# Codex Proxy

面向 Windows x64 的个人启动器。编译好的 CodexProxy.exe 在压缩包根目录中，通常只需运行该文件。

## 在 Windows 上构建

安装 Rust stable、MSVC C++ 生成工具和 Windows SDK，在 Visual Studio 的 x64 Native Tools 命令提示符中进入本文件所在目录。资源编译器 rc.exe 应在 PATH 中。

~~~powershell
cargo test --locked
cargo build --release --locked
~~~

输出文件为 target\release\CodexProxy.exe。

## 在 Linux 上交叉编译

需要 Rust stable、MinGW-w64 x64 工具链以及 windres。运行本地测试还需要系统的 OpenSSL 开发库。

~~~sh
rustup target add x86_64-pc-windows-gnu
cargo test --locked
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --release --locked --target x86_64-pc-windows-gnu
~~~

## 代码导读

- src/paths.rs 处理路径、配置、应用类型识别及子进程启动参数。
- src/platform.rs 通过 Windows 进程和应用包 API 识别安装位置。
- src/ui.rs 管理窗口消息、托盘、异步检测和运行状态。
- src/view.rs 定义界面布局和原生控件。
- src/net.rs 实现本机转发、SOCKS5、连通性检测和计数。
- src/tests.rs 用本地模拟服务器验证转发、认证、并发、重试和退出清理，同时检查路径和参数。
- assets 与 build.rs 提供图标、清单与版本资源。
- 使用的第三方库及其许可见压缩包内的 licenses 目录。

## 实机验收

1. 从桌面应用打开和完全退出两种状态启动，核对“完整路径”。
2. 选择包含空格与中文的目录并保存，重新打开确认保留。点击“自动识别”并保存后应恢复本机自动检测。
3. 测试代理成功后用代理模式启动，发送消息并查看连接计数。最小化到托盘，再打开窗口。
4. 完全退出桌面应用，等待转发停止，再普通启动。验证原图标和系统网络配置没有改变。

