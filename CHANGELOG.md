# Changelog · 更新记录

[English](README.md) · [简体中文](README.zh-CN.md)

## v1.2.0 · 2027-01-01

- Start the Microsoft Store version of Skydive using a separate HTTP-to-SOCKS5 relay while the main desktop session stays open.
- Check the local client process and target hostname before showing a verified Skydive connection. Stop its relay independently.
- Ask before a temporary user-level `HTTPS_PROXY` change. Preserve existing values and later edits. Include cleanup on launch, timeout and failure, a short-lived cleanup helper and recovery on the next launch.
- Reuse 1.0 and 1.1 settings. The desktop and CLI launch buttons keep their existing behavior.

- 新增 **Skydive 代理** 按钮。Windows 商店版 Skydive 使用独立的本机转发端口，可与桌面代理同时运行。
- 根据客户端进程和目标域名判断连接来源，单独显示端口流量，支持独立停止。
- 确认后才短暂设置用户级 `HTTPS_PROXY`。保留既有配置和用户后续修改。启动成功、超时或失败时尝试清理，另有临时清理进程和再次启动时的恢复检查。
- 兼容 1.0 与 1.1 的设置，沿用现有桌面和 CLI 启动方式。

[中文升级指南](UPGRADE.zh-CN.md) · [English upgrade guide](UPGRADE.md) · [Release notes · 发布说明](docs/releases/v1.2.0.md) · [Compare · 查看差异](https://github.com/zero2019/CodexProxy/compare/v1.1.0...v1.2.0)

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
