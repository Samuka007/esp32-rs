# ESP32 Lab05 - Rust Workspace

基于 espup 的 ESP32 Rust 开发环境，使用 Cargo workspace 管理三个实验项目。

## 环境要求

- Nix 包管理器（启用 flakes）
- TTGO T-Beam ESP32 开发板

## 快速开始

### 1. 进入开发环境

```bash
nix develop
```

### 2. 首次初始化（安装工具链）

**重要**：ESP32 需要 Xtensa 架构的专用 Rust 工具链。

```bash
# 1. 进入 nix 环境
nix develop

# 2. 安装 espup 和 Xtensa 工具链
init-esp

# 3. 激活环境（每次新开终端都需要）
source $HOME/export-esp.sh
```

这会安装：
- **espup** - ESP32 Rust 工具链管理器
- **Xtensa Rust** - ESP32 专用编译器

nix 环境已提供：
- **espflash** - 烧录工具（来自 nixpkgs）
- **ldproxy** - 链接器代理（来自 nixpkgs）
- **rust-analyzer** - Rust LSP（来自 nixpkgs）
- **clippy** - Rust 代码检查
- **rustfmt** - Rust 代码格式化

## Workspace 结构

```
esp32-rs/
├── Cargo.toml              # Workspace 定义
├── sdkconfig.defaults      # 共享的 ESP-IDF 配置
├── .cargo/
│   └── config.toml        # 共享的 Cargo 配置
├── lab05_webserver/        # Web 服务器项目
│   ├── Cargo.toml
│   ├── build.rs
│   └── src/main.rs
├── lab05_chatterbox/       # 聊天室项目
│   ├── Cargo.toml
│   ├── build.rs
│   └── src/main.rs
└── lab05_gps/             # GPS 读取项目
    ├── Cargo.toml
    ├── build.rs
    └── src/main.rs
```

## 构建项目

### 构建所有项目

```bash
cargo build --workspace --release
```

### 构建特定项目

```bash
# WebServer
cargo build -p lab05-webserver --release

# ChatterBox
cargo build -p lab05-chatterbox --release

# GPS
cargo build -p lab05-gps --release
```

### 烧录项目

```bash
# 方法 1: 使用 espflash 直接烧录二进制文件
espflash flash target/xtensa-esp32-espidf/release/lab05-webserver --monitor --port /dev/ttyUSB0
espflash flash target/xtensa-esp32-espidf/release/lab05-chatterbox --monitor --port /dev/ttyUSB0
espflash flash target/xtensa-esp32-espidf/release/lab05-gps --monitor --port /dev/ttyUSB0

# 方法 2: 使用辅助脚本（自动检测二进制）
flash-esp /dev/ttyUSB0
```

## 项目说明

### lab05-webserver
WiFi AP + Web 服务器控制 LED（GPIO13 和 GPIO14）

- **SSID**: `00110577`
- **Password**: `12345678`
- **URL**: http://192.168.4.1

功能：
- 连接 WiFi 后自动弹出网页
- 点击按钮控制两个 LED 开关
- 串口输出 LED 状态

### lab05-chatterbox
WiFi AP + 简单聊天室

- **SSID**: `ChatBox-<00110577>` (开放网络，无密码)
- **URL**: http://192.168.4.1

功能：
- 实时聊天室
- 消息存储在内存中
- 自动刷新显示新消息

### lab05-gps
AXP192 电源管理 + GPS NMEA 解析

硬件：
- **GPS 模块**: VKEL 9600 Bds
- **I2C**: GPIO21 (SDA), GPIO22 (SCL) - AXP192
- **UART**: GPIO34 (RX), GPIO12 (TX) - GPS

功能：
- 初始化 AXP192 电源管理芯片
- 启用 GPS 模块电源
- 解析 NMEA 数据输出经纬度、高度、卫星数等

## 共享依赖

所有项目共享 workspace 中定义的依赖版本：

```toml
[workspace.dependencies]
esp-idf-sys = { version = "0.35", features = ["binstart"] }
esp-idf-hal = "0.44"
esp-idf-svc = "0.49"
log = "0.4"
anyhow = "1"
embedded-svc = "0.28"
nmea = { version = "0.6", default-features = false, features = ["std"] }
```

## USB 权限设置（Linux）

```bash
# 创建 udev 规则
sudo tee /etc/udev/rules.d/50-esp32.rules << 'EOF'
SUBSYSTEM=="usb", ATTR{idVendor}=="10c4", ATTR{idProduct}=="ea60", MODE="0666", GROUP="dialout"
SUBSYSTEM=="usb", ATTR{idVendor}=="1a86", ATTR{idProduct}=="7523", MODE="0666", GROUP="dialout"
EOF

sudo udevadm control --reload-rules
sudo udevadm trigger
```

## 硬件连接

### TTGO T-Beam v1.1

| 功能 | GPIO | 说明 |
|------|------|------|
| LED1 | GPIO13 | 外部 LED |
| LED2 | GPIO14 | 板载 LED |
| I2C SDA | GPIO21 | AXP192 电源管理 |
| I2C SCL | GPIO22 | AXP192 电源管理 |
| UART TX | GPIO12 | GPS 模块 |
| UART RX | GPIO34 | GPS 模块 |
| AXP192 | I2C 0x34 | 电源管理芯片 |

## 首次编译

首次编译需要下载 ESP-IDF，可能需要较长时间（10-30分钟）：

```bash
# 确保已加载 ESP32 环境
source $HOME/export-esp.sh

# 构建所有项目
cargo build --workspace --release
```

## 故障排除

### 错误: `unknown target triple 'xtensa'`
**原因**: 未安装 ESP32 Xtensa 工具链  
**解决**:
```bash
# 1. 确保在 nix 环境中
nix develop

# 2. 安装工具链
init-esp
source $HOME/export-esp.sh

# 3. 验证安装
rustc --print target-list | grep xtensa
```

### 错误: `cargo-espflash not found`
**解决**: nix 环境已提供 espflash，直接使用：
```bash
espflash flash <binary> --monitor
```

### 错误: `libz.so.1: cannot open shared object file`
**原因**: espup 安装的 libclang 缺少 zlib  
**解决**: flake.nix 已添加 zlib，重新进入 nix 环境：
```bash
# 退出并重新进入
exit
nix develop

# 然后重新编译
source $HOME/export-esp.sh
cargo build -p lab05-webserver --release
```

### 找不到目标
```bash
rustup target add xtensa-esp32-espidf
```

### 链接错误
确保已运行 `source $HOME/export-esp.sh`

### 串口权限
```bash
sudo usermod -a -G dialout $USER
# 然后重新登录
```

## VS Code 配置

项目已包含 `.vscode/settings.json`，自动配置了 rust-analyzer：

```json
{
  "rust-analyzer.cargo.target": "xtensa-esp32-espidf",
  "rust-analyzer.checkOnSave.allTargets": false,
  "rust-analyzer.cargo.features": ["all"]
}
```

推荐安装的扩展：
- **rust-analyzer** - Rust 语言支持
- **Even Better TOML** - TOML 文件支持
- **Crates** - Cargo.toml 依赖版本管理

确保在 nix develop 环境中启动 VS Code：
```bash
nix develop
code .
```