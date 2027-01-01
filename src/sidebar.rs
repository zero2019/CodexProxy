//! Attach one user environment entry to a successful desktop proxy launch.
//! The app still opens Skydive itself. There is no second launch or relay.
#[cfg(windows)]
pub mod windows;

pub const IN_USE: &str = "已有 HTTPS_PROXY，已保留原值，无法自动为 Skydive 设置代理。";
pub const BUSY: &str = "另一个用户会话正在使用 Skydive 代理，已保留它的设置。";
pub const REGISTRY: &str = "无法安全设置用户 HTTPS_PROXY，请检查 Windows 权限。";
pub const GUARD: &str = "清理助手不可用，已停用 Skydive 自动代理。";
pub const CLEANUP: &str = "临时代理清理失败。请重新打开启动器，并核对用户 HTTPS_PROXY。";
pub const CHANGED: &str = "用户代理设置已变更，已保留新设置，Skydive 自动代理已停用。";
pub const NOTICE: &str =
    "桌面代理期间临时设置用户 HTTPS_PROXY，其他新开的应用也可能继承。退出桌面版或启动器后清理。";

/// An environment value belongs to this session only if both records match.
/// Never copy an existing address, possibly containing credentials, to disk.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Id {
    pub pid: u32,
    pub started: u64,
    pub port: u16,
}
impl Id {
    pub fn marker(self) -> String {
        format!("v1:{}:{}:{}", self.pid, self.started, self.port)
    }
    pub fn url(self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
    pub fn parse(value: &str) -> Option<Self> {
        let mut fields = value.strip_prefix("v1:")?.split(':');
        let id = Self {
            pid: fields.next()?.parse().ok()?,
            started: fields.next()?.parse().ok()?,
            port: fields.next()?.parse().ok()?,
        };
        (id.pid != 0 && id.port != 0 && id.started != 0 && id.marker() == value).then_some(id)
    }
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Slot {
    Empty,
    Matches,
    Other,
}
#[derive(PartialEq, Debug)]
pub enum Change {
    SetBoth,
    ClearBoth,
    ClearRecord,
    Nothing,
}

pub fn change(install: bool, proxy: Slot, record: Slot) -> Result<Change, &'static str> {
    use Slot::*;
    match (install, proxy, record) {
        (true, Empty, Empty) => Ok(Change::SetBoth),
        (true, _, Empty) => Err(IN_USE),
        (true, _, _) => Err(BUSY),
        (false, Matches, Matches) => Ok(Change::ClearBoth),
        (false, _, Matches) => Ok(Change::ClearRecord),
        (false, _, _) => Ok(Change::Nothing),
    }
}

pub fn eligible(proxy: bool, console: bool) -> bool {
    proxy && !console
}
pub fn needs_exit(proxy: bool, console: bool, desktop: bool, skydive: bool) -> bool {
    !console && (desktop || (proxy && skydive))
}

/// A process name alone does not prove traffic. Called only after matching
/// a TCP owner in the current logon session. Return the Skydive PID for
/// the UI so an old success is not shown as a new instance's connection.
pub fn owner(name: &str, pid: u32, parent: u32, sky: &[u32]) -> Option<u32> {
    let id = match name {
        "skydive.exe" => pid,
        "codex.exe" => parent,
        _ => return None,
    };
    (id != 0 && sky.contains(&id)).then_some(id)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Ready,
    Waiting,
    Verified,
    Unknown,
}
pub fn status(pids: &[u32], scan_error: bool, last_pid: u32) -> Status {
    if scan_error {
        Status::Unknown
    } else if pids.is_empty() {
        Status::Ready
    } else if last_pid != 0 && pids.contains(&last_pid) {
        Status::Verified
    } else {
        Status::Waiting
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_proxy_and_every_new_user_value_are_preserved() {
        use Slot::*;
        for p in [Empty, Matches, Other] {
            for m in [Empty, Matches, Other] {
                assert_eq!(change(true, p, m).is_ok(), p == Empty && m == Empty);
                assert_eq!(
                    change(false, p, m).unwrap() == Change::ClearBoth,
                    p == Matches && m == Matches
                );
                assert_eq!(
                    change(false, p, m).unwrap() == Change::ClearRecord,
                    p != Matches && m == Matches
                );
            }
        }
    }
    #[test]
    fn recovery_uses_a_canonical_process_creation_time_and_local_port() {
        let id = Id {
            pid: 123,
            started: 456,
            port: 10808,
        };
        assert_eq!(Id::parse(&id.marker()), Some(id));
        assert_eq!(id.url(), "http://127.0.0.1:10808");
        for bad in [
            "v1:0:456:10808",
            "v1:123:0:10808",
            "v1:123:456:0",
            "v1:123:456:65536",
            "v1:123:456:01",
            "v1:123:456:98:4",
            "v1:123:456:100 ",
            "http://127.0.0.1:1234",
            "v2:123:456:10808",
            "",
        ] {
            assert_eq!(Id::parse(bad), None);
        }
        let next = Id { started: 457, ..id };
        assert_ne!(next.marker(), id.marker());
    }
    #[test]
    fn only_proxied_desktop_requires_fresh_skydive() {
        for (proxy, console) in [(false, false), (true, true), (false, true), (true, false)] {
            assert_eq!(eligible(proxy, console), proxy && !console);
            assert_eq!(
                needs_exit(proxy, console, false, true),
                eligible(proxy, console)
            );
            assert_eq!(needs_exit(proxy, console, true, false), !console);
            assert!(!needs_exit(proxy, console, false, false));
        }
    }
    #[test]
    fn an_old_instance_or_unrelated_cli_cannot_confirm_a_new_window() {
        assert_eq!(owner("skydive.exe", 123, 9, &[123]), Some(123));
        assert_eq!(owner("codex.exe", 456, 123, &[123]), Some(123));
        assert_eq!(owner("codex.exe", 456, 1, &[123]), None);
        assert_eq!(owner("chatgpt.exe", 11, 123, &[123]), None);
        assert_eq!(owner("other.exe", 444, 123, &[123]), None);
        assert_eq!(owner("skydive.exe", 45, 123, &[123]), None);
        assert_eq!(status(&[123], false, 123), Status::Verified);
        assert_eq!(status(&[], false, 123), Status::Ready);
        assert_eq!(status(&[456], false, 123), Status::Waiting);
        assert_eq!(status(&[123], true, 123), Status::Unknown);
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use Slot::*;
    #[test]
    fn multiple_sidebar_reopens_do_not_consume_the_lease() {
        assert_eq!(change(true, Empty, Empty), Ok(Change::SetBoth));
        // A second launcher must not change the first launcher's value.
        assert_eq!(change(true, Other, Other), Err(BUSY));
        assert_eq!(change(false, Other, Other), Ok(Change::Nothing));
        for pid in [10, 11, 12] {
            assert_eq!(status(&[], false, 0), Status::Ready);
            assert_eq!(status(&[pid], false, 0), Status::Waiting);
            assert_eq!(status(&[pid], false, pid), Status::Verified);
        }
        assert_eq!(change(false, Matches, Matches), Ok(Change::ClearBoth));
        // The helper can run cleanup again after normal exit.
        assert_eq!(change(false, Empty, Empty), Ok(Change::Nothing));
    }
}
