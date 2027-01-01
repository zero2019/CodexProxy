# 升级到 Codex Proxy v1.2.0

**简体中文** · [English](UPGRADE.md) · [中文主页](README.zh-CN.md) · [正式版下载](https://github.com/zero2019/CodexProxy/releases/tag/v1.2.0)

这次发布已替换同名的旧版。新版从 ChatGPT 左侧栏打开 Skydive。若窗口仍有独立的蓝色 Skydive 按钮，请检查托盘里是否仍在运行旧版，或快捷方式是否指向旧文件。

## 从 1.0、1.1、测试版或早期 1.2 升级

1. 保存工作，完全退出 Skydive，再从系统托盘退出 ChatGPT / Codex。右键旧版 Codex Proxy 的托盘图标，选择 **退出启动器**。仅关闭窗口可能会收至托盘。
2. 从同一个[发布页](https://github.com/zero2019/CodexProxy/releases/tag/v1.2.0)重新下载 `CodexProxy-v1.2.0-Windows-x64.zip` 和 `SHA256SUMS.txt`。此前下载过同名文件的用户请留意浏览器添加的序号。程序为未签名的 Windows 10 / 11 x64 便携版。
3. 在下载目录打开 PowerShell，核对下面两条命令显示的 SHA-256 值。

   ~~~powershell
   Get-FileHash .\CodexProxy-v1.2.0-Windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ~~~

4. 解压到新目录，运行 `CodexProxy.exe`。**完整路径** 中应显示 v1.2.0。解压后的文件夹包含程序校验值 `SHA256.txt`。如有快捷方式，请确认指向新目录。
5. 原有代理地址、端口、程序路径、工作目录和语言保存在 `%LOCALAPPDATA%\CodexProxyRust\settings.json`，无需复制。若代理要求认证，请重新填写账号和密码。

## 使用侧栏自动代理

1. 确认桌面版已支持 Skydive，账号有权限并已完成[首次设置](https://help.openai.com/en/articles/20001745-using-skydive-on-mac-and-windows)。选择桌面程序作为启动目标。
2. 核对 SOCKS5 服务器和端口，点击绿色 **代理启动**。启动器会先经 SOCKS5 检查 `chatgpt.com` 连接和 TLS 证书。可将启动器收至托盘。
3. 需要时点击 ChatGPT 左侧栏的 **Skydive**。没有倒计时，退出 Skydive 后也能从侧栏再次打开。
4. 在 Skydive 中发送一条文字请求，例如“只回复你好，不操作电脑”。核对启动器底部提示。

| 状态 | 含义 |
| --- | --- |
| Skydive 已就绪 | 已为本次会话准备代理，可从侧栏打开。 |
| Skydive 已运行，等待确认 OpenAI 连接 | 启动器检测到进程，尚未确认该进程的代理连接。 |
| Skydive 已确认 OpenAI 连接 | 本次运行的 Skydive 或其直接子进程已通过转发端口连接 OpenAI 域名。 |
| Skydive 进程状态未知 | Windows 暂时无法确认进程状态，请稍后复查。 |

**完整路径** 会显示本次会话的 Skydive 累计确认数。顶部仪表统计整个端口的流量，可能包含其他程序。连接识别范围为 `Skydive.exe` 或其直接子进程 `codex.exe`，目标为 `chatgpt.com`、`openai.com` 及其子域。客户端版本、进程权限和其他通信通道都会影响识别结果。一条确认记录无法证明全部语音等流量均经代理。

## 网络和清理

- 代理会话在本机 `127.0.0.1` 的临时端口接收请求。HTTPS 通过 HTTP CONNECT 建立隧道，启动器用所填的 SOCKS5 服务器连接目标。代理认证信息只在内存中使用。
- **桌面代理会话期间会临时设置当前用户的 `HTTPS_PROXY`。** 其他新开的应用也可能继承它。请在可信且允许更改用户环境的电脑上使用。普通启动、单独测试代理和 CLI 启动不会设置这个用户变量。程序不更改 Windows 系统代理、VPN 或 TUN。
- 若已有 `HTTPS_PROXY`，原值会保留。选择仅为桌面版启动时，Skydive 自动代理不可用。不要删除来源不明的配置。若用户或其他软件改写本次设置，启动器会保留新值。
- 退出 Skydive 不影响桌面代理。完全退出桌面版并等启动器显示已退出，或直接退出启动器，会停止共享转发并尝试清理本次设置。仅收至托盘会保留会话。若其他程序仍保留旧端口，请重启受影响的程序。
- 任务管理器中可能看到两个 `CodexProxy.exe`。第二个是清理助手，等待本次会话结束或启动器异常退出。断电或出现清理提示后，重新打开本版启动器以检查遗留设置。

## 回退

先退出 Skydive、桌面版和启动器。确认没有清理警告后，运行保留的 [v1.1.0](https://github.com/zero2019/CodexProxy/releases/tag/v1.1.0)。两版共用设置文件，1.1.0 不提供侧栏自动代理。
