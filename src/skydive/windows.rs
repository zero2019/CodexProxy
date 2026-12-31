//! Windows Store activation uses a separate environment. Only the dedicated
//! relay URL is exposed during activation. Never write upstream credentials.
use super::*;
use crate::{
    net::Proxy,
    platform::{self, from_wide, wide},
};
use std::{
    env,
    io::{Read, Write},
    mem::size_of_val,
    path::PathBuf,
    process::{Child, Command, Stdio},
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, HANDLE,
        INVALID_HANDLE_VALUE,
    },
    Storage::FileSystem::{CommitTransaction, CreateTransaction},
    System::{Registry::*, SystemInformation::GetSystemWindowsDirectoryW},
};

type Result<T> = std::result::Result<T, &'static str>;
const NAME: &str = "HTTPS_PROXY";
const MARK: &str = "PendingSkydive";
const APP_KEY: &str = r"Software\CodexProxyRust";
const USER_ENV: &str = "Environment";
const SYSTEM_ENV: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";

const GUARD_ARG: &str = "--skydive-cleanup";
const LIMIT: Duration = Duration::from_secs(12);

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
struct Transaction(HANDLE);
impl Drop for Transaction {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn success(code: u32) -> Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(REGISTRY)
    }
}
impl Key {
    fn read_only(root: HKEY, key: &str) -> Result<Option<Self>> {
        let mut out = null_mut();
        let code = unsafe { RegOpenKeyExW(root, wide(key).as_ptr(), 0, KEY_QUERY_VALUE, &mut out) };
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        success(code)?;
        Ok(Some(Self(out)))
    }

    fn transaction(tx: &Transaction, key: &str, create: bool) -> Result<Self> {
        let mut out = null_mut();
        let access = KEY_QUERY_VALUE | KEY_SET_VALUE;
        let path = wide(key);
        let status = unsafe {
            if create {
                RegCreateKeyTransactedW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    0,
                    null(),
                    0,
                    access,
                    null(),
                    &mut out,
                    null_mut(),
                    tx.0,
                    null(),
                )
            } else {
                RegOpenKeyTransactedW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    0,
                    access,
                    &mut out,
                    tx.0,
                    null(),
                )
            }
        };
        success(status)?;
        Ok(Self(out))
    }

    // Only the two short REG_SZ values created by this app can match. Anything
    // larger, malformed, or of another type is still considered occupied.
    fn read(&self, name: &str) -> Result<Option<String>> {
        let mut buf = [0u16; 64];
        let mut bytes = size_of_val(&buf) as u32;
        let mut kind = 0;
        let rc = unsafe {
            RegQueryValueExW(
                self.0,
                wide(name).as_ptr(),
                null(),
                &mut kind,
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if rc == ERROR_MORE_DATA {
            return Ok(Some(String::new()));
        }
        success(rc)?;
        let len = bytes as usize / 2;
        if kind != REG_SZ || bytes % 2 != 0 || len == 0 || len > buf.len() || buf[len - 1] != 0 {
            return Ok(Some(String::new()));
        }
        Ok(Some(
            String::from_utf16(&buf[..len - 1]).unwrap_or_default(),
        ))
    }

    fn state(&self, name: &str, expected: &str) -> Result<Slot> {
        Ok(match self.read(name)? {
            None => Slot::Empty,
            Some(v) if v == expected => Slot::Matches,
            _ => Slot::Other,
        })
    }
    fn set(&self, name: &str, value: &str) -> Result<()> {
        let data = wide(value);
        success(unsafe {
            RegSetValueExW(
                self.0,
                wide(name).as_ptr(),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                size_of_val(data.as_slice()) as u32,
            )
        })
    }
    fn remove(&self, name: &str) -> Result<()> {
        success(unsafe { RegDeleteValueW(self.0, wide(name).as_ptr()) })
    }
}

// Check and modify both keys in one transaction. Never hold it open while
// launching an app. A failed or conflicting transaction is not committed.
fn update(port: u16, install: bool) -> Result<()> {
    let url = local_url(port);
    let raw = unsafe { CreateTransaction(null_mut(), null_mut(), 0, 0, 0, 0, null()) };
    if raw == INVALID_HANDLE_VALUE || raw.is_null() {
        return Err(REGISTRY);
    }
    let tx = Transaction(raw);
    {
        let record = Key::transaction(&tx, APP_KEY, install)?;
        let env = Key::transaction(&tx, USER_ENV, false)?;
        match change(install, env.state(NAME, &url)?, record.state(MARK, &url)?)? {
            Change::SetBoth => {
                record.set(MARK, &url)?;
                env.set(NAME, &url)?;
            }
            Change::ClearBoth => {
                env.remove(NAME)?;
                record.remove(MARK)?;
            }
            Change::ClearRecord => record.remove(MARK)?,
            Change::Nothing => return Ok(()),
        }
    }
    if unsafe { CommitTransaction(tx.0) } == 0 {
        return Err(REGISTRY);
    }
    Ok(())
}
fn cleanup(port: u16) -> Result<()> {
    for delay in [0, 50, 100, 200] {
        if delay > 0 {
            thread::sleep(Duration::from_millis(delay));
        }
        if update(port, false).is_ok() {
            return Ok(());
        }
    }
    Err(CLEANUP)
}
/// Recover a pending lease after an abrupt power loss. Always compare both
/// values again inside the transaction, including on a later launch.
pub fn recover() -> Result<()> {
    let Some(key) = Key::read_only(HKEY_CURRENT_USER, APP_KEY)? else {
        return Ok(());
    };
    if let Some(value) = key.read(MARK)? {
        let port = recorded_port(&value).ok_or(CLEANUP)?;
        cleanup(port)?;
    }
    Ok(())
}

fn preflight() -> Result<()> {
    let run = platform::running();
    if run.scan_error {
        return Err(SCAN);
    }
    if run.skydive_seen {
        return Err(RUNNING);
    }
    if !platform::has_skydive() {
        return Err(FAILED);
    }
    if env::var_os(NAME).is_some() {
        return Err(IN_USE);
    }
    for (root, path) in [
        (HKEY_LOCAL_MACHINE, SYSTEM_ENV),
        (HKEY_CURRENT_USER, USER_ENV),
        (HKEY_CURRENT_USER, "Volatile Environment"),
    ] {
        if let Some(k) = Key::read_only(root, path)? {
            if k.read(NAME)?.is_some() {
                return Err(IN_USE);
            }
        }
    }
    Ok(())
}

// A short-lived second copy waits on its parent's anonymous pipe. Closing
// the pipe unexpectedly requests cleanup. It cannot install proxy values.
pub fn is_cleanup_helper() -> bool {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(GUARD_ARG)) {
        return false;
    }
    let Some(port) = args
        .next()
        .and_then(|p| p.to_str()?.parse::<u16>().ok())
        .filter(|p| *p != 0)
    else {
        return true;
    };
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut byte = [0u8; 1];
        let normal = std::io::stdin().read_exact(&mut byte).is_ok() && byte == [1];
        let _ = tx.send(normal);
    });
    if rx.recv_timeout(LIMIT + Duration::from_secs(5)) != Ok(true) {
        let _ = cleanup(port);
    }
    true
}

