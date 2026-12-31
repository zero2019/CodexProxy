# 升级到 Codex Proxy 1.2.0

**简体中文** · [English](UPGRADE.md)　|　[中文主页](README.zh-CN.md) · [下载 1.2.0](https://github.com/zero2019/CodexProxy/releases/tag/v1.2.0)

## 从 1.1 或 1.0 升级

1. 保存工作，退出正在由旧启动器转发的应用，然后右键托盘中的 Codex Proxy，选择 **退出启动器**。关闭窗口可能只会让它收至托盘。
2. 从发布页下载 `CodexProxy-v1.2.0-Windows-x64.zip` 和 `SHA256SUMS.txt`。在下载目录打开 PowerShell，对比以下两条命令显示的 SHA-256 值。便携程序未签名。

   ~~~powershell
   Get-FileHash .\CodexProxy-v1.2.0-Windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ~~~

3. 解压到新文件夹，运行 `CodexProxy.exe`，确认顶部显示 **v1.2.0**。旧版可以保留备用。若平时使用快捷方式，请确保它指向新版。
4. 核对代理主机、端口、程序路径、工作目录及语言。沿用 `%LOCALAPPDATA%\CodexProxyRust\settings.json`，无需复制或重置。账号密码需重新输入。1.0 没有语言记录，首次升级默认简体中文。

如果只使用普通启动、桌面端代理或 CLI，操作和 1.1 一样。Skydive 功能需要单独点击并确认。

## 第一次使用 Skydive 代理

需要支持 Skydive 的 Windows 商店版 ChatGPT 和有使用资格的账号。请先按照 [OpenAI 的设置说明](https://help.openai.com/en/articles/20001745-using-skydive-on-mac-and-windows) 在桌面端完成首次设置。启动器不提供账号权限，也不会自动开启麦克风或提交操作指令。

1. 打开 ChatGPT 桌面版。需要主程序也走代理时，先点绿色 **代理启动**。如果 ChatGPT 已经运行，可以保持打开。
2. 从任务栏完全退出已有的 Skydive，停止当前任务后确认进程已结束。仅最小化窗口可能仍保留旧进程。
3. 核对上方 SOCKS5 设置并点 **测试代理**。如需保存改动，请先点 **保存设置**。蓝色按钮使用当前输入，不会另存一套密码或覆盖已保存的程序路径。
4. 点击蓝色 **Skydive 代理**，阅读提示并确认。此时请暂缓打开其他应用。等待 Skydive 窗口出现后，输入一句简单的文字，例如“只回答你好，不操作电脑”。
5. 查看 **Skydive** 一行。顶部仪表和底部状态仍属于主程序，不能据此判断 Skydive 是否通过代理。启动器可收至托盘。

| Skydive 状态 | 含义和操作 |
| --- | --- |
| 等待流量 | 已检测到进程，专用端口还没有成功转发连接。发送文字请求，观察状态变化。 |
| 来源待确认 | 专用端口已有连接，尚不能同时确认进程和 OpenAI 目标域名。检查 Skydive 是否确实回复。 |
| 已确认 OpenAI 连接 | 本次会话至少一个成功转发的连接同时符合进程和域名条件。此处显示累计连接数和整个专用端口的流量，无法证明所有流量或语音通道均走代理。 |
| 已停止 / 已退出 | 只停止了 Skydive 的转发。重新使用前先退出旧 Skydive 进程，再点蓝色按钮。 |

**停止转发** 会断开 Skydive 专用端口，并让 Skydive 程序保持打开。正常退出 Skydive 后，启动器连续三次检测不到该进程便自动停止对应转发。退出 Codex Proxy 会停止它管理的全部转发。

## 临时设置与故障排查

部分 Windows 版本下，Skydive 的后端可能收不到 ChatGPT 启动进程的代理变量。此功能采用社区报告的兼容办法，具体效果取决于 Windows 和 ChatGPT 版本。参见 [问题 71752](https://github.com/openai/codex/issues/71752) 和 [问题 70062](https://github.com/openai/codex/issues/70062)。

- 确认后先经 SOCKS5 验证 `chatgpt.com` 的 TLS 连接，再开启独立的本机 HTTP 转发端口。预检流量不计入 Skydive 成功连接。
- 在 Windows 激活 Skydive 时，启动器临时向当前用户的 `HKCU\Environment\HTTPS_PROXY` 写入 `http://127.0.0.1:临时端口`。检测到进程后立即尝试清理，启动等待上限为 12 秒。此操作不改 Windows 系统代理、VPN 或 TUN，不广播环境变更，也不会把上游密码写入注册表。
- **这段时间启动的其他应用也可能继承该变量，并在清理后继续使用它。** 请只在可信且允许更改用户环境的电脑上使用。若其他应用受到影响，请在清理完成后重启相应应用。
- 若已有 `HTTPS_PROXY`，即使值为空，启动器也会取消本次操作。不要为此删除组织管理的配置。如果商店版未安装、权限不足、代理检测失败或 Skydive 仍在运行，请按窗口提示处理。
- 清理时会比对临时端口和本次记录，保留其他程序或用户改写的新值。启动期间可能短暂出现第二个 `CodexProxy.exe` 进程，负责异常退出时的清理。若断电或清理报错，先重新打开 1.2，再检查用户环境变量。不要手动删除来源不明的代理地址。
- 连接判断只在本机将端口对应到进程。识别范围为 `Skydive.exe` 或其直接子进程 `codex.exe`，目标为 `chatgpt.com`、`openai.com` 及其子域。权限限制、进程退出过快、使用 IP 或其他域名都可能导致无法确认。

## 回退

保存工作，完全退出 Skydive、相关桌面应用和启动器。确认没有待清理提示后，运行保留的 [1.1.0](https://github.com/zero2019/CodexProxy/releases/tag/v1.1.0)。两版共用同一份设置，1.1 不提供独立的 Skydive 转发。
