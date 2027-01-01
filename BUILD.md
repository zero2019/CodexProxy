# Build and test · 编译与测试

[English overview](README.md) · [中文说明](README.zh-CN.md)

## Windows x64

Install stable Rust for `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools and the Windows SDK. Open an x64 Native Tools Command Prompt at the repository root and make sure `rc.exe` is on PATH.

安装 Rust 稳定版（MSVC x64）、Visual Studio C++ 生成工具和 Windows SDK。在 x64 Native Tools 命令提示符中进入仓库根目录，确认可用 `rc.exe`。

~~~powershell
cargo fmt --all -- --check
cargo test --locked -- --include-ignored
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
~~~

Output · 输出文件　`target\release\CodexProxy.exe`

## Cross-compile on Linux · Linux 交叉编译

Use stable Rust and MinGW-w64 with the x64 GCC linker and `windres`. Host tests use OpenSSL development files and `pkg-config`. Set `WINDRES` if the resource compiler has a nonstandard name. Adjust the linker name if your distribution uses a suffix such as `-posix`.

准备 Rust 稳定版、MinGW-w64 的 x64 GCC 链接器和 `windres`。运行 Linux 本机测试还需要 OpenSSL 开发库及 `pkg-config`。资源编译器路径可用 `WINDRES` 指定。部分发行版的链接器名称带 `-posix` 后缀，按实际情况调整。

~~~sh
rustup target add x86_64-pc-windows-gnu
rustup component add rustfmt clippy
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo fmt --all -- --check
cargo test --locked -- --include-ignored
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --no-run
export RUSTFLAGS="--remap-path-prefix=$HOME=/build/home --remap-path-prefix=$PWD=/build/CodexProxy -C link-arg=-Wl,--no-insert-timestamp"
cargo build --release --locked --target x86_64-pc-windows-gnu
~~~

Output · 输出文件　`target/x86_64-pc-windows-gnu/release/CodexProxy.exe`

Host tests use local mock servers. The cross-target `--no-run` step checks that the Windows tests link. Exercise the native window and tray on Windows separately.

本机测试使用本地模拟服务器。交叉编译中的 `--no-run` 步骤检查 Windows 测试程序能否成功链接。窗口和托盘操作需另行在 Windows 上验证。

## Windows checklist · Windows 实机检查

1. Start with a saved 1.0 configuration. Verify the proxy, app and working folder under **All paths**.
   使用 1.0 的配置启动，核对代理地址，点 **完整路径** 对照程序和工作目录。
2. Edit a field without saving, switch languages twice, then restart without saving. Check the original saved value and the last language. Repeat during forwarding and check the traffic counters.
   修改一项输入，先不保存，来回切换语言后退出重开。核对原来保存的值和最后一次选择的语言。转发过程中再切换一次，查看连接和流量计数。
3. Test a folder with spaces and Chinese characters. Check both languages in dialogs, the tray and the running status. Test both desktop and CLI targets where available.
   选择含空格和中文的路径，核对两种语言下的弹窗、托盘和运行状态。有条件时分别测试桌面版和命令行版。
4. Quit the proxied app fully. Check that forwarding stops, then use **Normal launch** and the original shortcut in turn.
   完全退出通过代理启动的应用，确认转发停止，再分别检查 **普通启动** 和原有快捷方式。

## Versioning · 版本管理

The `main` branch uses annotated `vMAJOR.MINOR.PATCH` tags. For each release, update `Cargo.toml`, `Cargo.lock`, `assets/app.rc` and `assets/app.manifest` together. Record the changes in `CHANGELOG.md`, prepare bilingual notes in `docs/releases/` and build from the tagged commit. Keep local settings and binaries out of Git. Attach the Windows ZIP and `SHA256SUMS.txt` to the corresponding GitHub release.

在 `main` 分支使用 `v主版本.次版本.修订号` 附注标签。发版时同步更新上述四个版本文件，补充更新记录和双语发布说明，使用对应标签的源码编译。不要提交本机设置和编译产物。将 Windows 压缩包及校验文件上传到对应的 GitHub Release。

## Sidebar testing · 侧栏验证

The timed test waits 13 seconds and uses the same loopback endpoint for simulated desktop clients and two Skydive process IDs. It does not modify the host environment. The Windows session and its cleanup helper require separate native verification.

计时测试在模拟桌面版请求后等待 13 秒，用两个模拟的 Skydive 进程标识重复接入同一端口。测试不会修改宿主环境。Windows 会话和异常清理助手需在实机上单独核对。

1. Follow [these steps](UPGRADE.md) on a trusted Windows PC. Compare the user proxy before startup, while idle, after reopening Skydive and after fully quitting ChatGPT. The following command checks presence only.
   在可信的 Windows 电脑上按[测试说明](UPGRADE.zh-CN.md)操作。启动前、空闲时、重开 Skydive 后以及完全退出桌面版后，用下列命令核对用户环境变量是否存在。命令不会输出代理值。

   ~~~powershell
   $null -ne [Environment]::GetEnvironmentVariable('HTTPS_PROXY', 'User')
   ~~~

2. Verify that the desktop and Skydive share the relay, that an existing user value is preserved and that normal launch and the CLI do not install a user proxy.
   检查是否共用转发端口、是否保留已有配置，以及普通启动和 CLI 启动是否保持用户环境不变。
