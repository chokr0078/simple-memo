//! 날짜별 백업: 하루에 하나, 오래된 것은 솎아 낸다.

use std::collections::BTreeSet;
use crate::lang::t;
use crate::tf;
use std::path::{Path, PathBuf};

/// 파일 이름의 머리. 화면의 말이 바뀌어도 앞서 만든 것을 알아보게 둘 다 읽는다.
const HEADS: [&str; 2] = ["심플메모 ", "Simple Memo "];

/// 날마다 7, 주마다 4, 달마다 12
const KEEP: [usize; 3] = [7, 4, 12];

/// 1970-01-01 부터 센 날 ↔ 연·월·일
pub fn to_days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (e, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    e * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * ((m + 9) % 12) + 2) / 5 + d - 1 - 719468
}
pub fn to_date(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let (e, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + e * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
fn named(head: &str, tag: u32, day: i64) -> String { let (y, m, d) = to_date(day); format!("{head}{y:04}-{m:02}-{d:02} {tag:08x}.smemo") }
pub fn name(tag: u32, day: i64) -> String { named(t(HEADS[0], HEADS[1]), tag, day) }
/// 우리가 붙인 이름이면 그 날. 조금이라도 다르면 없다.
pub fn day_of(tag: u32, file: &str) -> Option<i64> {
    let head = HEADS.into_iter().find(|h| file.starts_with(h))?;
    let d: Vec<i64> = file.strip_prefix(head)?.get(..10)?.split('-').map(|s| s.parse().ok()).collect::<Option<_>>()?;
    let day = to_days(*d.first()?, *d.get(1)?, *d.get(2)?);
    (named(head, tag, day) == file).then_some(day)
}
/// 남길 날들. 최근 것부터 날마다, 그 앞은 주마다, 그 앞은 달마다 마지막 것 하나.
pub fn keep(days: &BTreeSet<i64>) -> BTreeSet<i64> {
    let (mut out, mut weeks, mut months) = (BTreeSet::new(), vec![], vec![]);
    for d in days.iter().rev() {
        let (y, m, _) = to_date(*d);
        let (w, m) = ((d + 3).div_euclid(7), y * 12 + m);
        if out.len() < KEEP[0] { out.insert(*d); }
        else if weeks.contains(&w) || months.contains(&m) {}
        else if weeks.len() < KEEP[1] { weeks.push(w); out.insert(*d); }
        else if months.len() < KEEP[2] { months.push(m); out.insert(*d); }
    }
    out
}
fn list(dir: &Path, tag: u32) -> Vec<(i64, PathBuf)> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((day_of(tag, e.file_name().to_str()?)?, e.path()))).collect()
}
/// 백업을 쓰고, 다시 읽어 확인한 다음에만 오래된 것을 지운다. 지우는 것은 이 컴퓨터가 만든 이름의 파일뿐이다.
pub fn run(dir: &Path, tag: u32, day: i64, bytes: &[u8]) -> Result<PathBuf, String> {
    // 끝낼 때의 백업이 돌고 있던 백업과 겹치지 않게 차례로 한다.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock();
    // 드라이브가 꺼져 있으면 폴더를 새로 만들지 않고 알린다.
    let up = dir.parent().filter(|p| p.is_dir());
    if !dir.is_dir() {
        if up.is_none() { return Err(t("백업 폴더가 없습니다", "the backup folder is missing").into()) }
        std::fs::create_dir(dir).map_err(|e| tf!("백업 폴더를 만들지 못했습니다({e})", "could not make the backup folder ({e})"))?;
    }
    let to = dir.join(name(tag, day));
    crate::vault::put(&to, bytes).map_err(|e| tf!("백업을 쓰지 못했습니다({e})", "could not write the backup ({e})"))?;
    if std::fs::read(&to).ok().as_deref() != Some(bytes) { return Err(t("쓴 백업을 다시 읽으니 다릅니다", "the backup reads back differently").into()) }
    let all = list(dir, tag);
    let stay = keep(&all.iter().map(|x| x.0).collect());
    for (d, p) in all { if d != day && !stay.contains(&d) { let _ = std::fs::remove_file(p); } }
    Ok(to)
}
/// 폴더 안의 심플메모 백업 모두(다른 컴퓨터가 만든 것도)
pub fn everything(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "smemo") && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| HEADS.iter().any(|h| n.starts_with(h))) && std::fs::read(p).is_ok_and(|b| crate::vault::is_ours(&b)))
        .collect()
}
