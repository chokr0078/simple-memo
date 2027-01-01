use crate::backup::*;
use crate::vault::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

const PW: &str = "바다와 등대 2026";
fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("simple-memo-test-{}", std::process::id())).join(n); std::fs::create_dir_all(&d).unwrap(); d }
fn sample(pw: bool) -> Vault {
    let mut v = Vault::new().unwrap();
    v.add("장보기\n사과와 우유", [10, 20, 300, 300], 1, 100);
    let k = v.add("금고 번호는 아무도 모른다", [-900, 20, 300, 300], 2, 200);
    if pw { v.set_password(PW).unwrap(); assert!(v.set_secret(k, true, 300)); }
    v
}
fn texts(v: &Vault) -> Vec<Option<String>> { (0..v.memos.len()).map(|i| v.read(i).map(|t| t.to_string())).collect() }
fn has(b: &[u8], s: &str) -> bool { let u: Vec<u8> = s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect(); b.windows(s.len()).any(|w| w == s.as_bytes()) || b.windows(u.len()).any(|w| w == u) }

/// 저장했다 열면 그대로고, 파일에 글이 드러나지 않는다.
#[test] fn round() {
    let mut v = sample(true);
    v.memos[0].top = true; v.memos[1].pin = true; v.memos[1].open = false; v.folder = r"X:\drive\심플메모 백업".into(); v.list = [-5, 6, 700, 800]; v.note = [410, 420]; v.on = true; v.size = 14; v.backed = 5;
    let b = v.bytes(false);
    for s in ["장보기", "사과", "금고", "심플메모 백업"] { assert!(!has(&b, s), "{s}") }
    let mut o = Vault::open(&b).unwrap();
    assert_eq!((&o.memos, &o.folder, (o.list, o.note), o.on, o.size, o.changed, o.backed, o.tag), (&v.memos, &v.folder, ([-5, 6, 700, 800], [410, 420]), true, 14, v.changed, 5, v.tag));
    // 윈도 로그인만으로는 비밀 메모가 열리지 않는다.
    assert_eq!(texts(&o), [Some("장보기\n사과와 우유".into()), None]);
    assert!(!o.is_open() && !o.write(1, "덮어쓰기", 9) && !o.set_secret(1, false, 9));
    assert_eq!(o.unlock("바다와 등대 2027"), Err(Bad::WrongPassword));
    assert_eq!(texts(&o)[1], None);
    o.unlock(PW).unwrap();
    assert_eq!(texts(&o)[1].as_deref(), Some("금고 번호는 아무도 모른다"));
    assert!(o.write(1, "새 번호", 400));
    o.close();
    assert_eq!(texts(&o)[1], None);
    let mut o = Vault::open(&o.bytes(false)).unwrap();
    o.unlock(PW).unwrap();
    assert_eq!(texts(&o)[1].as_deref(), Some("새 번호"));
    // 같은 내용을 두 번 저장해도 암호문이 다르다.
    assert_ne!(v.bytes(false), v.bytes(false));
}

/// 처음에는 이 컴퓨터에만 저장한다.
#[test] fn local_first() { let v = Vault::new().unwrap(); assert!(!v.on && v.folder.is_empty() && !v.has_password()); }

/// 비밀번호를 정하기 전에도 쓸 수 있다. 다른 곳에서는 열 수 없다고 알린다.
#[test] fn without_password() {
    let v = sample(false);
    assert_eq!(texts(&Vault::open(&v.bytes(false)).unwrap()), texts(&v));
    assert!(matches!(Vault::open_with(&v.bytes(false), PW), Err(Bad::NoPassword)));
    assert!(matches!(Vault::open(&v.bytes(true)), Err(Bad::NeedPassword(false))));
}

/// 백업은 윈도 상자 없이 비밀번호로만 열린다.
#[test] fn backup_opens_with_password() {
    let v = sample(true);
    let b = v.bytes(true);
    assert!(matches!(Vault::open(&b), Err(Bad::NeedPassword(true))));
    assert!(matches!(Vault::open_with(&b, "틀린 비밀번호"), Err(Bad::WrongPassword)));
    let o = Vault::open_with(&b, PW).unwrap();
    assert_eq!(texts(&o), texts(&v));
    // 되찾은 것은 이 컴퓨터에서 비밀번호 없이 켜진다.
    assert_eq!(texts(&Vault::open(&o.bytes(false)).unwrap())[0], texts(&v)[0]);
}

