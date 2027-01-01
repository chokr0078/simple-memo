//! 창을 그리고 묻는 데 함께 쓰는 것.

use std::ptr::{null, null_mut};
use windows_sys::core::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use crate::lang::t;
use zeroize::{Zeroize, Zeroizing};

pub const BACK: u32 = 0x262626;
pub const FIELD: u32 = 0x343434;
pub const TEXT: u32 = 0xE8E8E8;
pub const DIM: u32 = 0xA0A0A0;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
/// 0xRRGGBB → 윈도의 색
pub const fn rgb(c: u32) -> u32 { (c & 255) << 16 | c & 0xFF00 | c >> 16 }
pub unsafe fn fill(dc: HDC, r: &RECT, c: u32) { SetDCBrushColor(dc, c); FillRect(dc, r, GetStockObject(DC_BRUSH)); }
pub unsafe fn font(px: i32, name: &str, bold: bool) -> HFONT { CreateFontW(-px, 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide(name).as_ptr()) }
pub unsafe fn text(dc: HDC, s: &str, mut r: RECT, c: u32, how: u32) { SetTextColor(dc, c); SetBkMode(dc, TRANSPARENT as i32); let t = Zeroizing::new(wide(s)); DrawTextW(dc, t.as_ptr(), t.len() as i32 - 1, &mut r, how | DT_NOPREFIX); }
/// 창의 글. 비밀 글일 수 있어 거쳐 간 버퍼를 지운다.
pub unsafe fn window_text(h: HWND) -> Zeroizing<String> {
    let n = GetWindowTextLengthW(h).max(0) as usize;
    let mut b = Zeroizing::new(vec![0u16; n + 2]);
    let got = GetWindowTextW(h, b.as_mut_ptr(), n as i32 + 1).max(0) as usize;
    let mut raw = String::from_utf16_lossy(&b[..got]);
    let t = Zeroizing::new(raw.replace("\r\n", "\n").replace('\r', "\n"));
    raw.zeroize();
    t
}

/// 단추에 마우스를 올리면 나오는 이름. `tip` 이 비어 있으면 만든다. 단추의 곳과 말이 바뀔 때마다 부른다.
pub unsafe fn tips(w: HWND, tip: &mut HWND, all: &[(usize, String, RECT)]) {
    if tip.is_null() {
        *tip = CreateWindowExW(WS_EX_TOPMOST, w!("tooltips_class32"), null(), WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP, 0, 0, 0, 0, w, null_mut(), GetModuleHandleW(null()), null());
        SetWindowTheme(*tip, w!("DarkMode_Explorer"), null());
        SendMessageW(*tip, TTM_SETMAXTIPWIDTH, 0, 400);
    }
    let mut t: TTTOOLINFOW = std::mem::zeroed();
    (t.cbSize, t.hwnd, t.uFlags) = (size_of::<TTTOOLINFOW>() as u32, w, TTF_SUBCLASS);
    for id in 1..30 { t.uId = id; SendMessageW(*tip, TTM_DELTOOLW, 0, &t as *const _ as LPARAM); }
    for (id, s, r) in all { let mut s = wide(s); (t.uId, t.rect, t.lpszText) = (*id, *r, s.as_mut_ptr()); SendMessageW(*tip, TTM_ADDTOOLW, 0, &t as *const _ as LPARAM); }
}

/// 묻거나 알리는 동안 우리 창을 모두 막는다. 다른 메모를 지우거나 끝내지 못하게.
pub unsafe fn modal<T>(f: impl FnOnce() -> T) -> T {
    let on: Vec<HWND> = crate::windows().into_iter().filter(|w| IsWindowEnabled(*w) != 0).collect();
    MODAL += 1;
    for w in &on { EnableWindow(*w, 0); }
    let r = f();
    for w in &on { if IsWindow(*w) != 0 { EnableWindow(*w, 1); } }
    MODAL -= 1;
    r
}
pub static mut MODAL: i32 = 0;

pub fn say(owner: HWND, s: &str, how: u32) -> i32 {
    unsafe {
        let r = modal(|| MessageBoxW(owner, wide(s).as_ptr(), tw!("심플메모", "Simple Memo"), how | MB_SETFOREGROUND | MB_TOPMOST));
        if !owner.is_null() && IsWindow(owner) != 0 { SetForegroundWindow(owner); }
        r
    }
}

