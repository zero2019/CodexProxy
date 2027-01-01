# Changelog · 更新记录

[English](README.md) · [简体中文](README.zh-CN.md)

## v1.2.0 · 2027-01-01

- Click **Proxy launch**, then open Skydive at any time from the ChatGPT sidebar. Both apps share the same local relay and SOCKS5 upstream. You can close and reopen Skydive while the desktop proxy is running.
- Check the status at the bottom of the window. **All paths** includes the cumulative count of Skydive connections verified by process and domain.
- User `HTTPS_PROXY` is temporarily set for the desktop proxy session. Other apps launched during this interval can inherit it. Existing values and later edits are preserved. The launcher checks ownership before cleanup.
- This build replaces the earlier v1.2.0 ZIP. Download the new archive and checksum together. It retains the v1.1 window and removes the separate launch button and startup countdown.

- 点击 **代理启动** 后，随时从 ChatGPT 左侧栏打开 Skydive。两者共用同一个本机端口与 SOCKS5 上游。退出 Skydive 后可以再次从侧栏打开。
- 底部显示连接状态。**完整路径** 中可查看经进程与目标域名核实的 Skydive 累计连接数。
- 桌面代理会话期间临时设置用户 `HTTPS_PROXY`，新开的其他应用可能继承。已有配置和用户后续改动会保留。清理前核对会话标记。
- 此版本已替换原 v1.2.0 安装包。请重新下载压缩包和校验文件。保留 v1.1 界面，移除独立启动按钮和倒计时。

[Release notes · 发布说明](docs/releases/v1.2.0.md) · [Compare · 查看差异](https://github.com/zero2019/CodexProxy/compare/v1.1.0...v1.2.0)

## v1.1.0 · 2026-12-29

- Switch between Simplified Chinese and English from the main window, including during a proxy session. The tray menu, prompts, status and diagnostics follow the selection.
- Remember the language separately from other form edits. Existing 1.0 settings load in Simplified Chinese until a language is chosen.
- The relay, proxy checks, path detection and launch modes are unchanged from the public 1.0.0 baseline.

- 主窗口支持简体中文和英文即时切换，代理运行期间也可使用。托盘菜单、提示、运行状态和诊断信息同步切换。
- 单独记住语言选择，保留表单中尚未保存的修改。兼容 1.0 设置，首次升级默认显示简体中文。
- 相比公开的 1.0.0 基线，转发、代理检测、路径识别和启动方式保持不变。

[Release notes · 发布说明](docs/releases/v1.1.0.md) · [Compare · 查看差异](https://github.com/zero2019/CodexProxy/compare/v1.0.0...v1.1.0)

## v1.0.0 · 2026-12-29

- Initial Rust version for Windows x64 with per-session SOCKS5 forwarding, path detection, a working folder selector, connection tests, traffic counters and tray controls.
- The public source baseline replaces the original machine-specific default and its test fixture with `127.0.0.1:10808`. This tag documents the sanitized starting point. The earlier private executable is excluded.

- Rust 版 Windows x64 启动器，支持单次启动使用 SOCKS5、程序路径识别、工作目录选择、代理检测、流量统计和托盘操作。
- 公开基线已将原先面向单台电脑的默认地址和测试用例改为 `127.0.0.1:10808`。此标签用于记录整理后的源码起点，未收录早期个人版可执行文件。
