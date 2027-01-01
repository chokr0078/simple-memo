//! 심플메모 — 치면 저절로 저장되는 메모. 디스크에는 암호화된 것만 남긴다.
#![windows_subsystem = "windows"]
#![allow(static_mut_refs)]

/// 두 말의 창 글
macro_rules! tw { ($ko:literal, $en:literal) => { if $crate::lang::english() { windows_sys::core::w!($en) } else { windows_sys::core::w!($ko) } }; }

mod about; mod backup; mod lang; mod note; mod list; mod pick; mod settings; mod ui; mod update; mod vault;
#[cfg(test)] mod tests;

use lang::t;
use note::Note;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use ui::*;
use vault::*;
use windows_sys::core::w;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::ErrorReporting::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::RemoteDesktop::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SAVE: usize = 1;
const TICK: usize = 2;
/// 비밀번호의 가장 짧은 글자 수. 이 컴퓨터에서 쓰는 데는 네 글자로도 된다.
const SHORTEST: usize = 4;
/// 백업은 파일째 남의 손에 들어갈 수 있다. 이보다 짧은 비밀번호로 잠그려 하면 한 번 묻는다.
const SAFE: usize = 8;
const KIT: update::App = update::App { text: include_str!("../release/app.txt"), key: include_str!("../release/key.pub"), version: env!("CARGO_PKG_VERSION") };
const SHOW: u32 = WM_APP + 1;
const BACKED: u32 = WM_APP + 2;
const WM_NEWS: u32 = WM_APP + 3;

// 메모의 색은 100 부터, 나머지는 메뉴와 단추의 번호
pub const NEW: usize = 1; pub const LIST: usize = 2; pub const MENU: usize = 3; pub const CLOSE: usize = 4; pub const LOCK: usize = 5;
pub const TOP: usize = 6; pub const SECRET: usize = 7; pub const BIG: usize = 8; pub const SMALL: usize = 9; pub const DELETE: usize = 10;
pub const QUIT: usize = 11; pub const OPEN: usize = 12; pub const BACK_UP: usize = 13; pub const FOLDER: usize = 14; pub const TOGGLE: usize = 15;
pub const RESTORE: usize = 16; pub const FRESH: usize = 17; pub const PASSWORD: usize = 18; pub const AUTO: usize = 19; pub const ABOUT: usize = 20;
pub const UNDELETE: usize = 21; pub const ERASE: usize = 22; pub const SEARCH: usize = 23; pub const PIN: usize = 24; pub const UNDO: usize = 25; pub const LANG: usize = 26; pub const COLOR: usize = 100;

pub struct App {
    dir: PathBuf,
    pub v: Vault,
    main: HWND,
    pub notes: Vec<Note>,
    pub list: list::List,
    waiting: bool,
    /// 저장하지 못했을 때 보일 말. 비어 있으면 저장이 잘 되고 있다.
    pub trouble: String,
    pub back_trouble: String,
    /// 방금 지운 메모와, 그때 창이 열려 있었는지, 지운 때
    undo: Option<(u64, bool, Instant)>,
    /// 이번에 켠 뒤 앞선 파일을 남겼는가
    spared: bool,
    /// 비밀 메모를 마지막으로 만진 때
    pub touched: Instant,
    backing: bool,
    back_try: Option<Instant>,
    /// 알아낸 새 버전과, 새 버전을 확인할지 마지막으로 살핀 날
    pub news: Option<update::Release>,
    asked: String,
}
static mut APP: *mut App = null_mut();
pub fn a() -> &'static mut App { unsafe { &mut *APP } }
pub fn windows() -> Vec<HWND> { unsafe { if APP.is_null() { return vec![] } } a().notes.iter().map(|n| n.w).chain((!a().list.w.is_null()).then_some(a().list.w)).collect() }

