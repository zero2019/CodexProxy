use crate::paths::{self, cli, exists, filename};
use std::{
    env,
    ffi::OsString,
    fs,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, INVALID_HANDLE_VALUE},
    Storage::Packaging::Appx::{
        ClosePackageInfo, GetPackageApplicationIds, GetPackagePathByFullName,
        GetPackagesByPackageFamily, OpenPackageInfoByFullName,
    },
    System::{Diagnostics::ToolHelp::*, RemoteDesktop::ProcessIdToSessionId, Threading::*},
};
pub fn wide(v: &str) -> Vec<u16> {
    v.encode_utf16().chain(Some(0)).collect()
}
pub fn from_wide(v: &[u16]) -> OsString {
    OsString::from_wide(&v[..v.iter().position(|&x| x == 0).unwrap_or(v.len())])
}
#[derive(Default, Clone)]
pub struct Running {
    pub desktop: Option<PathBuf>,
    pub backend: Option<PathBuf>,
    pub desktop_seen: bool,
    pub skydive_seen: bool,
    pub scan_error: bool,
}
pub fn running() -> Running {
    scan(None).0
}
// Check process identity in the current logon session only. Skydive can
// deny OpenProcess, so use the snapshot name, parent and session ID.
fn scan(client: Option<u32>) -> (Running, bool) {
    let mut ids = Vec::new();
    let mut source = None;
    let mut out = Running::default();
    unsafe {
        let mut own = 0;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut own) == 0 {
            out.scan_error = true;
            return (out, false);
        }
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            out.scan_error = true;
            return (out, false);
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut go = Process32FirstW(snap, &mut entry);
        if go == 0 {
            out.scan_error = true;
        }
        while go != 0 {
            let name = from_wide(&entry.szExeFile)
                .to_string_lossy()
                .to_ascii_lowercase();
            let mut current = 0;
            let pid = entry.th32ProcessID;
            let sky = name == "skydive.exe";
            let origin = client == Some(pid);
            let desktop = client.is_none()
                && (name == "chatgpt.exe" && out.desktop.is_none()
                    || name == "codex.exe" && (out.backend.is_none() || out.desktop.is_none()));
            if (sky || origin || desktop)
                && ProcessIdToSessionId(pid, &mut current) != 0
                && current == own
            {
                if sky {
                    out.skydive_seen = true;
                    ids.push(pid);
                }
                if origin {
                    source = Some((name.clone(), entry.th32ParentProcessID));
                }
                if desktop {
                    if name == "chatgpt.exe" {
                        out.desktop_seen = true
                    }
                    let proc =
                        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                    if !proc.is_null() {
                        let mut buf = vec![0u16; 32768];
                        let mut len = buf.len() as u32;
                        if QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len) != 0 {
                            let path = PathBuf::from(from_wide(&buf[..len as usize]));
                            if name == "chatgpt.exe" || !cli(&path) {
                                out.desktop_seen = true;
                                if out.desktop.is_none() || name == "chatgpt.exe" {
                                    out.desktop = Some(path)
                                }
                            } else {
                                out.backend.get_or_insert(path);
                            }
                        }
                        CloseHandle(proc);
                    }
                }
            }
            go = Process32NextW(snap, &mut entry);
        }
        CloseHandle(snap);
    }
    let matched = source
        .is_some_and(|(name, parent)| crate::skydive::belongs_to_skydive(&name, parent, &ids));
    (out, matched)
}

/// Match the client side of this one loopback flow. Snapshot races or
/// denied lookups yield no attribution, never a false success by default.
pub fn skydive_client(peer: std::net::SocketAddr, local: std::net::SocketAddr) -> bool {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_CONNECTIONS,
    };
    let (std::net::SocketAddr::V4(peer), std::net::SocketAddr::V4(local)) = (peer, local) else {
        return false;
    };
    const AF_INET: u32 = 2;
    let mut size = 0u32;
    let query = |ptr, n: &mut u32| unsafe {
        GetExtendedTcpTable(ptr, n, 0, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0)
    };
    if query(null_mut(), &mut size) != ERROR_INSUFFICIENT_BUFFER {
        return false;
    }
    for _ in 0..3 {
        if !(4..=16 * 1024 * 1024).contains(&size) {
            return false;
        }
        // MIB_TCPTABLE_OWNER_PID consists of a DWORD count and DWORD-aligned rows.
        let mut table = vec![0u32; (size as usize).div_ceil(4)];
        match query(table.as_mut_ptr().cast(), &mut size) {
            ERROR_INSUFFICIENT_BUFFER => continue,
            0 => {}
            _ => return false,
        }
        let count = table[0] as usize;
        if count > (table.len() - 1) * 4 / size_of::<MIB_TCPROW_OWNER_PID>() {
            return false;
        }
        let rows = unsafe {
            std::slice::from_raw_parts(table[1..].as_ptr().cast::<MIB_TCPROW_OWNER_PID>(), count)
        };
        return rows
            .iter()
            .find(|r| {
                r.dwLocalAddr.to_ne_bytes() == peer.ip().octets()
                    && u16::from_be(r.dwLocalPort as u16) == peer.port()
                    && r.dwRemoteAddr.to_ne_bytes() == local.ip().octets()
                    && u16::from_be(r.dwRemotePort as u16) == local.port()
            })
            .is_some_and(|r| r.dwOwningPid != 0 && scan(Some(r.dwOwningPid)).1);
    }
    false
}

