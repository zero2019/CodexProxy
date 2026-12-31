//! Native Win32 controls over a double-buffered, DPI-scaled GDI surface.
use crate::{
    i18n::{choose, diagnostic, tr, Caption},
    platform::wide,
};
use std::{
    cell::{Cell, RefCell},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::*},
};
pub const WIDTH: i32 = 800;
pub const HEIGHT: i32 = 708;
pub const TRAY: i32 = 101;
pub const AUTO: i32 = 102;
pub const FOLDER: i32 = 103;
pub const FILE: i32 = 104;
pub const WORK: i32 = 105;
pub const CLEAR: i32 = 106;
pub const TEST: i32 = 107;
pub const EXITIP: i32 = 108;
pub const SAVE: i32 = 109;
pub const NORMAL: i32 = 110;
pub const START: i32 = 111;
pub const DETAIL: i32 = 112;
pub const LANG: i32 = 113;
pub const SKYDIVE: i32 = 114;
pub const ACTUAL: i32 = 201;
pub const EXE: i32 = 202;
pub const CWD: i32 = 203;
pub const HOST: i32 = 204;
pub const PORT: i32 = 205;
pub const USER: i32 = 206;
pub const PASS: i32 = 207;
const FIELDS: [(i32, i32, i32, i32, &str); 7] = [
    (ACTUAL, 145, 218, 612, "未找到正在运行的 Codex"),
    (EXE, 145, 262, 421, "选择安装目录或 .exe 文件"),
    (CWD, 145, 306, 421, "默认使用当前用户主目录"),
    (HOST, 42, 424, 196, "主机名或 IP"),
    (PORT, 250, 424, 85, "端口"),
    (USER, 347, 424, 187, "可留空"),
    (PASS, 546, 424, 212, "仅本次有效"),
];
const BUTTONS: [(i32, i32, i32, i32, i32, &str); 14] = [
    (LANG, 402, 17, 104, 32, "English"),
    (TRAY, 667, 17, 110, 32, "收至托盘"),
    (DETAIL, 551, 174, 96, 30, "完整路径"),
    (AUTO, 655, 174, 102, 30, "自动识别"),
    (FOLDER, 576, 262, 86, 34, "选目录"),
    (FILE, 671, 262, 86, 34, "选文件"),
    (WORK, 576, 306, 86, 34, "选择"),
    (CLEAR, 671, 306, 86, 34, "清空"),
    (TEST, 42, 476, 100, 32, "测试代理"),
    (EXITIP, 151, 476, 100, 32, "查询出口"),
    (SKYDIVE, 582, 546, 175, 36, "Skydive 代理"),
    (SAVE, 24, 646, 113, 41, "保存设置"),
    (NORMAL, 477, 646, 133, 41, "普通启动"),
    (START, 622, 646, 155, 41, "代理启动"),
];
pub const LOCKED: [i32; 14] = [
    AUTO, FOLDER, FILE, WORK, CLEAR, SAVE, NORMAL, EXE, CWD, HOST, PORT, USER, PASS, START,
];
pub const INK: u32 = 0x172e40;
pub const DIM: u32 = 0x576e7b;
pub const GOOD: u32 = 0x036d5b;
pub const BAD: u32 = 0xaa3927;
pub const WHITE: u32 = 0xffffff;
const BG: u32 = 0xf2f6f8;
const LINE: u32 = 0xd6e1e6;
pub fn rgb(c: u32) -> u32 {
    ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255)
}
#[derive(Default, Clone)]
pub struct View {
    pub computer: String,
    pub location: String,
    pub mode: String,
    pub badge: String,
    pub color: u32,
    pub metrics: [String; 5],
    pub exit: String,
    pub message: Caption,
    pub retry: bool,
    pub details: Caption,
    pub sky_state: String,
    pub sky_color: u32,
    pub sky_detail: Caption,
}
thread_local! {
    pub static VIEW:RefCell<View>=RefCell::new(View::default());
    static SCALE:Cell<f64>=const {Cell::new(1.0)};
}
pub fn scale(f: f64) {
    SCALE.set(f)
}
pub fn px(n: i32) -> i32 {
    (n as f64 * SCALE.get()).round() as i32
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: px(x),
        top: px(y),
        right: px(x + w),
        bottom: px(y + h),
    }
}
pub unsafe fn icon(size: i32) -> HICON {
    LoadImageW(
        GetModuleHandleW(std::ptr::null()),
        101usize as _,
        IMAGE_ICON,
        px(size),
        px(size),
        LR_SHARED,
    )
}
pub unsafe fn font(sz: i32, bold: bool, numeric: bool) -> HFONT {
    let face = wide(if numeric {
        "Segoe UI"
    } else {
        "Microsoft YaHei UI"
    });
    CreateFontW(
        -px(sz),
        0,
        0,
        0,
        if bold { 650 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        face.as_ptr(),
    )
}
#[allow(clippy::too_many_arguments)]
unsafe fn label(
    dc: HDC,
    s: &str,
    mut r: RECT,
    sz: i32,
    bold: bool,
    color: u32,
    flags: u32,
    number: bool,
) {
    if s.is_empty() {
        return;
    }
    let f = font(sz, bold, number);
    let old = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as _);
    SetTextColor(dc, rgb(color));
    DrawTextW(
        dc,
        wide(tr(s)).as_ptr(),
        -1,
        &mut r,
        flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
unsafe fn box_fill(dc: HDC, r: RECT, c: u32) {
    let brush = CreateSolidBrush(rgb(c));
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}
unsafe fn round(dc: HDC, r: RECT, corner: i32, fill: u32, stroke: u32) {
    let brush = CreateSolidBrush(rgb(fill));
    let pen = CreatePen(PS_SOLID, px(1).max(1), rgb(stroke));
    let b = SelectObject(dc, brush);
    let p = SelectObject(dc, pen);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, px(corner), px(corner));
    SelectObject(dc, p);
    SelectObject(dc, b);
    DeleteObject(pen);
    DeleteObject(brush);
}
unsafe fn scene(dc: HDC, v: &View) {
    box_fill(dc, rect(0, 0, WIDTH, HEIGHT), BG);
    DrawIconEx(
        dc,
        px(24),
        px(14),
        icon(38),
        px(38),
        px(38),
        0,
        null_mut(),
        DI_NORMAL,
    );
    label(
        dc,
        "Codex Proxy",
        rect(74, 10, 167, 42),
        24,
        true,
        INK,
        DT_LEFT,
        true,
    );
    round(dc, rect(230, 21, 72, 23), 12, 0xdfe9ed, 0xdfe9ed);
    label(
        dc,
        "SOCKS5",
        rect(230, 20, 72, 24),
        12,
        true,
        DIM,
        DT_CENTER,
        true,
    );
    label(
        dc,
        concat!("v", env!("CARGO_PKG_VERSION")),
        rect(315, 19, 78, 26),
        13,
        false,
        DIM,
        DT_LEFT,
        true,
    );
    let badge_bg = match v.color {
        GOOD => 0xd6f2e8,
        BAD => 0xfce6df,
        _ => 0xe0e9ef,
    };
    round(dc, rect(519, 17, 135, 32), 32, badge_bg, badge_bg);
    round(dc, rect(534, 29, 8, 8), 8, v.color, v.color);
    label(
        dc,
        &v.badge,
        rect(546, 16, 98, 33),
        13,
        true,
        v.color,
        DT_CENTER,
        false,
    );
    round(dc, rect(23, 67, 754, 86), 24, 0x132d40, 0x132d40);
    for (i, cap) in ["连接耗时", "活动连接", "上传速度", "下载速度", "累计流量"]
        .iter()
        .enumerate()
    {
        let x = 43 + i as i32 * 148;
        if i > 0 {
            box_fill(dc, rect(x - 18, 85, 1, 50), 0x304c5e)
        }
        label(
            dc,
            cap,
            rect(x, 80, 131, 22),
            13,
            false,
            0xc3d6df,
            DT_LEFT,
            false,
        );
        label(
            dc,
            &v.metrics[i],
            rect(x, 103, 132, 35),
            if v.metrics[i].len() > 10 { 17 } else { 21 },
            true,
            if i == 0 { 0x70efc7 } else { WHITE },
            DT_LEFT,
            true,
        );
    }
    round(dc, rect(23, 162, 754, 194), 20, WHITE, LINE);
    label(
        dc,
        "程序位置",
        rect(42, 172, 90, 34),
        17,
        true,
        INK,
        DT_LEFT,
        false,
    );
    label(
        dc,
        &format!("{}   /   {}", tr("本机"), v.computer),
        rect(139, 172, 400, 34),
        13,
        false,
        DIM,
        DT_LEFT,
        false,
    );
    for (tag, y) in [
        (&v.location[..], 218),
        (&v.mode[..], 262),
        ("工作目录", 306),
    ] {
        label(
            dc,
            tag,
            rect(42, y, 102, 34),
            14,
            false,
            DIM,
            DT_LEFT,
            false,
        )
    }
    round(dc, rect(23, 367, 754, 157), 20, WHITE, LINE);
    label(
        dc,
        "代理设置",
        rect(42, 373, 113, 30),
        17,
        true,
        INK,
        DT_LEFT,
        false,
    );
    label(
        dc,
        "账号和密码按需填写，不保存到磁盘",
        rect(394, 373, 362, 30),
        13,
        false,
        DIM,
        DT_RIGHT,
        false,
    );
    for (x, w, s) in [
        (42, 196, "SOCKS5 服务器"),
        (250, 85, "端口"),
        (347, 187, "账号"),
        (546, 212, "密码"),
    ] {
        label(dc, s, rect(x, 400, w, 23), 13, false, DIM, DT_LEFT, false);
    }
    label(
        dc,
        &diagnostic(&v.exit),
        rect(265, 475, 492, 34),
        13,
        false,
        DIM,
        DT_LEFT,
        false,
    );
    round(dc, rect(23, 534, 754, 60), 20, WHITE, LINE);
    label(
        dc,
        "Skydive",
        rect(42, 538, 76, 26),
        17,
        true,
        INK,
        DT_LEFT,
        true,
    );
    round(dc, rect(126, 547, 8, 8), 8, v.sky_color, v.sky_color);
    label(
        dc,
        &v.sky_state,
        rect(143, 538, 415, 26),
        13,
        true,
        v.sky_color,
        DT_LEFT,
        false,
    );
    label(
        dc,
        &v.sky_detail.read(),
        rect(42, 564, 528, 22),
        13,
        false,
        DIM,
        DT_LEFT,
        false,
    );
    for (id, x, y, w, _) in FIELDS {
        let focused = GetDlgCtrlID(GetFocus()) == id;
        let border = if focused {
            0x00836b
        } else if id == ACTUAL {
            WHITE
        } else {
            LINE
        };
        round(dc, rect(x, y, w, 34), 10, WHITE, border)
    }
    label(
        dc,
        &format!(
            "{}{}",
            v.message.read(),
            if v.retry {
                choose("，每 10 秒重新检测。", " · Retrying every 10 s.")
            } else {
                ""
            }
        ),
        rect(26, 599, 750, 22),
        14,
        true,
        v.color,
        DT_LEFT,
        false,
    );
    label(
        dc,
        &v.details.read(),
        rect(26, 620, 748, 20),
        12,
        false,
        DIM,
        DT_LEFT,
        false,
    );
    label(
        dc,
        "设置仅保存在本机",
        rect(151, 647, 260, 38),
        13,
        false,
        DIM,
        DT_LEFT,
        false,
    );
}
pub unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let src = BeginPaint(h, &mut ps);
    let dc = CreateCompatibleDC(src);
    let bmp = CreateCompatibleBitmap(src, px(WIDTH), px(HEIGHT));
    let old = SelectObject(dc, bmp);
    VIEW.with_borrow(|view| scene(dc, view));
    BitBlt(src, 0, 0, px(WIDTH), px(HEIGHT), dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
pub unsafe fn text(h: HWND) -> String {
    let mut buf = vec![0; GetWindowTextLengthW(h).clamp(0, 32768) as usize + 1];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}
pub unsafe fn get(h: HWND, id: i32) -> String {
    text(GetDlgItem(h, id))
}
pub unsafe fn set(h: HWND, id: i32, txt: &str) {
    let ctl = GetDlgItem(h, id);
    let txt = if matches!(id, START | ACTUAL | SKYDIVE) {
        tr(txt)
    } else {
        txt
    };
    if text(ctl) != txt {
        SetWindowTextW(ctl, wide(txt).as_ptr());
        if matches!(id, EXE | CWD) && !txt.is_empty() {
            let end = GetWindowTextLengthW(ctl);
            SendMessageW(ctl, EM_SETSEL, end as usize, end as isize);
            SendMessageW(ctl, EM_SCROLLCARET, 0, 0);
        }
    }
}
pub unsafe fn button(info: &DRAWITEMSTRUCT) {
    let id = info.CtlID as i32;
    let dc = info.hDC;
    let r = info.rcItem;
    let pressed = info.itemState & ODS_SELECTED != 0;
    let disabled = info.itemState & ODS_DISABLED != 0;
    let main = id == START;
    let back = if matches!(id, TRAY | LANG | SAVE | NORMAL | START) {
        BG
    } else {
        WHITE
    };
    box_fill(dc, r, back);
    let (fill, fg, line) = if disabled {
        (0xeff2f4, 0x8a99a2, 0xe0e7eb)
    } else if main {
        (if pressed { 0x045a49 } else { 0x007963 }, WHITE, GOOD)
    } else if pressed {
        (0xd7efe8, GOOD, GOOD)
    } else if id == SKYDIVE {
        (0xe8f1fc, 0x194f87, 0xb8cfe9)
    } else if id == NORMAL {
        (0xe3efed, GOOD, 0xb7d5ce)
    } else {
        (WHITE, INK, LINE)
    };
    round(dc, r, 12, fill, line);
    label(
        dc,
        &text(info.hwndItem),
        r,
        if main { 16 } else { 14 },
        matches!(id, NORMAL | START | SKYDIVE),
        fg,
        DT_CENTER,
        false,
    );
    if info.itemState & ODS_FOCUS != 0 {
        let mut inner = r;
        InflateRect(&mut inner, -px(4), -px(4));
        DrawFocusRect(dc, &inner);
    }
}
/// Change native captions and placeholders in place. Do not recreate the
/// controls or replace paths, account names or in-progress password edits.
pub unsafe fn refresh_language(h: HWND) {
    for (id, _, _, _, _, key) in BUTTONS {
        let caption = if id == LANG {
            choose("English", "简体中文")
        } else {
            tr(key)
        };
        set(h, id, caption);
        InvalidateRect(GetDlgItem(h, id), std::ptr::null(), 1);
    }
    for (id, _, _, _, cue) in FIELDS {
        let ctl = GetDlgItem(h, id);
        SendMessageW(ctl, EM_SETCUEBANNER, 1, wide(tr(cue)).as_ptr() as isize);
        InvalidateRect(ctl, std::ptr::null(), 1);
    }
    InvalidateRect(h, std::ptr::null(), 0);
}
pub unsafe fn controls(h: HWND) -> HFONT {
    let editfont = font(14, false, false);
    let new = |cls: &str, title: &str, id: i32, x: i32, y: i32, w: i32, height: i32, style: u32| {
        CreateWindowExW(
            0,
            wide(cls).as_ptr(),
            wide(title).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
            px(x),
            px(y),
            px(w),
            px(height),
            h,
            id as _,
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        )
    };
    for (id, x, y, w, cue) in FIELDS {
        let extra = if id == ACTUAL {
            ES_READONLY
        } else if id == PASS {
            ES_PASSWORD
        } else if id == PORT {
            ES_NUMBER
        } else {
            0
        };
        let ctl = new(
            "EDIT",
            "",
            id,
            x + 8,
            y + 7,
            w - 16,
            22,
            (ES_AUTOHSCROLL | extra) as u32,
        );
        SendMessageW(ctl, WM_SETFONT, editfont as usize, 1);
        SendMessageW(
            ctl,
            EM_SETLIMITTEXT,
            if id == PORT {
                5
            } else if id >= HOST {
                255
            } else {
                32760
            },
            0,
        );
        SendMessageW(ctl, EM_SETCUEBANNER, 1, wide(cue).as_ptr() as isize);
    }
    for (id, x, y, w, height, txt) in BUTTONS {
        new("BUTTON", txt, id, x, y, w, height, BS_OWNERDRAW as u32);
    }
    editfont
}
