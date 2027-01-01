//! SOCKS5 client and a per-session, loopback-only HTTP proxy.
//! Only the diagnostic probes terminate TLS. User traffic is relayed byte for byte.
use native_tls::TlsConnector;
use std::{
    io::{self, Read, Write},
    net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed},
        Arc, Mutex, Weak,
    },
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(8);
fn err(s: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s.into())
}

#[derive(Clone)]
pub struct Proxy {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
}
impl Proxy {
    pub fn validate(&self) -> Result<(), String> {
        if self.port == 0
            || self.host.is_empty()
            || self.host.len() > 253
            || (self.host.parse::<IpAddr>().is_err()
                && !self
                    .host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)))
        {
            return Err("请填写代理 IP 或域名和有效端口，不用输入协议前缀。".into());
        }
        if self.user.is_empty() != self.password.is_empty()
            || self.user.len() > 255
            || self.password.len() > 255
        {
            return Err("账号和密码需同时填写或同时留空，每项最多 255 字节。".into());
        }
        Ok(())
    }
    fn dial(&self) -> io::Result<TcpStream> {
        let mut last = err("无法解析代理地址");
        for a in (self.host.as_str(), self.port).to_socket_addrs()?.take(4) {
            match TcpStream::connect_timeout(&a, TIMEOUT) {
                Ok(s) => {
                    s.set_read_timeout(Some(TIMEOUT))?;
                    s.set_write_timeout(Some(TIMEOUT))?;
                    s.set_nodelay(true)?;
                    return Ok(s);
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }
    fn connect(&self, host: &str, port: u16) -> io::Result<TcpStream> {
        self.validate().map_err(err)?;
        let mut s = self.dial()?;
        let method = if self.user.is_empty() { 0 } else { 2 };
        let mut reply = [0u8; 2];
        s.write_all(&[5, 1, method])?;
        s.read_exact(&mut reply)?;
        if reply[0] != 5 {
            return Err(err("服务端未返回 SOCKS5 响应，请检查端口"));
        }
        if reply[1] != method {
            return Err(err("代理不接受当前认证方式，请核对账号设置"));
        }
        if method == 2 {
            let mut buf = vec![1, self.user.len() as u8];
            buf.extend_from_slice(self.user.as_bytes());
            buf.push(self.password.len() as u8);
            buf.extend_from_slice(self.password.as_bytes());
            let sent = s.write_all(&buf);
            buf.fill(0);
            sent?;
            s.read_exact(&mut reply)?;
            if reply != [1, 0] {
                return Err(err("SOCKS5 账号或密码验证失败"));
            }
        }
        let mut req = vec![5, 1, 0];
        match host.parse::<IpAddr>() {
            Ok(IpAddr::V4(v)) => {
                req.push(1);
                req.extend(v.octets());
            }
            Ok(IpAddr::V6(v)) => {
                req.push(4);
                req.extend(v.octets());
            }
            Err(_) => {
                if !valid_host(host) {
                    return Err(err("目标主机名无效"));
                }
                req.extend([3, host.len() as u8]);
                req.extend_from_slice(host.as_bytes());
            }
        }
        req.extend(port.to_be_bytes());
        s.write_all(&req)?;
        let mut ans = [0; 4];
        s.read_exact(&mut ans)?;
        if ans[0] != 5 || ans[2] != 0 {
            return Err(err("SOCKS5 响应格式错误"));
        }
        if ans[1] != 0 {
            return Err(err(format!("代理连接目标失败，SOCKS5 返回码 {}", ans[1])));
        }
        let n = match ans[3] {
            1 => 4,
            4 => 16,
            3 => {
                let mut x = [0];
                s.read_exact(&mut x)?;
                x[0] as usize
            }
            _ => return Err(err("代理响应地址无效")),
        };
        let mut discard = [0u8; 257];
        s.read_exact(&mut discard[..n + 2])?;
        Ok(s)
    }
    /// Do not retry access or authentication failures. Never replay application data.
    fn connect_retry(&self, host: &str, port: u16) -> io::Result<TcpStream> {
        match self.connect(host, port) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::ConnectionRefused
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionAborted
                ) =>
            {
                thread::sleep(Duration::from_millis(300));
                self.connect(host, port)
            }
            result => result,
        }
    }
    fn tls(&self, host: &str) -> Result<native_tls::TlsStream<TcpStream>, String> {
        let s = self
            .connect(host, 443)
            .map_err(|e| format!("连接失败 · {e}"))?;
        let tls = TlsConnector::new().map_err(|e| e.to_string())?;
        tls.connect(host, s)
            .map_err(|e| format!("TLS 证书或握手校验失败 · {e}"))
    }
    pub fn probe(&self) -> Result<u64, String> {
        let start = Instant::now();
        let _stream = self.tls("chatgpt.com")?;
        Ok(start.elapsed().as_millis() as u64)
    }
    pub fn exit_info(&self) -> Result<String, String> {
        let mut s = self.tls("www.cloudflare.com")?;
        s.write_all(b"GET /cdn-cgi/trace HTTP/1.1\r\nHost: www.cloudflare.com\r\nAccept: text/plain\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n").map_err(|e|e.to_string())?;
        let mut buf = Vec::new();
        let mut chunk = [0; 4096];
        while buf.len() < 32768 {
            match s.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e.to_string()),
            }
            if let Some(pos) = buf.windows(4).position(|b| b == b"\r\n\r\n") {
                if let Ok(info) = trace_body(&buf[..pos], &buf[pos + 4..]) {
                    return Ok(info);
                }
            }
        }
        Err("未获得出口信息，请稍后重试".into())
    }
}
fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && (host.parse::<IpAddr>().is_ok()
            || host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)))
}
fn trace_body(header: &[u8], body: &[u8]) -> Result<String, ()> {
    let h = std::str::from_utf8(header).map_err(|_| ())?;
    if h.split_ascii_whitespace().nth(1) != Some("200") {
        return Err(());
    }
    let mut decoded = Vec::new();
    if h.to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut left = body;
        loop {
            let i = left.windows(2).position(|a| a == b"\r\n").ok_or(())?;
            let size = usize::from_str_radix(
                std::str::from_utf8(&left[..i])
                    .map_err(|_| ())?
                    .split(';')
                    .next()
                    .ok_or(())?,
                16,
            )
            .map_err(|_| ())?;
            if size == 0 {
                break;
            }
            left = &left[i + 2..];
            if size > 32768 || left.len() < size + 2 {
                return Err(());
            }
            decoded.extend_from_slice(&left[..size]);
            left = &left[size + 2..];
        }
    } else {
        decoded.extend_from_slice(body)
    }
    let t = std::str::from_utf8(&decoded).map_err(|_| ())?;
    let ip = t
        .lines()
        .find_map(|x| x.strip_prefix("ip="))
        .ok_or(())?
        .parse::<IpAddr>()
        .map_err(|_| ())?;
    let loc = t
        .lines()
        .find_map(|x| x.strip_prefix("loc="))
        .filter(|x| x.len() == 2 && x.bytes().all(|b| b.is_ascii_uppercase()))
        .ok_or(())?;
    let country = match loc {
        "US" => "美国",
        "CA" => "加拿大",
        "GB" => "英国",
        "DE" => "德国",
        "JP" => "日本",
        "KR" => "韩国",
        "CN" => "中国大陆",
        "HK" => "中国香港",
        "TW" => "中国台湾",
        "MO" => "中国澳门",
        "SG" => "新加坡",
        "IN" => "印度",
        "AU" => "澳大利亚",
        "FR" => "法国",
        "NL" => "荷兰",
        "MY" => "马来西亚",
        "IT" => "意大利",
        "TH" => "泰国",
        "PH" => "菲律宾",
        "CH" => "瑞士",
        "VN" => "越南",
        "RU" => "俄罗斯",
        "BR" => "巴西",
        s => s,
    };
    Ok(format!("{ip}  ·  {country}"))
}

