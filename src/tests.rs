use crate::{
    net::{Bridge, Proxy},
    paths::{self, Plan, Settings},
};
use std::{
    fs,
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    path::PathBuf,
    sync::atomic::Ordering::Relaxed,
    thread,
    time::Duration,
};

fn mock() -> (TcpListener, Proxy) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    (
        l,
        Proxy {
            host: "127.0.0.1".into(),
            port,
            user: String::new(),
            password: String::new(),
        },
    )
}
fn read(s: &mut TcpStream, n: usize) -> Vec<u8> {
    let mut buf = vec![0; n];
    s.read_exact(&mut buf).unwrap();
    buf
}
fn check_proxy(s: &mut TcpStream, auth: bool, host: &[u8], port: u16, code: u8) {
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let method = if auth { 2 } else { 0 };
    assert_eq!(read(s, 3), [5, 1, method]);
    s.write_all(&[5, method]).unwrap();
    if auth {
        assert_eq!(read(s, 2), [1, 4]);
        assert_eq!(read(s, 4), b"test");
        assert_eq!(read(s, 1), [5]);
        assert_eq!(read(s, 5), b"p@ss!");
        s.write_all(&[1, 0]).unwrap();
    }
    assert_eq!(read(s, 4), [5, 1, 0, 3]);
    assert_eq!(read(s, 1)[0] as usize, host.len());
    assert_eq!(read(s, host.len()), host);
    assert_eq!(read(s, 2), port.to_be_bytes());
    s.write_all(&[5, code, 0, 3, 3, b'f', b'o', b'o', 0, 0])
        .unwrap();
}
fn client(bridge: &Bridge) -> TcpStream {
    let c = TcpStream::connect(bridge.addr).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(6))).unwrap();
    c
}
const OK: &[u8] = b"HTTP/1.1 200 Connection Established\r\n\r\n";
#[test]
fn connect_chunked_echo_counts_and_idle() {
    let (l, p) = mock();
    let bridge = Bridge::open(p).unwrap();
    assert!(bridge.addr.ip().is_loopback());
    let server = thread::spawn(move || {
        let mut s = l.accept().unwrap().0;
        check_proxy(&mut s, false, b"api.openai.com", 443, 0);
        let mut buf = vec![0; 262144];
        s.read_exact(&mut buf).unwrap();
        assert_eq!(buf[100], 42);
        s.write_all(&buf).unwrap();
    });
    let mut c = client(&bridge);
    c.write_all(b"CONNECT api.openai").unwrap();
    let mut out = b".com:443 HTTP/1.1\r\nHost: api.openai.com\r\n\r\n".to_vec();
    out.extend(vec![42; 262144]);
    c.write_all(&out).unwrap();
    c.shutdown(Shutdown::Write).unwrap();
    assert_eq!(read(&mut c, OK.len()), OK);
    assert_eq!(read(&mut c, 262144), vec![42; 262144]);
    server.join().unwrap();
    for _ in 0..100 {
        if bridge.stats.active.load(Relaxed) == 0 && bridge.stats.down.load(Relaxed) == 262144 {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(bridge.stats.openai.load(Relaxed), 1);
    assert_eq!(bridge.stats.down.load(Relaxed), 262144);
    assert_eq!(bridge.stats.up.load(Relaxed), 262144);
    assert_eq!(bridge.stats.active.load(Relaxed), 0);
}
#[test]
fn username_password_and_http() {
    let (l, mut p) = mock();
    p.user = "test".into();
    p.password = "p@ss!".into();
    let bridge = Bridge::open(p).unwrap();
    let server = thread::spawn(move || {
        let mut s = l.accept().unwrap().0;
        check_proxy(&mut s, true, b"assets.test", 80, 0);
        let mut req = String::new();
        s.read_to_string(&mut req).unwrap();
        assert!(req.starts_with("GET /a?q=5 HTTP/1.1\r\nHost: assets.test\r\n"));
        assert!(!req.to_lowercase().contains("proxy-authorization"));
        assert!(!req.contains("p@ss!"));
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK")
            .unwrap();
    });
    let mut c = client(&bridge);
    c.write_all(b"GET http://assets.test/a?q=5 HTTP/1.1\r\nHost: assets.test\r\nProxy-Authorization: xyz\r\n\r\n").unwrap();
    c.shutdown(Shutdown::Write).unwrap();
    let mut reply = String::new();
    c.read_to_string(&mut reply).unwrap();
    assert!(reply.ends_with("OK"));
    server.join().unwrap();
}
#[test]
fn proxy_refusal_does_not_fall_back() {
    let (l, p) = mock();
    let b = Bridge::open(p).unwrap();
    let server = thread::spawn(move || {
        let mut s = l.accept().unwrap().0;
        check_proxy(&mut s, false, b"chatgpt.com", 443, 2);
    });
    let mut c = client(&b);
    c.write_all(b"CONNECT chatgpt.com:443 HTTP/1.1\r\n\r\n")
        .unwrap();
    assert_eq!(read(&mut c, 12), b"HTTP/1.1 502");
    server.join().unwrap();
    assert_eq!(b.stats.openai.load(Relaxed), 0);
    assert_eq!(b.stats.errors.load(Relaxed), 1);
}
#[test]
fn incorrect_auth_never_reaches_application() {
    let (l, mut p) = mock();
    p.user = "u".into();
    p.password = "p".into();
    let b = Bridge::open(p).unwrap();
    let server = thread::spawn(move || {
        let mut s = l.accept().unwrap().0;
        assert_eq!(read(&mut s, 3), [5, 1, 2]);
        s.write_all(&[5, 2]).unwrap();
        assert_eq!(read(&mut s, 5), [1, 1, b'u', 1, b'p']);
        s.write_all(&[1, 1]).unwrap();
    });
    let mut c = client(&b);
    c.write_all(b"CONNECT chatgpt.com:443 HTTP/1.1\r\n\r\n")
        .unwrap();
    assert_eq!(read(&mut c, 12), b"HTTP/1.1 502");
    server.join().unwrap();
    assert_eq!(b.stats.total.load(Relaxed), 0);
}
#[test]
fn transport_disconnect_is_retried_before_payload() {
    let (l, p) = mock();
    let b = Bridge::open(p).unwrap();
    let server = thread::spawn(move || {
        let mut s = l.accept().unwrap().0;
        assert_eq!(read(&mut s, 3), [5, 1, 0]);
        drop(s);
        let mut s = l.accept().unwrap().0;
        check_proxy(&mut s, false, b"chatgpt.com", 443, 0);
        assert_eq!(read(&mut s, 2), b"hi");
        s.write_all(b"ok").unwrap();
    });
    let mut c = client(&b);
    c.write_all(b"CONNECT chatgpt.com:443 HTTP/1.1\r\n\r\nhi")
        .unwrap();
    assert_eq!(read(&mut c, OK.len()), OK);
    assert_eq!(read(&mut c, 2), b"ok");
    server.join().unwrap();
}
#[test]
fn authenticated_credentials_are_not_serialized() {
    let cfg = Settings::default();
    let json = serde_json::to_string(&cfg).unwrap();
    assert!(json.contains("127.0.0.1"));
    assert!(!json.contains("password"));
    assert!(!json.contains("user"));
    let parsed: Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, cfg);
    let (_, mut proxy) = mock();
    proxy.user = "u".into();
    assert!(proxy.validate().is_err());
    proxy.password = "x".repeat(256);
    assert!(proxy.validate().is_err());
}
#[test]
fn desktop_and_cli_options_do_not_mix() {
    let work = std::env::temp_dir();
    for console in [false, true] {
        let plan = Plan {
            exe: PathBuf::from(if console {
                "codex.exe"
            } else {
                "chatgpt-desktop.exe"
            }),
            work: work.clone(),
            console,
        };
        let plain = plan.command(None);
        assert_eq!(plain.get_args().count(), 0);
        assert_eq!(plain.get_envs().count(), 0);
        let p = plan.command(Some("127.0.0.1:4444".parse().unwrap()));
        assert_eq!(p.get_current_dir(), Some(work.as_path()));
        let args: Vec<_> = p.get_args().collect();
        if console {
            assert!(args.is_empty());
        } else {
            assert_eq!(args[0], "--proxy-server=http://127.0.0.1:4444");
        }
        let env: Vec<_> = p.get_envs().collect();
        assert_eq!(env.len(), 6);
        for (k, val) in env {
            if !k.to_string_lossy().eq_ignore_ascii_case("NO_PROXY") {
                assert_eq!(val.unwrap(), "http://127.0.0.1:4444")
            }
        }
    }
}
#[test]
fn directory_unicode_spaces_and_stale_path() {
    let dir = std::env::temp_dir().join(format!("codex-test 文件夹 {}", std::process::id()));
    let app = dir.join("app");
    fs::create_dir_all(&app).unwrap();
    let path = app.join("ChatGPT.exe");
    fs::write(&path, []).unwrap();
    assert_eq!(
        paths::resolve(&format!("\"{}\"", dir.display())).unwrap(),
        path
    );
    assert_eq!(paths::resolve(&path.to_string_lossy()).unwrap(), path);
    assert_eq!(paths::work_dir(&app.to_string_lossy()).unwrap(), app);
    fs::remove_file(&path).unwrap();
    assert!(paths::resolve(&path.to_string_lossy()).is_err());
    assert!(paths::resolve(&dir.to_string_lossy()).is_err());
    let core = app.join("codex.exe");
    let mut pe = [0u8; 200];
    pe[0..2].copy_from_slice(b"MZ");
    pe[60] = 64;
    pe[64..68].copy_from_slice(b"PE\0\0");
    pe[156] = 3;
    fs::write(&core, pe).unwrap();
    assert!(paths::cli(&core));
    pe[156] = 2;
    fs::write(&core, pe).unwrap();
    assert!(!paths::cli(&core));
    fs::remove_file(core).unwrap();
    fs::remove_dir(&app).unwrap();
    fs::remove_dir(&dir).unwrap();
    assert!(paths::work_dir(&app.to_string_lossy()).is_err());
}
#[test]
fn concurrent_independent_sessions() {
    let (l, p) = mock();
    let b = Bridge::open(p).unwrap();
    let server = thread::spawn(move || {
        for _ in 0..12 {
            let mut s = l.accept().unwrap().0;
            check_proxy(&mut s, false, b"cdn.openai.com", 443, 0);
            s.write_all(b"data").unwrap();
        }
    });
    thread::scope(|scope| {
        for _ in 0..12 {
            scope.spawn(|| {
                let mut c = client(&b);
                c.write_all(b"CONNECT cdn.openai.com:443 HTTP/1.1\r\n\r\n")
                    .unwrap();
                assert_eq!(read(&mut c, OK.len()), OK);
                assert_eq!(read(&mut c, 4), b"data");
            });
        }
    });
    server.join().unwrap();
    assert_eq!(b.stats.openai.load(Relaxed), 12);
}

#[test]
fn closing_session_releases_idle_tunnel() {
    let (l, p) = mock();
    let b = Bridge::open(p).unwrap();
    let meter = b.stats.clone();
    let server = thread::spawn(move || {
        let mut s = l.accept().unwrap().0;
        check_proxy(&mut s, false, b"assets.test", 443, 0);
        let mut byte = [0u8; 1];
        match s.read(&mut byte) {
            Ok(0) => (),
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => (),
            other => panic!("expected shutdown, got {other:?}"),
        }
    });
    let mut c = client(&b);
    c.write_all(b"CONNECT assets.test:443 HTTP/1.1\r\n\r\n")
        .unwrap();
    assert_eq!(read(&mut c, OK.len()), OK);
    drop(b);
    server.join().unwrap();
    for _ in 0..100 {
        if meter.active.load(Relaxed) == 0 {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(meter.active.load(Relaxed), 0);
}

#[test]
fn shared_desktop_and_sidebar_use_one_authenticated_socks5_endpoint() {
    exercise_sidebar(Duration::ZERO);
}

#[test]
#[ignore = "13-second real-time idle check"]
fn sidebar_after_more_than_twelve_seconds_still_uses_the_same_relay() {
    exercise_sidebar(Duration::from_secs(13));
}

fn exercise_sidebar(delay: Duration) {
    use crate::sidebar::Id;
    // Each expected PID is a fixture, not a Windows process lookup.
    // Assign the source by the peer TCP port so independent clients can coexist.
    use std::sync::Mutex;
    static CLIENTS: Mutex<Vec<(u16, u16, u32)>> = Mutex::new(Vec::new());
    let (listener, mut proxy) = mock();
    proxy.user = "test".into();
    proxy.password = "p@ss!".into();
    let b = Bridge::open_with(proxy, |peer, relay| {
        // The test associates each client before sending its request.
        CLIENTS
            .lock()
            .unwrap()
            .iter()
            .find(|(port, local, _)| *port == peer.port() && *local == relay.port())
            .map(|(_, _, pid)| *pid)
    })
    .unwrap();
    let id = Id {
        pid: 111,
        started: 222,
        port: b.addr.port(),
    };
    let desktop = Plan {
        exe: PathBuf::from("ChatGPT.exe"),
        work: std::env::temp_dir(),
        console: false,
    };
    let cmd = desktop.command(Some(b.addr));
    let url = id.url();
    assert!(cmd
        .get_envs()
        .any(|(k, v)| k == "HTTPS_PROXY" && v == Some(std::ffi::OsStr::new(&url))));
    assert!(!cmd.get_args().any(|s| s == "--open-skydive"));
    assert!(b.addr.ip().is_loopback());
    let server = thread::spawn(move || {
        for idx in 0..4u8 {
            let mut s = listener.accept().unwrap().0;
            check_proxy(&mut s, true, b"chatgpt.com", 443, 0);
            assert_eq!(read(&mut s, 1), [idx]);
            s.write_all(&[idx + 1]).unwrap();
        }
    });
    // One desktop request, the first sidebar launch, a new instance
    // after closing it, and another desktop request.
    for (idx, (pid, expected)) in [(0, 0), (101, 1), (202, 2), (0, 2)].into_iter().enumerate() {
        if idx == 1 {
            thread::sleep(delay);
        }
        let mut c = client(&b);
        let port = c.local_addr().unwrap().port();
        if pid != 0 {
            CLIENTS.lock().unwrap().push((port, b.addr.port(), pid));
        }
        c.write_all(b"CONNECT chatgpt.com:443 HTTP/1.1\r\nHost: chatgpt.com:443\r\n\r\n")
            .unwrap();
        c.write_all(&[idx as u8]).unwrap();
        c.shutdown(Shutdown::Write).unwrap();
        assert_eq!(read(&mut c, OK.len()), OK);
        assert_eq!(read(&mut c, 1), [idx as u8 + 1]);
        assert_eq!(b.stats.skydive_openai.load(Relaxed), expected);
        if pid != 0 {
            assert_eq!(b.stats.skydive_pid.load(Relaxed), pid);
        }
        CLIENTS
            .lock()
            .unwrap()
            .retain(|(p, local, _)| *p != port || *local != b.addr.port());
    }
    server.join().unwrap();
    assert_eq!(b.stats.openai.load(Relaxed), 4);
    assert_eq!(b.stats.total.load(Relaxed), 4);
}

#[test]
fn failed_upstream_and_unrelated_domains_do_not_confirm_skydive() {
    let (listener, proxy) = mock();
    let b = Bridge::open_with(proxy, |_, _| Some(123)).unwrap();
    let server = thread::spawn(move || {
        let mut s = listener.accept().unwrap().0;
        check_proxy(&mut s, false, b"chatgpt.com", 443, 2);
        let mut c = listener.accept().unwrap().0;
        check_proxy(&mut c, false, b"notopenai.com", 443, 0);
        c.write_all(b"ok").unwrap();
    });
    let mut c = client(&b);
    c.write_all(b"CONNECT chatgpt.com:443 HTTP/1.1\r\n\r\n")
        .unwrap();
    assert_eq!(read(&mut c, 12), b"HTTP/1.1 502");
    let mut c = client(&b);
    c.write_all(b"CONNECT notopenai.com:443 HTTP/1.1\r\n\r\n")
        .unwrap();
    c.shutdown(Shutdown::Write).unwrap();
    assert_eq!(read(&mut c, OK.len()), OK);
    assert_eq!(read(&mut c, 2), b"ok");
    server.join().unwrap();
    assert_eq!(b.stats.openai.load(Relaxed), 0);
    assert_eq!(b.stats.skydive_openai.load(Relaxed), 0);
    assert_eq!(b.stats.errors.load(Relaxed), 1);
}

#[test]
fn original_settings_and_languages_remain_compatible() {
    use crate::{
        i18n::{set_language, tr, Language},
        sidebar::*,
    };
    let old = r#"{"host":"localhost","port":10808,"manual_exe":"D:\\Apps\\ChatGPT.exe","work_dir":"D:\\Example","language":"en"}"#;
    let settings = serde_json::from_str::<Settings>(old).unwrap();
    assert_eq!(settings.language, Language::English);
    assert_eq!(
        serde_json::to_value(settings).unwrap(),
        serde_json::from_str::<serde_json::Value>(old).unwrap()
    );
    set_language(Language::English);
    for value in [IN_USE, BUSY, REGISTRY, GUARD, CLEANUP, CHANGED, NOTICE] {
        assert_ne!(tr(value), value);
    }
    assert!(tr(NOTICE).contains("HTTPS_PROXY"));
    set_language(Language::Chinese);
    assert_eq!(tr(NOTICE), NOTICE);
}