fn installed_package() -> Option<PathBuf> {
    package_lookup(|_, path| paths::in_dir(path))
}
pub const SKYDIVE_ID: &str = "OpenAI.Codex_2p2nqsd0c76g0!Skydive";
pub fn has_skydive() -> bool {
    package_lookup(|full_name, path| {
        let known = path.join("app/resources/skydive/Skydive.exe");
        if known.is_file() {
            return Some(());
        }
        // Some Store installations restrict direct reads of the package
        // directory. Check the registered app IDs before reporting absence.
        unsafe {
            let mut info = null_mut();
            if OpenPackageInfoByFullName(full_name, 0, &mut info) != 0 {
                return None;
            }
            let (mut len, mut n) = (0, 0);
            let mut found = false;
            if GetPackageApplicationIds(info, &mut len, null_mut(), &mut n)
                == ERROR_INSUFFICIENT_BUFFER
                && len <= 1024 * 1024
            {
                let mut buf = vec![0usize; (len as usize).div_ceil(size_of::<usize>())];
                if GetPackageApplicationIds(info, &mut len, buf.as_mut_ptr().cast(), &mut n) == 0
                    && n != 0
                    && len as usize <= std::mem::size_of_val(buf.as_slice())
                {
                    // The caller's buffer holds pointers followed by wide strings.
                    // Match only complete, terminated IDs inside the allocation.
                    let ids =
                        std::slice::from_raw_parts(buf.as_ptr().cast::<u16>(), len as usize / 2);
                    let expected = wide(SKYDIVE_ID);
                    found = ids.windows(expected.len()).any(|id| id == expected);
                }
            }
            ClosePackageInfo(info);
            found.then_some(())
        }
    })
    .is_some()
}
fn package_lookup<T>(mut f: impl FnMut(*const u16, &Path) -> Option<T>) -> Option<T> {
    let family = wide("OpenAI.Codex_2p2nqsd0c76g0");
    unsafe {
        let (mut count, mut len) = (0, 0);
        if GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            null_mut(),
            &mut len,
            null_mut(),
        ) != ERROR_INSUFFICIENT_BUFFER
            || count == 0
        {
            return None;
        }
        let mut names = vec![null_mut(); count as usize];
        let mut data = vec![0u16; len as usize];
        if GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut len,
            data.as_mut_ptr(),
        ) != 0
        {
            return None;
        }
        for ptr in names.into_iter().take(count as usize) {
            if ptr.is_null() {
                continue;
            }
            let mut buf = vec![0u16; 32768];
            let mut n = buf.len() as u32;
            if GetPackagePathByFullName(ptr, &mut n, buf.as_mut_ptr()) == 0 {
                let p = PathBuf::from(from_wide(&buf));
                if let Some(e) = f(ptr, &p) {
                    return Some(e);
                }
            }
        }
    }
    None
}
fn local() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(PathBuf::from)
}
fn app_alias() -> Option<PathBuf> {
    let dir = local()?.join("Microsoft/WindowsApps");
    ["chatgpt-desktop.exe", "codex-desktop.exe"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| exists(p))
}
/// Keep the alias as the stable Store entry point. Show the real image separately.
pub fn auto(run: &Running) -> Option<PathBuf> {
    if let Some(p) = app_alias() {
        return Some(p);
    }
    if let Some(p) = run.desktop.clone().filter(|p| exists(p)) {
        return Some(p);
    }
    if let Some(p) = installed_package() {
        return Some(p);
    }
    let mut dirs = Vec::new();
    if let Some(root) = local() {
        for sub in [
            "Programs/ChatGPT",
            "Programs/Codex",
            "OpenAI/ChatGPT",
            "OpenAI/Codex",
        ] {
            dirs.push(root.join(sub))
        }
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = env::var_os(var) {
            for sub in ["ChatGPT", "Codex", "OpenAI/ChatGPT", "OpenAI/Codex"] {
                dirs.push(PathBuf::from(&dir).join(sub))
            }
        }
    }
    if let Some(p) = dirs.iter().find_map(|d| paths::in_dir(d)) {
        return Some(p);
    }
    if let Some(p) = run.backend.clone().filter(|p| exists(p)) {
        return Some(p);
    }
    if let Some(p) = env::var_os("PATH").and_then(|raw| {
        env::split_paths(&raw)
            .filter(|d| d.is_absolute())
            .map(|d| d.join("codex.exe"))
            .find(|p| exists(p))
    }) {
        return Some(p);
    }
    let dir = local()?.join("OpenAI/Codex/bin");
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|d| d.path().join("codex.exe"))
        .filter(|p| exists(p))
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}
pub fn discovered(run: &Running, default: Option<&Path>) -> Option<PathBuf> {
    run.desktop
        .clone()
        .or_else(installed_package)
        .or_else(|| default.map(Path::to_owned))
        .or_else(|| run.backend.clone())
}
pub fn displayed(run: &Running, detected: Option<&Path>, console: bool) -> (String, String) {
    let live = if console {
        run.backend.as_ref().or(run.desktop.as_ref())
    } else {
        run.desktop.as_ref().or(run.backend.as_ref())
    };
    if let Some(p) = live {
        let tag = if run.desktop.as_ref() == Some(p) {
            "桌面运行目录"
        } else {
            "核心运行目录"
        };
        return (tag.into(), p.parent().unwrap_or(p).display().to_string());
    }
    if let Some(p) = detected {
        let label = if filename(p).contains("desktop") {
            "本机启动别名"
        } else {
            "本机安装目录"
        };
        return (label.into(), p.parent().unwrap_or(p).display().to_string());
    }
    (
        "本机运行目录".into(),
        "未检测到程序，请在下方选择 Codex 安装目录或程序文件。".into(),
    )
}