#[derive(Default)]
pub struct Stats {
    pub up: AtomicU64,
    pub down: AtomicU64,
    pub active: AtomicUsize,
    pub total: AtomicU64,
    pub openai: AtomicU64,
    pub skydive_openai: AtomicU64,
    pub skydive_pid: AtomicU32,
    pub errors: AtomicU64,
    slots: AtomicUsize,
    stop: AtomicBool,
    streams: Mutex<Vec<Weak<TcpStream>>>,
}
impl Stats {
    fn track(&self, s: &TcpStream) -> io::Result<Arc<TcpStream>> {
        let handle = Arc::new(s.try_clone()?);
        let mut connections = self.streams.lock().unwrap_or_else(|e| e.into_inner());
        if self.stop.load(Relaxed) {
            return Err(err("启动器已停止转发"));
        }
        connections.retain(|stream| stream.strong_count() > 0);
        connections.push(Arc::downgrade(&handle));
        Ok(handle)
    }
}
pub struct Bridge {
    pub addr: SocketAddr,
    pub stats: Arc<Stats>,
}
impl Bridge {
    pub fn open(proxy: Proxy) -> io::Result<Self> {
        Self::open_with(proxy, |_, _| None)
    }
    /// Use the same loopback endpoint for all clients of this launch.
    /// Attribution is advisory. A failed lookup never selects a different upstream.
    pub fn open_with(
        proxy: Proxy,
        classify: fn(SocketAddr, SocketAddr) -> Option<u32>,
    ) -> io::Result<Self> {
        proxy.validate().map_err(err)?;
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let addr = listener.local_addr()?;
        let stats = Arc::new(Stats::default());
        let st = stats.clone();
        let p = Arc::new(proxy);
        thread::Builder::new()
            .name("listener".into())
            .spawn(move || {
                while !st.stop.load(Relaxed) {
                    match listener.accept() {
                        Ok((c, peer)) => {
                            if st.stop.load(Relaxed) {
                                break;
                            }
                            if !peer.ip().is_loopback() || st.slots.load(Relaxed) >= 128 {
                                continue;
                            }
                            st.slots.fetch_add(1, Relaxed);
                            let meter = st.clone();
                            let upstream = p.clone();
                            if thread::Builder::new()
                                .stack_size(512 * 1024)
                                .spawn(move || {
                                    let _ = handle(c, &upstream, &meter, || classify(peer, addr));
                                    meter.slots.fetch_sub(1, Relaxed);
                                })
                                .is_err()
                            {
                                st.slots.fetch_sub(1, Relaxed);
                            }
                        }
                        Err(_) => thread::sleep(Duration::from_millis(150)),
                    }
                }
            })?;
        Ok(Self { addr, stats })
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.stats.stop.store(true, Relaxed);
        // Wake the blocked accept call without periodic polling.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(150));
        let mut connections = self.stats.streams.lock().unwrap_or_else(|e| e.into_inner());
        for stream in connections.drain(..).filter_map(|sock| sock.upgrade()) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

fn target(text: &str, default: Option<u16>) -> io::Result<(String, u16)> {
    let bad = || err("目标地址无效");
    let (host, port) = if let Some(rest) = text.strip_prefix('[') {
        let (h, end) = rest.split_once(']').ok_or_else(bad)?;
        if h.parse::<std::net::Ipv6Addr>().is_err() {
            return Err(bad());
        }
        (
            h,
            if end.is_empty() {
                default.ok_or_else(bad)?
            } else {
                end.strip_prefix(':')
                    .ok_or_else(bad)?
                    .parse()
                    .map_err(|_| bad())?
            },
        )
    } else if let Some((h, p)) = text.rsplit_once(':') {
        if h.contains(':') {
            return Err(bad());
        }
        (h, p.parse().map_err(|_| bad())?)
    } else {
        (text, default.ok_or_else(bad)?)
    };
    if !valid_host(host) || port == 0 {
        return Err(bad());
    }
    Ok((host.to_ascii_lowercase(), port))
}
fn handle(
    mut client: TcpStream,
    p: &Proxy,
    st: &Arc<Stats>,
    classify: impl FnOnce() -> Option<u32>,
) -> io::Result<()> {
    let client_guard = st.track(&client)?;
    client.set_nodelay(true)?;
    client.set_read_timeout(Some(Duration::from_secs(12)))?;
    client.set_write_timeout(Some(TIMEOUT))?;
    let mut buf = Vec::with_capacity(2048);
    let mut block = [0; 4096];
    let end = loop {
        let n = client.read(&mut block)?;
        if n == 0 {
            return Ok(());
        }
        let old = buf.len().saturating_sub(3);
        buf.extend_from_slice(&block[..n]);
        if let Some(i) = buf[old..].windows(4).position(|v| v == b"\r\n\r\n") {
            break old + i + 4;
        }
        if buf.len() > 32768 {
            return Err(err("请求头过长"));
        }
    };
    let mut headers = [httparse::EMPTY_HEADER; 128];
    let mut req = httparse::Request::new(&mut headers);
    if !req
        .parse(&buf[..end])
        .map_err(|_| err("HTTP 格式错误"))?
        .is_complete()
    {
        return Err(err("缺少头字段"));
    }
    let method = req.method.unwrap_or_default();
    let path = req.path.unwrap_or_default();
    let mut first = Vec::new();
    let connect = method == "CONNECT";
    let (host, port) = if connect {
        target(path, None)?
    } else if let Some(raw) = path.strip_prefix("http://") {
        let idx = raw.find(['/', '?']).unwrap_or(raw.len());
        let (raw_host, uri) = raw.split_at(idx);
        let dst = target(raw_host, Some(80))?;
        let slash = if uri.starts_with('/') { "" } else { "/" };
        write!(
            first,
            "{method} {slash}{uri} HTTP/1.1\r\nHost: {raw_host}\r\n"
        )?;
        for h in req.headers.iter() {
            if !matches!(
                h.name.to_ascii_lowercase().as_str(),
                "host" | "proxy-authorization" | "proxy-connection" | "connection"
            ) {
                write!(first, "{}: ", h.name)?;
                first.extend_from_slice(h.value);
                first.extend_from_slice(b"\r\n");
            }
        }
        first.extend_from_slice(b"Connection: close\r\n\r\n");
        dst
    } else {
        client.write_all(
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )?;
        return Ok(());
    };
    let openai = ["chatgpt.com", "openai.com"]
        .iter()
        .any(|s| host == *s || host.ends_with(&format!(".{s}")));
    let sky = if openai { classify() } else { None };
    let mut remote = match p.connect_retry(&host, port) {
        Ok(x) => x,
        Err(e) => {
            st.errors.fetch_add(1, Relaxed);
            let _ = client.write_all(
                b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            return Err(e);
        }
    };
    let _remote_guard = st.track(&remote)?;
    if connect {
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?
    }
    first.extend_from_slice(&buf[end..]);
    if !first.is_empty() {
        remote.write_all(&first)?;
        st.up.fetch_add(first.len() as u64, Relaxed);
    }
    for s in [&client, &remote] {
        s.set_read_timeout(None)?;
        s.set_write_timeout(Some(Duration::from_secs(90)))?;
    }
    let from_client = client.try_clone()?;
    let to_server = remote.try_clone()?;
    let m = st.clone();
    let tx = thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(move || transfer(from_client, to_server, &m.up))?;
    st.active.fetch_add(1, Relaxed);
    st.total.fetch_add(1, Relaxed);
    if openai {
        st.openai.fetch_add(1, Relaxed);
        if let Some(pid) = sky.filter(|pid| *pid != 0) {
            st.skydive_pid.store(pid, Relaxed);
            st.skydive_openai.fetch_add(1, Relaxed);
        }
    }
    transfer(remote, client, &st.down);
    // Once the upstream response channel closes, release any idle local reader.
    let _ = client_guard.shutdown(Shutdown::Read);
    let _ = tx.join();
    st.active.fetch_sub(1, Relaxed);
    Ok(())
}
fn transfer(mut src: TcpStream, mut dst: TcpStream, count: &AtomicU64) {
    let mut buf = vec![0u8; 32768];
    loop {
        match src.read(&mut buf) {
            Ok(0) => {
                let _ = dst.shutdown(Shutdown::Write);
                break;
            }
            Ok(n) if dst.write_all(&buf[..n]).is_ok() => {
                count.fetch_add(n as u64, Relaxed);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            _ => {
                let _ = src.shutdown(Shutdown::Both);
                let _ = dst.shutdown(Shutdown::Both);
                break;
            }
        }
    }
}

#[cfg(test)]
mod unit {
    use super::*;
    #[test]
    fn validate_targets() {
        assert_eq!(target("[::1]:123", None).unwrap(), ("::1".into(), 123));
        for raw in [
            "x:0",
            "a@b:123",
            "x:443/hi",
            "[::1]",
            "-x:99999",
            "user:pw@private.test:443",
        ] {
            assert!(target(raw, None).is_err(), "{raw}");
        }
    }
    #[test]
    fn region_from_tls_trace() {
        assert_eq!(
            trace_body(b"HTTP/1.1 200 OK", b"ip=203.0.113.24\nloc=JP\n").unwrap(),
            "203.0.113.24  ·  日本"
        );
        let data = "ip=2001:db8::11\nloc=SG\n";
        let chunks = format!("{:x}\r\n{}\r\n0\r\n\r\n", data.len(), data);
        assert_eq!(
            trace_body(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked",
                chunks.as_bytes()
            )
            .unwrap(),
            "2001:db8::11  ·  新加坡"
        );
        assert!(trace_body(b"HTTP/1.1 403 Forbidden", b"ip=1.2.3.4\nloc=HK").is_err());
    }
}
