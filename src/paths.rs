use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub manual_exe: String,
    pub work_dir: String,
    pub language: Language,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 10808,
            manual_exe: String::new(),
            work_dir: String::new(),
            language: Language::default(),
        }
    }
}
impl Settings {
    pub fn path() -> Option<PathBuf> {
        env::var_os("LOCALAPPDATA").map(|p| {
            PathBuf::from(p)
                .join("CodexProxyRust")
                .join("settings.json")
        })
    }
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> io::Result<()> {
        let p = Self::path().ok_or_else(|| io::Error::other("缺少本地配置目录"))?;
        Self::write(&p, &serde_json::to_vec_pretty(self)?)
    }
    fn write(p: &Path, data: &[u8]) -> io::Result<()> {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        let part = p.with_extension("tmp");
        fs::write(&part, data)?;
        fs::rename(part, p)
    }
    /// Changing language must never commit an in-progress form or reset saved paths.
    pub fn remember_language(p: &Path, lang: Language) -> io::Result<()> {
        let mut json: serde_json::Value = match fs::read(p) {
            Ok(data) => serde_json::from_slice(&data)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => serde_json::json!({}),
            Err(e) => return Err(e),
        };
        let obj = json
            .as_object_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid settings object"))?;
        obj.insert("language".into(), serde_json::to_value(lang)?);
        Self::write(p, &serde_json::to_vec_pretty(&json)?)
    }
}
pub fn clean(s: &str) -> String {
    s.trim().trim_matches('"').trim().to_string()
}
pub fn home() -> PathBuf {
    env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .or_else(|| env::current_dir().ok())
        .unwrap_or_default()
}
pub fn filename(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn exists(path: &Path) -> bool {
    path.is_file()
        || (path.symlink_metadata().is_ok_and(|m| !m.is_dir())
            && path.parent().is_some_and(|p| filename(p) == "windowsapps"))
}
pub fn supported(path: &Path) -> bool {
    matches!(
        filename(path).as_str(),
        "codex.exe" | "chatgpt.exe" | "chatgpt-desktop.exe" | "codex-desktop.exe"
    )
}
/// Only look for known app names at fixed locations. Do not scan entire drives.
pub fn in_dir(folder: &Path) -> Option<PathBuf> {
    [
        "ChatGPT.exe",
        "Codex.exe",
        "chatgpt-desktop.exe",
        "codex-desktop.exe",
        "codex.exe",
        "app/ChatGPT.exe",
        "app/Codex.exe",
        "bin/codex.exe",
    ]
    .iter()
    .map(|x| folder.join(x))
    .find(|p| exists(p))
}
pub fn resolve(text: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(clean(text));
    if p.as_os_str().is_empty() {
        return Err("未找到 Codex，请选择安装目录或可执行文件。".into());
    }
    if !p.is_absolute() {
        return Err("请使用完整的程序路径或安装目录。".into());
    }
    if p.is_dir() {
        return in_dir(&p)
            .ok_or_else(|| "此目录没有 ChatGPT.exe 或 Codex.exe，请选择程序所在目录。".into());
    }
    if !supported(&p) {
        return Err("请选择 ChatGPT.exe、Codex.exe 或相应的桌面执行别名。".into());
    }
    if !exists(&p) {
        return Err("找不到所选程序，请重新选择目录，或切换到自动识别。".into());
    }
    Ok(p)
}
pub fn work_dir(text: &str) -> Result<PathBuf, String> {
    let val = clean(text);
    let p = if val.is_empty() {
        home()
    } else {
        PathBuf::from(val)
    };
    if p.is_absolute() && p.is_dir() {
        Ok(p)
    } else {
        Err("工作目录不存在，请重新选择或留空。".into())
    }
}
/// Desktop versions named Codex.exe use IMAGE_SUBSYSTEM_WINDOWS_GUI (2).
/// The console binary uses IMAGE_SUBSYSTEM_WINDOWS_CUI (3).
pub fn console_subsystem(path: &Path) -> Option<bool> {
    let mut file = fs::File::open(path).ok()?;
    let mut dos = [0u8; 64];
    file.read_exact(&mut dos).ok()?;
    if &dos[0..2] != b"MZ" {
        return None;
    }
    let pe = u32::from_le_bytes(dos[60..64].try_into().ok()?) as u64;
    file.seek(SeekFrom::Start(pe)).ok()?;
    let mut data = [0; 94];
    file.read_exact(&mut data).ok()?;
    if &data[..4] != b"PE\0\0" {
        return None;
    }
    match u16::from_le_bytes([data[92], data[93]]) {
        2 => Some(false),
        3 => Some(true),
        _ => None,
    }
}
pub fn cli(p: &Path) -> bool {
    filename(p) == "codex.exe"
        && console_subsystem(p)
            .unwrap_or_else(|| !p.parent().is_some_and(|d| d.join("resources").is_dir()))
}
pub struct Plan {
    pub exe: PathBuf,
    pub work: PathBuf,
    pub console: bool,
}
impl Plan {
    pub fn command(&self, local: Option<std::net::SocketAddr>) -> Command {
        let mut c = Command::new(&self.exe);
        c.current_dir(&self.work);
        if let Some(addr) = local {
            let url = format!("http://{addr}");
            for name in [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "WS_PROXY",
                "WSS_PROXY",
                "ALL_PROXY",
            ] {
                c.env(name, &url);
            }
            c.env("NO_PROXY", "localhost,127.0.0.1,::1,[::1]");
            if !self.console {
                c.arg(format!("--proxy-server={url}"))
                    .arg("--proxy-bypass-list=localhost;127.0.0.1;[::1]");
            }
        }
        #[cfg(windows)]
        if self.console {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x00000010); // CREATE_NEW_CONSOLE
        }
        c
    }
}
