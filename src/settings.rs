//! 메모 파일 옆의 「설정.txt」 — 고른 언어와 새 버전 확인. 메모의 내용과 상관없는 것만 두며, 잠그지 않는다.

use crate::update::Saved;
use std::path::PathBuf;

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub update: Saved,
    /// `ko`·`en`. 고른 적이 없으면 비어 있고 윈도 언어를 따른다.
    pub lang: String,
}

/// 시험으로 띄웠는가.
pub fn test() -> bool { std::env::var_os("SIMPLE_MEMO_DIR").is_some() }
/// 메모를 두는 폴더
pub fn dir() -> PathBuf { std::env::var_os("SIMPLE_MEMO_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("SimpleMemo")) }

pub fn load() -> Settings {
    let s = std::fs::read_to_string(dir().join("설정.txt")).unwrap_or_default();
    let get = |k: &str| s.lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix(k)).unwrap_or("").trim().to_string();
    Settings { update: Saved { daily: get("새 버전 확인=") != "끔", checked: get("확인한 날="), noticed: get("새 버전=") }, lang: get("언어=") }
}
/// 바뀐 것만 고쳐 적는다. 적지 못해도 메모는 그대로 쓴다.
pub fn change(f: impl FnOnce(&mut Settings)) {
    let old = load();
    let mut new = old.clone();
    f(&mut new);
    if new == old { return }
    let u = &new.update;
    let text = format!("새 버전 확인={}\r\n확인한 날={}\r\n새 버전={}\r\n언어={}\r\n", if u.daily { "켬" } else { "끔" }, u.checked, u.noticed, new.lang);
    let (to, tmp) = (dir().join("설정.txt"), dir().join("설정.tmp"));
    if std::fs::write(&tmp, text).is_err() || std::fs::rename(&tmp, to).is_err() { let _ = std::fs::remove_file(&tmp); }
}
