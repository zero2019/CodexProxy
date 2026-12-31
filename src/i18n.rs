//! App-owned labels stay in the original language in the model. Translate only
//! at the UI boundary, including results that arrived before a language switch.
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, cell::Cell};

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Language {
    #[serde(rename = "en", alias = "en-US")]
    English,
    #[default]
    #[serde(rename = "zh-CN", other)]
    Chinese,
}
thread_local! {static ACTIVE: Cell<Language> = const {Cell::new(Language::Chinese)};}
pub fn language() -> Language {
    ACTIVE.get()
}
pub fn set_language(value: Language) {
    ACTIVE.set(value)
}
pub fn toggle() -> Language {
    match language() {
        Language::Chinese => Language::English,
        Language::English => Language::Chinese,
    }
}
pub fn choose<'a>(zh: &'a str, en: &'a str) -> &'a str {
    if language() == Language::English {
        en
    } else {
        zh
    }
}
/// Chinese source strings double as stable keys. Values entered by the user,
/// paths and system error text are never searched for words to replace.
macro_rules! messages{
    ($($zh:literal => $en:literal,)+)=>{
        pub fn tr(key:&str)->&str{
            if language()==Language::Chinese{return key}
            match key{$($zh=>$en,)+other=>other}
        }
        #[cfg(test)]
        const CATALOG:&[(&str,&str)]=&[$(($zh,$en)),+];
    }
}
messages! {
    "Skydive 代理"=>"Skydive proxy",
    "正在启动…"=>"Starting…",
    "停止转发"=>"Stop forwarding",
    "待启动"=>"Ready to start",
    "已停止"=>"Stopped",
    "来源待确认"=>"Source unconfirmed",
    "已确认 OpenAI 连接"=>"OpenAI connection verified",
    "使用上方 SOCKS5 设置，独立统计 Skydive 流量。"=>"Use the SOCKS5 settings above and track Skydive traffic separately.",
    "正在检测代理并启动 Skydive…"=>"Testing the proxy and starting Skydive…",
    "Skydive 已退出，独立转发已停止。"=>"Skydive closed. Its separate relay has stopped.",
    "已有 HTTPS_PROXY，未更改。请先核对用户或系统环境变量。"=>"HTTPS_PROXY already exists. Check the user and system settings.",
    "请从任务栏退出 Skydive 再试。可让 ChatGPT 保持运行。"=>"Quit Skydive from the taskbar and try again. ChatGPT can stay open.",
    "无法确认 Skydive 进程状态，请稍后重试。"=>"Cannot check the Skydive process. Try again later.",
    "清理失败。请重开启动器并核对用户的 HTTPS_PROXY。"=>"Cleanup failed. Reopen this launcher and check the user HTTPS_PROXY.",
    "无法安全地设置临时代理。请检查 Windows 权限或策略。"=>"Temporary proxy unavailable. Check Windows permissions or policy.",
    "无法启动 Skydive。请检查商店版 ChatGPT 并完成首次设置。"=>"Cannot start Skydive. Check the Store app and complete initial setup.",
    "无法启动清理助手，已取消本次操作。"=>"Cleanup helper unavailable. Launch canceled.",
    "未检测到 Skydive 启动。请检查桌面版和账号是否支持。"=>"Skydive did not start. Check the app version and account eligibility.",
    "停止此端口的转发？Skydive 会保持打开，重新代理前请退出它。"=>"Stop this relay? Skydive will stay open. Quit it before starting a new proxy session.",
    "正在启动 Skydive。请等待代理检测和环境清理结束后再退出。"=>"Skydive is starting. Wait for the connection check and cleanup before quitting.",
    "将通过上方 SOCKS5 代理启动 Windows 商店版 Skydive。\n\n启动时会短暂设置当前用户的 HTTPS_PROXY，指向本机临时端口。检测到 Skydive 后立即清理，最多等待 12 秒。期间新开的其他应用也可能继承此设置。已有 HTTPS_PROXY 时会取消操作。\n\n仅在可信且允许更改用户环境的电脑上继续。是否启动？"=>"Start Skydive from the Windows Store app using the SOCKS5 settings above?\n\nDuring startup, your user HTTPS_PROXY will point to a temporary local port. It will be removed when Skydive appears or after a 12-second wait. Other apps started in that interval may inherit the setting. An existing HTTPS_PROXY will cancel the launch.\n\nContinue only on a trusted PC where you can change your user environment.",
    "收至托盘"=>"Hide to tray",
    "完整路径"=>"All paths",
    "自动识别"=>"Detect",
    "选目录"=>"Folder",
    "选文件"=>"File",
    "选择"=>"Browse",
    "清空"=>"Clear",
    "测试代理"=>"Test proxy",
    "查询出口"=>"Check IP",
    "保存设置"=>"Save",
    "普通启动"=>"Normal launch",
    "代理启动"=>"Proxy launch",
    "取消等待"=>"Cancel wait",
    "检测中…"=>"Testing…",
    "连接耗时"=>"Handshake",
    "活动连接"=>"Active",
    "上传速度"=>"Upload",
    "下载速度"=>"Download",
    "累计流量"=>"Total traffic",
    "程序位置"=>"Paths",
    "本机"=>"This PC",
    "工作目录"=>"Start in",
    "代理设置"=>"Proxy",
    "账号和密码按需填写，不保存到磁盘"=>"Optional credentials stay in memory.",
    "SOCKS5 服务器"=>"SOCKS5 server",
    "端口"=>"Port",
    "账号"=>"Username",
    "密码"=>"Password",
    "设置仅保存在本机"=>"Settings stay on this PC",
    "未找到正在运行的 Codex"=>"No running instance detected",
    "选择安装目录或 .exe 文件"=>"Select the app folder or .exe file",
    "默认使用当前用户主目录"=>"Defaults to your home folder",
    "主机名或 IP"=>"Host or IP",
    "可留空"=>"Optional",
    "仅本次有效"=>"This session only",
    "桌面运行目录"=>"Desktop app",
    "核心运行目录"=>"CLI folder",
    "本机启动别名"=>"Alias folder",
    "本机安装目录"=>"Install folder",
    "本机运行目录"=>"App folder",
    "未检测到程序，请在下方选择 Codex 安装目录或程序文件。"=>"No app detected. Choose a folder or executable below.",
    "缺少本地配置目录"=>"Local settings folder unavailable",
    "未找到 Codex，请选择安装目录或可执行文件。"=>"Codex was not found. Select the app folder or executable.",
    "请使用完整的程序路径或安装目录。"=>"Enter an absolute path to the executable or app folder.",
    "此目录没有 ChatGPT.exe 或 Codex.exe，请选择程序所在目录。"=>"Choose the folder containing ChatGPT.exe or Codex.exe.",
    "请选择 ChatGPT.exe、Codex.exe 或相应的桌面执行别名。"=>"Choose ChatGPT.exe, Codex.exe or a supported desktop alias.",
    "找不到所选程序，请重新选择目录，或切换到自动识别。"=>"App not found. Select a new folder or click Detect.",
    "工作目录不存在，请重新选择或留空。"=>"Choose an existing working folder or leave it blank.",
    "Codex 或 ChatGPT 可执行文件\0*.exe\0\0"=>"Codex or ChatGPT executable\0*.exe\0\0",
    "选择 ChatGPT.exe 或 Codex.exe"=>"Select ChatGPT.exe or Codex.exe",
    "Codex Proxy  ·  单击打开，右键查看菜单"=>"Codex Proxy  ·  Click to open, right-click for options",
    "打开主窗口"=>"Open Codex Proxy",
    "退出启动器"=>"Quit launcher",
    "通过 Cloudflare 查询出口 IP 和地区"=>"Check your proxy IP and region using Cloudflare",
    "待选择"=>"Select app",
    "请选择本机的 Codex 安装目录或可执行文件。"=>"Select the Codex installation folder or executable.",
    "已在运行"=>"App running",
    "已检测到桌面版。切换启动方式时，请先从系统托盘退出桌面版。"=>"The desktop app is running. Quit it from the tray before switching modes.",
    "准备就绪"=>"Ready",
    "代理启动会先验证 SOCKS5 和 ChatGPT 证书，普通启动沿用原网络设置。"=>"Proxy launch checks SOCKS5 and TLS. Normal launch keeps your network settings.",
    "命令行程序"=>"CLI app",
    "指定程序"=>"Custom app",
    "启动程序"=>"App target",
    "“完整路径”可查看桌面版、命令行核心及工作目录。启动器不会强制关闭现有进程。"=>"All paths shows the desktop app, CLI and working folder. Existing processes stay open.",
    "未检测到"=>"Not detected",
    "目录无效"=>"Invalid folder",
    "本机程序与目录    ·    Ctrl+C 可复制全部信息"=>"Paths on this PC    ·    Press Ctrl+C to copy",
    "选择包含 ChatGPT.exe 或 Codex.exe 的目录"=>"Select the folder containing ChatGPT.exe or Codex.exe",
    "待保存"=>"Unsaved",
    "已选择命令行版本，将在单独的控制台中启动。"=>"The CLI will open in a separate console.",
    "已选择桌面程序，启动时会保存本机路径。"=>"Desktop app selected. The path will be saved on launch.",
    "正在通过当前代理查询 Cloudflare…"=>"Checking the proxy IP with Cloudflare…",
    "检测中"=>"Testing",
    "正在经 SOCKS5 连接 chatgpt.com 并验证 TLS 证书…"=>"Checking the SOCKS5 connection and TLS certificate for chatgpt.com…",
    "无法读取本机进程，请稍后重试。"=>"Unable to check running apps. Try again shortly.",
    "桌面程序正在运行"=>"Desktop app running",
    "请保存工作后，从系统托盘完全退出 ChatGPT / Codex。\n\n是否等待桌面程序退出后自动启动一次？启动器不会强制关闭任何程序。"=>"Save your work and quit ChatGPT or Codex from the system tray.\n\nWait for it to exit, then start it once? The launcher will not force it to close.",
    "等待退出"=>"Waiting",
    "请从系统托盘完全退出桌面程序，退出后将自动启动一次。"=>"Quit the desktop app from the tray. It will then start once automatically.",
    "桌面程序仍在运行或无法检测状态，请完全退出后重试。"=>"Cannot confirm the desktop app has exited. Quit it and try again.",
    "普通启动不经过本地转发，流量不计入统计"=>"Normal launch does not track traffic.",
    "启动中"=>"Launching",
    "已发送启动请求，正在确认程序状态。"=>"Launch requested. Checking the app…",
    "工作目录已恢复为当前用户主目录。"=>"The working folder now defaults to your home folder.",
    "选择启动工作目录"=>"Select the working folder",
    "已选择工作目录，启动时会保存到本机。"=>"Working folder selected. It will be saved on launch.",
    "已保存"=>"Saved",
    "本机的程序路径、工作目录和代理地址已保存，账号密码仅保留在当前窗口。"=>"App, folder and proxy saved. Credentials stay in this window only.",
    "检测通过"=>"Verified",
    "SOCKS5 已连接，chatgpt.com 的 TLS 证书验证通过。"=>"SOCKS5 connected. The TLS certificate for chatgpt.com is valid.",
    "检测失败"=>"Test failed",
    "已退出"=>"Stopped",
    "程序已退出，转发已停止。可重新选择启动方式。"=>"App closed and forwarding stopped. Choose a launch mode to start again.",
    "启动未完成"=>"Launch failed",
    "尚未检测到目标程序。请检查程序目录和 Windows 应用执行别名。"=>"App not detected. Check the app folder and Windows app execution aliases.",
    "普通运行"=>"Normal",
    "普通模式已启动，应用沿用原网络设置。"=>"Running with your existing network settings.",
    "自动重试"=>"Retrying",
    "代理运行中"=>"Proxy active",
    "等待流量"=>"No traffic yet",
    "尚未检测到 OpenAI 连接。请在 Codex 发送消息，并确认旧桌面实例已退出。"=>"No OpenAI connection yet. Send a message and check that the old app has exited.",
    "代理已就绪"=>"Proxy ready",
    "已通过代理检测，正在等待应用连接 OpenAI…"=>"Proxy verified. Waiting for the app to connect to OpenAI…",
    "未启动"=>"Not started",
    "已修改本机设置。可先测试代理，再保存或启动。"=>"Settings changed. Test the proxy, then save or launch.",
    "退出 Codex Proxy"=>"Quit Codex Proxy",
    "退出启动器将中断本次代理连接。\n\n选择“是”退出，选择“否”收至托盘继续运行。"=>"Quitting will stop forwarding for this session.\n\nChoose Yes to quit or No to keep running in the tray.",
    "请检查"=>"Check input",
    "无法注册窗口。"=>"Could not register the window.",
    "无法创建窗口。"=>"Could not create the window.",
    "语言已切换，但无法保存偏好。原有设置文件保持不变。"=>"Language changed, but the preference could not be saved. Existing settings are unchanged.",
    "请填写代理 IP 或域名和有效端口，不用输入协议前缀。"=>"Enter a host or IP and a valid port. Omit the protocol prefix.",
    "账号和密码需同时填写或同时留空，每项最多 255 字节。"=>"Fill in both credentials or leave both blank. Limit each to 255 bytes.",
    "无法解析代理地址"=>"Cannot resolve the proxy address",
    "服务端未返回 SOCKS5 响应，请检查端口"=>"No SOCKS5 reply. Check the port.",
    "代理不接受当前认证方式，请核对账号设置"=>"The proxy rejected the authentication method. Check your credentials.",
    "SOCKS5 账号或密码验证失败"=>"SOCKS5 authentication failed.",
    "目标主机名无效"=>"Invalid destination hostname",
    "SOCKS5 响应格式错误"=>"Invalid SOCKS5 response",
    "代理响应地址无效"=>"Invalid address in the proxy response",
    "未获得出口信息，请稍后重试"=>"No IP information received. Try again later.",
    "启动器已停止转发"=>"Forwarding has stopped",
    "目标地址无效"=>"Invalid destination",
    "请求头过长"=>"Request headers too large",
    "HTTP 格式错误"=>"Invalid HTTP request",
    "缺少头字段"=>"Missing header",
    "美国"=>"United States","加拿大"=>"Canada","英国"=>"United Kingdom","德国"=>"Germany",
    "日本"=>"Japan","韩国"=>"South Korea","中国大陆"=>"Mainland China","中国香港"=>"Hong Kong",
    "中国台湾"=>"Taiwan","中国澳门"=>"Macao","新加坡"=>"Singapore","印度"=>"India",
    "澳大利亚"=>"Australia","法国"=>"France","荷兰"=>"Netherlands","马来西亚"=>"Malaysia",
    "意大利"=>"Italy","泰国"=>"Thailand","菲律宾"=>"Philippines","瑞士"=>"Switzerland",
    "越南"=>"Vietnam","俄罗斯"=>"Russia","巴西"=>"Brazil",
}