static mut DONE: i32 = 0;
unsafe extern "system" fn ask_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT => {
            let (dc, c) = (wp as HDC, if m == WM_CTLCOLOREDIT { FIELD } else { BACK });
            SetTextColor(dc, TEXT); SetBkColor(dc, c); SetDCBrushColor(dc, c);
            GetStockObject(DC_BRUSH) as LRESULT
        }
        WM_ERASEBKGND => { let mut r = std::mem::zeroed(); GetClientRect(h, &mut r); fill(wp as HDC, &r, BACK); 1 }
        // 「글자 보기」: 적은 비밀번호를 보이거나 가린다.
        WM_COMMAND if wp == 3 => {
            let e = GetDlgItem(h, 10);
            let hide = SendMessageW(e, 0xD2, 0, 0) == 0; // EM_GETPASSWORDCHAR
            for i in 10..14 { let e = GetDlgItem(h, i); if !e.is_null() { SendMessageW(e, 0xCC, if hide { 0x25CF } else { 0 }, 0); InvalidateRect(e, null(), 1); } }
            SetWindowTextW(GetDlgItem(h, 3), if hide { tw!("글자 보기", "Show") } else { tw!("글자 가리기", "Hide") });
            0
        }
        WM_COMMAND => { if wp == 1 || wp == 2 || (100..120).contains(&wp) { DONE = wp as i32 } 0 }
        WM_CLOSE => { DONE = 2; 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
/// 비밀번호를 묻는 창. `fields` 는 칸의 이름들. 그만두면 없다.
pub fn ask(owner: HWND, title: &str, say: &str, fields: &[&str]) -> Option<Vec<Zeroizing<String>>> { let (r, v) = form(owner, title, say, fields, &[]); (r == 1).then_some(v) }
/// 여럿 가운데 하나를 단추로 고르는 창
pub fn choose(owner: HWND, title: &str, say: &str, what: &[String]) -> Option<usize> { usize::try_from(form(owner, title, say, &[], what).0 - 100).ok() }
fn form(owner: HWND, title: &str, say: &str, fields: &[&str], what: &[String]) -> (i32, Vec<Zeroizing<String>>) {
    unsafe {
        let inst = GetModuleHandleW(null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = Some(ask_proc); c.hInstance = inst; c.hCursor = LoadCursorW(null_mut(), IDC_ARROW); c.hIcon = LoadIconW(inst, 1 as _); c.lpszClassName = w!("SimpleMemoAsk");
        RegisterClassW(&c);
        let dpi = if owner.is_null() { GetDpiForSystem() } else { GetDpiForWindow(owner) }.max(96) as i32;
        let s = |v: i32| v * dpi / 96;
        let f = font(s(13), t("맑은 고딕", "Segoe UI"), false);
        // 글의 높이를 재서 창을 맞춘다.
        let dc = GetDC(null_mut());
        let old = SelectObject(dc, f);
        let mut t = RECT { left: 0, top: 0, right: s(360), bottom: 0 };
        DrawTextW(dc, wide(say).as_ptr(), -1, &mut t, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
        SelectObject(dc, old); ReleaseDC(null_mut(), dc);
        let top = s(18) + t.bottom + s(12);
        let high = top + fields.len() as i32 * s(54) + what.len() as i32 * s(42) + s(52);
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let mut r = RECT { left: 0, top: 0, right: s(400), bottom: high };
        AdjustWindowRectExForDpi(&mut r, style, 0, WS_EX_TOPMOST, dpi as u32);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut m: MONITORINFO = std::mem::zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(owner, if owner.is_null() { MONITOR_DEFAULTTOPRIMARY } else { MONITOR_DEFAULTTONEAREST }), &mut m);
        let (a, mut o) = (m.rcWork, m.rcWork);
        if !owner.is_null() { GetWindowRect(owner, &mut o); }
        let (x, y) = (((o.left + o.right - w) / 2).clamp(a.left, (a.right - w).max(a.left)), ((o.top + o.bottom - h) / 2).clamp(a.top, (a.bottom - h).max(a.top)));
        let win = CreateWindowExW(WS_EX_TOPMOST, w!("SimpleMemoAsk"), wide(title).as_ptr(), style, x, y, w, h, owner, null_mut(), inst, null());
        DwmSetWindowAttribute(win, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &1i32 as *const _ as _, 4);
        let child = |class: &str, text: &str, style: u32, id: i32, r: [i32; 4]| {
            let c = CreateWindowExW(0, wide(class).as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, r[0], r[1], r[2], r[3], win, id as isize as HMENU, inst, null());
            SendMessageW(c, WM_SETFONT, f as usize, 1);
            SetWindowTheme(c, w!("DarkMode_Explorer"), null());
            c
        };
        child("STATIC", say, 0x80 | 0x2000, -1, [s(20), s(18), s(360), t.bottom + s(4)]);
        let mut v = vec![];
        for (i, n) in fields.iter().enumerate() {
            let y = top + i as i32 * s(54);
            child("STATIC", n, 0x80, -1, [s(20), y, s(360), s(20)]);
            let e = child("EDIT", "", WS_TABSTOP | WS_BORDER | (ES_PASSWORD | ES_AUTOHSCROLL) as u32, 10 + i as i32, [s(20), y + s(21), s(360), s(25)]);
            SendMessageW(e, 0xC5, 200, 0); // EM_LIMITTEXT
            v.push(e);
        }
        for (i, n) in what.iter().enumerate() {
            let b = child("BUTTON", n, WS_TABSTOP | if i == 0 { BS_DEFPUSHBUTTON as u32 } else { 0 }, 100 + i as i32, [s(20), top + i as i32 * s(42), s(360), s(34)]);
            if i == 0 { v.push(b) }
        }
        if what.is_empty() { child("BUTTON", crate::lang::t("확인", "OK"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 1, [s(194), high - s(42), s(88), s(28)]); }
        if !fields.is_empty() { child("BUTTON", crate::lang::t("글자 보기", "Show"), WS_TABSTOP, 3, [s(20), high - s(42), s(96), s(28)]); }
        child("BUTTON", crate::lang::t("취소", "Cancel"), WS_TABSTOP, 2, [s(292), high - s(42), s(88), s(28)]);
        modal(|| {
            DONE = 0;
            ShowWindow(win, SW_SHOW);
            SetForegroundWindow(win);
            SetFocus(v[0]);
            let mut m: MSG = std::mem::zeroed();
            while DONE == 0 {
                if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 { PostQuitMessage(m.wParam as i32); DONE = 2; break }
                if IsDialogMessageW(win, &m) == 0 { TranslateMessage(&m); DispatchMessageW(&m); }
            }
        });
        let out = (DONE, if fields.is_empty() { vec![] } else { v.iter().map(|e| window_text(*e)).collect() });
        for e in &v { SetWindowTextW(*e, w!("")); }
        if !owner.is_null() && IsWindow(owner) != 0 { SetForegroundWindow(owner); }
        DestroyWindow(win);
        DeleteObject(f);
        out
    }
}
