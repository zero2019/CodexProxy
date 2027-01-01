//! Windows can launch Skydive independently of the desktop process. Use a
//! transaction and a per-launch owner record to publish just the loopback URL.
//! Do not broadcast the change or edit WinINET, WinHTTP or machine settings.
use super::*;
use crate::platform::wide;
use std::{
    env,
    mem::size_of_val,
    process::{Child, Command},
    ptr::{null, null_mut},
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND,
        ERROR_INVALID_PARAMETER, ERROR_MORE_DATA, ERROR_SUCCESS, FILETIME, HANDLE,
        INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    Storage::FileSystem::{CommitTransaction, CreateTransaction},
    System::{Registry::*, Threading::*},
};

type Result<T> = std::result::Result<T, &'static str>;
const NAME: &str = "HTTPS_PROXY";
const MARK: &str = "SidebarSessionV1";
const APP_KEY: &str = r"Software\CodexProxyRust";
const USER_ENV: &str = "Environment";
const SYSTEM_ENV: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";

const GUARD_ARG: &str = "--sidebar-cleanup";
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
struct Handle(HANDLE);
impl Drop for Handle {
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

    fn transaction(tx: &Handle, key: &str, create: bool) -> Result<Self> {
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
fn update(id: Id, install: bool) -> Result<()> {
    let url = id.url();
    let marker = id.marker();
    let raw = unsafe { CreateTransaction(null_mut(), null_mut(), 0, 0, 0, 0, null()) };
    if raw == INVALID_HANDLE_VALUE || raw.is_null() {
        return Err(REGISTRY);
    }
    let tx = Handle(raw);
    {
        let record = Key::transaction(&tx, APP_KEY, install)?;
        let env = Key::transaction(&tx, USER_ENV, install)?;
        match change(
            install,
            env.state(NAME, &url)?,
            record.state(MARK, &marker)?,
        )? {
            Change::SetBoth => {
                record.set(MARK, &marker)?;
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
fn cleanup(id: Id) -> Result<()> {
    for delay in [0, 50, 100, 200] {
        if delay > 0 {
            thread::sleep(Duration::from_millis(delay));
        }
        if matches!(recorded(),Ok(other) if other != Some(id)) || update(id, false).is_ok() {
            return Ok(());
        }
    }
    Err(CLEANUP)
}
fn recorded() -> Result<Option<Id>> {
    let Some(key) = Key::read_only(HKEY_CURRENT_USER, APP_KEY)? else {
        return Ok(None);
    };
    key.read(MARK)?
        .map(|s| Id::parse(&s).ok_or(CLEANUP))
        .transpose()
}

fn available() -> Result<()> {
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

fn created(process: HANDLE) -> Result<u64> {
    let (mut start, mut end, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    if unsafe { GetProcessTimes(process, &mut start, &mut end, &mut kernel, &mut user) } == 0 {
        return Err(GUARD);
    }
    Ok((u64::from(start.dwHighDateTime) << 32) | u64::from(start.dwLowDateTime))
}

/// Compare the creation timestamp as well as the PID. Never reclaim another
/// live session, including one running on a different interactive desktop.
fn live_owner(id: Id) -> Result<Option<Handle>> {
    unsafe {
        let raw = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            id.pid,
        );
        if raw.is_null() {
            return if GetLastError() == ERROR_INVALID_PARAMETER {
                Ok(None)
            } else {
                Err(BUSY)
            };
        }
        let process = Handle(raw);
        if created(process.0)? != id.started {
            return Ok(None);
        }
        match WaitForSingleObject(process.0, 0) {
            WAIT_TIMEOUT => Ok(Some(process)),
            WAIT_OBJECT_0 => Ok(None),
            _ => Err(BUSY),
        }
    }
}

pub fn recover() -> Result<()> {
    let Some(id) = recorded()? else { return Ok(()) };
    if live_owner(id)?.is_some() {
        return Err(BUSY);
    }
    cleanup(id)
}

fn event(id: Id, kind: &str, create: bool) -> Result<Handle> {
    let name = wide(&format!(
        r"Local\CodexProxy.Sidebar.{}.{}",
        id.marker(),
        kind
    ));
    unsafe {
        let raw = if create {
            SetLastError(0);
            CreateEventW(null(), 1, 0, name.as_ptr())
        } else {
            OpenEventW(
                EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                0,
                name.as_ptr(),
            )
        };
        if raw.is_null() {
            return Err(GUARD);
        }
        let handle = Handle(raw);
        if create && GetLastError() == ERROR_ALREADY_EXISTS {
            return Err(GUARD);
        }
        Ok(handle)
    }
}

/// No polling or fixed timeout. The helper sleeps until the launcher exits
/// or releases this particular session. It has no path that installs a value.
fn watch(id: Id) -> Result<()> {
    let Some(parent) = live_owner(id)? else {
        return Err(GUARD);
    };
    let ready = event(id, "Ready", false)?;
    let done = event(id, "Done", false)?;
    let handles = [parent.0, done.0];
    unsafe {
        if SetEvent(ready.0) == 0 {
            return Err(GUARD);
        }
        let rc = WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE);
        if rc != WAIT_OBJECT_0 && rc != WAIT_OBJECT_0 + 1 {
            return Err(GUARD);
        }
    }
    cleanup(id)
}

pub fn is_helper() -> bool {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(GUARD_ARG)) {
        return false;
    }
    if let Some(id) = args.next().and_then(|v| v.to_str().and_then(Id::parse)) {
        let _ = watch(id);
    }
    true
}

struct Guard {
    done: Handle,
    child: Child,
}
impl Guard {
    fn start(id: Id) -> Result<Self> {
        let ready = event(id, "Ready", true)?;
        let done = event(id, "Done", true)?;
        let child = Command::new(env::current_exe().map_err(|_| GUARD)?)
            .args([GUARD_ARG, &id.marker()])
            .spawn()
            .map_err(|_| GUARD)?;
        let mut guard = Self { done, child };
        if unsafe { WaitForSingleObject(ready.0, 5000) } != WAIT_OBJECT_0
            || !matches!(guard.child.try_wait(), Ok(None))
        {
            return Err(GUARD);
        }
        Ok(guard)
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        unsafe {
            SetEvent(self.done.0);
        }
    }
}

/// Dropped before the loopback listener. Keep the helper alive until the
/// main process has tried to restore its own setting, even on a spawn error.
pub struct Lease {
    id: Id,
    guard: Option<Guard>,
}
impl Lease {
    pub fn start(port: u16) -> Result<Self> {
        recover()?;
        available()?;
        let id = Id {
            pid: std::process::id(),
            started: created(unsafe { GetCurrentProcess() })?,
            port,
        };
        let guard = Guard::start(id)?;
        available()?;
        update(id, true)?;
        Ok(Self {
            id,
            guard: Some(guard),
        })
    }

    pub fn check(&mut self) -> Result<()> {
        let guard = self.guard.as_mut().ok_or(GUARD)?;
        if !matches!(guard.child.try_wait(), Ok(None)) {
            return Err(GUARD);
        }
        if recorded()? != Some(self.id) {
            return Err(CHANGED);
        }
        let env = Key::read_only(HKEY_CURRENT_USER, USER_ENV)?.ok_or(CHANGED)?;
        if env.state(NAME, &self.id.url())? != Slot::Matches {
            return Err(CHANGED);
        }
        Ok(())
    }
    pub fn release(&mut self) -> Result<()> {
        if self.guard.is_some() {
            let result = cleanup(self.id);
            self.guard.take();
            result
        } else {
            Ok(())
        }
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.release();
    }
}
