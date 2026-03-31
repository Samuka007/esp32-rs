use anyhow::Result;
use embedded_svc::http::Method;
use embedded_svc::io::Write;
use embedded_svc::wifi::{AccessPointConfiguration, Configuration};
use esp_idf_hal::gpio::PinDriver;
use esp_idf_hal::prelude::*;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::http::server::{Configuration as HttpConfig, EspHttpServer};
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::EspWifi;
use esp_idf_sys as _;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

// WiFi AP 配置
const SSID: &str = "00110577";
const PASSWORD: &str = "12345678";

// LED 状态 - 使用原子变量
static LED1_STATE: AtomicBool = AtomicBool::new(false);
static LED2_STATE: AtomicBool = AtomicBool::new(false);

// HTML 页面生成
fn generate_html() -> String {
    let led1 = LED1_STATE.load(Ordering::Relaxed);
    let led2 = LED2_STATE.load(Ordering::Relaxed);

    format!(
        r##"<!DOCTYPE html>
<html>
<head>
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>ESP32 LED Control</title>
    <style>
        html {{ font-family: Helvetica; display: inline-block; margin: 0px auto; text-align: center; }}
        body {{ margin-top: 50px; }}
        h1 {{ color: #444444; margin: 50px auto 30px; }}
        h3 {{ color: #444444; margin-bottom: 50px; }}
        .button {{
            display: block;
            width: 80px;
            background-color: #3498db;
            border: none;
            color: white;
            padding: 13px 30px;
            text-decoration: none;
            font-size: 25px;
            margin: 0px auto 35px;
            cursor: pointer;
            border-radius: 4px;
        }}
        .button-on {{ background-color: #3498db; }}
        .button-on:active {{ background-color: #2980b9; }}
        .button-off {{ background-color: #34495e; }}
        .button-off:active {{ background-color: #2c3e50; }}
        p {{ font-size: 14px; color: #888; margin-bottom: 10px; }}
    </style>
</head>
<body>
    <h1>ESP32 Web Server</h1>
    <h3>Using Access Point(AP) Mode</h3>
    <p>LED1 Status: {}</p><a class="button button-{}" href="/led1{}">{}</a>
    <p>LED2 Status: {}</p><a class="button button-{}" href="/led2{}">{}</a>
</body>
</html>"##,
        if led1 { "ON" } else { "OFF" },
        if led1 { "off" } else { "on" },
        if led1 { "off" } else { "on" },
        if led1 { "OFF" } else { "ON" },
        if led2 { "ON" } else { "OFF" },
        if led2 { "off" } else { "on" },
        if led2 { "off" } else { "on" },
        if led2 { "OFF" } else { "ON" },
    )
}

fn main() -> Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    log::info!("Lab05 WebServer Starting...");

    let peripherals = Peripherals::take()?;
    let sysloop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // 初始化 LED
    let mut led1 = PinDriver::output(peripherals.pins.gpio13)?;
    let mut led2 = PinDriver::output(peripherals.pins.gpio14)?;
    led1.set_low()?;
    led2.set_low()?;

    // 配置 WiFi AP
    log::info!("Setting up WiFi AP: {}", SSID);
    let mut wifi = EspWifi::new(peripherals.modem, sysloop.clone(), Some(nvs))?;

    let ap_config = AccessPointConfiguration {
        ssid: heapless::String::<32>::from_str(SSID).unwrap(),
        password: heapless::String::<64>::from_str(PASSWORD).unwrap(),
        ssid_hidden: false,
        channel: 1,
        ..Default::default()
    };

    wifi.set_configuration(&Configuration::AccessPoint(ap_config))?;
    wifi.start()?;

    log::info!("WiFi AP started");
    log::info!("SSID: {}", SSID);
    log::info!("Password: {}", PASSWORD);
    log::info!("Connect to http://192.168.4.1");

    // 创建 HTTP 服务器
    let mut server = EspHttpServer::new(&HttpConfig::default())?;

    // 主页
    server.fn_handler("/", Method::Get, |req| {
        let html = generate_html();
        req.into_ok_response()?.write_all(html.as_bytes())?;
        Ok(())
    })?;

    // LED1 ON
    server.fn_handler("/led1on", Method::Get, |req| {
        LED1_STATE.store(true, Ordering::Relaxed);
        log::info!("GPIO13 Status: ON");
        let html = generate_html();
        req.into_ok_response()?.write_all(html.as_bytes())?;
        Ok(())
    })?;

    // LED1 OFF
    server.fn_handler("/led1off", Method::Get, |req| {
        LED1_STATE.store(false, Ordering::Relaxed);
        log::info!("GPIO13 Status: OFF");
        let html = generate_html();
        req.into_ok_response()?.write_all(html.as_bytes())?;
        Ok(())
    })?;

    // LED2 ON
    server.fn_handler("/led2on", Method::Get, |req| {
        LED2_STATE.store(true, Ordering::Relaxed);
        log::info!("GPIO14 Status: ON");
        let html = generate_html();
        req.into_ok_response()?.write_all(html.as_bytes())?;
        Ok(())
    })?;

    // LED2 OFF
    server.fn_handler("/led2off", Method::Get, |req| {
        LED2_STATE.store(false, Ordering::Relaxed);
        log::info!("GPIO14 Status: OFF");
        let html = generate_html();
        req.into_ok_response()?.write_all(html.as_bytes())?;
        Ok(())
    })?;

    log::info!("HTTP server started on port 80");

    // 主循环 - 更新 LED 硬件状态
    loop {
        let s1 = LED1_STATE.load(Ordering::Relaxed);
        let s2 = LED2_STATE.load(Ordering::Relaxed);

        if s1 {
            led1.set_high()?;
        } else {
            led1.set_low()?;
        }

        if s2 {
            led2.set_high()?;
        } else {
            led2.set_low()?;
        }

        thread::sleep(Duration::from_millis(100));
    }
}