pub fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// 이 컴퓨터의 시각으로 고친 초
pub fn local(t: i64) -> i64 {
    unsafe {
        let mut s = std::mem::zeroed();
        GetLocalTime(&mut s);
        let here = backup::to_days(s.wYear as i64, s.wMonth as i64, s.wDay as i64) * 86400 + s.wHour as i64 * 3600 + s.wMinute as i64 * 60 + s.wSecond as i64;
        // 시간대는 15분 단위라, 그 사이 흐른 1초를 버린다.
        t + (here - now() + 450).div_euclid(900) * 900
    }
}
pub fn when(t: i64) -> String { let t = local(t); let (y, m, d) = backup::to_date(t.div_euclid(86400)); let s = t.rem_euclid(86400); format!("{y}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s / 60 % 60) }
fn secs(name: &str, or: u64) -> Duration { Duration::from_secs(std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(or)) }

// 창에 신호를 보내면 이 함수들이 겹쳐 불린다. `self` 를 거치면 컴파일러가 그 사이 값이 바뀌지 않는다고 여기므로 늘 `a()` 로 새로 읽는다.
impl App {
    /// 고친 것이 있으니 곧 저장한다. 계속 쳐도 미루지 않는다.
    pub fn soon(&mut self) { if !a().waiting { a().waiting = true; unsafe { SetTimer(a().main, SAVE, 1000, None); } } }
    /// 창에 친 글을 메모에 옮긴다.
    pub fn collect(&mut self) {
        for k in 0..a().notes.len() { note::commit(k) }
        a().list.remember();
    }
    pub fn save(&mut self) -> bool {
        unsafe { KillTimer(a().main, SAVE); }
        a().waiting = false;
        a().collect();
        let to = a().dir.join("memo.dat");
        if !a().spared && to.exists() { if let Err(e) = std::fs::copy(&to, a().dir.join("memo.prev")) { return a().failed(e) } }
        a().spared = true;
        if let Err(e) = put(&to, &a().v.bytes(false)) { return a().failed(e) }
        let was = !std::mem::take(&mut a().trouble).is_empty();
        if was { a().redraw() }
        a().list.refresh();
        true
    }
    fn failed(&mut self, e: std::io::Error) -> bool {
        a().trouble = tf!("저장하지 못함 — 다시 해 보는 중 ({e})", "Not saved — trying again ({e})");
        a().waiting = true;
        unsafe { SetTimer(a().main, SAVE, 5000, None); }
        a().redraw();
        false
    }
    pub fn redraw(&self) { for w in windows() { unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(w, null(), 0); } } }

    // ── 비밀번호 ──
    pub fn lock(&mut self) {
        a().collect();
        for n in &mut a().notes { n.hide_secret() }
        a().v.close();
        a().redraw();
        a().list.refresh();
    }
    /// 비밀 메모를 열 수 있게 한다. 비밀번호가 없으면 정하게 한다.
    pub fn unlock(&mut self, owner: HWND) -> bool {
        a().touched = Instant::now();
        if a().v.is_open() { return true }
        if !a().v.has_password() { return a().new_password(owner, t("비밀 메모와 백업을 여는 비밀번호를 정합니다.", "Set a password that opens your secret notes and backups."), false) }
        let mut text = t("비밀 메모를 여는 비밀번호를 적어 주세요.", "Enter the password for your secret notes.");
        loop {
            let Some(p) = ask(owner, t("비밀 메모 열기", "Open secret notes"), text, &[t("비밀번호", "Password")]) else { return false };
            match a().v.unlock(&p[0]) { Ok(()) => break, _ => text = t("비밀번호가 맞지 않습니다. 다시 적어 주세요.", "Wrong password. Please try again.") }
        }
        a().touched = Instant::now();
        a().opened();
        true
    }
    fn opened(&mut self) { for n in &mut a().notes { n.show_text() } a().redraw(); a().list.refresh(); }
    /// 짧은 비밀번호로 백업을 잠그려 할 때 한 번 묻는다.
    fn short_ok(owner: HWND, p: &str) -> bool {
        p.chars().count() >= SAFE || say(owner, t("비밀번호가 짧습니다. 백업 파일이 남의 손에 들어가면, 짧은 비밀번호는 컴퓨터로 하나씩 넣어 보아 알아낼 수 있습니다. 여덟 글자가 넘는 비밀번호를 권합니다.\n\n그래도 이 비밀번호로 할까요?", "This password is short. If someone gets hold of a backup file, a short password can be found by trying them all on a computer. Eight characters or more are recommended.\n\nUse this password anyway?"), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES
    }
    fn new_password(&mut self, owner: HWND, why: &str, backup: bool) -> bool {
        let rest = t("\n\n이 비밀번호를 잃으면 비밀 메모와 백업을 아무도 열 수 없습니다. 종이에 적어 안전한 곳에 두세요. 네 글자부터 됩니다. 드라이브 백업을 켜실 때는 길수록 안전합니다.", "\n\nIf you lose this password, nobody can open your secret notes or backups. Write it down and keep it somewhere safe. Four characters or more; if you turn on backup, longer is safer.");
        let mut text = format!("{why}{rest}");
        loop {
            let Some(p) = ask(owner, t("비밀번호 정하기", "Set a password"), &text, &[t("비밀번호 (네 글자 이상)", "Password (4 characters or more)"), t("한 번 더", "Once more")]) else { return false };
            if p[0].chars().count() < SHORTEST { text = tf!("비밀번호가 너무 짧습니다.{rest}", "The password is too short.{rest}"); continue }
            if p[0] != p[1] { text = tf!("두 번 적은 것이 서로 다릅니다.{rest}", "The two passwords do not match.{rest}"); continue }
            if backup && !App::short_ok(owner, &p[0]) { text = format!("{why}{rest}"); continue }
            return a().set_password(owner, &p[0]);
        }
    }
    fn set_password(&mut self, owner: HWND, p: &str) -> bool {
        a().collect();
        if a().v.set_password(p).is_err() { say(owner, t("비밀번호를 정하지 못했습니다. 메모는 그대로입니다.", "Could not set the password. Your notes are unchanged."), MB_ICONWARNING); return false }
        a().touched = Instant::now();
        // 앞선 파일은 옛 열쇠로 잠겨 있으므로 새것으로 바꾼다.
        if a().save() { a().spared = false; a().save(); }
        a().opened();
        true
    }
    fn change_password(&mut self, owner: HWND) {
        if !a().v.has_password() { if a().new_password(owner, t("비밀 메모와 백업을 여는 비밀번호를 정합니다.", "Set a password that opens your secret notes and backups."), false) { say(owner, t("비밀번호를 정했습니다.", "Your password is set."), MB_ICONINFORMATION); } return }
        let mut text = t("새 비밀번호는 네 글자부터 됩니다. 잃으면 비밀 메모와 백업을 아무도 열 수 없습니다.", "The new password needs four characters or more. If you lose it, nobody can open your secret notes or backups.").to_string();
        loop {
            let Some(p) = ask(owner, t("비밀번호 바꾸기", "Change password"), &text, &[t("지금 비밀번호", "Current password"), t("새 비밀번호 (네 글자 이상)", "New password (4 characters or more)"), t("새 비밀번호 한 번 더", "New password once more")]) else { return };
            if a().v.unlock(&p[0]).is_err() { text = t("지금 비밀번호가 맞지 않습니다.", "The current password is wrong.").into(); continue }
            if p[1].chars().count() < SHORTEST { text = t("새 비밀번호가 너무 짧습니다. 네 글자 이상이어야 합니다.", "The new password is too short. It needs four characters or more.").into(); continue }
            if p[1] != p[2] { text = t("새 비밀번호를 두 번 적은 것이 서로 다릅니다.", "The two new passwords do not match.").into(); continue }
            if a().v.on && !App::short_ok(owner, &p[1]) { continue }
            if !a().set_password(owner, &p[1]) { return }
            if !a().v.on { say(owner, t("비밀번호를 바꿨습니다.", "Your password is changed."), MB_ICONINFORMATION); return }
            let ok = a().back_up(true, true);
            say(owner, if ok { t("비밀번호를 바꾸고 새 백업을 만들었습니다.\n\n전에 만든 백업은 옛 비밀번호로 열립니다. 남기고 싶지 않으면 메뉴의 「옛 백업 모두 지우고 새로 만들기」를 누르세요.", "Your password is changed and a new backup was made.\n\nEarlier backups still open with the old password. To remove them, choose “Delete old backups and make a new one” in the menu.") } else { t("비밀번호는 바꿨지만 새 백업을 만들지 못했습니다. 지금 있는 백업은 옛 비밀번호로 열립니다.", "Your password is changed, but a new backup could not be made. The existing backups open with the old password.") }, MB_ICONINFORMATION);
            return;
        }
    }

    // ── 백업 ──
    fn need_backup(&self) -> bool { a().v.on && a().v.has_password() && a().v.changed > 0 && a().v.changed >= a().v.backed }
    /// 백업한다. 드라이브가 느려도 창이 멈추지 않게 따로 돌리고, `wait` 면 끝날 때까지 기다린다.
    fn back_up(&mut self, force: bool, wait: bool) -> bool {
        if !a().v.on || !a().v.has_password() || !force && (!a().need_backup() || a().backing) { return false }
        a().collect();
        a().back_try = Some(Instant::now());
        a().backing = true;
        let (dir, tag, bytes, at, main) = (PathBuf::from(&a().v.folder), a().v.tag, a().v.bytes(true), now(), a().main as isize);
        let day = local(at).div_euclid(86400);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let r = backup::run(&dir, tag, day, &bytes).map(drop);
            if wait { let _ = tx.send(r); } else {
                let p = Box::into_raw(Box::new(r));
                if unsafe { PostMessageW(main as HWND, BACKED, at as usize, p as LPARAM) } == 0 { drop(unsafe { Box::from_raw(p) }) }
            }
        });
        if !wait { return true }
        let r = rx.recv_timeout(Duration::from_secs(15)).unwrap_or_else(|_| Err(t("백업 폴더가 대답하지 않습니다", "the backup folder does not respond").into()));
        a().backed(at, r)
    }
    fn backed(&mut self, at: i64, r: Result<(), String>) -> bool {
        a().backing = false;
        let ok = r.is_ok();
        match r { Ok(()) => { a().v.backed = at; a().back_trouble.clear(); a().soon() } Err(e) => a().back_trouble = e }
        a().list.refresh();
        ok
    }
    /// 구글 드라이브 폴더들. 드라이브 앱은 드라이브 글자 하나에 「내 드라이브」를 둔다.
    fn drives() -> Vec<PathBuf> {
        // 시험할 때는 진짜 드라이브를 보지 않는다.
        if std::env::var_os("SIMPLE_MEMO_DIR").is_some() { return std::env::var("SIMPLE_MEMO_DRIVE").iter().flat_map(|s| s.split(';')).map(PathBuf::from).collect() }
        ('D'..='Z').flat_map(|c| ["내 드라이브", "My Drive"].map(|n| PathBuf::from(format!("{c}:\\{n}")))).filter(|p| p.is_dir()).collect()
    }
    /// 드라이브 백업을 켜고 끈다.
    fn toggle(&mut self, owner: HWND) {
        if a().v.on {
            a().v.on = false;
            a().back_trouble.clear();
            a().save();
            say(owner, &tf!("드라이브 백업을 껐습니다. 이제 이 컴퓨터에만 저장합니다.\n\n전에 만든 백업은 그대로 있습니다.\n{}", "Backup is off. Notes are now saved on this computer only.\n\nEarlier backups are still there.\n{}", a().v.folder), MB_ICONINFORMATION);
        } else if a().v.folder.is_empty() || !a().v.has_password() { a().set_folder(owner) } else { a().v.on = true; a().back_now(owner); a().save(); }
    }
    /// 어디에 백업할지 묻는다. 드라이브가 여럿이면 저마다 단추로 보인다.
    fn ask_folder(&mut self, owner: HWND) -> Option<PathBuf> {
        let found = App::drives();
        let mut what: Vec<String> = found.iter().map(|p| { let l = label(p); let who = l.split(" - ").next().filter(|s| s.contains('@')).unwrap_or(""); tf!("구글 드라이브 {}  {who}", "Google Drive {}  {who}", p.display().to_string().chars().take(2).collect::<String>()).trim().to_string() }).collect();
        what.push(t("다른 폴더 고르기...", "Choose another folder...").into());
        let say = if found.is_empty() { t("백업을 어디에 둘까요?\n\n구글 드라이브를 찾지 못했습니다. 드라이브 앱이 켜져 있는지 보시거나 다른 폴더를 골라 주세요.", "Where should backups go?\n\nGoogle Drive was not found. Check that the Drive app is running, or choose another folder.") } else { t("백업을 어디에 둘까요?\n\n드라이브를 고르면 그 안에 「심플메모 백업」 폴더를 만듭니다. 메모가 바뀐 날마다 비밀번호로 잠근 파일을 하나씩 두고, 오래된 것은 솎아 냅니다.", "Where should backups go?\n\nIf you choose a drive, a “Simple Memo Backup” folder is made there. Each day your notes change, one password-locked file is saved, and old ones are thinned out.") };
        let i = choose(owner, t("드라이브 백업", "Backup"), say, &what)?;
        match found.get(i) { Some(d) => Some(d.join(t("심플메모 백업", "Simple Memo Backup"))), None => unsafe { modal(|| pick::folder(owner, t("백업을 둘 폴더 고르기", "Choose a folder for backups"))) }.map(PathBuf::from) }
    }
    fn set_folder(&mut self, owner: HWND) {
        let Some(to) = a().ask_folder(owner) else { return };
        if !a().v.has_password() && !a().new_password(owner, &tf!("백업할 곳: {}\n\n백업은 비밀번호로 잠가 둡니다. 다른 컴퓨터에서 되찾을 때 이 비밀번호가 필요합니다.", "Backups go to: {}\n\nBackups are locked with a password. You will need it to restore them on another computer.", to.display()), true) { say(owner, t("비밀번호를 정하지 않아 백업을 켜지 않았습니다. 메모는 이 컴퓨터에만 저장합니다.", "Backup was not turned on because no password was set. Notes are saved on this computer only."), MB_ICONINFORMATION); return }
        let was = (std::mem::replace(&mut a().v.folder, to.display().to_string()), std::mem::replace(&mut a().v.on, true));
        if a().back_up(true, true) { a().save(); say(owner, &tf!("첫 백업을 만들었습니다. 앞으로 메모가 바뀐 날마다 하나씩 저절로 만듭니다.\n\n{}", "Your first backup is made. From now on, one is made each day your notes change.\n\n{}", to.display()), MB_ICONINFORMATION); }
        else { let e = std::mem::take(&mut a().back_trouble); (a().v.folder, a().v.on) = was; a().list.refresh(); say(owner, &tf!("그 폴더에는 백업하지 못했습니다.\n\n{e}", "Could not back up to that folder.\n\n{e}"), MB_ICONWARNING); }
    }
    fn back_now(&mut self, owner: HWND) {
        if !a().v.on { return a().toggle(owner) }
        if a().back_up(true, true) { say(owner, &tf!("백업했습니다. 앞으로 메모가 바뀐 날마다 하나씩 저절로 만듭니다.\n\n{}", "Backup made. From now on, one is made each day your notes change.\n\n{}", a().v.folder), MB_ICONINFORMATION); } else { say(owner, &tf!("지금은 백업하지 못했습니다. 켜 둔 동안 10분마다 다시 해 봅니다.\n\n{}\n{}", "Could not back up now. It is tried again every 10 minutes while the program runs.\n\n{}\n{}", a().back_trouble, a().v.folder), MB_ICONWARNING); }
    }
    fn fresh_backups(&mut self, owner: HWND) {
        if !a().v.on { return a().toggle(owner) }
        let all = backup::everything(&PathBuf::from(&a().v.folder));
        if say(owner, &tf!("이 폴더에 있는 심플메모 백업 {}개를 모두 지우고, 지금 메모로 하나를 새로 만듭니다. 지운 메모함도 비웁니다.\n\n{}\n\n지운 백업은 구글 드라이브의 휴지통에 남을 수 있습니다. 거기서도 비워야 완전히 없어집니다. 계속할까요?", "All Simple Memo backups in this folder ({}) will be deleted and one new backup made from your current notes. Deleted notes are also removed for good.\n\n{}\n\nDeleted backups may stay in the trash of Google Drive until you empty it. Continue?", all.len(), a().v.folder), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) != IDYES { return }
        // 지운 메모가 새 백업에 다시 들어가지 않게 한다.
        a().v.memos.retain(|m| m.gone == 0);
        // 새것을 먼저 만들고, 잘 되었을 때만 옛것을 지운다. 이름표를 바꿔 오늘 것과 섞이지 않게 한다.
        let was = a().v.tag;
        a().v.tag = was.wrapping_add(1);
        if !a().back_up(true, true) { a().v.tag = was; a().save(); say(owner, &tf!("새 백업을 만들지 못해 옛 백업을 그대로 두었습니다.\n\n{}", "A new backup could not be made, so the old ones were kept.\n\n{}", a().back_trouble), MB_ICONWARNING); return }
        let left = all.iter().filter(|p| std::fs::remove_file(p).is_err()).count();
        if a().save() { a().spared = false; a().save(); }
        say(owner, &if left == 0 { tf!("옛 백업 {}개를 지우고 새로 하나를 만들었습니다.", "Old backups deleted ({}) and one new backup made.", all.len()) } else { tf!("새 백업을 만들었지만 옛 백업 {left}개를 지우지 못했습니다. 폴더에서 직접 지워 주세요.", "A new backup was made, but some old ones ({left}) could not be deleted. Please delete them in the folder.") }, MB_ICONINFORMATION);
    }
    fn restore(&mut self, owner: HWND) {
        let Some(p) = file(owner, &a().v.folder) else { return };
        let Ok(b) = std::fs::read(&p) else { say(owner, t("그 파일을 읽지 못했습니다.", "Could not read that file."), MB_ICONWARNING); return };
        let mut text = t("백업을 만들 때 쓰던 비밀번호를 적어 주세요.", "Enter the password that was in use when the backup was made.");
        let from = loop {
            let Some(p) = ask(owner, t("백업에서 되찾기", "Restore from backup"), text, &[t("백업의 비밀번호", "Backup password")]) else { return };
            match Vault::open_with(&b, &p[0]) { Ok(v) => break v, Err(Bad::WrongPassword) => text = t("비밀번호가 맞지 않습니다. 비밀번호를 바꾸기 전의 백업이면 옛 비밀번호로 열립니다.", "Wrong password. If you changed your password after this backup was made, use the old one."), Err(e) => { say(owner, &tf!("백업을 열지 못했습니다.\n\n{}", "Could not open the backup.\n\n{}", tell(e)), MB_ICONWARNING); return } }
        };
        // 비밀 메모는 이곳의 열쇠로 다시 잠가야 하므로 먼저 연다.
        if a().v.has_password() && from.memos.iter().any(|m| m.is_secret() && m.gone == 0) && !a().unlock(owner) { return }
        a().collect();
        let (n, back, skip) = a().v.merge(&from, now());
        a().save();
        list::show();
        let mut s = if n + back == 0 { t("백업에 있는 메모가 이미 모두 있어 더한 것이 없습니다.", "Every note in the backup is already here. Nothing was added.").to_string() } else { tf!("메모 {}개를 되찾았습니다. 지금 있던 메모는 그대로입니다.", "Notes restored: {}. Your current notes are unchanged.", n + back) };
        if skip > 0 { s += &tf!("\n\n비밀 메모 {skip}개는 잠겨 있어 더하지 못했습니다.", "\n\nSecret notes that stayed locked and were not added: {skip}."); }
        say(a().list.w, &s, MB_ICONINFORMATION);
    }

    // ── 메모 ──
    pub fn new_note(&mut self, from: HWND) {
        let (at, color) = note::place(from);
        let i = a().v.add("", at, color, now());
        let id = a().v.memos[i].id;
        note::open(id, true);
        a().soon();
    }
    pub fn delete(&mut self, id: u64) {
        a().collect();
        let Some(i) = a().v.find(id) else { return };
        let empty = a().v.read(i).is_some_and(|t| t.trim().is_empty());
        let was = a().v.memos[i].open;
        let m = &mut a().v.memos[i];
        (m.gone, m.open) = (now(), false);
        a().v.changed = now();
        if empty { a().v.memos.remove(i); } else { a().undo = Some((id, was, Instant::now())) }
        note::shut(id);
        a().save();
        // 마지막 창의 메모를 지웠으면 끝내지 않고 목록을 낸다. 되살리는 말이 거기에 있다.
        if !empty && a().notes.is_empty() && !a().list.shown() { return list::show() }
        a().leave();
    }
    /// 방금 지운 메모. 얼마 지나면 없다.
    pub fn undoing(&self) -> Option<(u64, bool)> { a().undo.filter(|u| u.2.elapsed().as_secs() < 20).map(|u| (u.0, u.1)) }
    /// 보이는 창이 없으면 끝낸다.
    pub fn leave(&mut self) { if a().notes.is_empty() && !a().list.shown() { quit() } }
    fn about(&mut self, owner: HWND) {
        let r = unsafe { modal(|| about::show(owner, about::About {
            app: KIT,
            what: t("치면 저절로 저장되는 메모.\r\n디스크에는 암호화된 것만 남깁니다.", "Notes that save themselves as you type.\r\nOnly encrypted data is written to disk."),
            license: include_str!("../LICENSE"),
            parts: t("함께 든 부품\n\nargon2, chacha20poly1305, blake2 — RustCrypto\ngetrandom, zeroize, typenum, cfg-if\nwindows-sys — Microsoft\n\n모두 MIT 또는 Apache 2.0 입니다. 전문은 같은 폴더의 THIRD-PARTY.txt 에 있습니다.\n\n암호: XChaCha20-Poly1305, Argon2id, 윈도 DPAPI", "Included components\n\nargon2, chacha20poly1305, blake2 — RustCrypto\ngetrandom, zeroize, typenum, cfg-if\nwindows-sys — Microsoft\n\nAll under MIT or Apache 2.0. The full texts are in THIRD-PARTY.txt in the same folder.\n\nEncryption: XChaCha20-Poly1305, Argon2id, Windows DPAPI"),
            saved: settings::load().update,
            found: a().news.clone(),
        })) };
        settings::change(|s| s.update = r.saved);
        a().news = r.found;
        a().list.relabel();
        if r.replaced {
            match update::restart(&["/list"]) { Ok(()) => quit(), Err(_) => { say(owner, t("새 버전으로 바꿨습니다. 프로그램을 끝냈다가 다시 켜 주세요.", "Updated to the new version. Please quit the program and start it again."), MB_ICONINFORMATION); } }
        }
    }
    pub fn command(&mut self, c: usize, owner: HWND, id: u64) {
        let owner = if windows().contains(&owner) { owner } else { null_mut() };
        match c {
            NEW => a().new_note(owner),
            LIST => list::show(),
            SEARCH => list::show(),
            BIG | SMALL => { a().v.size = if c == BIG { a().v.size + 1 } else { a().v.size - 1 }.clamp(8, 32); for n in &mut a().notes { n.refont() } a().soon() }
            LOCK => if a().v.is_open() { a().lock() } else { a().unlock(owner); },
            QUIT => quit(),
            BACK_UP => a().back_now(owner), FOLDER => a().set_folder(owner), RESTORE => a().restore(owner), FRESH => a().fresh_backups(owner),
            TOGGLE => a().toggle(owner),
            PASSWORD => a().change_password(owner),
            AUTO => { auto_start(Some(!auto_start(None))); }
            ABOUT => a().about(owner),
            LANG => { let to = lang::other().1; settings::change(|s| s.lang = to.into()); lang::set(to); for n in &mut a().notes { n.refont() } for n in &a().notes { note::retitle(n.id) } a().list.relabel(); a().redraw() }
            _ => {}
        }
        if c >= COLOR { if let Some(i) = a().v.find(id) { a().v.memos[i].color = (c - COLOR) as u8; if let Some(n) = a().notes.iter_mut().find(|n| n.id == id) { n.lay() } a().soon() } return }
        match c {
            DELETE => a().delete(id),
            TOP => if let Some(i) = a().v.find(id) { a().v.memos[i].top ^= true; note::raise(id); a().soon() },
            SECRET => {
                a().collect();
                if !a().unlock(owner) { return }
                if let Some(i) = a().v.find(id) { let on = !a().v.memos[i].is_secret(); a().v.set_secret(i, on, now());
                    // 앞선 파일에 비밀번호 없이 열리는 옛 글이 남지 않게 한 번 더 쓴다.
                    if a().save() { a().spared = false; a().save(); } note::retitle(id); for n in &mut a().notes { n.lay() } a().redraw() }
            }
            OPEN => note::open(id, true),
            PIN => if let Some(i) = a().v.find(id) { a().v.memos[i].pin ^= true; a().save(); },
            UNDELETE => if let Some(i) = a().v.find(id) { a().v.memos[i].gone = 0; a().v.changed = now(); a().undo = None; a().save(); },
            UNDO => if let Some((id, open)) = a().undoing() { a().command(UNDELETE, owner, id); if open { note::open(id, true) } },
            ERASE => if say(owner, t("이 메모를 완전히 지웁니다. 되돌릴 수 없습니다.\n(전에 만든 백업에는 남아 있을 수 있습니다.)", "This note will be deleted for good. This cannot be undone.\n(It may still be in earlier backups.)"), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES {
                a().v.memos.retain(|m| m.id != id);
                a().v.changed = now();
                if a().save() { a().spared = false; a().save(); }
            },
            _ => {}
        }
    }
}

pub fn tell(e: Bad) -> &'static str {
    match e {
        Bad::Broken => t("심플메모 파일이 아니거나 망가졌습니다.", "This is not a Simple Memo file, or it is damaged."), Bad::Newer => t("더 새 버전의 심플메모가 만든 파일입니다.", "This file was made by a newer version of Simple Memo."), Bad::NoPassword => t("비밀번호 없이 만든 파일이라 다른 곳에서는 열 수 없습니다.", "This file was made without a password and cannot be opened elsewhere."),
        Bad::NeedPassword(_) => t("이 윈도 계정으로 만든 파일이 아닙니다.", "This file was not made with this Windows account."), Bad::WrongPassword => t("비밀번호가 맞지 않습니다.", "Wrong password."), Bad::Locked => t("비밀 메모가 잠겨 있습니다.", "Secret notes are locked."), Bad::System => t("윈도의 암호 기능이 대답하지 않습니다.", "Windows encryption does not respond."),
    }
}
/// 드라이브의 이름. 구글 드라이브는 여기에 계정이 적혀 있어 둘을 구별할 수 있다.
fn label(p: &std::path::Path) -> String {
    unsafe {
        let mut b = [0u16; 261];
        let root = wide(&format!("{}\\", p.display().to_string().chars().take(2).collect::<String>()));
        if windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW(root.as_ptr(), b.as_mut_ptr(), 261, null_mut(), null_mut(), null_mut(), null_mut(), 0) == 0 { return String::new() }
        String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])
    }
}
/// 백업 파일 고르기
fn file(owner: HWND, dir: &str) -> Option<PathBuf> {
    unsafe {
        let mut b = vec![0u16; 2000];
        let (kinds, dir) = (wide(t("심플메모 백업 (*.smemo)\0*.smemo\0모든 파일\0*.*\0", "Simple Memo backup (*.smemo)\0*.smemo\0All files\0*.*\0")), wide(dir));
        let mut o: OPENFILENAMEW = std::mem::zeroed();
        o.lStructSize = size_of::<OPENFILENAMEW>() as u32; o.hwndOwner = owner; o.lpstrFilter = kinds.as_ptr(); o.lpstrFile = b.as_mut_ptr(); o.nMaxFile = b.len() as u32;
        o.lpstrTitle = tw!("되찾을 백업 고르기", "Choose a backup to restore"); if dir.len() > 1 { o.lpstrInitialDir = dir.as_ptr() }
        o.Flags = OFN_EXPLORER | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | OFN_FILEMUSTEXIST;
        use std::os::windows::ffi::OsStringExt;
        (modal(|| GetOpenFileNameW(&mut o)) != 0).then(|| std::ffi::OsString::from_wide(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).into())
    }
}
/// 윈도를 켤 때 함께 켜기. `set` 이 없으면 지금 상태만 본다.
pub fn auto_start(set: Option<bool>) -> bool {
    unsafe {
        let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let mine = format!("\"{}\" /quiet", std::env::current_exe().unwrap_or_default().display());
        match set {
            Some(true) => { let v = wide(&mine); RegSetKeyValueW(HKEY_CURRENT_USER, key, w!("SimpleMemo"), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2) == 0 }
            Some(false) => { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, w!("SimpleMemo")); false }
            None => { let mut n = 0; RegGetValueW(HKEY_CURRENT_USER, key, w!("SimpleMemo"), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut n) == 0 }
        }
    }
}