/// 한 바이트라도 바뀌거나 잘리면 열지 않는다. 멈추거나 죽지도 않는다.
#[test] fn damaged() {
    let v = sample(true);
    let b = v.bytes(false);
    for i in 0..b.len() { let mut c = b.clone(); c[i] ^= 1; assert!(Vault::open(&c).is_err(), "{i}"); }
    for n in 0..b.len() { assert!(Vault::open(&b[..n]).is_err(), "{n}"); }
    assert!(Vault::open(&[&b[..], b"x"].concat()).is_err());
    // 비밀번호로 열 때도 값을 꾸민 상자는 받지 않는다. Argon2 를 돌리므로 몇 곳만 본다.
    let c = v.bytes(true);
    for i in (0..c.len()).step_by(37) { let mut c = c.clone(); c[i] ^= 0x80; assert!(Vault::open_with(&c, PW).is_err(), "{i}"); }
    let mut n = b.clone(); n[6] = 2;
    assert!(matches!(Vault::open(&n), Err(Bad::Newer)));
}

/// 비밀번호를 바꾸면 새 파일은 새 비밀번호로만 열리고 글은 그대로다.
#[test] fn change_password() {
    let mut v = sample(true);
    let (old, was) = (v.bytes(true), texts(&v));
    v.close();
    assert_eq!(v.set_password("새 비밀번호 1234"), Err(Bad::Locked));
    v.unlock(PW).unwrap();
    v.set_password("새 비밀번호 1234").unwrap();
    assert_eq!(texts(&v), was);
    let b = v.bytes(true);
    assert!(matches!(Vault::open_with(&b, PW), Err(Bad::WrongPassword)));
    assert_eq!(texts(&Vault::open_with(&b, "새 비밀번호 1234").unwrap()), was);
    assert_eq!(texts(&Vault::open_with(&old, PW).unwrap()), was);
}

/// 백업에서 되찾기: 새 컴퓨터, 지운 것, 고친 것, 두 번 하기, 비밀번호가 다른 곳
#[test] fn restore() {
    let v = sample(true);
    let from = Vault::open_with(&v.bytes(true), PW).unwrap();
    let mut new = Vault::new().unwrap();
    new.add("새 컴퓨터의 메모", [0; 4], 0, 1);
    assert_eq!(new.merge(&from, 1000), (2, 0, 0));
    assert_eq!(texts(&new).iter().flatten().count(), 3);
    assert!(new.memos[2].is_secret() && !new.memos[1].open);
    let mut again = Vault::open(&new.bytes(false)).unwrap();
    again.unlock(PW).unwrap();
    assert_eq!(texts(&again), texts(&new));
    assert_eq!(new.merge(&from, 1000), (0, 0, 0));
    // 지운 것은 되살리고, 고친 것은 덮지 않고 따로 더한다.
    let mut a = Vault::open(&v.bytes(false)).unwrap();
    a.memos[0].gone = 500;
    assert_eq!(a.merge(&from, 1000), (0, 1, 1), "잠겨 있으면 비밀 메모는 건너뛰었다고 알린다");
    a.unlock(PW).unwrap();
    a.write(1, "고친 번호", 600);
    assert_eq!(a.merge(&from, 1000), (1, 0, 0));
    assert_eq!(a.merge(&from, 1000), (0, 0, 0));
    assert_eq!(texts(&a), [Some("장보기\n사과와 우유".into()), Some("고친 번호".into()), Some("금고 번호는 아무도 모른다".into())]);
    assert!(a.memos[2].is_secret() && a.memos[1].id != a.memos[2].id);
    // 비밀번호가 다른 곳에 더하면 그곳의 열쇠로 다시 잠근다.
    let mut c = Vault::new().unwrap();
    c.set_password("다른 비밀번호 99").unwrap();
    assert_eq!(c.merge(&from, 1000), (2, 0, 0));
    assert_eq!(texts(&Vault::open_with(&c.bytes(true), "다른 비밀번호 99").unwrap()), texts(&from));
}

#[test] fn tidy() {
    let mut v = sample(true);
    let now = 100 * 86400;
    v.add("  \n", [0; 4], 0, 1); v.memos[2].open = false;
    v.add("", [0; 4], 0, 1);
    v.memos[0].gone = now - 31 * 86400; v.memos[1].gone = now - 29 * 86400;
    v.close();
    let keep = [v.memos[1].id, v.memos[3].id];
    v.tidy(now);
    assert_eq!(v.memos.iter().map(|m| m.id).collect::<Vec<_>>(), keep);
}

