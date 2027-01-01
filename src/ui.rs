use crate::i18n::{self, choose, tr, Caption};
use crate::{
    net::{Bridge, Proxy},
    paths::{self, Plan, Settings},
    platform::{self, from_wide, wide, Running},
    sidebar::{self, windows::Lease},
    view::*,
};
use std::{
    cell::RefCell,
    env,
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    process::Child,
    ptr::{null, null_mut},
    sync::{
        atomic::Ordering::Relaxed,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::GetModuleHandleW},
    UI::{
        Controls::{Dialogs::*, *},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
const TRAY_MSG: u32 = WM_APP + 11;
const TITLE: &str = "Codex Proxy";
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
#[derive(PartialEq, Copy, Clone)]
enum Job {
    Test,
    Start,
    Poll,
    Ip,
}
enum Response {
    Probe(Job, Result<u64, String>),
    Ip(Result<String, String>),
}
struct Session {
    proc: Child,
    // Drop the owned environment entry before closing the relay.
    sidebar: Option<Lease>,
    sidebar_issue: Option<&'static str>,
    bridge: Option<Bridge>,
    console: bool,
    seen: bool,
    spawned: Instant,
    missing: u32,
    up: u64,
    down: u64,
    sample: Instant,
}
impl Session {
    fn release(&mut self) -> Result<(), &'static str> {
        if let Some(mut lease) = self.sidebar.take() {
            lease.release()?;
        }
        Ok(())
    }
    fn check(&mut self) {
        if let Some(reason) = self.sidebar.as_mut().and_then(|lease| lease.check().err()) {
            self.sidebar_issue = Some(self.release().err().unwrap_or(reason));
        }
    }
    fn sky_status(&self, run: &Running) -> &'static str {
        if let Some(reason) = self.sidebar_issue {
            return reason;
        }
        if self.sidebar.is_none() {
            return "Skydive 自动代理未启用";
        }
        let pid = self
            .bridge
            .as_ref()
            .map_or(0, |b| b.stats.skydive_pid.load(Relaxed));
        match sidebar::status(&run.skydive_pids, run.scan_error, pid) {
            sidebar::Status::Ready => "Skydive 已就绪，可从左侧栏打开",
            sidebar::Status::Waiting => "Skydive 已运行，等待确认 OpenAI 连接",
            sidebar::Status::Verified => "Skydive 已确认 OpenAI 连接",
            sidebar::Status::Unknown => "Skydive 进程状态未知",
        }
    }
}
struct App {
    h: HWND,
    auto_path: Option<PathBuf>,
    detected: Option<PathBuf>,
    running: Running,
    manual: bool,
    console: bool,
    session: Option<Session>,
    pending: Option<bool>,
    started_wait: Option<Instant>,
    job: Option<Job>,
    tx: Sender<Response>,
    rx: Receiver<Response>,
    next_probe: Instant,
    ok: bool,
    latency: String,
    last_probe: String,
    exit: String,
    saved: bool,
}
fn display(p: Option<&Path>) -> String {
    p.map(|x| x.display().to_string()).unwrap_or_default()
}
fn bytes(x: u64) -> String {
    let mut n = x as f64;
    let mut unit = "B";
    for u in ["KB", "MB", "GB", "TB"] {
        if n < 1024.0 {
            break;
        }
        n /= 1024.0;
        unit = u
    }
    if unit == "B" || n >= 100.0 {
        format!("{n:.0} {unit}")
    } else {
        format!("{n:.1} {unit}")
    }
}
fn info(badge: &str, color: u32, txt: &str) {
    VIEW.with_borrow_mut(|v| {
        v.badge = badge.into();
        v.color = color;
        v.retry = false;
        v.message = txt.into()
    })
}
unsafe fn msg(h: HWND, title: &str, body: &str, flags: u32) -> i32 {
    MessageBoxW(h, wide(tr(body)).as_ptr(), wide(tr(title)).as_ptr(), flags)
}
unsafe fn enabled(h: HWND, id: i32, on: bool) {
    EnableWindow(GetDlgItem(h, id), on as i32);
}
unsafe fn pick_exe(h: HWND) -> Option<PathBuf> {
    let mut ofn: OPENFILENAMEW = zeroed();
    let filter = wide(tr("Codex 或 ChatGPT 可执行文件\0*.exe\0\0"));
    let title = wide(tr("选择 ChatGPT.exe 或 Codex.exe"));
    let mut buf = vec![0; 32768];
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = h;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    (GetOpenFileNameW(&mut ofn) != 0).then(|| PathBuf::from(from_wide(&buf)))
}
unsafe extern "system" fn browse_init(h: HWND, m: u32, _: isize, ptr: isize) -> i32 {
    if m == BFFM_INITIALIZED && ptr != 0 {
        SendMessageW(h, BFFM_SETSELECTIONW, 1, ptr);
    }
    0
}
unsafe fn pick_folder(h: HWND, title: &str, seed: &Path) -> Option<PathBuf> {
    let title = wide(tr(title));
    let seed = wide(&seed.to_string_lossy());
    let mut bi: BROWSEINFOW = zeroed();
    let mut label = vec![0u16; 32768];
    bi.hwndOwner = h;
    bi.pszDisplayName = label.as_mut_ptr();
    bi.lpszTitle = title.as_ptr();
    bi.ulFlags = BIF_NEWDIALOGSTYLE | BIF_RETURNONLYFSDIRS | BIF_EDITBOX;
    bi.lpfn = Some(browse_init);
    bi.lParam = seed.as_ptr() as isize;
    let pidl = SHBrowseForFolderW(&bi);
    if pidl.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 32768];
    let ok = SHGetPathFromIDListEx(pidl, buf.as_mut_ptr(), buf.len() as u32, 0);
    CoTaskMemFree(pidl as _);
    (ok != 0).then(|| PathBuf::from(from_wide(&buf)))
}
unsafe fn tray(h: HWND, op: u32) -> bool {
    let mut n: NOTIFYICONDATAW = zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = h;
    n.hIcon = icon(16);
    n.uID = 1;
    n.uCallbackMessage = TRAY_MSG;
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    let tip = wide(tr("Codex Proxy  ·  单击打开，右键查看菜单"));
    n.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(op, &n) != 0
}
unsafe fn restore(h: HWND) {
    ShowWindow(h, SW_RESTORE);
    SetForegroundWindow(h);
}
unsafe fn hide(h: HWND) {
    if tray(h, NIM_MODIFY) || tray(h, NIM_ADD) {
        ShowWindow(h, SW_HIDE);
    } else {
        ShowWindow(h, SW_MINIMIZE);
    }
}
unsafe fn tray_click(h: HWND, k: u32) {
    if matches!(k, WM_LBUTTONUP | WM_LBUTTONDBLCLK) {
        restore(h);
    } else if k == WM_RBUTTONUP {
        let popup = CreatePopupMenu();
        AppendMenuW(popup, MF_STRING, 1, wide(tr("打开主窗口")).as_ptr());
        AppendMenuW(popup, MF_SEPARATOR, 0, null());
        AppendMenuW(popup, MF_STRING, 2, wide(tr("退出启动器")).as_ptr());
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(h);
        let result = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            h,
            null(),
        );
        DestroyMenu(popup);
        if result == 1 {
            restore(h)
        } else if result == 2 {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
    }
}
impl App {
    unsafe fn new(h: HWND) -> Self {
        let (tx, rx) = mpsc::channel();
        let settings = Settings::load();
        i18n::set_language(settings.language);
        refresh_language(h);
        let running = platform::running();
        let auto_path = platform::auto(&running);
        let detected = platform::discovered(&running, auto_path.as_deref());
        let manual = !settings.manual_exe.is_empty();
        let path = if manual {
            settings.manual_exe
        } else {
            display(auto_path.as_deref())
        };
        let console = paths::cli(Path::new(&path));
        set(h, EXE, &path);
        set(h, CWD, &settings.work_dir);
        set(h, HOST, &settings.host);
        set(h, PORT, &settings.port.to_string());
        VIEW.with_borrow_mut(|v| {
            v.computer = env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into());
            v.metrics = [
                "—".to_string(),
                "0".into(),
                "0 B/s".into(),
                "0 B/s".into(),
                "0 B".into(),
            ];
        });
        let mut app = Self {
            h,
            auto_path,
            detected,
            running,
            manual,
            console,
            session: None,
            pending: None,
            started_wait: None,
            job: None,
            tx,
            rx,
            next_probe: Instant::now(),
            ok: false,
            latency: "—".into(),
            last_probe: String::new(),
            exit: "通过 Cloudflare 查询出口 IP 和地区".into(),
            saved: true,
        };
        app.path_view();
        app.idle_message();
        if let Err(reason) = sidebar::windows::recover() {
            info("请检查", BAD, reason);
        }
        app.controls();
        app
    }
    unsafe fn idle_message(&self) {
        if paths::resolve(&get(self.h, EXE)).is_err() {
            info("待选择", DIM, "请选择本机的 Codex 安装目录或可执行文件。");
        } else if self.running.desktop_seen && !self.console {
            info(
                "已在运行",
                DIM,
                "已检测到桌面版。切换启动方式时，请先从系统托盘退出桌面版。",
            );
        } else {
            info(
                "准备就绪",
                DIM,
                if self.console {
                    "代理启动会先验证 SOCKS5 和 ChatGPT 证书，普通启动沿用原网络设置。"
                } else {
                    "代理启动后，点击 ChatGPT 左侧栏的 Skydive 即可共用 SOCKS5。普通启动沿用原网络设置。"
                },
            );
        }
    }
    unsafe fn path_view(&mut self) {
        let (tag, location) =
            platform::displayed(&self.running, self.detected.as_deref(), self.console);
        set(self.h, ACTUAL, &location);
        VIEW.with_borrow_mut(|v| {
            v.location = tag;
            v.mode = if self.console {
                "命令行程序"
            } else if self.manual {
                "指定程序"
            } else {
                "启动程序"
            }
            .into();
            v.exit = self.exit.clone();
            if self.session.is_none() && self.pending.is_none() {
                v.details = if self.console {
                    "“完整路径”可查看桌面版、命令行核心及工作目录。启动器不会强制关闭现有进程。"
                } else {
                    sidebar::NOTICE
                }
                .into()
            }
        });
    }
    unsafe fn controls(&self) {
        let wait = self.pending.is_some();
        let busy = self.job.is_some();
        let idle = !wait && !busy && self.session.is_none();
        for id in LOCKED {
            enabled(self.h, id, idle)
        }
        enabled(self.h, START, idle || wait);
        let allow = !wait && !busy && self.session.as_ref().is_none_or(|s| s.bridge.is_some());
        enabled(self.h, TEST, allow);
        enabled(self.h, EXITIP, allow);
        set(
            self.h,
            START,
            if wait {
                "取消等待"
            } else if self.job == Some(Job::Start) {
                "检测中…"
            } else if self.session.as_ref().is_some_and(|s| s.bridge.is_some()) {
                "代理运行中"
            } else {
                "代理启动"
            },
        );
    }
    unsafe fn proxy(&self) -> Result<Proxy, String> {
        let proxy = Proxy {
            host: get(self.h, HOST)
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .into(),
            port: get(self.h, PORT).parse().unwrap_or(0),
            user: get(self.h, USER),
            password: get(self.h, PASS),
        };
        proxy.validate()?;
        Ok(proxy)
    }
    unsafe fn plan(&self) -> Result<Plan, String> {
        let exe = paths::resolve(&get(self.h, EXE))?;
        let work = paths::work_dir(&get(self.h, CWD))?;
        Ok(Plan {
            console: paths::cli(&exe),
            exe,
            work,
        })
    }
    unsafe fn save(&mut self) -> Result<(), String> {
        let values = Settings {
            language: i18n::language(),
            host: get(self.h, HOST)
                .trim()
                .trim_start_matches('[')
                .trim_end_matches(']')
                .into(),
            port: get(self.h, PORT).parse().unwrap_or(0),
            manual_exe: if self.manual {
                paths::clean(&get(self.h, EXE))
            } else {
                String::new()
            },
            work_dir: paths::clean(&get(self.h, CWD)),
        };
        let check = Proxy {
            host: values.host.clone(),
            port: values.port,
            user: String::new(),
            password: String::new(),
        };
        check.validate()?;
        if self.manual {
            paths::resolve(&values.manual_exe)?;
        }
        paths::work_dir(&values.work_dir)?;
        values
            .save()
            .map_err(|e| format!("保存本机设置失败 · {e}"))?;
        self.saved = true;
        Ok(())
    }
    unsafe fn detail(&self) {
        let line = |p: Option<&Path>| {
            p.map(|x| x.display().to_string())
                .unwrap_or_else(|| tr("未检测到").into())
        };
        let s = [
            (
                choose("当前桌面程序", "Running desktop app"),
                line(self.running.desktop.as_deref()),
            ),
            (
                choose("当前 Codex 核心 / CLI", "Running Codex core / CLI"),
                line(self.running.backend.as_deref()),
            ),
            (
                choose("本机识别的程序", "Detected app"),
                line(self.detected.as_deref()),
            ),
            (
                choose("本次启动目标", "Selected launch target"),
                paths::resolve(&get(self.h, EXE))
                    .map(|x| x.display().to_string())
                    .unwrap_or_else(|_| tr("待选择").into()),
            ),
            (
                choose("启动工作目录", "Working folder"),
                paths::work_dir(&get(self.h, CWD))
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| tr("目录无效").into()),
            ),
            (
                concat!("Codex Proxy  v", env!("CARGO_PKG_VERSION")),
                self.session.as_ref().map_or_else(
                    || tr("Skydive 自动代理未启用").into(),
                    |s| tr(s.sky_status(&self.running)).to_owned(),
                ),
            ),
            (
                choose("Skydive 会话统计", "Skydive session"),
                self.session
                    .as_ref()
                    .filter(|s| !s.console)
                    .and_then(|s| s.bridge.as_ref())
                    .map(|b| {
                        let count = b.stats.skydive_openai.load(Relaxed);
                        format!(
                            "{} {count}   ·   {} → SOCKS5",
                            choose("已确认连接", "Verified connections"),
                            b.addr
                        )
                    })
                    .unwrap_or_else(|| "—".into()),
            ),
            (
                choose("本机设置文件", "Local settings"),
                line(Settings::path().as_deref()),
            ),
        ]
        .into_iter()
        .map(|(title, path)| format!("{title}\r\n{path}"))
        .collect::<Vec<_>>()
        .join("\r\n\r\n");
        msg(
            self.h,
            "本机程序与目录    ·    Ctrl+C 可复制全部信息",
            &s,
            MB_OK | MB_ICONINFORMATION,
        );
    }
    unsafe fn choose(&mut self, folder: bool) -> Result<(), String> {
        let seed = PathBuf::from(get(self.h, EXE));
        let selected = if folder {
            pick_folder(
                self.h,
                "选择包含 ChatGPT.exe 或 Codex.exe 的目录",
                seed.parent().unwrap_or(&paths::home()),
            )
        } else {
            pick_exe(self.h)
        };
        if let Some(p) = selected {
            let exe = paths::resolve(&p.to_string_lossy())?;
            self.manual = true;
            self.console = paths::cli(&exe);
            set(self.h, EXE, &exe.to_string_lossy());
            self.path_view();
            info(
                "待保存",
                DIM,
                if self.console {
                    "已选择命令行版本，将在单独的控制台中启动。"
                } else {
                    "已选择桌面程序，启动时会保存本机路径。"
                },
            );
        }
        Ok(())
    }
    unsafe fn job(&mut self, which: Job) -> Result<(), String> {
        if self.job.is_some() {
            return Ok(());
        }
        let proxy = self.proxy()?;
        let tx = self.tx.clone();
        thread::Builder::new()
            .name("diagnostics".into())
            .spawn(move || {
                let response = if which == Job::Ip {
                    Response::Ip(proxy.exit_info())
                } else {
                    Response::Probe(which, proxy.probe())
                };
                let _ = tx.send(response);
            })
            .map_err(|e| e.to_string())?;
        self.job = Some(which);
        if which == Job::Ip {
            self.exit = "正在通过当前代理查询 Cloudflare…".into();
        } else if which != Job::Poll {
            info(
                "检测中",
                DIM,
                "正在经 SOCKS5 连接 chatgpt.com 并验证 TLS 证书…",
            )
        }
        self.controls();
        Ok(())
    }
    unsafe fn request(&mut self, proxy: bool) -> Result<(), String> {
        let plan = self.plan()?;
        self.console = plan.console;
        if proxy {
            self.proxy()?;
        }
        self.running = platform::running();
        if !plan.console && self.running.scan_error {
            return Err("无法读取本机进程，请稍后重试。".into());
        }
        if sidebar::needs_exit(
            proxy,
            plan.console,
            self.running.desktop_seen,
            !self.running.skydive_pids.is_empty(),
        ) {
            let prompt = if proxy {
                "请保存工作，完全退出 ChatGPT / Codex 和 Skydive。\n\n是否等它们退出后自动启动桌面代理？启动器不会强制关闭任何程序。"
            } else {
                "请保存工作后，从系统托盘完全退出 ChatGPT / Codex。\n\n是否等待桌面程序退出后自动启动一次？启动器不会强制关闭任何程序。"
            };
            if msg(
                self.h,
                "桌面程序正在运行",
                prompt,
                MB_YESNO | MB_ICONQUESTION,
            ) == IDYES
            {
                self.pending = Some(proxy);
                self.started_wait = None;
                info(
                    "等待退出",
                    DIM,
                    if proxy {
                        "请完全退出 ChatGPT / Codex 和 Skydive，随后将自动启动桌面代理。"
                    } else {
                        "请从系统托盘完全退出桌面程序，退出后将自动启动一次。"
                    },
                );
                self.controls();
            }
            return Ok(());
        }
        if proxy {
            self.job(Job::Start)
        } else {
            self.launch(false)
        }
    }
    unsafe fn launch(&mut self, proxy: bool) -> Result<(), String> {
        let plan = self.plan()?;
        let r = platform::running();
        if !plan.console && (r.desktop_seen || r.scan_error) {
            return Err("桌面程序仍在运行或无法检测状态，请完全退出后重试。".into());
        }
        let auto = sidebar::eligible(proxy, plan.console);
        if auto && !r.skydive_pids.is_empty() {
            return Err("请完全退出已打开的 Skydive，再点代理启动。".into());
        }
        let mut sidebar = None;
        let mut sidebar_issue = None;
        let bridge = if proxy {
            let p = self.proxy()?;
            let relay = if auto {
                Bridge::open_with(p, platform::skydive_client)
            } else {
                Bridge::open(p)
            }
            .map_err(|e| format!("本机转发启动失败 · {e}"))?;
            if auto {
                match Lease::start(relay.addr.port()) {
                    Ok(lease) => sidebar = Some(lease),
                    Err(reason @ (sidebar::IN_USE | sidebar::GUARD | sidebar::REGISTRY)) => {
                        let prompt = format!(
                            "{}\n\n{}",
                            tr(reason),
                            choose(
                                "仍要仅为桌面版启动代理吗？",
                                "Continue with desktop proxy only?"
                            )
                        );
                        if msg(
                            self.h,
                            TITLE,
                            &prompt,
                            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                        ) != IDYES
                        {
                            return Err(reason.into());
                        }
                        sidebar_issue = Some(reason);
                    }
                    Err(reason) => return Err(reason.into()),
                }
            }
            Some(relay)
        } else {
            None
        };
        // The cleanup helper can take time to start, or the conflict
        // dialog may have been open. Never silently reuse an old instance.
        if auto {
            let latest = platform::running();
            if latest.scan_error || latest.desktop_seen || !latest.skydive_pids.is_empty() {
                if let Some(lease) = sidebar.as_mut() {
                    lease.release()?;
                }
                return Err(if !latest.skydive_pids.is_empty() {
                    "请完全退出已打开的 Skydive，再点代理启动。"
                } else {
                    "桌面程序仍在运行或无法检测状态，请完全退出后重试。"
                }
                .into());
            }
        }
        let proc = match plan.command(bridge.as_ref().map(|b| b.addr)).spawn() {
            Ok(proc) => proc,
            Err(e) => {
                if let Some(lease) = sidebar.as_mut() {
                    lease.release()?;
                }
                return Err(format!("启动失败 · {e}。请检查程序路径或改用自动识别。"));
            }
        };
        self.console = plan.console;
        self.saved = self.save().is_ok();
        let now = Instant::now();
        self.session = Some(Session {
            proc,
            sidebar,
            sidebar_issue,
            bridge,
            console: plan.console,
            seen: false,
            spawned: now,
            missing: 0,
            up: 0,
            down: 0,
            sample: now,
        });
        self.next_probe = now + Duration::from_secs(45);
        if !proxy {
            self.latency = "—".into();
            self.exit = "普通启动不经过本地转发，流量不计入统计".into();
        }
        info("启动中", DIM, "已发送启动请求，正在确认程序状态。");
        self.controls();
        Ok(())
    }
    unsafe fn action(&mut self, id: i32) -> Result<(), String> {
        match id {
            LANG => {
                let language = i18n::toggle();
                i18n::set_language(language);
                refresh_language(self.h);
                self.path_view();
                self.controls();
                tray(self.h, NIM_MODIFY);
                let saved = Settings::path()
                    .is_some_and(|p| Settings::remember_language(&p, language).is_ok());
                if !saved {
                    msg(
                        self.h,
                        TITLE,
                        "语言已切换，但无法保存偏好。原有设置文件保持不变。",
                        MB_ICONWARNING | MB_OK,
                    );
                }
            }
            TRAY => hide(self.h),
            DETAIL => self.detail(),
            AUTO => {
                self.running = platform::running();
                self.auto_path = platform::auto(&self.running);
                self.detected = platform::discovered(&self.running, self.auto_path.as_deref());
                self.manual = false;
                self.console = self.auto_path.as_deref().is_some_and(paths::cli);
                set(self.h, EXE, &display(self.auto_path.as_deref()));
                self.path_view();
                self.idle_message();
            }
            FOLDER | FILE => self.choose(id == FOLDER)?,
            CLEAR => {
                set(self.h, CWD, "");
                info("待保存", DIM, "工作目录已恢复为当前用户主目录。");
            }
            WORK => {
                let initial = paths::work_dir(&get(self.h, CWD)).unwrap_or_else(|_| paths::home());
                if let Some(d) = pick_folder(self.h, "选择启动工作目录", &initial) {
                    set(self.h, CWD, &d.to_string_lossy());
                    info("待保存", DIM, "已选择工作目录，启动时会保存到本机。");
                }
            }
            SAVE => {
                self.save()?;
                info(
                    "已保存",
                    GOOD,
                    "本机的程序路径、工作目录和代理地址已保存，账号密码仅保留在当前窗口。",
                );
            }
            TEST => self.job(Job::Test)?,
            EXITIP => self.job(Job::Ip)?,
            NORMAL => self.request(false)?,
            START if self.pending.is_some() => {
                self.pending = None;
                self.started_wait = None;
                self.idle_message();
                self.controls();
            }
            START => self.request(true)?,
            _ => {}
        }
        Ok(())
    }
    unsafe fn response(&mut self, r: Response) -> Result<(), String> {
        self.job = None;
        match r {
            Response::Ip(res) => {
                self.exit = res.unwrap_or_else(|e| format!("查询失败 · {e}"));
            }
            Response::Probe(which, result) => {
                self.ok = result.is_ok();
                self.next_probe =
                    Instant::now() + Duration::from_secs(if self.ok { 45 } else { 10 });
                match result {
                    Ok(ms) => {
                        self.latency = format!("{ms} ms");
                        self.last_probe.clear();
                        if which == Job::Start {
                            self.launch(true)?;
                        } else if self.session.is_none() {
                            info(
                                "检测通过",
                                GOOD,
                                "SOCKS5 已连接，chatgpt.com 的 TLS 证书验证通过。",
                            )
                        }
                    }
                    Err(e) => {
                        self.latency = "—".into();
                        self.last_probe = e.clone();
                        if self.session.is_none() {
                            info("检测失败", BAD, &e)
                        }
                    }
                }
            }
        }
        self.controls();
        Ok(())
    }

    unsafe fn monitor(&mut self) {
        let Some(s) = self.session.as_mut() else {
            return;
        };
        let now = Instant::now();
        let alive = if s.console {
            s.proc.try_wait().ok().flatten().is_none()
        } else {
            self.running.desktop_seen
                || self.running.scan_error
                || s.proc.try_wait().ok().flatten().is_none()
        };
        if alive {
            s.seen = true;
            s.missing = 0
        } else {
            s.missing += 1
        }
        let ended = if s.console {
            !alive
        } else if s.seen {
            s.missing >= 3
        } else {
            s.spawned.elapsed().as_secs() > 25
        };
        if ended {
            let seen = s.seen;
            let cleanup = s.release();
            self.session = None;
            self.controls();
            if let Err(reason) = cleanup {
                info("请检查", BAD, reason);
                msg(self.h, TITLE, reason, MB_ICONWARNING | MB_OK);
            } else if seen {
                info(
                    "已退出",
                    DIM,
                    "程序已退出，转发已停止。可重新选择启动方式。",
                )
            } else {
                info(
                    "启动未完成",
                    BAD,
                    "尚未检测到目标程序。请检查程序目录和 Windows 应用执行别名。",
                )
            }
            VIEW.with_borrow_mut(|v| {
                v.metrics[1] = "0".into();
                v.metrics[2] = "0 B/s".into();
                v.metrics[3] = "0 B/s".into()
            });
            return;
        }
        s.check();
        let elapsed = (now - s.sample).as_secs_f64().max(0.05);
        s.sample = now;
        let en_suffix = if self.saved {
            ""
        } else {
            "  ·  Settings not saved"
        };
        let suffix = if self.saved {
            ""
        } else {
            "    ·    设置未能保存"
        };
        let Some(b) = &s.bridge else {
            info("普通运行", DIM, "普通模式已启动，应用沿用原网络设置。");
            VIEW.with_borrow_mut(|v| {
                v.metrics = ["—".into(), "—".into(), "—".into(), "—".into(), "—".into()];
                v.details = Caption::pair(
                    format!("系统代理与第三方网络软件保持原设置。{suffix}"),
                    format!("System and third-party network settings are unchanged.{en_suffix}"),
                )
            });
            return;
        };
        let st = &b.stats;
        let (up, down, active, total, openai, errors) = (
            st.up.load(Relaxed),
            st.down.load(Relaxed),
            st.active.load(Relaxed),
            st.total.load(Relaxed),
            st.openai.load(Relaxed),
            st.errors.load(Relaxed),
        );
        let ur = bytes((up.saturating_sub(s.up) as f64 / elapsed) as u64);
        let dr = bytes((down.saturating_sub(s.down) as f64 / elapsed) as u64);
        s.up = up;
        s.down = down;
        VIEW.with_borrow_mut(|v|{
            v.metrics=[self.latency.clone(),active.to_string(),format!("{ur}/s"),format!("{dr}/s"),bytes(up+down)];
            v.details=Caption::pair(
            format!("本机转发 {}    ·    累计 {total} 条连接    ·    上传 {}    ·    下载 {}    ·    失败 {errors}{suffix}",b.addr,bytes(up),bytes(down)),
            format!("Relay {}   ·   Connections {total}   ·   Up {}   ·   Down {}   ·   Failed {errors}{en_suffix}",b.addr,bytes(up),bytes(down)));
        });
        if !self.ok {
            info("自动重试", BAD, &self.last_probe);
            VIEW.with_borrow_mut(|v| v.retry = true);
        } else if let Some(reason) = s.sidebar_issue {
            info("请检查", BAD, reason);
        } else if !s.console {
            let label = tr(s.sky_status(&self.running));
            let summary = choose("OpenAI 连接", "OpenAI connections");
            let message = format!("{summary} {openai}   ·   {label}");
            let (badge, color) = if openai > 0 {
                ("代理运行中", GOOD)
            } else if s.spawned.elapsed().as_secs() > 20 {
                ("等待流量", DIM)
            } else {
                ("代理已就绪", GOOD)
            };
            info(badge, color, &message);
        } else if openai > 0 {
            info("代理运行中", GOOD, "");
            VIEW.with_borrow_mut(|v| v.message=Caption::pair(
                format!("已建立 {openai} 条通往 OpenAI 的连接。可收至托盘，启动器需保持运行。"),
                format!("OpenAI connections opened: {openai}. Keep the launcher running in the tray.")));
        } else if s.spawned.elapsed().as_secs() > 20 {
            info(
                "等待流量",
                DIM,
                "尚未检测到 OpenAI 连接。请在 Codex 发送消息，并确认旧桌面实例已退出。",
            )
        } else {
            info(
                "代理已就绪",
                GOOD,
                "已通过代理检测，正在等待应用连接 OpenAI…",
            )
        }
        if now >= self.next_probe && self.job.is_none() {
            if let Err(e) = self.job(Job::Poll) {
                self.last_probe = e;
                self.ok = false;
                self.next_probe = now + Duration::from_secs(10)
            }
        }
    }
    unsafe fn tick(&mut self) {
        self.running = platform::running();
        if let Some(proxy) = self.pending {
            if sidebar::needs_exit(
                proxy,
                false,
                self.running.desktop_seen,
                !self.running.skydive_pids.is_empty(),
            ) || self.running.scan_error
            {
                self.started_wait = None;
            } else if self.started_wait.get_or_insert_with(Instant::now).elapsed()
                >= Duration::from_secs(3)
            {
                self.pending = None;
                self.started_wait = None;
                if let Err(e) = self.request(proxy) {
                    info("未启动", BAD, &e)
                }
                self.controls();
            }
        }
        if let Ok(reply) = self.rx.try_recv() {
            if let Err(e) = self.response(reply) {
                info("未启动", BAD, &e);
                self.controls();
            }
        }
        self.path_view();
        self.monitor();
        VIEW.with_borrow_mut(|v| {
            v.metrics[0] = self.latency.clone();
            v.exit = self.exit.clone()
        });
        if IsWindowVisible(self.h) != 0 && IsIconic(self.h) == 0 {
            InvalidateRect(self.h, null(), 0);
        }
    }
    unsafe fn changed(&mut self, id: i32) {
        if id == EXE {
            self.manual = true;
            let p = PathBuf::from(paths::clean(&get(self.h, EXE)));
            self.console = paths::filename(&p) == "codex.exe"
                && p.parent().is_some_and(|d| paths::filename(d) == "bin");
        }
        if id >= HOST {
            self.ok = false;
            self.latency = "—".into();
            self.exit = "通过 Cloudflare 查询出口 IP 和地区".into();
        }
        self.path_view();
        info(
            "待保存",
            DIM,
            "已修改本机设置。可先测试代理，再保存或启动。",
        );
    }
    unsafe fn release(&mut self) {
        if let Some(session) = self.session.as_mut() {
            if let Err(reason) = session.release() {
                msg(self.h, TITLE, reason, MB_ICONWARNING | MB_OK);
            }
        }
    }
    unsafe fn quit(&mut self) -> bool {
        if self.session.as_ref().is_some_and(|s| s.bridge.is_some()) {
            let ans = msg(
                self.h,
                "退出 Codex Proxy",
                "退出启动器将中断本次代理连接。\n\n选择“是”退出，选择“否”收至托盘继续运行。",
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            );
            if ans != IDYES {
                hide(self.h);
                return false;
            }
        }
        self.release();
        true
    }
}
unsafe fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|slot| {
        if let Ok(mut state) = slot.try_borrow_mut() {
            if let Some(app) = state.as_mut() {
                f(app)
            }
        }
    });
}
unsafe extern "system" fn window(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(h);
            return 0;
        }
        WM_DRAWITEM if l != 0 => {
            button(&*(l as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = w as HDC;
            SetBkColor(dc, rgb(WHITE));
            SetTextColor(dc, rgb(INK));
            return GetStockObject(WHITE_BRUSH) as isize;
        }
        WM_COMMAND => {
            let id = (w & 0xffff) as i32;
            let code = (w >> 16) as u32;
            if code == BN_CLICKED && (TRAY..=LANG).contains(&id) {
                with_app(|app| {
                    if let Err(e) = app.action(id) {
                        info("请检查", BAD, &e);
                        app.controls();
                    }
                    VIEW.with_borrow_mut(|v| {
                        v.exit = app.exit.clone();
                        v.metrics[0] = app.latency.clone()
                    });
                });
            } else if code == EN_CHANGE && (EXE..=PASS).contains(&id) {
                with_app(|app| app.changed(id));
            }
            if code == BN_CLICKED
                || code == EN_CHANGE
                || code == EN_SETFOCUS
                || code == EN_KILLFOCUS
            {
                InvalidateRect(h, null(), 0);
            }
            return 0;
        }
        WM_TIMER => {
            with_app(|app| app.tick());
            return 0;
        }
        TRAY_MSG => {
            tray_click(h, l as u32);
            return 0;
        }
        WM_ENDSESSION if w != 0 => {
            with_app(|app| {
                if let Some(s) = app.session.as_mut() {
                    let _ = s.release();
                }
            });
            return 0;
        }
        WM_CLOSE => {
            with_app(|app| {
                if app.quit() {
                    DestroyWindow(h);
                }
            });
            return 0;
        }
        WM_DESTROY => {
            KillTimer(h, 1);
            tray(h, NIM_DELETE);
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    if m >= 0xc000 && m == RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) {
        if !tray(h, NIM_ADD) {
            restore(h)
        }
        return 0;
    }
    DefWindowProcW(h, m, w, l)
}

pub fn run() {
    unsafe {
        let class = wide("PersonalCodexProxyRustWindowV1");
        let existing = FindWindowW(class.as_ptr(), null());
        if !existing.is_null() {
            restore(existing);
            return;
        }
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let common = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_WIN95_CLASSES,
        };
        InitCommonControlsEx(&common);
        let mut wa: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as _, 0);
        let ratio = (GetDpiForSystem() as f64 / 96.)
            .min((wa.right - wa.left - 26) as f64 / WIDTH as f64)
            .min((wa.bottom - wa.top - 60) as f64 / HEIGHT as f64)
            .max(0.68);
        scale(ratio);
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window),
            hInstance: instance,
            hIcon: icon(32),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            msg(null_mut(), TITLE, "无法注册窗口。", MB_ICONERROR);
            return;
        }
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: px(WIDTH),
            bottom: px(HEIGHT),
        };
        AdjustWindowRectEx(&mut r, style, 0, 0);
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let h = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(TITLE).as_ptr(),
            style,
            wa.left + (wa.right - wa.left - width) / 2,
            wa.top + (wa.bottom - wa.top - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            msg(null_mut(), TITLE, "无法创建窗口。", MB_ICONERROR);
            return;
        }
        let editfont = controls(h);
        let app = App::new(h);
        APP.with(|slot| slot.replace(Some(app)));
        tray(h, NIM_ADD);
        SetTimer(h, 1, 1000, None);
        ShowWindow(h, SW_SHOW);
        UpdateWindow(h);
        let mut event: MSG = zeroed();
        while GetMessageW(&mut event, null_mut(), 0, 0) > 0 {
            if event.message == WM_KEYDOWN
                && event.wParam == 65
                && GetKeyState(VK_CONTROL as i32) < 0
            {
                let focused = GetFocus();
                if (ACTUAL..=PASS).contains(&GetDlgCtrlID(focused)) {
                    SendMessageW(focused, EM_SETSEL, 0, -1);
                    continue;
                }
            }
            if event.message == WM_KEYDOWN && event.wParam == VK_RETURN as usize {
                let id = GetDlgCtrlID(GetFocus());
                if (TRAY..=LANG).contains(&id) {
                    SendMessageW(GetFocus(), BM_CLICK, 0, 0);
                    continue;
                }
            }
            if IsDialogMessageW(h, &event) == 0 {
                TranslateMessage(&event);
                DispatchMessageW(&event);
            }
        }
        APP.with(|s| s.replace(None));
        DeleteObject(editfont);
        if com >= 0 {
            CoUninitialize();
        }
    }
}