/// Format only known wrappers from our own diagnostics. Native Windows
/// diagnostics retain the system language and original error number.
pub fn diagnostic(input: &str) -> Cow<'_, str> {
    if language() == Language::Chinese {
        return Cow::Borrowed(input);
    }
    if let Some((ip, name)) = input.split_once("  ·  ") {
        if ip.parse::<std::net::IpAddr>().is_ok() {
            return Cow::Owned(format!("{ip}  ·  {}", tr(name)));
        }
    }
    let mut rest = input;
    let mut out = String::new();
    for (zh, en) in [
        ("查询失败 · ", "IP check failed · "),
        ("本机转发启动失败 · ", "Local relay failed · "),
        ("保存本机设置失败 · ", "Save failed · "),
        ("连接失败 · ", "Connection failed · "),
        ("TLS 证书或握手校验失败 · ", "TLS check failed · "),
        ("代理连接目标失败，SOCKS5 返回码 ", "SOCKS5 reply code "),
    ] {
        if let Some(detail) = rest.strip_prefix(zh) {
            out.push_str(en);
            rest = detail
        }
    }
    if let Some(reason) = rest
        .strip_prefix("启动失败 · ")
        .and_then(|s| s.strip_suffix("。请检查程序路径或改用自动识别。"))
    {
        return Cow::Owned(format!(
            "Launch failed · {reason}. Check the path or click Detect."
        ));
    }
    if out.is_empty() {
        return Cow::Borrowed(tr(rest));
    }
    out.push_str(tr(rest));
    Cow::Owned(out)
}

