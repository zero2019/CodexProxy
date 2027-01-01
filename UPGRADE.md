# Upgrade to Codex Proxy v1.2.0

[简体中文](UPGRADE.zh-CN.md) · **English** · [Overview](README.md) · [Download](https://github.com/zero2019/CodexProxy/releases/tag/v1.2.0)

This release replaces the earlier download under the same version. Open Skydive from the ChatGPT sidebar. If you still see a separate blue Skydive button, check for the old launcher in the tray or a shortcut pointing to the previous executable.

## Upgrade from 1.0, 1.1, a test build or the earlier 1.2

1. Save your work. Quit Skydive and fully quit ChatGPT / Codex from the system tray. Right-click the previous Codex Proxy tray icon and select **Quit launcher**. Closing the window may just hide it.
2. Download fresh copies of `CodexProxy-v1.2.0-Windows-x64.zip` and `SHA256SUMS.txt` from the same [release](https://github.com/zero2019/CodexProxy/releases/tag/v1.2.0). Check for duplicate filenames if you downloaded the original archive. The portable Windows 10 / 11 x64 executable is unsigned.
3. Open PowerShell in the download folder and compare the two SHA-256 values.

   ~~~powershell
   Get-FileHash .\CodexProxy-v1.2.0-Windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ~~~

4. Extract the ZIP into a new folder and run `CodexProxy.exe`. **All paths** should show v1.2.0. The extracted `SHA256.txt` contains the executable digest. Update any shortcuts to point to the new folder.
5. Keep `%LOCALAPPDATA%\CodexProxyRust\settings.json` in place. Saved proxy, paths, working folder and language carry over. Reenter proxy credentials if needed.

## Use the sidebar

1. Use a compatible ChatGPT desktop build and an eligible account. Complete [initial Skydive setup](https://help.openai.com/en/articles/20001745-using-skydive-on-mac-and-windows) first. Choose a desktop target in the launcher.
2. Check your SOCKS5 host and port. Click **Proxy launch**. The launcher checks the connection and TLS certificate for `chatgpt.com` through SOCKS5. You can hide the launcher in the tray.
3. Select **Skydive** in the ChatGPT sidebar whenever you need it. There is no countdown. You can quit and reopen Skydive during the same desktop session.
4. Send a short text request in Skydive and check the status near the bottom of the launcher.

| Status | Meaning |
| --- | --- |
| Skydive ready | The session is prepared for a sidebar launch. |
| Skydive running | The launcher detected the process. A relayed OpenAI connection is still unconfirmed. |
| Skydive connection to OpenAI verified | The current Skydive process or its direct child connected to an OpenAI domain through the relay. |
| Skydive process status unknown | Windows could not confirm process status. Check again shortly. |

**All paths** shows the cumulative verified Skydive count for this session. The top counters cover the entire port, possibly including other apps. Attribution matches `Skydive.exe` or its direct `codex.exe` child with `chatgpt.com`, `openai.com` or a subdomain. Permissions, app versions and other transports affect attribution. A verified connection does not establish that all traffic, including voice, uses the proxy.

## Networking and cleanup

- The desktop and Skydive share a temporary local port on `127.0.0.1`. For HTTPS, apps request an HTTP CONNECT tunnel. The relay connects through the configured SOCKS5 service. Upstream credentials stay in memory.
- **Desktop proxy sessions temporarily set your user-level `HTTPS_PROXY`.** Other apps opened during the session may inherit it. Use a trusted PC where this is allowed. Normal launch, standalone proxy tests and CLI launches do not set this user variable. The launcher leaves Windows system proxy settings, VPN and TUN unchanged.
- Existing `HTTPS_PROXY` values are preserved. Choosing desktop-only mode leaves automatic Skydive proxying unavailable. Leave unknown settings intact. Later edits by you or another app are preserved.
- Quitting Skydive alone keeps the session alive. Fully quit the desktop app and wait for exit detection, or quit the launcher to stop forwarding and trigger cleanup. Hiding the launcher in the tray keeps the session active. Restart any apps that retained the previous port.
- A second `CodexProxy.exe` in Task Manager is the cleanup helper. It waits for the session to end or the launcher to exit unexpectedly. After a power loss or cleanup warning, reopen this build to check for a leftover setting.

## Roll back

Quit Skydive, the desktop app and the launcher. Resolve any cleanup warning, then run your retained copy of [v1.1.0](https://github.com/zero2019/CodexProxy/releases/tag/v1.1.0). Both use the same settings file. Version 1.1.0 does not include automatic sidebar proxying.