#[test] fn dates() {
    assert_eq!((to_days(1970, 1, 1), to_days(2000, 3, 1), to_days(2026, 12, 31)), (0, 11017, 20818));
    for d in -200000..200000 { let (y, m, n) = to_date(d); assert_eq!(to_days(y, m, n), d); }
    assert_eq!(name(0xA1, 20818), "심플메모 2026-12-31 000000a1.smemo");
    assert_eq!(day_of(0xA1, "심플메모 2026-12-31 000000a1.smemo"), Some(20818));
    for s in ["심플메모 2026-12-31 000000a2.smemo", "심플메모 2026-02-30 000000a1.smemo", "심플메모 2026-12-31 000000a1 (1).smemo", "심플메모 2026-12-31 000000a1.tmp", "심플메모", "메모.txt", "심플메모 가나다라마바사"] { assert_eq!(day_of(0xA1, s), None, "{s}") }
}

/// 삼 년을 날마다, 또 띄엄띄엄 백업해도 스물셋을 넘지 않고, 최근 7일과 여러 때의 사본이 늘 남는다.
#[test] fn thinning() {
    for every in [1, 2, 5, 17] {
        let mut have = BTreeSet::new();
        for d in (20000..21100).step_by(every) {
            have.insert(d);
            have = keep(&have);
            assert!(have.contains(&d) && have.len() <= 23, "{every} {}", have.len());
            assert_eq!(keep(&have), have, "다시 솎아도 그대로");
            if d > 20500 {
                let old = d - have.first().unwrap();
                assert!(old > 300, "{every} {d}: 가장 오래된 것이 {old}일 전");
                // 한 달 넘게 비는 곳이 없다.
                let v: Vec<_> = have.iter().collect();
                assert!(v.windows(2).all(|w| w[1] - w[0] <= 62), "{every} {d} {v:?}");
            }
        }
        if every == 1 { assert_eq!(have.iter().rev().take(7).copied().collect::<Vec<_>>(), (21093..21100).rev().collect::<Vec<_>>()) }
    }
}

/// 백업 폴더: 남의 파일은 건드리지 않고, 폴더가 사라지면 알린다.
#[test] fn folder() {
    let up = dir("드라이브"); let d = up.join("심플메모 백업");
    let v = sample(true);
    let b = v.bytes(true);
    run(&d, v.tag, 20000, &b).unwrap();
    std::fs::write(d.join("내 사진.jpg"), "사진").unwrap();
    std::fs::write(d.join("심플메모 메모.smemo"), "심플메모 파일이 아님").unwrap();
    std::fs::write(d.join(name(v.tag ^ 1, 19000)), &b).unwrap();
    for i in 1..60 { run(&d, v.tag, 20000 + i, &b).unwrap(); }
    let all: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert!(all.iter().any(|n| n == "내 사진.jpg") && all.iter().any(|n| n == "심플메모 메모.smemo") && all.contains(&name(v.tag ^ 1, 19000)) && !all.iter().any(|n| n.ends_with(".tmp")), "{all:?}");
    let ours = all.iter().filter(|n| day_of(v.tag, n).is_some()).count();
    assert!((8..=23).contains(&ours), "{ours}");
    assert_eq!(everything(&d).len(), ours + 1);
    assert_eq!(texts(&Vault::open_with(&std::fs::read(d.join(name(v.tag, 20059))).unwrap(), PW).unwrap()), texts(&v));
    assert!(run(&up.join("없는 드라이브").join("심플메모 백업"), v.tag, 20000, &b).is_err());
}

/// 쓰다 만 옆 파일이 있어도 옛 파일은 그대로 열린다.
#[test] fn half_written() {
    let p = dir("반").join("memo.dat");
    let v = sample(true);
    put(&p, &v.bytes(false)).unwrap();
    std::fs::write(p.with_extension("tmp"), b"SMEMO").unwrap();
    assert!(Vault::open(&std::fs::read(&p).unwrap()).is_ok());
    put(&p, &v.bytes(false)).unwrap();
    assert!(Vault::open(&std::fs::read(&p).unwrap()).is_ok() && !p.with_extension("tmp").exists());
}

/// 어느 말로 만든 백업이든 알아보고, 조금 다른 이름은 건드리지 않는다.
#[test] fn backup_names() {
    let day = to_days(2027, 1, 2);
    for (n, want) in [("심플메모 2027-01-02 0000002a.smemo", Some(day)), ("Simple Memo 2027-01-02 0000002a.smemo", Some(day)), ("Simple Memo 2027-1-2 0000002a.smemo", None), ("Simple Memo 2027-01-02 0000002b.smemo", None), ("Simple Memo 2027-01-02 0000002a (1).smemo", None), ("simple memo 2027-01-02 0000002a.smemo", None)] { assert_eq!(day_of(0x2a, n), want, "{n}") }
}
