//! 메모 창 하나

use crate::ui::*;
use crate::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

/// 띠의 색과 종이의 색
pub const COLORS: [(&str, u32, u32); 6] = [
    ("노랑", rgb(0x5C4F1E), rgb(0x2E2A1A)), ("초록", rgb(0x2F5233), rgb(0x1E2A20)), ("파랑", rgb(0x2A4A66), rgb(0x1C2731)),
    ("분홍", rgb(0x63384C), rgb(0x2E2128)), ("보라", rgb(0x4A3C66), rgb(0x262130)), ("회색", rgb(0x484848), rgb(0x262626)),
];
const COLORS_EN: [&str; 6] = ["Yellow", "Green", "Blue", "Pink", "Purple", "Gray"];
const STRIP: i32 = 32;
const EDGE: i32 = 6;
// 리치에디트의 신호
const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
const EM_SETCHARFORMAT: u32 = WM_USER + 68;
const EM_SETEVENTMASK: u32 = WM_USER + 69;
const EM_SETTEXTMODE: u32 = WM_USER + 89;
const EM_EXLIMITTEXT: u32 = WM_USER + 53;
const EM_SETLANGOPTIONS: u32 = WM_USER + 120;
const EM_GETSELTEXT: u32 = WM_USER + 62;
const EM_EXGETSEL: u32 = WM_USER + 52;
#[repr(C)]
struct CharFormat { size: u32, mask: u32, effects: u32, height: i32, offset: i32, color: u32, charset: u8, pitch: u8, face: [u16; 32] }

pub struct Note {
    pub id: u64, pub w: HWND, edit: HWND, font: HFONT, icons: HFONT, hot: usize, tip: HWND,
    /// 글이 창에 나와 있는가(잠긴 비밀 메모면 아니다)
    shown: bool,
    /// 메모에 옮기지 않은 글이 창에 있는가
    typed: bool,
}

fn of(h: HWND) -> Option<&'static mut Note> { a().notes.iter_mut().find(|n| n.w == h) }
fn by(id: u64) -> Option<&'static mut Note> { a().notes.iter_mut().find(|n| n.id == id) }
fn color(id: u64) -> (u32, u32) { let c = a().v.find(id).map_or(0, |i| a().v.memos[i].color as usize) % COLORS.len(); (COLORS[c].1, COLORS[c].2) }
fn secret(id: u64) -> bool { a().v.find(id).is_some_and(|i| a().v.memos[i].is_secret()) }
/// 첫 글줄
pub fn title(t: &str) -> String { let s: String = t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(lang::t("새 메모", "New note")).chars().take(60).collect(); s }

