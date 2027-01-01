# Codex Proxy

[简体中文](README.zh-CN.md) · **English**　|　[Download for Windows x64](https://github.com/zero2019/CodexProxy/releases/download/v1.2.0/CodexProxy-v1.2.0-Windows-x64.zip) · [Upgrade and rollback](UPGRADE.md) · [Changelog](CHANGELOG.md) · [Build](BUILD.md)

Launch ChatGPT or Codex on Windows with a SOCKS5 proxy for the current session. This small Rust launcher also offers a normal launch and leaves Windows proxy settings and existing shortcuts alone.

**v1.2.0 adds automatic proxying for Skydive from the ChatGPT sidebar.** If you downloaded the earlier build with the separate blue button, download the replacement ZIP and checksum file.

Click **English** at the top of the window to switch from Simplified Chinese. Click **简体中文** to switch back. You can do this during a session without resetting the connection, traffic counters or form fields. The launcher remembers your choice.

![English interface preview with the language switch, app paths, proxy settings and launch buttons](docs/en.png)

*Layout preview with sample paths and values.*

## Open Skydive from the sidebar

Save your work and quit any previous Skydive, ChatGPT and launcher processes. Start the desktop app with **Proxy launch**. You can open and reopen Skydive from the ChatGPT sidebar at any time. Both use the same relay and SOCKS5 service. Quitting the desktop or launcher stops forwarding.

**A proxied desktop session temporarily sets user `HTTPS_PROXY`.** Other newly opened apps may inherit this value. The launcher preserves existing settings and later edits. Cleanup runs at session end, with a helper for abnormal exits and recovery on the next start. Only use a trusted machine where user environment changes are allowed. Normal launch, standalone proxy tests and CLI launches do not install this variable.

Send a text request in Skydive. Look for **Skydive connection to OpenAI verified** at the bottom. The overall traffic counter cannot establish that Skydive used the relay. See the [status and cleanup notes](UPGRADE.md).

For background, see [OpenAI sidebar instructions](https://help.openai.com/en/articles/20001745-using-skydive-on-mac-and-windows), [Windows process environment observations](https://github.com/openai/codex/issues/71752) and [user proxy compatibility reports](https://github.com/openai/codex/issues/71399). Results depend on the client build.

## Get started

You need Windows 10 or 11 on x64, the ChatGPT or Codex desktop app or the Codex CLI, and a working SOCKS5 service. The portable build runs without Rust or Python installed.

1. Download `CodexProxy-v1.2.0-Windows-x64.zip` from the [v1.2.0 release](https://github.com/zero2019/CodexProxy/releases/tag/v1.2.0). The executable is unsigned. Check the download as described below, extract it and run `CodexProxy.exe`.
2. Click **English**. Under **Paths**, check the detected location on this PC. Use **Detect**, or choose **Folder** or **File** to select `ChatGPT.exe` or `Codex.exe`. **All paths** shows the running app, selected target and working folder. Leave **Start in** blank to use your home folder.
3. Enter the SOCKS5 hostname or IP and the port in separate fields. Omit `socks5://`. The initial values, `127.0.0.1` and `10808`, work only if your proxy listens on that port on this PC. Supply both credentials if your proxy requires authentication.
4. Click **Test proxy**, then **Proxy launch**. If the desktop app is already running, save your work and fully quit it from the system tray. The launcher can wait and start the app once it exits.
5. Send a message. Check the OpenAI connection count near the bottom and **Total traffic** at the top. Use **Hide to tray** to keep forwarding. Quitting the launcher interrupts the proxy session.

### Return to normal mode

Fully quit the proxied app and wait for forwarding to stop. Click **Normal launch** or use your original desktop shortcut. Existing network settings, including any system proxy or VPN, still apply.

### Upgrade from a previous version

Quit the app and the previous launcher before starting the new version. Keep `%LOCALAPPDATA%\CodexProxyRust\settings.json` in place. See the [upgrade guide](UPGRADE.md). Version 1.2 reuses your saved proxy, app path and working folder. If you never saved the proxy address, check the defaults before launching.

Switching languages saves only your language preference. **Save** and launching the app also try to save the server, port and paths. The launcher keeps proxy credentials in memory for the current run. Language selection applies to the launcher alone. Windows file dialogs, standard buttons and system error messages may follow the Windows display language.

## How it works

- Proxy launch opens an HTTP relay on an ephemeral port on `127.0.0.1`. It passes proxy settings to the new process and forwards requests through your SOCKS5 service. HTTPS uses CONNECT tunnels and remains encrypted through the relay. Other processes on the same PC could use the local port if they know it. Use the launcher on a trusted machine.
- **Test proxy** and **Proxy launch** check the connection and TLS certificate for `chatgpt.com` over SOCKS5. During a proxy session, checks repeat about every 45 seconds, or every 10 seconds after a failure. **Handshake** includes connection setup and TLS.
- Only **Check IP** requests Cloudflare's `/cdn-cgi/trace` through your proxy to display the exit IP and region. Redact addresses, usernames and local paths before sharing screenshots.
- **Active** counts current relay connections. The OpenAI status counts connections opened to `chatgpt.com`, `openai.com` and their subdomains over the session. Some components can ignore application proxy settings. The counters cover only traffic that passes through this relay.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Test succeeds but traffic stays at zero after a message | Open **All paths**, verify the target and check the tray for an older instance of the desktop app. |
| The app is missing on a different PC | Click **Detect** or select the installation folder on that machine and save. |
| Authentication fails | Check that the port accepts SOCKS5. Fill both credential fields or leave both empty. |
| The language reverts on restart | Check that the settings file is writable and contains valid JSON. Back it up before editing. |

## Verify the download

Save the ZIP and `SHA256SUMS.txt` from the same release in one folder. Open PowerShell there and compare the hash values reported by these commands.

~~~powershell
Get-FileHash .\CodexProxy-v1.2.0-Windows-x64.zip -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
~~~

[Build and test](BUILD.md) · [Upgrade and rollback](UPGRADE.md) · [Changelog](CHANGELOG.md) · [Third-party notices](THIRD_PARTY_NOTICES.txt)

This independent community project is unaffiliated with OpenAI. ChatGPT, Codex and a SOCKS5 service are supplied separately.