/// 저장하고 백업하고 끝낸다. 창은 켰을 때 다시 나오게 열린 것으로 적어 둔다.
pub fn quit() {
    unsafe {
        let a = a();
        while !a.save() { if say(null_mut(), &tf!("메모를 저장하지 못했습니다. 끝내면 마지막에 친 글을 잃습니다.\n\n{}", "Your notes could not be saved. If you quit, the last thing you typed is lost.\n\n{}", a.trouble), MB_RETRYCANCEL | MB_ICONWARNING) != IDRETRY { if a.notes.is_empty() && !a.list.shown() { list::show() } return } }
        for w in windows() { ShowWindow(w, SW_HIDE); }
        // 이름을 지워, 마지막 백업을 하는 동안 다시 켠 것이 이 창에 맡기고 끝나지 않고 기다리게 한다.
        SetWindowTextW(a.main, w!(""));
        if a.need_backup() && a.back_up(true, true) { a.save(); }
        KillTimer(a.main, SAVE);
        a.v.close();
        PostQuitMessage(0);
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if APP.is_null() { return DefWindowProcW(h, m, wp, lp) }
    match m {
        WM_TIMER if wp == SAVE => { a().save(); }
        WM_TIMER if wp == TICK => {
            if a().undo.is_some() && a().undoing().is_none() { a().undo = None; a().redraw() }
            if a().v.is_open() && a().touched.elapsed() >= secs("SIMPLE_MEMO_LOCK", 600) { a().lock() }
            if MODAL > 0 { return 0 }
            // 며칠씩 켜 두는 프로그램이라 켤 때만이 아니라 날이 바뀔 때마다 본다.
            let today = update::today();
            if a().asked != today { a().asked = today; if settings::load().update.due(settings::test()) { about::daily(KIT, h, WM_NEWS) } }
            if a().need_backup() && !a().backing && a().back_try.is_none_or(|t| t.elapsed() >= secs("SIMPLE_MEMO_BACKUP", 600)) { a().back_up(false, false); }
        }
        // 두 번째로 켠 것이 보낸다.
        SHOW => if MODAL == 0 { list::show() },
        WM_NEWS => if let Some(r) = about::daily_found() { settings::change(|s| s.update.learn(&r)); a().news = r; a().list.relabel() },
        BACKED => { let r = Box::from_raw(lp as *mut Result<(), String>); a().backed(wp as i64, *r); }
        WM_WTSSESSION_CHANGE if wp as u32 == WTS_SESSION_LOCK => a().lock(),
        WM_POWERBROADCAST if wp as u32 == PBT_APMSUSPEND => { a().save(); a().lock() }
        WM_QUERYENDSESSION => { a().save(); return 1 }
        WM_ENDSESSION => { if wp != 0 { a().save(); } }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

/// 메모 파일을 연다. 읽지 못했을 때 새 파일로 덮는 일이 없게, 없을 때만 새로 만든다.
fn load(dir: &std::path::Path) -> Option<Vault> {
    let (to, prev) = (dir.join("memo.dat"), dir.join("memo.prev"));
    let stop = |s: &str| { say(null_mut(), &tf!("{s}\n\n파일은 건드리지 않았습니다.\n{}", "{s}\n\nThe file was not touched.\n{}", to.display()), MB_ICONWARNING); None };
    let b = match std::fs::read(&to) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !prev.exists() => return match Vault::new() { Ok(v) => Some(v), Err(e) => stop(tell(e)) },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(e) => return stop(&tf!("메모 파일을 읽지 못했습니다. ({e})", "Could not read the notes file. ({e})")),
    };
    match Vault::open(&b) {
        Ok(v) => Some(v),
        Err(Bad::NeedPassword(true)) => {
            let mut text = t("윈도 계정이 바뀌어 저절로 열 수 없습니다. 심플메모의 비밀번호를 적어 주세요.", "The Windows account has changed, so your notes cannot open by themselves. Enter your Simple Memo password.");
            loop {
                let p = ask(null_mut(), t("메모 열기", "Open notes"), text, &[t("비밀번호", "Password")])?;
                match Vault::open_with(&b, &p[0]) { Ok(v) => return Some(v), Err(Bad::WrongPassword) => text = t("비밀번호가 맞지 않습니다. 다시 적어 주세요.", "Wrong password. Please try again."), Err(e) => return stop(tell(e)) }
            }
        }
        Err(Bad::Broken) => match std::fs::read(&prev).ok().and_then(|b| Vault::open(&b).ok()) {
            Some(v) => {
                if !b.is_empty() && std::fs::rename(&to, dir.join(format!("memo.broken-{}", now()))).is_err() { return stop(t("메모 파일이 망가졌습니다.", "The notes file is damaged.")) }
                say(null_mut(), t("메모 파일이 망가져, 지난번에 켰을 때의 메모를 열었습니다. 망가진 파일은 옆에 남겨 두었습니다.", "The notes file is damaged, so your notes from the previous session were opened. The damaged file was kept next to it."), MB_ICONWARNING);
                Some(v)
            }
            None => stop(t("메모 파일이 망가져 열 수 없습니다. 백업이 있으면 이 파일을 다른 곳으로 옮긴 뒤 「백업에서 되찾기」를 쓰세요.", "The notes file is damaged and cannot be opened. If you have a backup, move this file elsewhere and use “Restore from backup”.")),
        },
        Err(e) => stop(tell(e)),
    }
}

fn main() {
    unsafe {
        // 멈췄을 때 메모리 속의 글이 오류 보고에 실리지 않게 한다.
        WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP);
        let mut args: Vec<_> = std::env::args_os().skip(1).collect();
        update::after(&mut args);
        lang::set(&settings::load().lang);
        let dir = settings::dir();
        // `/quiet` 는 윈도와 함께 켜질 때, `/list` 는 새 메모 없이 목록부터 낼 때
        let (quiet, only) = (args.iter().any(|s| s == "/quiet"), args.iter().any(|s| s == "/list"));
        // 둘이 한 파일에 쓰지 않게 하나만 켠다.
        let title = wide(&dir.display().to_string());
        let once = CreateMutexW(null(), 0, wide(&format!("SimpleMemo {}", dir.display().to_string().replace('\\', "/"))).as_ptr());
        loop {
            let r = WaitForSingleObject(once, 0);
            if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED { break }
            let w = FindWindowW(w!("SimpleMemoMain"), title.as_ptr());
            if !w.is_null() {
                if quiet { return }
                let mut pid = 0;
                GetWindowThreadProcessId(w, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(w, SHOW, 0, 0);
                return;
            }
            // 앞의 것이 마지막 백업을 하는 중이다.
            Sleep(100);
        }
        if let Err(e) = std::fs::create_dir_all(&dir) { say(null_mut(), &tf!("메모를 둘 폴더를 만들지 못했습니다. ({e})\n{}", "Could not make the folder for your notes. ({e})\n{}", dir.display()), MB_ICONWARNING); return }
        // 메뉴를 어둡게
        let ux = LoadLibraryW(w!("uxtheme.dll"));
        if let Some(f) = GetProcAddress(ux, 135 as _) { std::mem::transmute::<_, unsafe extern "system" fn(i32) -> i32>(f)(2); }
        LoadLibraryW(w!("msftedit.dll"));
        let Some(mut v) = load(&dir) else { return };
        v.tidy(now());
        let h = GetModuleHandleW(null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = Some(proc); c.hInstance = h; c.lpszClassName = w!("SimpleMemoMain");
        RegisterClassW(&c);
        let main = CreateWindowExW(WS_EX_TOOLWINDOW, w!("SimpleMemoMain"), title.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), h, null());
        APP = Box::into_raw(Box::new(App { dir, v, main, notes: vec![], list: list::List::default(), waiting: false, trouble: String::new(), back_trouble: String::new(), undo: None, spared: false, touched: Instant::now(), backing: false, back_try: None, news: None, asked: String::new() }));
        WTSRegisterSessionNotification(main, NOTIFY_FOR_THIS_SESSION);
        SetTimer(main, TICK, 1000, None);
        note::class(); list::class();
        KIT.clean();
        if a().v.memos.is_empty() && !quiet && !only { a().new_note(null_mut()) }
        let ids: Vec<u64> = a().v.memos.iter().filter(|m| m.open && m.gone == 0).map(|m| m.id).collect();
        for id in ids { note::open(id, false) }
        if a().notes.is_empty() && quiet { return }
        if a().notes.is_empty() || only { list::show() }
        // 백업이 오래 안 되면 켤 때 한 번 알린다.
        if a().need_backup() && a().v.backed > 0 && now() - a().v.backed > 3 * 86400 && !a().back_up(true, true) {
            say(null_mut(), &tf!("{} 뒤로 백업하지 못했습니다. 구글 드라이브가 켜져 있는지 보아 주세요.\n\n{}\n{}", "No backup has been made since {}. Please check that Google Drive is running.\n\n{}\n{}", when(a().v.backed), a().back_trouble, a().v.folder), MB_ICONWARNING);
        }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == WM_KEYDOWN && MODAL == 0 && keys(&m) { continue }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
/// 어느 창에서나 듣는 단축키
unsafe fn keys(m: &MSG) -> bool {
    let root = GetAncestor(m.hwnd, GA_ROOT);
    if !windows().contains(&root) || GetKeyState(VK_CONTROL as i32) >= 0 || GetKeyState(VK_MENU as i32) < 0 { return false }
    let id = a().notes.iter().find(|n| n.w == root).map_or(0, |n| n.id);
    let c = match m.wParam as u16 {
        0x4E => NEW, 0x4C => LOCK, 0x46 => SEARCH, 0xBB | VK_ADD => BIG, 0xBD | VK_SUBTRACT => SMALL,
        0x53 => { a().save(); return true }
        0x57 => { PostMessageW(root, WM_CLOSE, 0, 0); return true }
        _ => return false,
    };
    // 비밀 메모가 하나도 없으면 Ctrl+L 은 아무 일도 하지 않는다.
    if c == LOCK && !a().v.memos.iter().any(|m| m.is_secret()) { return true }
    a().command(c, root, id);
    true
}
