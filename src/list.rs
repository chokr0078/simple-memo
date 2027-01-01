//! 모든 메모를 보이는 창. 찾기, 지운 메모, 백업과 비밀번호가 여기 있다.

use crate::ui::*;
use crate::*;
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

struct Row { id: u64, head: String, more: String, color: u8, gone: bool, secret: bool, pin: bool }
const NONE: usize = usize::MAX;
pub struct List { pub w: HWND, find: HWND, rows_w: HWND, font: HFONT, icons: HFONT, hot: usize, over: usize, rows: Vec<Row>, tip: HWND }
impl Default for List { fn default() -> List { List { w: null_mut(), find: null_mut(), rows_w: null_mut(), font: null_mut(), icons: null_mut(), hot: 0, over: NONE, rows: vec![], tip: null_mut() } } }

pub fn class() {
    unsafe {
        let h = GetModuleHandleW(null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = Some(proc); c.hInstance = h; c.hCursor = LoadCursorW(null_mut(), IDC_ARROW); c.hIcon = LoadIconW(h, 1 as _); c.lpszClassName = w!("SimpleMemoList");
        RegisterClassW(&c);
    }
}
pub fn show() {
    unsafe {
        let l = &mut a().list;
        if l.w.is_null() {
            let h = GetModuleHandleW(null());
            let w = CreateWindowExW(0, w!("SimpleMemoList"), w!(""), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, 0, 400, 560, null_mut(), null_mut(), h, null());
            DwmSetWindowAttribute(w, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &1i32 as *const _ as _, 4);
            l.w = w;
            let k = |v| l.s(v);
            // 놓았던 곳에 다시 낸다. 제목 막대를 잡을 수 없는 곳(떼어 낸 모니터)이면 크기만 따른다.
            let [x, y, cx, cy] = a().v.list;
            let bar = RECT { left: x + k(40), top: y, right: x + cx - k(40), bottom: y + k(30) };
            let (seen, set) = (!MonitorFromRect(&bar, MONITOR_DEFAULTTONULL).is_null(), cx > 0 && cy > 0);
            SetWindowPos(w, null_mut(), x, y, if set { cx } else { k(400) }, if set { cy } else { k(560) }, if set && seen { 0 } else { SWP_NOMOVE } | SWP_NOZORDER | SWP_NOACTIVATE);
            l.find = CreateWindowExW(0, w!("EDIT"), null(), WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32, 0, 0, 10, 10, w, 1 as _, h, null());
            l.rows_w = CreateWindowExW(0, w!("LISTBOX"), null(), WS_CHILD | WS_VISIBLE | WS_VSCROLL | (LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_NOINTEGRALHEIGHT) as u32, 0, 0, 10, 10, w, 2 as _, h, null());
            for e in [l.find, l.rows_w] { SetWindowSubclass(e, Some(sub), 1, 0); }
            for e in [l.find, l.rows_w] { SetWindowTheme(e, w!("DarkMode_Explorer"), null()); }
            l.relabel();
        }
        ShowWindow(l.w, if IsIconic(l.w) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(l.w);
        SetFocus(l.find);
        a().collect();
        a().list.refresh();
    }
}
impl List {
    fn s(&self, v: i32) -> i32 { unsafe { v * GetDpiForWindow(self.w).max(96) as i32 / 96 } }
    pub fn shown(&self) -> bool { unsafe { !self.w.is_null() && IsWindowVisible(self.w) != 0 } }
    /// 놓은 곳과 크기를 적어 둔다. 최소화하거나 화면에 꽉 채운 때의 것은 적지 않는다.
    pub fn remember(&self) {
        unsafe {
            if !self.shown() || IsIconic(self.w) != 0 || IsZoomed(self.w) != 0 { return }
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(self.w, &mut r);
            a().v.list = [r.left, r.top, r.right - r.left, r.bottom - r.top];
        }
    }
    /// 창의 이름과 찾기 칸의 안내. 말이 바뀌거나 새 버전이 나왔을 때 다시 적는다.
    pub fn relabel(&mut self) {
        if self.w.is_null() { return }
        let mut s = lang::t("심플메모", "Simple Memo").to_string();
        if let Some(r) = &a().news { s += &tf!(" — 새 버전 {} 있음", " — version {} available", r.version) }
        unsafe {
            SetWindowTextW(self.w, wide(&s).as_ptr());
            SendMessageW(self.find, 0x1501, 1, tw!("메모 찾기", "Find in notes") as LPARAM); // EM_SETCUEBANNER
            self.refont();
        }
        self.refresh();
    }
    unsafe fn refont(&mut self) {
        DeleteObject(self.font); DeleteObject(self.icons);
        self.font = font(self.s(13), lang::t("맑은 고딕", "Segoe UI"), false);
        self.icons = font(self.s(14), "Segoe MDL2 Assets", false);
        SendMessageW(self.find, WM_SETFONT, self.font as usize, 1);
        SendMessageW(self.rows_w, LB_SETITEMHEIGHT, 0, self.s(52) as LPARAM);
        self.lay();
    }
    unsafe fn lay(&mut self) {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(self.w, &mut r);
        MoveWindow(self.find, self.s(20), self.s(17), r.right - self.s(20 + 12 + 76), self.s(20), 1);
        MoveWindow(self.rows_w, self.s(8), self.s(54), r.right - self.s(16), (r.bottom - self.s(54 + 34)).max(0), 1);
        InvalidateRect(self.w, null(), 0);
        let all: Vec<(usize, String, RECT)> = self.buttons().into_iter().map(|(id, _, r)| (id, if id == NEW { lang::t("새 메모 (Ctrl+N)", "New note (Ctrl+N)") } else { lang::t("메뉴", "Menu") }.to_string(), r)).collect();
        tips(self.w, &mut self.tip, &all);
    }
    fn picked(&self) -> Option<&Row> { unsafe { self.rows.get(SendMessageW(self.rows_w, LB_GETCURSEL, 0, 0) as usize) } }
    pub fn refresh(&mut self) {
        if !self.shown() { return }
        unsafe {
            let (was, top) = (self.picked().map(|r| r.id), SendMessageW(self.rows_w, LB_GETTOPINDEX, 0, 0));
            let word = window_text(self.find).to_lowercase();
            let v = &a().v;
            // 고정한 것은 고쳐도 차례가 바뀌지 않게 만든 때의 차례로 맨 위에 둔다.
            let mut rows: Vec<((u8, i64), Row)> = vec![];
            for (i, m) in v.memos.iter().enumerate() {
                let t = v.read(i);
                if !word.is_empty() && !t.as_ref().is_some_and(|t| t.to_lowercase().contains(&word)) { continue }
                let head = t.as_ref().map_or(lang::t("비밀 메모", "Secret note").into(), |t| note::title(t));
                let rest: String = t.map_or(String::new(), |t| t.lines().map(str::trim).filter(|l| !l.is_empty()).skip(1).collect::<Vec<_>>().join(" ").chars().take(80).collect());
                let more = if m.gone != 0 { tf!("지움 · {}일 뒤 없어짐", "Deleted · gone in {} days", (TRASH_DAYS - (now() - m.gone) / 86400).max(0)) } else { format!("{}{}{rest}", when(m.edited), if rest.is_empty() { "" } else { " · " }) };
                rows.push((if m.gone != 0 { (0, m.gone) } else if m.pin { (2, m.made) } else { (1, m.edited) }, Row { id: m.id, head, more, color: m.color, gone: m.gone != 0, secret: m.is_secret(), pin: m.pin && m.gone == 0 }));
            }
            rows.sort_by_key(|r| std::cmp::Reverse(r.0));
            self.rows = rows.into_iter().map(|r| r.1).collect();
            SendMessageW(self.rows_w, WM_SETREDRAW, 0, 0);
            SendMessageW(self.rows_w, LB_RESETCONTENT, 0, 0);
            for i in 0..self.rows.len() { SendMessageW(self.rows_w, LB_ADDSTRING, 0, i as LPARAM); }
            if let Some(i) = was.and_then(|id| self.rows.iter().position(|r| r.id == id)) { SendMessageW(self.rows_w, LB_SETCURSEL, i, 0); }
            SendMessageW(self.rows_w, LB_SETTOPINDEX, top.max(0) as usize, 0);
            SendMessageW(self.rows_w, WM_SETREDRAW, 1, 0);
            InvalidateRect(self.rows_w, null(), 1);
            InvalidateRect(self.w, null(), 0);
        }
    }
    /// 아래에 보이는 백업 상태
    fn state(&self) -> (String, bool) {
        let v = &a().v;
        if !a().trouble.is_empty() { return (a().trouble.clone(), true) }
        if a().undoing().is_some() { return (lang::t("메모를 지웠습니다 · 되살리기 (Ctrl+Z)", "Note deleted · click to undo (Ctrl+Z)").into(), false) }
        if !v.on { return (lang::t("이 컴퓨터에만 저장 · 드라이브 백업 꺼짐", "Saved on this computer only · backup off").into(), false) }
        if !a().back_trouble.is_empty() { return (tf!("백업 못함: {}{}", "Backup failed: {}{}", a().back_trouble, if v.backed > 0 { tf!(" · 마지막 {}", " · last {}", &when(v.backed)[..10]) } else { String::new() }), true) }
        (tf!("드라이브 백업 켜짐 · 마지막 {}", "Backup on · last {}", when(v.backed)), false)
    }
    fn buttons(&self) -> [(usize, &'static str, RECT); 2] {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(self.w, &mut r);
            let (w, y) = (self.s(36), self.s(10));
            let at = |x: i32| RECT { left: x, top: y, right: x + w, bottom: y + self.s(34) };
            [(NEW, "\u{E710}", at(r.right - self.s(8) - 2 * w)), (MENU, "\u{E712}", at(r.right - self.s(8) - w))]
        }
    }
    fn hit(&self, x: i32, y: i32) -> usize { unsafe { self.buttons().iter().find(|b| PtInRect(&b.2, POINT { x, y }) != 0).map_or(0, |b| b.0) } }
    unsafe fn paint(&self, dc: HDC) {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(self.w, &mut r);
        fill(dc, &r, BACK);
        fill(dc, &RECT { left: self.s(8), top: self.s(10), right: r.right - self.s(88), bottom: self.s(44) }, FIELD);
        SelectObject(dc, self.icons);
        for (id, icon, b) in self.buttons() { if id == self.hot { fill(dc, &b, rgb(0x4A4A4A)) } text(dc, icon, b, TEXT, DT_CENTER | DT_VCENTER | DT_SINGLELINE); }
        SelectObject(dc, self.font);
        let (s, bad) = self.state();
        text(dc, &s, RECT { left: self.s(14), top: r.bottom - self.s(32), right: r.right - self.s(14), bottom: r.bottom - self.s(4) }, if bad { rgb(0xFF8A80) } else if a().undoing().is_some() { rgb(0xF2CC5B) } else { DIM }, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    /// 그 곳의 메모와, 압정 위인지
    unsafe fn at(&self, lp: LPARAM) -> (usize, bool) {
        let i = SendMessageW(self.rows_w, LB_ITEMFROMPOINT, 0, lp);
        if i >> 16 != 0 || (i & 0xFFFF) as usize >= self.rows.len() { return (NONE, false) }
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(self.rows_w, &mut r);
        ((i & 0xFFFF) as usize, (lp & 0xFFFF) as i16 as i32 >= r.right - self.s(PIN_W) && !self.rows[(i & 0xFFFF) as usize].gone)
    }
    unsafe fn row(&self, d: &DRAWITEMSTRUCT) {
        let Some(r) = self.rows.get(d.itemID as usize) else { return };
        let (dc, b) = (d.hDC, d.rcItem);
        fill(dc, &b, if d.itemState & ODS_SELECTED != 0 { rgb(0x3F4A5A) } else { BACK });
        fill(dc, &RECT { left: b.left, top: b.top + self.s(5), right: b.left + self.s(5), bottom: b.bottom - self.s(5) }, if r.gone { rgb(0x505050) } else { note::COLORS[r.color as usize % note::COLORS.len()].1 });
        // 지운 메모가 시작하는 곳에 선을 긋는다.
        if r.gone && (d.itemID == 0 || !self.rows[d.itemID as usize - 1].gone) { fill(dc, &RECT { bottom: b.top + self.s(1).max(1), ..b }, rgb(0x5A5A5A)) }
        let right = b.right - self.s(if r.gone { 8 } else { 38 });
        if !r.gone {
            SelectObject(dc, self.icons);
            text(dc, if r.pin { "\u{E840}" } else { "\u{E718}" }, RECT { left: b.right - self.s(PIN_W), ..b }, if r.pin { rgb(0xF2CC5B) } else if self.over == d.itemID as usize { TEXT } else { rgb(0x8A8A8A) }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        let mut x = b.left + self.s(14);
        if r.secret { SelectObject(dc, self.icons); text(dc, if a().v.is_open() { "\u{E785}" } else { "\u{E72E}" }, RECT { left: x, top: b.top + self.s(5), right: x + self.s(20), bottom: b.top + self.s(27) }, DIM, DT_VCENTER | DT_SINGLELINE); x += self.s(20) }
        SelectObject(dc, self.font);
        text(dc, &r.head, RECT { left: x, top: b.top + self.s(5), right, bottom: b.top + self.s(27) }, if r.gone { DIM } else { TEXT }, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        text(dc, &r.more, RECT { left: b.left + self.s(14), top: b.top + self.s(26), right, bottom: b.bottom - self.s(4) }, DIM, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
}
/// 줄의 오른쪽 끝, 압정이 놓이는 너비
const PIN_W: i32 = 36;
/// 「드라이브 백업」 아래 메뉴. 메모와 목록의 메뉴에 함께 쓴다.
const BACKUPS: usize = 99;
pub unsafe fn backup_menu(to: HMENU) {
    let (p, on) = (CreatePopupMenu(), a().v.on);
    AppendMenuW(p, if on { MF_CHECKED } else { 0 }, TOGGLE, tw!("켜기", "On"));
    if on {
        AppendMenuW(p, MF_SEPARATOR, 0, null());
        for (c, s) in [(BACK_UP, tw!("지금 백업하기", "Back up now")), (FOLDER, tw!("백업 폴더 바꾸기...", "Change the backup folder...")), (FRESH, tw!("옛 백업 모두 지우고 새로 만들기...", "Delete old backups and make a new one..."))] { AppendMenuW(p, 0, c, s); }
    }
    AppendMenuW(p, MF_SEPARATOR, 0, null());
    AppendMenuW(p, 0, RESTORE, tw!("백업에서 되찾기...", "Restore from backup..."));
    AppendMenuW(to, MF_POPUP, p as usize, if on { tw!("드라이브 백업: 켜짐", "Backup: on") } else { tw!("드라이브 백업: 꺼짐", "Backup: off") });
}
unsafe fn run(items: &[(usize, &str, u32)], x: i32, y: i32, how: u32, id: u64) {
    let p = CreatePopupMenu();
    for (c, s, f) in items { if *c == BACKUPS { backup_menu(p); continue } AppendMenuW(p, if s.is_empty() { MF_SEPARATOR } else { *f }, *c, wide(s).as_ptr()); }
    let c = TrackPopupMenu(p, TPM_RETURNCMD | how, x, y, 0, a().list.w, null());
    DestroyMenu(p);
    if c > 0 && MODAL == 0 { a().command(c as usize, a().list.w, id) }
}
unsafe fn menu() {
    let v = &a().v;
    let secret = v.memos.iter().any(|m| m.is_secret());
    let mut m = vec![(NEW, lang::t("새 메모\tCtrl+N", "New note\tCtrl+N"), 0)];
    if secret { m.push((LOCK, if v.is_open() { lang::t("비밀 메모 모두 잠그기\tCtrl+L", "Lock all secret notes\tCtrl+L") } else { lang::t("비밀 메모 열기...\tCtrl+L", "Open secret notes...\tCtrl+L") }, 0)) }
    m.push((PASSWORD, if v.has_password() { lang::t("비밀번호 바꾸기...", "Change password...") } else { lang::t("비밀번호 정하기...", "Set a password...") }, 0));
    m.push((0, "", 0));
    m.push((BACKUPS, "", 0));
    m.extend([(0, "", 0), (AUTO, lang::t("윈도를 켤 때 함께 켜기", "Start with Windows"), if auto_start(None) { MF_CHECKED } else { 0 }), (LANG, lang::other().0, 0), (ABOUT, if a().news.is_some() { lang::t("정보 — 새 버전 있음...", "About — new version...") } else { lang::t("정보...", "About...") }, 0), (0, "", 0), (QUIT, lang::t("모두 저장하고 끝내기", "Save all and quit"), 0)]);
    let b = a().list.buttons()[1].2;
    let mut q = POINT { x: b.right, y: b.bottom };
    ClientToScreen(a().list.w, &mut q);
    run(&m, q.x, q.y, TPM_RIGHTALIGN, 0)
}
unsafe fn open_picked() { if let Some((id, gone)) = a().list.picked().map(|r| (r.id, r.gone)) { if !gone { a().command(OPEN, a().list.w, id) } else { row_menu() } } }
unsafe fn row_menu() {
    let Some((id, gone, pin)) = a().list.picked().map(|r| (r.id, r.gone, r.pin)) else { return };
    let mut q = std::mem::zeroed();
    GetCursorPos(&mut q);
    let check = if pin { MF_CHECKED } else { 0 };
    if gone { run(&[(UNDELETE, lang::t("되살리기", "Bring back"), 0), (ERASE, lang::t("완전히 지우기...", "Delete for good..."), 0)], q.x, q.y, 0, id) } else { run(&[(OPEN, lang::t("열기", "Open"), 0), (PIN, lang::t("목록 맨 위에 고정", "Pin to the top of the list"), check), (0, "", 0), (DELETE, lang::t("메모 지우기\tDel", "Delete note\tDel"), 0)], q.x, q.y, 0, id) }
}
unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if APP.is_null() || a().list.w != h { return DefWindowProcW(h, m, wp, lp) }
    let l = &mut a().list;
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16 & 0xFFFF) as i16 as i32);
    match m {
        WM_SIZE => { l.lay(); 0 }
        WM_GETMINMAXINFO => { let i = &mut *(lp as *mut MINMAXINFO); i.ptMinTrackSize = POINT { x: l.s(300), y: l.s(280) }; 0 }
        WM_DPICHANGED => { let r = &*(lp as *const RECT); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); l.refont(); 0 }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let (dc, c) = (wp as HDC, if m == WM_CTLCOLOREDIT { FIELD } else { BACK });
            SetTextColor(dc, TEXT); SetBkColor(dc, c); SetDCBrushColor(dc, c);
            GetStockObject(DC_BRUSH) as LRESULT
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => { let mut p = std::mem::zeroed(); let dc = BeginPaint(h, &mut p); l.paint(dc); EndPaint(h, &p); 0 }
        WM_DRAWITEM => { l.row(&*(lp as *const DRAWITEMSTRUCT)); 1 }
        WM_COMMAND => { match (wp & 0xFFFF, (wp >> 16) as u32) { (900, 0) if lp == 0 => a().command(ABOUT, h, 0), (1, EN_CHANGE) => l.refresh(), (2, LBN_DBLCLK) => open_picked(), _ => {} } 0 }
        WM_MOUSEMOVE => {
            let k = l.hit(x, y);
            if k != l.hot { l.hot = k; InvalidateRect(h, null(), 0); }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            0
        }
        0x2A3 => { l.hot = 0; InvalidateRect(h, null(), 0); 0 }
        WM_LBUTTONUP => { match l.hit(x, y) { MENU => menu(), NEW => a().command(NEW, h, 0), _ => { let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); if y >= r.bottom - l.s(34) { a().command(UNDO, h, 0) } } } 0 }
        WM_EXITSIZEMOVE => { a().soon(); 0 }
        WM_CLOSE => { l.remember(); a().soon(); ShowWindow(h, SW_HIDE); SetWindowTextW(l.find, w!("")); a().leave(); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
unsafe extern "system" fn sub(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let l = &a().list;
    let (find, rows) = (l.find, l.rows_w);
    match (m, wp as u16) {
        (WM_KEYDOWN, VK_DOWN) if h == find => { SetFocus(rows); if SendMessageW(rows, LB_GETCURSEL, 0, 0) < 0 { SendMessageW(rows, LB_SETCURSEL, 0, 0); } 0 }
        (WM_KEYDOWN, VK_RETURN) => { if SendMessageW(rows, LB_GETCURSEL, 0, 0) < 0 { SendMessageW(rows, LB_SETCURSEL, 0, 0); } open_picked(); 0 }
        (WM_KEYDOWN, VK_TAB) => { SetFocus(if h == find { rows } else { find }); 0 }
        (WM_KEYDOWN, VK_ESCAPE) => { if GetWindowTextLengthW(find) > 0 { SetWindowTextW(find, w!("")); } else { PostMessageW(l.w, WM_CLOSE, 0, 0); } 0 }
        (WM_KEYDOWN, VK_DELETE) if h == rows => { if let Some((id, gone)) = l.picked().map(|r| (r.id, r.gone)) { a().command(if gone { ERASE } else { DELETE }, l.w, id) } 0 }
        // 찾기 칸에서 되돌릴 글이 없을 때와 목록에서는 방금 지운 메모를 되살린다.
        (WM_KEYDOWN, 0x5A) if GetKeyState(VK_CONTROL as i32) < 0 && a().undoing().is_some() && (h == rows || SendMessageW(find, 0xC6, 0, 0) == 0) => { a().command(UNDO, l.w, 0); 0 }
        (WM_CHAR, 9 | 13 | 27) => 0,
        (WM_CHAR, 26) if h == rows => 0,
        (WM_LBUTTONDOWN, _) if h == rows && l.at(lp).1 => { let id = l.rows[l.at(lp).0].id; a().command(PIN, l.w, id); 0 }
        (WM_LBUTTONDBLCLK, _) if h == rows && l.at(lp).1 => 0,
        (WM_MOUSEMOVE | 0x2A3, _) if h == rows => {
            let k = if m == WM_MOUSEMOVE { l.at(lp).0 } else { NONE };
            if k != l.over {
                for i in [l.over, k] { let mut r: RECT = std::mem::zeroed(); if i != NONE && SendMessageW(rows, LB_GETITEMRECT, i, &mut r as *mut _ as LPARAM) >= 0 { InvalidateRect(rows, &r, 0); } }
                a().list.over = k;
            }
            // 벗어났다는 신호에 다시 걸면 신호가 끝없이 돌아, 묻는 창이 뜨지 못한다.
            if m == WM_MOUSEMOVE {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
            }
            DefSubclassProc(h, m, wp, lp)
        }
        (WM_RBUTTONDOWN, _) if h == rows => {
            let i = SendMessageW(rows, LB_ITEMFROMPOINT, 0, lp);
            if i >> 16 == 0 { SetFocus(rows); SendMessageW(rows, LB_SETCURSEL, (i & 0xFFFF) as usize, 0); }
            0
        }
        (WM_RBUTTONUP, _) if h == rows => { row_menu(); 0 }
        _ => DefSubclassProc(h, m, wp, lp),
    }
}
