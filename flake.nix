{
  description = "ESP32 Rust Dev Environment with espup";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-24.11";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { 
          inherit system;
          config.allowUnfree = true;
        };
        
        # ESP32 需要的工具和库
        espDeps = with pkgs; [
          # 基础构建工具
          gcc
          gnumake
          cmake
          ninja
          git
          wget
          curl
          
          # Python 工具（ESP-IDF 需要）
          python3
          python3Packages.pip
          python3Packages.virtualenv
          
          # 串口通信
          picocom
          minicom
          
          # USB 工具
          usbutils
          
          # 其他依赖
          openssl
          pkg-config
          libudev-zero
          
          # 库依赖（bindgen/LLVM 需要）
          zlib
          libxml2
          ncurses
          clang_16
          llvmPackages_16.libllvm
          
          # 从 nixpkgs 安装 ESP 工具（更稳定）
          espflash  # 来自 nixpkgs
          ldproxy   # 来自 nixpkgs
          
          # Rust 开发工具
          rust-analyzer
          clippy
          rustfmt
          
          # 基础 Rust（用于安装 espup）
          rustup
        ];
        
        # 确保 cargo bin 在 PATH 中
        cargoBinPath = "$HOME/.cargo/bin";
        
        # espup 安装脚本 - 只安装工具链
        init-esp = pkgs.writeShellScriptBin "init-esp" ''
          set -e
          echo "Setting up ESP32 Rust environment..."
          
          # 检查 espup 是否已安装
          if ! command -v espup &> /dev/null; then
            echo "Installing espup..."
            cargo install espup
          fi
          
          # 安装 ESP32 工具链
          if [ ! -d "$HOME/.rustup/toolchains/esp" ]; then
            echo "Installing ESP32 Rust toolchain..."
            espup install
          else
            echo "ESP32 toolchain already installed"
          fi
          
          echo ""
          echo "Setup complete! Run 'source $HOME/export-esp.sh' to activate the environment."
        '';
        
        # 构建脚本
        build-esp = pkgs.writeShellScriptBin "build-esp" ''
          if [ -f "$HOME/export-esp.sh" ]; then
            source "$HOME/export-esp.sh"
          fi
          cargo build --target xtensa-esp32-espidf --release
        '';
        
        # 烧录脚本 - 使用 nixpkgs 的 espflash
        flash-esp = pkgs.writeShellScriptBin "flash-esp" ''
          PORT="''${1:-/dev/ttyUSB0}"
          if [ -f "$HOME/export-esp.sh" ]; then
            source "$HOME/export-esp.sh"
          fi
          
          # 使用 espflash 直接烧录（nixpkgs 版本）
          if [ -f "target/xtensa-esp32-espidf/release/lab05-webserver" ]; then
            espflash flash target/xtensa-esp32-espidf/release/lab05-webserver --monitor --port "$PORT"
          elif [ -f "target/xtensa-esp32-espidf/release/lab05-chatterbox" ]; then
            espflash flash target/xtensa-esp32-espidf/release/lab05-chatterbox --monitor --port "$PORT"
          elif [ -f "target/xtensa-esp32-espidf/release/lab05-gps" ]; then
            espflash flash target/xtensa-esp32-espidf/release/lab05-gps --monitor --port "$PORT"
          else
            echo "No binary found. Build first with: cargo build --release"
            exit 1
          fi
        '';

      in
      {
        devShells.default = pkgs.mkShell {
          name = "esp32-rust-dev";
          
          buildInputs = espDeps ++ [ 
            init-esp 
            build-esp 
            flash-esp 
          ];

          shellHook = ''
            # 确保 cargo bin 在 PATH 中
            export PATH="${cargoBinPath}:$PATH"
            
            # 修复库依赖问题（espup 安装的 libclang 需要）
            export LD_LIBRARY_PATH="${pkgs.zlib}/lib:${pkgs.libxml2.out}/lib:${pkgs.stdenv.cc.cc.lib}/lib:$LD_LIBRARY_PATH"
            
            # 设置 ESP 工具链
            export RUSTUP_TOOLCHAIN="esp"
            
            echo "========================================="
            echo "ESP32 Rust Development Environment"
            echo "========================================="
            echo ""
            echo "First time setup:"
            echo "  1. Run: init-esp"
            echo "  2. Run: source \$HOME/export-esp.sh"
            echo ""
            echo "Available tools:"
            echo "  espflash --version    - Check espflash version"
            echo "  ldproxy --version     - Check ldproxy version"
            echo "  rust-analyzer --version - Check rust-analyzer version"
            echo ""
            echo "Build commands:"
            echo "  cargo build -p lab05-webserver --release"
            echo "  cargo build -p lab05-chatterbox --release"
            echo "  cargo build -p lab05-gps --release"
            echo ""
            echo "Flash commands:"
            echo "  flash-esp [PORT]    - Flash and monitor"
            echo "  espflash flash <binary> --monitor --port /dev/ttyUSB0"
            echo ""
            
            # 如果已安装，自动加载环境
            if [ -f "$HOME/export-esp.sh" ]; then
              source "$HOME/export-esp.sh"
              echo "✓ ESP32 toolchain loaded"
            else
              echo "⚠️  ESP32 toolchain not installed yet. Run 'init-esp' first."
            fi
          '';
        };
      }
    );
}