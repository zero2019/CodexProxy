# Upgrade to Codex Proxy 1.2.0

[简体中文](UPGRADE.zh-CN.md) · **English**　|　[README](README.md) · [Download 1.2.0](https://github.com/zero2019/CodexProxy/releases/tag/v1.2.0)

## Upgrade from 1.1 or 1.0

1. Save your work and quit the apps that use the old relay. Right-click Codex Proxy in the tray and choose **Quit launcher**. Closing a window may leave the launcher in the tray.
2. Download `CodexProxy-v1.2.0-Windows-x64.zip` and `SHA256SUMS.txt` from the release. Open PowerShell in the download folder and compare the SHA-256 values from these commands. The portable executable is unsigned.

   ~~~powershell
   Get-FileHash .\CodexProxy-v1.2.0-Windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ~~~

3. Extract the ZIP into a new folder and run `CodexProxy.exe`. Look for **v1.2.0** at the top. Keep the old folder for rollback. If you use a shortcut, point it at the new executable.
4. Check your proxy host and port, target, working folder and language. Keep `%LOCALAPPDATA%\CodexProxyRust\settings.json` in place. No migration is required. Enter credentials again if needed. Version 1.0 had no language preference, so the launcher initially opens in Simplified Chinese. Click **English** at the top to switch.

Normal launch, desktop proxy and CLI use the same controls as in 1.1. Skydive requires a separate click and confirmation.

## Start Skydive through the proxy

Use a supported Microsoft Store build of ChatGPT for Windows and an eligible account. Complete [OpenAI's initial Skydive setup](https://help.openai.com/en/articles/20001745-using-skydive-on-mac-and-windows) in the desktop app first. The launcher cannot grant account access. It does not enable the microphone or send a task.

1. Open ChatGPT. Use the green **Proxy launch** button first if the main app also needs the proxy. ChatGPT can stay open if it is already running.
2. End your current task and fully quit any existing Skydive instance from the taskbar. Minimizing a window can leave the old process running.
3. Check the SOCKS5 settings and click **Test proxy**. Click **Save** first if you want to persist edits. The blue button reads the current fields without storing credentials or replacing the saved application path.
4. Click the blue **Skydive proxy** button, read the notice and confirm. Avoid opening other applications while it starts. Once Skydive opens, try a text request such as “Just say hello. Do not control my computer.”
5. Check the **Skydive** row. The upper counters and lower status still describe the main app. You can hide the launcher in the tray.

| Skydive status | Meaning and next step |
| --- | --- |
| No traffic yet | The process was detected. Its relay has not forwarded a successful connection yet. Send a short text request. |
| Source unconfirmed | The relay has handled a connection, but the process and OpenAI destination have not both been matched. Check that Skydive responds. |
| OpenAI connection verified | At least one successful connection in this session matched both checks. The count is cumulative. Bytes cover the whole dedicated port. This does not verify every network path or voice channel. |
| Stopped | Only the Skydive relay has stopped. Fully quit the old Skydive process before relaunching with the blue button. |

**Stop forwarding** disconnects the Skydive relay and leaves the app open. When Skydive exits, three successive checks without its process close the relay automatically. Quitting Codex Proxy stops all of its relays.

## Temporary settings and troubleshooting

On some Windows builds, Skydive's backend can miss the proxy variables passed to the ChatGPT process. This compatibility approach relies on community reports and may vary with Windows and ChatGPT versions. See [issue 71752](https://github.com/openai/codex/issues/71752) and [issue 70062](https://github.com/openai/codex/issues/70062).

- After confirmation, the launcher checks TLS for `chatgpt.com` through SOCKS5 before opening a separate loopback HTTP relay. The check does not count as Skydive traffic.
- During Windows activation, the launcher temporarily writes `http://127.0.0.1:<port>` to `HKCU\Environment\HTTPS_PROXY` for the current user. It attempts cleanup as soon as the process appears, with a 12-second startup wait. It leaves Windows system proxy, VPN and TUN settings alone, sends no environment broadcast and writes no upstream password to the registry.
- **Other apps started in this interval can inherit the value and retain it after cleanup.** Use this option only on a trusted PC where user environment changes are allowed. Restart any affected applications after cleanup.
- An existing `HTTPS_PROXY`, even an empty value, cancels the operation. Leave managed settings in place. Follow the launcher prompt if the Store app is missing, access is denied, the proxy check fails or Skydive is already running.
- Cleanup checks the temporary URL against the recorded value and preserves subsequent edits. A short-lived second `CodexProxy.exe` helps clean up if the launcher exits unexpectedly. After a power loss or a cleanup error, reopen version 1.2 first and check your user environment. Do not delete an unfamiliar proxy value.
- The launcher locally matches the client port to `Skydive.exe` or its direct `codex.exe` child and checks for `chatgpt.com`, `openai.com` or their subdomains. Restricted access, short-lived processes, IP addresses and other domains can prevent attribution.

## Roll back

Save your work and fully quit Skydive, the related desktop app and the launcher. Resolve any cleanup warning first. Reopen [1.1.0](https://github.com/zero2019/CodexProxy/releases/tag/v1.1.0) from the folder you kept. Both versions reuse the same settings. Version 1.1 has no dedicated Skydive relay.