#[derive(Default, Clone)]
pub struct Caption {
    original: String,
    english: Option<String>,
}
impl Caption {
    pub fn pair(original: String, english: String) -> Self {
        Self {
            original,
            english: Some(english),
        }
    }
    pub fn read(&self) -> Cow<'_, str> {
        if let Some(en) = self.english.as_ref() {
            Cow::Borrowed(choose(&self.original, en))
        } else {
            diagnostic(&self.original)
        }
    }
}
impl From<&str> for Caption {
    fn from(s: &str) -> Self {
        Self {
            original: s.to_owned(),
            english: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Settings;
    use std::collections::HashSet;

    #[test]
    fn both_languages_cover_the_catalog() {
        let mut keys = HashSet::new();
        for &(zh, en) in CATALOG {
            assert!(keys.insert(zh), "duplicate {zh}");
            assert!(!zh.is_empty() && !en.is_empty());
            assert!(
                en.chars().all(|c| !('\u{4e00}'..='\u{9fff}').contains(&c)),
                "{en}"
            );
            set_language(Language::Chinese);
            assert_eq!(tr(zh), zh);
            set_language(toggle());
            assert_eq!(tr(zh), en);
        }
        assert_eq!(tr(r"C:\工具\Codex.exe"), r"C:\工具\Codex.exe");
        set_language(Language::Chinese);
    }

    #[test]
    fn changing_language_keeps_live_values_and_errors() {
        set_language(Language::Chinese);
        let count = Caption::pair("连接数 14".into(), "Connections 14".into());
        let error = Caption::from("查询失败 · 连接失败 · 代理连接目标失败，SOCKS5 返回码 5");
        let ip = Caption::from("2001:db8::11  ·  新加坡");
        let status = Caption::from("代理运行中");
        assert_eq!(status.read(), "代理运行中");
        set_language(toggle());
        assert_eq!(status.read(), "Proxy active");
        assert_eq!(count.read(), "Connections 14");
        assert_eq!(ip.read(), "2001:db8::11  ·  Singapore");
        assert_eq!(
            error.read(),
            "IP check failed · Connection failed · SOCKS5 reply code 5"
        );
        assert!(
            diagnostic("启动失败 · os error 2。请检查程序路径或改用自动识别。")
                .contains("os error 2")
        );
        set_language(toggle());
        assert_eq!(count.read(), "连接数 14");
        assert_eq!(ip.read(), "2001:db8::11  ·  新加坡");
        assert_eq!(status.read(), "代理运行中");
    }

    #[test]
    fn v1_settings_and_unknown_locales_are_accepted() {
        let old = r#"{"host":"proxy.example","port":10101,"manual_exe":"C:\\应用\\ChatGPT.exe","work_dir":"D:\\项目"}"#;
        let mut settings: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.language, Language::Chinese);
        settings.language = Language::English;
        let data = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&data).unwrap(), settings);
        assert!(!data.contains("password") && !data.contains("user"));
        assert_eq!(
            serde_json::from_str::<Settings>(r#"{"language":"xx"}"#)
                .unwrap()
                .language,
            Language::Chinese
        );
    }

    #[test]
    fn switching_only_updates_the_saved_language() {
        let file = std::env::temp_dir().join(format!("codex-language-{}.json", std::process::id()));
        Settings::remember_language(&file, Language::English).unwrap();
        let result = std::fs::read(&file).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&result).unwrap(),
            serde_json::json!({"language":"en"})
        );
        let initial = serde_json::json!({"host":"proxy.example","port":1345,"work_dir":"D:\\Demo Project","extra":true});
        std::fs::write(&file, initial.to_string()).unwrap();
        for lang in [Language::English, Language::Chinese, Language::English] {
            Settings::remember_language(&file, lang).unwrap();
            let mut v: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            assert_eq!(
                v.as_object_mut().unwrap().remove("language").unwrap(),
                serde_json::to_value(lang).unwrap()
            );
            assert_eq!(v, initial);
        }
        std::fs::write(&file, b"{bad data").unwrap();
        assert!(Settings::remember_language(&file, Language::English).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"{bad data");
        std::fs::remove_file(file).unwrap();
    }
}