/// 새 메모를 둘 곳과 색. 지금 메모의 옆으로 비켜 놓는다.
pub fn place(from: HWND) -> ([i32; 4], u8) {
    unsafe {
        let dpi = GetDpiForWindow(if from.is_null() { GetDesktopWindow() } else { from }).max(96) as i32;
        let s = |v: i32| v * dpi / 96;
        let (mut r, mut m) = (std::mem::zeroed::<RECT>(), std::mem::zeroed::<MONITORINFO>());
        m.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(from, MONITOR_DEFAULTTOPRIMARY), &mut m);
        let k = m.rcWork;
        // 크기를 조정한 적이 있으면 새 메모도 그 크기로 낸다.
        let [w, h] = match a().v.note { [0, _] => [s(320), s(300)], [w, h] => [w.clamp(s(200), k.right - k.left), h.clamp(s(110), k.bottom - k.top)] };
        let last = of(from).and_then(|n| a().v.find(n.id)).map_or(0, |i| a().v.memos[i].color);
        if of(from).is_none() { return ([(k.left + k.right - w) / 2, (k.top + k.bottom - h) / 3, w, h], 0) }
        GetWindowRect(from, &mut r);
        let (mut x, mut y) = (r.left + s(32), r.top + s(32));
        if x + w > k.right { x = k.left + s(20) }
        if y + h > k.bottom { y = k.top + s(20) }
        ([x, y, w, h], last)
    }
}
pub fn class() {
    unsafe {
        let h = GetModuleHandleW(null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.style = CS_DBLCLKS; c.lpfnWndProc = Some(proc); c.hInstance = h; c.hCursor = LoadCursorW(null_mut(), IDC_ARROW); c.hIcon = LoadIconW(h, 1 as _); c.lpszClassName = w!("SimpleMemoNote");
        RegisterClassW(&c);
    }
}
/// 메모 창을 연다. 이미 있으면 앞으로 가져온다.
pub fn open(id: u64, front: bool) {
    unsafe {
        if let Some(n) = by(id) { ShowWindow(n.w, SW_RESTORE); SetForegroundWindow(n.w); return }
        let Some(i) = a().v.find(id) else { return };
        let m = &mut a().v.memos[i];
        if m.gone != 0 { return }
        if !m.open { m.open = true; a().soon() }
        // 떼어 낸 모니터에 있던 메모는 주 모니터로 가져온다.
        let mut r = RECT { left: m.at[0], top: m.at[1], right: m.at[0] + m.at[2].clamp(200, 4000), bottom: m.at[1] + m.at[3].clamp(120, 4000) };
        let strip = RECT { bottom: r.top + STRIP, ..r };
        if MonitorFromRect(&strip, MONITOR_DEFAULTTONULL).is_null() { let (p, _) = place(null_mut()); OffsetRect(&mut r, p[0] - m.at[0], p[1] - m.at[1]); }
        let inst = GetModuleHandleW(null());
        let w = CreateWindowExW(if m.top { WS_EX_TOPMOST } else { 0 } | WS_EX_APPWINDOW, w!("SimpleMemoNote"), w!(""), WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN, r.left, r.top, r.right - r.left, r.bottom - r.top, null_mut(), null_mut(), inst, null());
        let edit = CreateWindowExW(0, w!("RICHEDIT50W"), null(), WS_CHILD | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32, 0, 0, 10, 10, w, 1 as _, inst, null());
        SendMessageW(edit, EM_SETTEXTMODE, 1 | 8, 0); // 글자만, 여러 번 되돌리기
        SendMessageW(edit, EM_EXLIMITTEXT, 0, 50_000_000);
        // 한글과 영문의 글꼴을 멋대로 바꾸지 않게 한다.
        SendMessageW(edit, EM_SETLANGOPTIONS, 0, 0);
        SetWindowTheme(edit, w!("DarkMode_Explorer"), null());
        SetWindowSubclass(edit, Some(edit_proc), 1, 0);
        a().notes.push(Note { id, w, edit, font: null_mut(), icons: null_mut(), hot: 0, tip: null_mut(), shown: false, typed: false });
        let n = by(id).unwrap();
        n.refont();
        n.show_text();
        retitle(id);
        n.lay();
        ShowWindow(w, if front { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if front { SetForegroundWindow(w); }
    }
}
/// 창만 없앤다.
pub fn shut(id: u64) {
    if let Some(k) = a().notes.iter().position(|n| n.id == id) {
        let n = a().notes.remove(k);
        unsafe { DestroyWindow(n.w); DeleteObject(n.font); DeleteObject(n.icons); }
    }
}
/// 창에 친 글을 메모에 옮긴다.
pub fn commit(k: usize) {
    let n = &mut a().notes[k];
    if !n.shown || !n.typed { return }
    let Some(i) = a().v.find(n.id) else { return };
    let t = unsafe { window_text(n.edit) };
    if a().v.write(i, &t, now()) { n.typed = false }
    retitle(n.id);
}
/// 작업 표시줄에 나오는 이름. 비밀 메모의 글은 드러내지 않는다.
pub fn retitle(id: u64) {
    let Some(n) = by(id) else { return };
    let t = if secret(id) { lang::t("비밀 메모", "Secret note").into() } else { a().v.find(id).and_then(|i| a().v.read(i)).map_or(String::new(), |t| title(&t)) };
    unsafe { SetWindowTextW(n.w, wide(&t).as_ptr()); }
}
pub fn raise(id: u64) {
    let (Some(n), Some(i)) = (by(id), a().v.find(id)) else { return };
    unsafe { SetWindowPos(n.w, if a().v.memos[i].top { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); InvalidateRect(n.w, null(), 0); }
}

impl Note {
    fn s(&self, v: i32) -> i32 { unsafe { v * GetDpiForWindow(self.w).max(96) as i32 / 96 } }
    pub fn refont(&mut self) {
        unsafe {
            DeleteObject(self.font); DeleteObject(self.icons);
            self.font = font(self.s(13), lang::t("맑은 고딕", "Segoe UI"), false);
            self.icons = font(self.s(13), "Segoe MDL2 Assets", false);
            let mut f: CharFormat = std::mem::zeroed();
            (f.size, f.mask, f.height, f.color) = (size_of::<CharFormat>() as u32, 0x8000_0000 | 0x4000_0000 | 0x2000_0000 | 0x0800_0000, a().v.size as i32 * 20, TEXT);
            let n = wide(lang::t("맑은 고딕", "Segoe UI")); f.face[..n.len()].copy_from_slice(&n);
            f.charset = if lang::english() { DEFAULT_CHARSET } else { HANGUL_CHARSET };
            SendMessageW(self.edit, EM_SETCHARFORMAT, 0, &f as *const _ as LPARAM);
            SendMessageW(self.edit, EM_SETCHARFORMAT, 4, &f as *const _ as LPARAM);
        }
    }
    /// 글을 창에 내놓는다. 잠겨 있으면 그대로 둔다.
    pub fn show_text(&mut self) {
        if self.shown { return }
        let Some(t) = a().v.find(self.id).and_then(|i| a().v.read(i)) else { self.lay(); return };
        unsafe {
            SendMessageW(self.edit, EM_SETEVENTMASK, 0, 0);
            let t = zeroize::Zeroizing::new(wide(&t.replace('\n', "\r\n")));
            SetWindowTextW(self.edit, t.as_ptr());
            SendMessageW(self.edit, EM_EMPTYUNDOBUFFER, 0, 0);
            SendMessageW(self.edit, EM_SETEVENTMASK, 0, 1); // ENM_CHANGE
        }
        (self.shown, self.typed) = (true, false);
        self.lay();
        unsafe { if GetForegroundWindow() == self.w || GetActiveWindow() == self.w { SetFocus(self.edit); } }
    }
    /// 비밀 메모의 글을 창에서 없앤다.
    pub fn hide_secret(&mut self) {
        if !self.shown || !secret(self.id) { return }
        unsafe {
            SendMessageW(self.edit, EM_SETEVENTMASK, 0, 0);
            SetWindowTextW(self.edit, w!(""));
            SendMessageW(self.edit, EM_EMPTYUNDOBUFFER, 0, 0);
            self.shown = false;
            ShowWindow(self.edit, SW_HIDE);
            if GetActiveWindow() == self.w { SetFocus(self.w); }
        }
        self.lay();
    }
    pub fn lay(&mut self) {
        unsafe {
            let mut r = std::mem::zeroed();
            GetClientRect(self.w, &mut r);
            let (e, t) = (self.s(EDGE), self.s(STRIP));
            MoveWindow(self.edit, e + self.s(6), t + self.s(6), (r.right - 2 * e - self.s(6)).max(0), (r.bottom - t - e - self.s(6)).max(0), 1);
            SendMessageW(self.edit, EM_SETBKGNDCOLOR, 0, color(self.id).1 as LPARAM);
            ShowWindow(self.edit, if self.shown { SW_SHOWNA } else { SW_HIDE });
            let all: Vec<(usize, String, RECT)> = self.buttons().into_iter().map(|(id, _, r)| (id, match id {
                NEW => lang::t("새 메모 (Ctrl+N)", "New note (Ctrl+N)"), LIST => lang::t("모든 메모 (Ctrl+F)", "All notes (Ctrl+F)"), MENU => lang::t("메뉴", "Menu"), CLOSE => lang::t("창 닫기 (메모는 목록에 남음)", "Close (the note stays in the list)"),
                _ => if a().v.is_open() { lang::t("비밀 메모 모두 잠그기 (Ctrl+L)", "Lock all secret notes (Ctrl+L)") } else { lang::t("비밀 메모 열기 (Ctrl+L)", "Open secret notes (Ctrl+L)") },
            }.to_string(), r)).collect();
            tips(self.w, &mut self.tip, &all);
            InvalidateRect(self.w, null(), 0);
        }
    }
    /// 띠의 단추: 번호, 그림, 곳
    fn buttons(&self) -> Vec<(usize, &'static str, RECT)> {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(self.w, &mut r);
            let (w, h) = (self.s(32), self.s(STRIP));
            let at = |x: i32| RECT { left: x, top: 0, right: x + w, bottom: h };
            let mut v = vec![(NEW, "\u{E710}", at(self.s(2))), (LIST, "\u{E8FD}", at(self.s(2) + w)), (CLOSE, "\u{E711}", at(r.right - w - self.s(2))), (MENU, "\u{E712}", at(r.right - 2 * w - self.s(2)))];
            if secret(self.id) { v.push((LOCK, if a().v.is_open() { "\u{E785}" } else { "\u{E72E}" }, at(r.right - 3 * w - self.s(2)))) }
            v
        }
    }
    fn hit(&self, x: i32, y: i32) -> usize { unsafe { self.buttons().iter().find(|b| PtInRect(&b.2, POINT { x, y }) != 0).map_or(0, |b| b.0) } }
    unsafe fn paint(&self, dc: HDC) {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(self.w, &mut r);
        let (strip, paper) = color(self.id);
        fill(dc, &r, paper);
        let top = RECT { bottom: self.s(STRIP), ..r };
        fill(dc, &top, if a().trouble.is_empty() { strip } else { rgb(0x9C2B2B) });
        SelectObject(dc, self.icons);
        for (id, icon, b) in self.buttons() {
            if id == self.hot { fill(dc, &b, rgb(0x707070)) }
            text(dc, icon, b, TEXT, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        SelectObject(dc, self.font);
        let mid = RECT { left: self.s(72), right: r.right - self.s(if secret(self.id) { 104 } else { 72 }), ..top };
        if !a().trouble.is_empty() { text(dc, if mid.right - mid.left < self.s(170) { lang::t("저장 못함", "Not saved") } else { lang::t("저장 못함 — 다시 해 보는 중", "Not saved — trying again") }, mid, TEXT, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS) }
        if !self.shown {
            let body = RECT { top: top.bottom, ..r };
            let y = (body.top + body.bottom) / 2;
            text(dc, lang::t("잠긴 비밀 메모", "Locked secret note"), RECT { top: y - self.s(26), bottom: y, ..body }, TEXT, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            text(dc, lang::t("누르면 비밀번호를 묻습니다", "Click to enter the password"), RECT { top: y, bottom: y + self.s(26), ..body }, DIM, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        }
    }
}

unsafe fn menu(h: HWND) {
    let Some(n) = of(h) else { return };
    let id = n.id;
    let Some(i) = a().v.find(id) else { return };
    let m = &a().v.memos[i];
    let (p, c) = (CreatePopupMenu(), CreatePopupMenu());
    let add = |p: HMENU, id: usize, s: &str, on: bool| { AppendMenuW(p, MF_STRING | if on { MF_CHECKED } else { 0 }, id, wide(s).as_ptr()); };
    for (k, x) in COLORS.iter().enumerate() { add(c, COLOR + k, lang::t(x.0, COLORS_EN[k]), m.color as usize == k) }
    AppendMenuW(p, MF_POPUP, c as usize, tw!("색", "Color"));
    add(p, TOP, lang::t("다른 창보다 항상 위에", "Always on top"), m.top);
    add(p, PIN, lang::t("목록 맨 위에 고정", "Pin to the top of the list"), m.pin);
    add(p, SECRET, if m.is_secret() { lang::t("보통 메모로 바꾸기", "Make it a normal note") } else { lang::t("비밀 메모로 바꾸기", "Make it a secret note") }, false);
    let line = || { AppendMenuW(p, MF_SEPARATOR, 0, null()); };
    line();
    add(p, BIG, lang::t("글자 크게\tCtrl++", "Larger text\tCtrl++"), false); add(p, SMALL, lang::t("글자 작게\tCtrl+-", "Smaller text\tCtrl+-"), false);
    line();
    add(p, LIST, lang::t("모든 메모\tCtrl+F", "All notes\tCtrl+F"), false);
    list::backup_menu(p);
    line();
    add(p, DELETE, lang::t("메모 지우기", "Delete note"), false);
    line();
    add(p, QUIT, lang::t("모두 저장하고 끝내기", "Save all and quit"), false);
    let b = n.buttons().iter().find(|b| b.0 == MENU).map(|b| b.2).unwrap();
    let mut q = POINT { x: b.right, y: b.bottom };
    ClientToScreen(h, &mut q);
    let c = TrackPopupMenu(p, TPM_RETURNCMD | TPM_RIGHTALIGN, q.x, q.y, 0, h, null());
    DestroyMenu(p);
    if c > 0 && MODAL == 0 { a().command(c as usize, h, id) }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let xy = || ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32);
    let Some(n) = of(h) else { return if m == WM_NCCALCSIZE && wp != 0 { 0 } else { DefWindowProcW(h, m, wp, lp) } };
    match m {
        WM_NCCALCSIZE if wp != 0 => 0,
        WM_NCACTIVATE => 1,
        WM_NCPAINT => 0,
        WM_NCHITTEST => {
            let (x, y) = xy();
            let (mut r, e) = (std::mem::zeroed::<RECT>(), n.s(EDGE));
            GetWindowRect(h, &mut r);
            let (l, t, rr, b) = (x < r.left + e, y < r.top + e.min(n.s(4)), x >= r.right - e, y >= r.bottom - e);
            (match (l, t, rr, b) {
                (true, true, ..) => HTTOPLEFT, (_, true, true, _) => HTTOPRIGHT, (true, _, _, true) => HTBOTTOMLEFT, (_, _, true, true) => HTBOTTOMRIGHT,
                (true, ..) => HTLEFT, (_, true, ..) => HTTOP, (_, _, true, _) => HTRIGHT, (.., true) => HTBOTTOM,
                _ if y < r.top + n.s(STRIP) && n.hit(x - r.left, y - r.top) == 0 => HTCAPTION,
                _ => HTCLIENT,
            }) as LRESULT
        }
        WM_GETMINMAXINFO => { let i = &mut *(lp as *mut MINMAXINFO); i.ptMinTrackSize = POINT { x: n.s(200), y: n.s(110) }; 0 }
        WM_SIZE => { n.lay(); 0 }
        WM_DPICHANGED => { let r = &*(lp as *const RECT); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); n.refont(); n.lay(); 0 }
        WM_EXITSIZEMOVE => {
            let mut r = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            if let Some(i) = a().v.find(n.id) {
                let (was, at) = (a().v.memos[i].at, [r.left, r.top, r.right - r.left, r.bottom - r.top]);
                if was[2..] != at[2..] { a().v.note = [at[2], at[3]] }
                a().v.memos[i].at = at;
                a().soon()
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut p = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let (mem, bmp) = (CreateCompatibleDC(dc), CreateCompatibleBitmap(dc, r.right.max(1), r.bottom.max(1)));
            let old = SelectObject(mem, bmp);
            n.paint(mem);
            BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old); DeleteObject(bmp); DeleteDC(mem);
            EndPaint(h, &p);
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy();
            let k = n.hit(x, y);
            if k != n.hot { n.hot = k; InvalidateRect(h, null(), 0); }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            0
        }
        0x2A3 | WM_NCMOUSEMOVE => { if n.hot != 0 { n.hot = 0; InvalidateRect(h, null(), 0); } if m == WM_NCMOUSEMOVE { DefWindowProcW(h, m, wp, lp) } else { 0 } } // WM_MOUSELEAVE
        WM_LBUTTONUP => {
            let (x, y) = xy();
            let id = n.id;
            match n.hit(x, y) {
                CLOSE => { PostMessageW(h, WM_CLOSE, 0, 0); }
                MENU => menu(h),
                0 => if !n.shown && y > n.s(STRIP) { a().command(LOCK, h, id) },
                c => a().command(c, h, id),
            }
            0
        }
        WM_KEYDOWN if !n.shown && wp == VK_RETURN as usize => { let id = n.id; a().command(LOCK, h, id); 0 }
        WM_COMMAND if wp >> 16 == EN_CHANGE as usize => { n.typed = true; a().touched = Instant::now(); a().soon(); 0 }
        WM_SETFOCUS => { if n.shown { SetFocus(n.edit); } 0 }
        // 다른 창으로 가면 기다리지 않고 저장한다.
        WM_ACTIVATE => { if wp & 0xFFFF == 0 && a().waiting && MODAL == 0 { a().save(); } DefWindowProcW(h, m, wp, lp) }
        WM_CLOSE => {
            let id = n.id;
            a().collect();
            if let Some(i) = a().v.find(id) {
                a().v.memos[i].open = false;
                if a().v.read(i).is_some_and(|t| t.trim().is_empty()) { a().v.memos.remove(i); }
            }
            // 저장하지 못했으면 창을 닫아도 글은 메모리에 남고, 끝내기 전에 다시 해 본다.
            shut(id);
            a().save();
            a().leave();
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

/// 비밀 메모에서 복사한 글은 윈도의 클립보드 기록과 다른 기기로 보내기에 남지 않게 한다.
unsafe fn copy(e: HWND, id: u64, cut: bool) {
    let mut s = [0i32; 2];
    SendMessageW(e, EM_EXGETSEL, 0, s.as_mut_ptr() as LPARAM);
    if s[1] <= s[0] { return }
    let mut b = zeroize::Zeroizing::new(vec![0u16; (s[1] - s[0]) as usize + 2]);
    let n = SendMessageW(e, EM_GETSELTEXT, 0, b.as_mut_ptr() as LPARAM).max(0) as usize;
    let mut out = zeroize::Zeroizing::new(Vec::with_capacity(n * 2 + 1));
    for c in &b[..n] { if *c == 13 { out.extend([13, 10]) } else { out.push(*c) } }
    out.push(0);
    if OpenClipboard(GetParent(e)) == 0 { return }
    EmptyClipboard();
    let put = |f: u32, p: *const u8, n: usize| { let g = GlobalAlloc(GMEM_MOVEABLE, n); if g.is_null() { return false } std::ptr::copy_nonoverlapping(p, GlobalLock(g) as *mut u8, n); GlobalUnlock(g); !SetClipboardData(f, g).is_null() };
    if secret(id) { for f in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] { put(RegisterClipboardFormatW(f), [0u8; 4].as_ptr(), 4); } }
    let ok = put(13, out.as_ptr() as _, out.len() * 2);
    CloseClipboard();
    if cut && ok { SendMessageW(e, EM_REPLACESEL, 1, w!("") as LPARAM); }
}
unsafe extern "system" fn edit_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let top = GetParent(h);
    let Some(id) = of(top).map(|n| n.id) else { return DefSubclassProc(h, m, wp, lp) };
    if matches!(m, WM_KEYDOWN | WM_CHAR | WM_LBUTTONDOWN | WM_MOUSEWHEEL | WM_IME_COMPOSITION) { a().touched = Instant::now() }
    let down = |k: VIRTUAL_KEY| GetKeyState(k as i32) < 0;
    match m {
        WM_KEYDOWN if down(VK_CONTROL) && matches!(wp as u16, 0x43 | 0x58 | VK_INSERT) && !down(VK_SHIFT) => { copy(h, id, wp == 0x58); 0 }
        WM_KEYDOWN if down(VK_SHIFT) && wp as u16 == VK_DELETE => { copy(h, id, true); 0 }
        // 문단 모양을 바꾸는 단축키는 글자만 쓰는 메모에 쓸모가 없다.
        WM_KEYDOWN if down(VK_CONTROL) && matches!(wp as u16, 0x45 | 0x4A | 0x52 | 0x31 | 0x32 | 0x35) => 0,
        WM_COPY => { copy(h, id, false); 0 }
        WM_CUT => { copy(h, id, true); 0 }
        WM_MOUSEWHEEL if wp & 8 != 0 => { let c = if (wp >> 16) as i16 > 0 { BIG } else { SMALL }; a().command(c, top, id); 0 }
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            let p = CreatePopupMenu();
            let mut s = [0i32; 2];
            SendMessageW(h, EM_EXGETSEL, 0, s.as_mut_ptr() as LPARAM);
            let sel = if s[1] > s[0] { 0 } else { MF_GRAYED };
            for (id, t, f) in [(1, tw!("되돌리기\tCtrl+Z", "Undo\tCtrl+Z"), if SendMessageW(h, EM_CANUNDO, 0, 0) != 0 { 0 } else { MF_GRAYED }), (0, null(), MF_SEPARATOR), (2, tw!("잘라내기\tCtrl+X", "Cut\tCtrl+X"), sel), (3, tw!("복사\tCtrl+C", "Copy\tCtrl+C"), sel), (4, tw!("붙여넣기\tCtrl+V", "Paste\tCtrl+V"), if IsClipboardFormatAvailable(13) != 0 { 0 } else { MF_GRAYED }), (0, null(), MF_SEPARATOR), (5, tw!("모두 고르기\tCtrl+A", "Select all\tCtrl+A"), 0)] { AppendMenuW(p, f, id, t); }
            let mut q = std::mem::zeroed();
            GetCursorPos(&mut q);
            let c = TrackPopupMenu(p, TPM_RETURNCMD, q.x, q.y, 0, top, null());
            DestroyMenu(p);
            match c { 1 => { SendMessageW(h, EM_UNDO, 0, 0); } 2 => copy(h, id, true), 3 => copy(h, id, false), 4 => { SendMessageW(h, WM_PASTE, 0, 0); } 5 => { SendMessageW(h, EM_SETSEL, 0, -1); } _ => {} }
            0
        }
        _ => DefSubclassProc(h, m, wp, lp),
    }
}
