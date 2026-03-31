use anyhow::Result;
use esp_idf_hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_hal::prelude::*;
use esp_idf_hal::uart::{config as UartConfig, UartDriver};
use esp_idf_sys as _;
use nmea::Nmea;
use std::io::BufRead;
use std::thread;
use std::time::Duration;

// AXP192 寄存器地址
const AXP192_SLAVE_ADDR: u8 = 0x34;
const AXP192_LDO2_VOLTAGE: u8 = 0x28;
const AXP192_LDO3_VOLTAGE: u8 = 0x29;
const AXP192_LDO23_DC123_EXT_CTL: u8 = 0x12;

// AXP192 电源管理芯片驱动
struct Axp192<I2C> {
    i2c: I2C,
}

impl<I2C> Axp192<I2C>
where
    I2C: embedded_hal::i2c::I2c,
{
    fn new(i2c: I2C) -> Self {
        Self { i2c }
    }

    fn init(&mut self) -> Result<()> {
        log::info!("Initializing AXP192...");

        // 启用 LDO2, LDO3 (GPS 电源)
        let mut reg = self.read_register(AXP192_LDO23_DC123_EXT_CTL)?;
        reg |= 0x04 | 0x08; // LDO2 和 LDO3 使能
        self.write_register(AXP192_LDO23_DC123_EXT_CTL, reg)?;

        // 设置电压为 3.3V (0xC0 = 3.3V)
        self.write_register(AXP192_LDO2_VOLTAGE, 0xC0)?;
        self.write_register(AXP192_LDO3_VOLTAGE, 0xC0)?;

        log::info!("AXP192 initialized - GPS power enabled");
        Ok(())
    }

    fn enable_gps(&mut self) -> Result<()> {
        let mut reg = self.read_register(AXP192_LDO23_DC123_EXT_CTL)?;
        reg |= 0x04; // LDO2 使能位
        self.write_register(AXP192_LDO23_DC123_EXT_CTL, reg)?;
        Ok(())
    }

    fn write_register(&mut self, reg: u8, value: u8) -> Result<()> {
        self.i2c.write(AXP192_SLAVE_ADDR, &[reg, value])?;
        Ok(())
    }

    fn read_register(&mut self, reg: u8) -> Result<u8> {
        let mut buf = [0u8; 1];
        self.i2c.write_read(AXP192_SLAVE_ADDR, &[reg], &mut buf)?;
        Ok(buf[0])
    }
}

fn main() -> Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    log::info!("Lab05 GPS Starting...");
    log::info!("TTGO T-Beam GPS VKEL 9600 Bds");

    let peripherals = Peripherals::take()?;

    // 初始化 I2C（用于 AXP192）
    let i2c_config = I2cConfig::new().baudrate(400.kHz().into());
    let i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio21, // SDA
        peripherals.pins.gpio22, // SCL
        &i2c_config,
    )?;

    // 初始化 AXP192
    let mut axp = Axp192::new(i2c);
    match axp.init() {
        Ok(_) => log::info!("AXP192 Begin PASS"),
        Err(e) => {
            log::error!("AXP192 Begin FAIL: {:?}", e);
            // 继续执行，可能 AXP192 不可用
        }
    }

    // 初始化 UART1 用于 GPS
    let uart_config = UartConfig::Config::new()
        .baudrate(Hertz(9600))
        .data_bits(UartConfig::DataBits::DataBits8)
        .parity_none()
        .stop_bits(UartConfig::StopBits::STOP1);

    let mut gps_uart = UartDriver::new(
        peripherals.uart1,
        peripherals.pins.gpio12, // TX
        peripherals.pins.gpio34, // RX
        Option::<AnyIOPin>::None,
        Option::<AnyIOPin>::None,
        &uart_config,
    )?;

    log::info!("GPS UART initialized at 9600 baud");
    log::info!("RX: GPIO34, TX: GPIO12");
    log::info!("Waiting for GPS data...");

    // NMEA 解析器
    let mut nmea_parser = Nmea::default();
    let mut line_buffer = String::new();
    let mut last_chars_processed: usize = 0;
    let start_time = std::time::Instant::now();

    loop {
        // 读取 GPS 数据
        let mut buf = [0u8; 128];
        match gps_uart.read(&mut buf, 10) {
            Ok(len) if len > 0 => {
                let data = &buf[..len];

                // 逐字节处理
                for &byte in data {
                    if byte == b'\n' || byte == b'\r' {
                        if !line_buffer.is_empty() {
                            // 处理完整的一行 NMEA 数据
                            if line_buffer.starts_with('$') {
                                // 尝试解析这一行
                                if let Err(e) = nmea_parser.parse(&line_buffer) {
                                    // 解析错误是正常的，记录但不 panic
                                    let _ = e;
                                }
                            }
                            line_buffer.clear();
                        }
                    } else {
                        line_buffer.push(byte as char);
                    }
                }

                last_chars_processed += len;
            }
            _ => {}
        }

        // 每秒输出一次 GPS 数据
        if start_time.elapsed().as_millis() % 1000 < 50 {
            print_gps_data(&nmea_parser);

            // 检查是否收到数据（5秒后）
            if start_time.elapsed().as_secs() > 5 && last_chars_processed < 10 {
                log::warn!("No GPS data received: check wiring");
            }
        }

        thread::sleep(Duration::from_millis(100));
    }
}

fn print_gps_data(nmea: &Nmea) {
    // 纬度
    if let Some(lat) = nmea.latitude {
        log::info!("Latitude  : {:.5}", lat);
    } else {
        log::info!("Latitude  : --");
    }

    // 经度
    if let Some(lon) = nmea.longitude {
        log::info!("Longitude : {:.4}", lon);
    } else {
        log::info!("Longitude : --");
    }

    // 卫星数
    if let Some(sats) = nmea.num_of_fix_satellites {
        log::info!("Satellites: {}", sats);
    } else {
        log::info!("Satellites: --");
    }

    // 高度
    if let Some(alt) = nmea.altitude {
        log::info!("Altitude  : {:.1} M", alt);
    } else {
        log::info!("Altitude  : --");
    }

    // 时间
    if let Some(time) = &nmea.fix_time {
        log::info!(
            "Time      : {:02}:{:02}:{:02}",
            time.hours,
            time.minutes,
            time.seconds
        );
    } else {
        log::info!("Time      : --:--:--");
    }

    // 速度
    if let Some(speed) = nmea.speed_over_ground {
        log::info!("Speed     : {:.1} km/h", speed);
    } else {
        log::info!("Speed     : --");
    }

    log::info!("**********************");
}