fn guard(port: u16) -> Result<Child> {
    Command::new(env::current_exe().map_err(|_| GUARD)?)
        .arg(GUARD_ARG)
        .arg(port.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| GUARD)
}
fn disarm(child: &mut Child) {
    if let Some(mut pipe) = child.stdin.take() {
        let _ = pipe.write_all(&[1]);
    }
}

fn activate(explorer: PathBuf) -> Result<()> {
    let start = Instant::now();
    // Explorer activates the registered Store app with its package identity.
    // The returned process is Explorer, not proof of a Skydive connection.
    let _explorer = Command::new(explorer)
        .arg(format!(r"shell:AppsFolder\{}", platform::SKYDIVE_ID))
        .spawn()
        .map_err(|_| FAILED)?;
    while start.elapsed() < LIMIT {
        let running = platform::running();
        if running.scan_error {
            return Err(SCAN);
        }
        if running.skydive_seen {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(TIMEOUT)
}

pub fn start(proxy: Proxy) -> std::result::Result<Session, String> {
    preflight()?;
    proxy.probe()?;
    let bridge = Bridge::open_with(proxy, platform::skydive_client)
        .map_err(|e| format!("本机转发启动失败 · {e}"))?;
    let port = bridge.addr.port();
    let mut buf = [0u16; 32768];
    let len = unsafe { GetSystemWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 || len >= buf.len() {
        return Err(FAILED.into());
    }
    let explorer = PathBuf::from(from_wide(&buf[..len])).join("explorer.exe");
    // Recheck after the asynchronous network probe, before any mutation.
    preflight()?;
    let mut child = guard(port)?;
    let result = while_starting(
        || update(port, true),
        || activate(explorer),
        || cleanup(port),
    );
    if result != Err(CLEANUP) {
        disarm(&mut child);
    }
    result?;
    Ok(Session::new(bridge))
}
