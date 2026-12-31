//! A separate, short-lived activation window for the packaged Skydive app.
//! The HTTP listener itself stays alive for the Skydive session.
use crate::net::Bridge;
use std::sync::atomic::Ordering::Relaxed;

#[cfg(windows)]
pub mod windows;

pub const NOTICE: &str = "将通过上方 SOCKS5 代理启动 Windows 商店版 Skydive。\n\n启动时会短暂设置当前用户的 HTTPS_PROXY，指向本机临时端口。检测到 Skydive 后立即清理，最多等待 12 秒。期间新开的其他应用也可能继承此设置。已有 HTTPS_PROXY 时会取消操作。\n\n仅在可信且允许更改用户环境的电脑上继续。是否启动？";
pub const IN_USE: &str = "已有 HTTPS_PROXY，未更改。请先核对用户或系统环境变量。";
pub const RUNNING: &str = "请从任务栏退出 Skydive 再试。可让 ChatGPT 保持运行。";
pub const SCAN: &str = "无法确认 Skydive 进程状态，请稍后重试。";
pub const CLEANUP: &str = "清理失败。请重开启动器并核对用户的 HTTPS_PROXY。";
pub const REGISTRY: &str = "无法安全地设置临时代理。请检查 Windows 权限或策略。";
pub const FAILED: &str = "无法启动 Skydive。请检查商店版 ChatGPT 并完成首次设置。";
pub const GUARD: &str = "无法启动清理助手，已取消本次操作。";
pub const TIMEOUT: &str = "未检测到 Skydive 启动。请检查桌面版和账号是否支持。";

/// Distinguish even an empty value or a value of a different registry type
/// from an absent value. Never copy an existing proxy into a log or backup.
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
        (true, Empty, _) => Err(CLEANUP),
        (true, _, _) => Err(IN_USE),
        (false, Matches, Matches) => Ok(Change::ClearBoth),
        (false, _, Matches) => Ok(Change::ClearRecord),
        (false, _, _) => Ok(Change::Nothing),
    }
}

/// Cleanup takes precedence over the activation result: a residue needs
/// attention even if Windows successfully opened the app.
pub fn while_starting(
    install: impl FnOnce() -> Result<(), &'static str>,
    activate: impl FnOnce() -> Result<(), &'static str>,
    cleanup: impl FnOnce() -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    install()?;
    let result = activate();
    cleanup()?;
    result
}

pub fn local_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

pub fn recorded_port(value: &str) -> Option<u16> {
    let port = value
        .strip_prefix("http://127.0.0.1:")?
        .parse::<u16>()
        .ok()?;
    (port != 0 && local_url(port) == value).then_some(port)
}

/// Only a direct Skydive connection or that app's own bundled CLI counts.
/// A matching destination alone cannot identify the originating application.
pub fn belongs_to_skydive(name: &str, parent: u32, skydive_pids: &[u32]) -> bool {
    name == "skydive.exe" || (name == "codex.exe" && skydive_pids.contains(&parent))
}

#[derive(PartialEq, Debug)]
pub enum Activity {
    Waiting,
    Other,
    Confirmed(u64),
}
pub fn activity(total: u64, confirmed: u64) -> Activity {
    if confirmed > 0 {
        Activity::Confirmed(confirmed)
    } else if total > 0 {
        Activity::Other
    } else {
        Activity::Waiting
    }
}

pub struct Session {
    pub bridge: Bridge,
    missing: u8,
}
impl Session {
    pub fn new(bridge: Bridge) -> Self {
        Self { bridge, missing: 0 }
    }
    pub fn ended(&mut self, present: bool, error: bool) -> bool {
        self.missing = if error || present {
            0
        } else {
            self.missing.saturating_add(1)
        };
        self.missing >= 3
    }
    pub fn counters(&self) -> (Activity, u64) {
        let stats = &self.bridge.stats;
        let status = activity(
            stats.total.load(Relaxed),
            stats.skydive_openai.load(Relaxed),
        );
        (
            status,
            stats
                .up
                .load(Relaxed)
                .saturating_add(stats.down.load(Relaxed)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Slot::*;

    #[test]
    fn timeout_errors_and_success_all_clear_the_lease() {
        use std::cell::Cell;
        for outcome in [Ok(()), Err(TIMEOUT), Err(SCAN), Err(FAILED)] {
            let active = Cell::new(false);
            let result = while_starting(
                || {
                    assert!(!active.replace(true));
                    Ok(())
                },
                || {
                    assert!(active.get());
                    outcome
                },
                || {
                    assert!(active.replace(false));
                    Ok(())
                },
            );
            assert!(!active.get());
            assert_eq!(result, outcome);
        }
    }
    #[test]
    fn installation_failure_cannot_activate_or_clear_someone_elses_setting() {
        assert_eq!(
            while_starting(|| Err(IN_USE), || panic!(), || panic!()),
            Err(IN_USE)
        );
        assert_eq!(
            while_starting(|| Ok(()), || Err(FAILED), || Err(CLEANUP)),
            Err(CLEANUP)
        );
    }
    #[test]
    fn disclosure_and_errors_switch_with_the_ui() {
        use crate::i18n::{set_language, tr, Language};
        set_language(Language::English);
        for value in [
            NOTICE, IN_USE, RUNNING, SCAN, CLEANUP, REGISTRY, FAILED, GUARD, TIMEOUT,
        ] {
            assert_ne!(tr(value), value);
        }
        assert!(tr(NOTICE).contains("HTTPS_PROXY"));
        assert!(tr(NOTICE).contains("12"));
        set_language(Language::Chinese);
        assert_eq!(tr(NOTICE), NOTICE);
    }

    #[test]
    fn user_settings_are_never_replaced() {
        for record in [Empty, Matches, Other] {
            for current in [Empty, Matches, Other] {
                assert_eq!(
                    change(true, current, record).is_ok(),
                    (current, record) == (Empty, Empty)
                );
                assert_eq!(
                    change(false, current, record).unwrap() == Change::ClearBoth,
                    (current, record) == (Matches, Matches)
                );
            }
        }
        assert_eq!(change(false, Other, Matches), Ok(Change::ClearRecord));
        assert_eq!(change(false, Matches, Empty), Ok(Change::Nothing));
    }

    #[test]
    fn only_exact_loopback_records_can_be_recovered() {
        assert_eq!(recorded_port(&local_url(58271)), Some(58271));
        for s in [
            "https://127.0.0.1:8044",
            "http://127.0.0.1:0",
            "http://127.0.0.1:65666",
            "http://127.0.0.1:0080",
            "http://example.org:80",
            "http://127.0.0.1:80/",
        ] {
            assert_eq!(recorded_port(s), None);
        }
    }

    #[test]
    fn only_skydive_and_its_direct_cli_are_attributed() {
        assert!(belongs_to_skydive("skydive.exe", 4, &[]));
        assert!(belongs_to_skydive("codex.exe", 9, &[10, 9]));
        assert!(!belongs_to_skydive("codex.exe", 8, &[10, 9]));
        assert!(!belongs_to_skydive("chatgpt.exe", 9, &[9]));
        assert!(!belongs_to_skydive("other.exe", 9, &[9]));
    }

    #[test]
    fn relay_traffic_does_not_prove_skydive_traffic() {
        assert_eq!(activity(0, 0), Activity::Waiting);
        assert_eq!(activity(5, 0), Activity::Other);
        assert_eq!(activity(6, 3), Activity::Confirmed(3));
    }
}
