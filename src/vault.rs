//! 메모와 그것을 암호화해 담는 파일.
//!
//! 파일 하나(`memo.dat`, 백업은 `.smemo`)의 짜임: 머리글 | 열쇠 상자 | 암호문.
//! - 메모 모두를 무작위 열쇠 `data` 로 잠근다(XChaCha20-Poly1305). 저장할 때마다 새 논스를 쓴다.
//! - `data` 는 두 상자에 든다. ① 이 컴퓨터의 윈도 계정으로 잠근 것(DPAPI) — 켤 때 비밀번호를 묻지 않는다. 백업에는 넣지 않는다.
//!   ② 비밀번호로 잠근 것(Argon2id) — 백업을 다른 컴퓨터에서 열 때 쓴다.
//! - 비밀 메모의 글은 다른 열쇠 `secret` 으로 한 번 더 잠근다. `secret` 은 ② 에만 들어 있어 윈도에 로그인한 것만으로는 열리지 않는다.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use std::path::Path;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::*;
use zeroize::{Zeroize, Zeroizing};

pub type Key = Zeroizing<[u8; 32]>;
pub type Text = Zeroizing<String>;

const MAGIC: &[u8; 8] = b"SMEMO\0\x01\n";
/// 비밀번호 한 번을 맞혀 보는 데 드는 값: 메모리 64MB × 3번.
const COST: (u32, u32, u32) = (65536, 3, 1);
/// 지운 메모를 두는 날수
pub const TRASH_DAYS: i64 = 30;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Bad {
    /// 심플메모 파일이 아니거나 망가졌다
    Broken,
    /// 더 새 버전이 만든 파일
    Newer,
    /// 이 윈도 계정으로는 열리지 않는다. 비밀번호가 있으면 참
    NeedPassword(bool),
    WrongPassword,
    /// 비밀번호를 정한 적이 없다
    NoPassword,
    Locked,
    System,
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    // 무작위 값을 얻지 못하면 안전하게 잠글 수 없다. 계속하지 않는다.
    getrandom::fill(&mut b).expect("random");
    b
}
fn seal(key: &[u8; 32], msg: &[u8], aad: &[u8]) -> Vec<u8> {
    let n: [u8; 24] = random();
    let c = XChaCha20Poly1305::new(key.into()).encrypt(&XNonce::from(n), Payload { msg, aad }).expect("encrypt");
    [&n[..], &c].concat()
}
fn unseal(key: &[u8; 32], b: &[u8], aad: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (n, msg) = b.split_at_checked(24)?;
    let n: [u8; 24] = n.try_into().ok()?;
    XChaCha20Poly1305::new(key.into()).decrypt(&XNonce::from(n), Payload { msg, aad }).ok().map(Zeroizing::new)
}
/// 윈도 계정으로 잠그거나 푼다.
fn dpapi(b: &[u8], lock: bool) -> Option<Zeroizing<Vec<u8>>> {
    unsafe {
        let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
        let mut o: CRYPT_INTEGER_BLOB = std::mem::zeroed();
        let n = std::ptr::null();
        let ok = if lock { CryptProtectData(&i, n, n as _, n as _, n as _, CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, std::ptr::null_mut(), n as _, n as _, n as _, CRYPTPROTECT_UI_FORBIDDEN, &mut o) };
        if ok == 0 || o.pbData.is_null() { return None }
        let s = std::slice::from_raw_parts_mut(o.pbData, o.cbData as usize);
        let v = Zeroizing::new(s.to_vec());
        s.zeroize();
        LocalFree(o.pbData as _);
        Some(v)
    }
}

/// 비밀번호로 잠근 열쇠 상자
#[derive(Clone)]
struct Lock { salt: [u8; 16], cost: (u32, u32, u32), keys: Vec<u8> }
impl Lock {
    fn aad(&self) -> Vec<u8> { let mut v = b"keys".to_vec(); v.extend(self.salt); for c in [self.cost.0, self.cost.1, self.cost.2] { v.extend(c.to_le_bytes()) } v }
    fn derive(&self, pw: &str) -> Option<Key> {
        let mut k = Key::new([0; 32]);
        let p = Params::new(self.cost.0, self.cost.1, self.cost.2, Some(32)).ok()?;
        Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into(pw.as_bytes(), &self.salt, &mut k[..]).ok()?;
        Some(k)
    }
    fn new(pw: &str, data: &Key, secret: &Key) -> Option<Lock> {
        let mut l = Lock { salt: random(), cost: COST, keys: vec![] };
        let both = Zeroizing::new([&data[..], &secret[..]].concat());
        l.keys = seal(&*l.derive(pw)?, &both, &l.aad());
        Some(l)
    }
    fn open(&self, pw: &str) -> Option<(Key, Key)> {
        let both = unseal(&*self.derive(pw)?, &self.keys, &self.aad())?;
        Some((Key::new(both.get(..32)?.try_into().ok()?), Key::new(both.get(32..64)?.try_into().ok()?)))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Body { Plain(Text), Secret(Vec<u8>) }
#[derive(Clone, PartialEq, Debug)]
pub struct Memo {
    pub id: u64,
    /// 만든 때·고친 때·지운 때(0 이면 지우지 않음). 1970년부터 센 초
    pub made: i64, pub edited: i64, pub gone: i64,
    pub at: [i32; 4],
    pub open: bool, pub top: bool,
    /// 목록 맨 위에 고정했는가
    pub pin: bool,
    pub color: u8,
    pub body: Body,
}
impl Memo {
    pub fn is_secret(&self) -> bool { matches!(self.body, Body::Secret(_)) }
}

pub struct Vault {
    data: Key,
    /// 비밀 메모의 열쇠. 비밀번호로 열어 둔 동안에만 있다.
    secret: Option<Key>,
    lock: Option<Lock>,
    /// 윈도 계정으로 잠근 `data`
    here: Vec<u8>,
    /// 이 컴퓨터에서 만든 백업의 이름표
    pub tag: u32,
    /// 백업할 폴더와, 백업을 켜 두었는가. 꺼도 폴더는 기억한다. 처음에는 꺼져 있어 이 컴퓨터에만 저장한다.
    pub folder: String, pub on: bool,
    pub size: u32,
    /// 목록 창을 놓은 곳과 크기, 새 메모의 크기(마지막에 조정한 것). 0 이면 정한 적이 없다.
    pub list: [i32; 4], pub note: [i32; 2],
    /// 메모를 마지막으로 고친 때와 마지막으로 백업한 때
    pub changed: i64, pub backed: i64,
    pub memos: Vec<Memo>,
}

struct Out(Vec<u8>);
impl Out {
    fn i(&mut self, v: i64) { self.0.extend(v.to_le_bytes()) }
    fn b(&mut self, v: &[u8]) { self.i(v.len() as i64); self.0.extend(v) }
}
struct In<'a>(&'a [u8]);
impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let (a, b) = self.0.split_at_checked(n)?; self.0 = b; Some(a) }
    fn i(&mut self) -> Option<i64> { Some(i64::from_le_bytes(self.take(8)?.try_into().ok()?)) }
    fn b(&mut self) -> Option<&'a [u8]> { let n = usize::try_from(self.i()?).ok()?; self.take(n) }
    fn s(&mut self) -> Option<String> { Some(std::str::from_utf8(self.b()?).ok()?.to_string()) }
}
fn memo_aad(id: u64) -> Vec<u8> { [&b"memo"[..], &id.to_le_bytes()].concat() }

/// 파일의 머리글: 윈도 상자, 비밀번호 상자, 암호문이 시작하는 곳
fn head(b: &[u8]) -> Result<(Vec<u8>, Option<Lock>, usize), Bad> {
    if b.len() < 8 || b[..6] != MAGIC[..6] { return Err(Bad::Broken) }
    if b[..8] != MAGIC[..] { return Err(Bad::Newer) }
    let mut r = In(&b[8..]);
    let f = |r: &mut In| -> Option<(Vec<u8>, Option<Lock>)> {
        let here = r.b()?.to_vec();
        let l = r.b()?;
        if l.is_empty() { return Some((here, None)) }
        let mut q = In(l);
        let salt = q.take(16)?.try_into().ok()?;
        let cost = (q.i()?.try_into().ok()?, q.i()?.try_into().ok()?, q.i()?.try_into().ok()?);
        // 꾸며 낸 파일이 메모리를 모두 쓰게 하지 못하게 한다.
        if cost.0 > 1 << 20 || cost.1 > 20 || cost.2 > 16 { return None }
        Some((here, Some(Lock { salt, cost, keys: q.b()?.to_vec() })))
    };
    let (here, lock) = f(&mut r).ok_or(Bad::Broken)?;
    Ok((here, lock, b.len() - r.0.len()))
}
/// 심플메모 파일인가(백업을 지우기 전에 본다)
pub fn is_ours(b: &[u8]) -> bool { head(b).is_ok() }

impl Vault {
    pub fn new() -> Result<Vault, Bad> {
        let data = Key::new(random());
        let here = dpapi(&data[..], true).ok_or(Bad::System)?.to_vec();
        Ok(Vault { data, secret: None, lock: None, here, tag: u32::from_le_bytes(random()), folder: String::new(), on: false, size: 11, list: [0; 4], note: [0; 2], changed: 0, backed: 0, memos: vec![] })
    }
    pub fn has_password(&self) -> bool { self.lock.is_some() }
    pub fn is_open(&self) -> bool { self.secret.is_some() }
    pub fn close(&mut self) { self.secret = None }
    pub fn unlock(&mut self, pw: &str) -> Result<(), Bad> {
        let (_, s) = self.lock.as_ref().ok_or(Bad::NoPassword)?.open(pw).ok_or(Bad::WrongPassword)?;
        self.secret = Some(s);
        Ok(())
    }
    /// 비밀번호를 정하거나 바꾼다. 열쇠를 모두 새로 만들어, 옛 비밀번호를 아는 사람이 옛 백업으로 새 백업을 열지 못하게 한다.
    pub fn set_password(&mut self, pw: &str) -> Result<(), Bad> {
        if self.lock.is_some() && self.secret.is_none() { return Err(Bad::Locked) }
        let (data, secret) = (Key::new(random()), Key::new(random()));
        let mut bodies = vec![];
        for (i, m) in self.memos.iter().enumerate().filter(|m| m.1.is_secret()) { bodies.push((i, seal(&secret, self.read(i).ok_or(Bad::Broken)?.as_bytes(), &memo_aad(m.id)))) }
        let here = dpapi(&data[..], true).ok_or(Bad::System)?.to_vec();
        let lock = Lock::new(pw, &data, &secret).ok_or(Bad::System)?;
        for (i, b) in bodies { self.memos[i].body = Body::Secret(b) }
        (self.data, self.secret, self.here, self.lock) = (data, Some(secret), here, Some(lock));
        Ok(())
    }

    // ── 메모 ──
    /// 글. 잠긴 비밀 메모면 없다.
    pub fn read(&self, i: usize) -> Option<Text> {
        let m = self.memos.get(i)?;
        match &m.body {
            Body::Plain(t) => Some(t.clone()),
            Body::Secret(b) => { let mut v = unseal(self.secret.as_ref()?, b, &memo_aad(m.id))?; String::from_utf8(std::mem::take(&mut *v)).ok().map(Text::new) }
        }
    }
    /// 글을 바꾼다. 잠긴 비밀 메모면 바꾸지 않고 거짓.
    pub fn write(&mut self, i: usize, t: &str, now: i64) -> bool {
        let Some(old) = self.read(i) else { return false };
        if *old == t { return true }
        let m = &mut self.memos[i];
        m.body = match (&m.body, &self.secret) {
            (Body::Plain(_), _) => Body::Plain(Text::new(t.into())),
            (Body::Secret(_), Some(k)) => Body::Secret(seal(k, t.as_bytes(), &memo_aad(m.id))),
            _ => return false,
        };
        m.edited = now;
        self.changed = now;
        true
    }
    /// 보통 메모와 비밀 메모를 서로 바꾼다. 비밀번호로 열어 둔 때만 된다.
    pub fn set_secret(&mut self, i: usize, on: bool, now: i64) -> bool {
        let (Some(t), Some(k)) = (self.read(i), self.secret.as_ref()) else { return false };
        let m = &mut self.memos[i];
        if m.is_secret() == on { return true }
        m.body = if on { Body::Secret(seal(k, t.as_bytes(), &memo_aad(m.id))) } else { Body::Plain(t) };
        self.changed = now;
        true
    }
    pub fn add(&mut self, t: &str, at: [i32; 4], color: u8, now: i64) -> usize {
        let id = loop { let n = u64::from_le_bytes(random()); if self.memos.iter().all(|m| m.id != n) { break n } };
        self.memos.push(Memo { id, made: now, edited: now, gone: 0, at, open: true, top: false, pin: false, color, body: Body::Plain(Text::new(t.into())) });
        if !t.is_empty() { self.changed = now }
        self.memos.len() - 1
    }
    pub fn find(&self, id: u64) -> Option<usize> { self.memos.iter().position(|m| m.id == id) }
    /// 빈 메모와 지운 지 오래된 메모를 없앤다. 열려 있는 빈 메모는 둔다.
    pub fn tidy(&mut self, now: i64) {
        let empty: Vec<bool> = (0..self.memos.len()).map(|i| !self.memos[i].open && self.read(i).is_some_and(|t| t.trim().is_empty())).collect();
        let mut i = 0;
        self.memos.retain(|m| { i += 1; !empty[i - 1] && (m.gone == 0 || now - m.gone < TRASH_DAYS * 86400) });
    }
    /// 백업에서 연 `from` 의 메모를 더한다. 같은 것은 건너뛰고, 글이 달라진 것은 따로 더한다. (더한 수, 되살린 수, 잠겨 있어 못 더한 수)
    pub fn merge(&mut self, from: &Vault, now: i64) -> (usize, usize, usize) {
        let (mut n, mut back, mut skip) = (0, 0, 0);
        // 새 컴퓨터처럼 비밀번호가 없으면 백업의 것을 그대로 물려받는다.
        if self.lock.is_none() && from.lock.is_some() && from.secret.is_some() {
            if let Some(b) = dpapi(&from.data[..], true) { (self.data, self.secret, self.lock, self.here) = (from.data.clone(), from.secret.clone(), from.lock.clone(), b.to_vec()) }
        }
        for (i, m) in from.memos.iter().enumerate().filter(|m| m.1.gone == 0) {
            let Some(t) = from.read(i) else { skip += 1; continue };
            if m.is_secret() && self.secret.is_none() { skip += 1; continue }
            let have = self.find(m.id);
            if let Some(k) = have {
                match self.read(k) {
                    Some(o) if *o == *t => { if self.memos[k].gone != 0 { self.memos[k].gone = 0; back += 1 } continue }
                    None => { skip += 1; continue }
                    _ => {}
                }
            }
            // 전에 이 백업에서 이미 따로 더한 것이면 다시 더하지 않는다.
            if have.is_some() && (0..self.memos.len()).any(|k| self.memos[k].gone == 0 && self.memos[k].made == m.made && self.memos[k].is_secret() == m.is_secret() && self.read(k).is_some_and(|o| *o == *t)) { continue }
            let k = self.add("", m.at, m.color, now);
            let q = &mut self.memos[k];
            if have.is_none() { q.id = m.id }
            (q.made, q.edited, q.top, q.pin, q.open) = (m.made, m.edited, m.top, m.pin, false);
            let id = q.id;
            q.body = match (&m.body, &self.secret) { (Body::Secret(_), Some(s)) => Body::Secret(seal(s, t.as_bytes(), &memo_aad(id))), _ => Body::Plain(t) };
            n += 1;
        }
        if n + back > 0 { self.changed = now }
        (n, back, skip)
    }

    // ── 파일 ──
    fn pack(&self) -> Zeroizing<Vec<u8>> {
        // 자라면서 옮겨 다니면 옛 조각이 메모리에 남으므로 처음부터 넉넉히 잡는다.
        let room = 256 + self.folder.len() + self.memos.iter().map(|m| 160 + match &m.body { Body::Plain(t) => t.len(), Body::Secret(b) => b.len() }).sum::<usize>();
        let mut o = Out(Vec::with_capacity(room));
        o.i(2); o.i(self.tag as i64); o.b(self.folder.as_bytes()); o.i(self.on as i64); o.i(self.size as i64); o.i(self.changed); o.i(self.backed);
        for v in self.list.iter().chain(&self.note) { o.i(*v as i64) }
        o.i(self.memos.len() as i64);
        for m in &self.memos {
            o.i(m.id as i64); o.i(m.made); o.i(m.edited); o.i(m.gone);
            for v in m.at { o.i(v as i64) }
            o.i(m.open as i64 | (m.top as i64) << 1 | (m.is_secret() as i64) << 2 | (m.pin as i64) << 3); o.i(m.color as i64);
            match &m.body { Body::Plain(t) => o.b(t.as_bytes()), Body::Secret(b) => o.b(b) }
        }
        debug_assert!(o.0.len() <= room);
        Zeroizing::new(o.0)
    }
    fn unpack(&mut self, b: &[u8]) -> Result<(), Bad> {
        let mut r = In(b);
        // 1 은 0.2.0 까지의 것으로, 창의 곳과 크기가 없다.
        let ver = r.i().ok_or(Bad::Broken)?;
        if !(1..=2).contains(&ver) { return Err(Bad::Newer) }
        let mut f = || -> Option<()> {
            self.tag = r.i()? as u32; self.folder = r.s()?; self.on = r.i()? != 0; self.size = r.i()?.clamp(6, 40) as u32; self.changed = r.i()?; self.backed = r.i()?;
            if ver > 1 { for v in self.list.iter_mut().chain(&mut self.note) { *v = r.i()? as i32 } }
            for _ in 0..r.i()? {
                let (id, made, edited, gone) = (r.i()? as u64, r.i()?, r.i()?, r.i()?);
                let at = [r.i()? as i32, r.i()? as i32, r.i()? as i32, r.i()? as i32];
                let (f, color) = (r.i()?, r.i()? as u8);
                let body = if f & 4 != 0 { Body::Secret(r.b()?.to_vec()) } else { Body::Plain(Text::new(r.s()?)) };
                self.memos.push(Memo { id, made, edited, gone, at, open: f & 1 != 0, top: f & 2 != 0, pin: f & 8 != 0, color, body });
            }
            r.0.is_empty().then_some(())
        };
        f().ok_or(Bad::Broken)
    }
    /// 파일로 쓸 바이트. 백업에는 윈도 상자를 넣지 않는다.
    pub fn bytes(&self, backup: bool) -> Vec<u8> {
        let mut o = Out(MAGIC.to_vec());
        o.b(if backup { &[] } else { &self.here });
        let mut l = Out(vec![]);
        if let Some(k) = &self.lock { l.0.extend(k.salt); for c in [k.cost.0, k.cost.1, k.cost.2] { l.i(c as i64) } l.b(&k.keys) }
        o.b(&l.0);
        let c = seal(&self.data, &self.pack(), &o.0);
        o.0.extend(c);
        o.0
    }
    fn load(data: Key, secret: Option<Key>, here: Vec<u8>, lock: Option<Lock>, b: &[u8], n: usize) -> Result<Vault, Bad> {
        let p = unseal(&data, &b[n..], &b[..n]).ok_or(Bad::Broken)?;
        let mut v = Vault { data, secret, lock, here, tag: 0, folder: String::new(), on: false, size: 11, list: [0; 4], note: [0; 2], changed: 0, backed: 0, memos: vec![] };
        v.unpack(&p)?;
        Ok(v)
    }
    /// 이 컴퓨터의 윈도 계정으로 연다.
    pub fn open(b: &[u8]) -> Result<Vault, Bad> {
        let (here, lock, n) = head(b)?;
        let k = dpapi(&here, false).and_then(|k| Some(Key::new(k[..].try_into().ok()?))).ok_or(Bad::NeedPassword(lock.is_some()))?;
        Vault::load(k, None, here, lock, b, n)
    }
    /// 비밀번호로 연다(백업, 또는 윈도 계정이 바뀐 때). 이 컴퓨터에서 다시 켤 수 있게 윈도 상자도 새로 만든다.
    pub fn open_with(b: &[u8], pw: &str) -> Result<Vault, Bad> {
        let (_, lock, n) = head(b)?;
        let (k, s) = lock.as_ref().ok_or(Bad::NoPassword)?.open(pw).ok_or(Bad::WrongPassword)?;
        let here = dpapi(&k[..], true).ok_or(Bad::System)?.to_vec();
        Vault::load(k, Some(s), here, lock, b, n)
    }
}

/// 옆에 다 쓴 다음 이름을 바꿔, 쓰는 도중에 꺼져도 옛 파일이 남게 한다. 옆 파일에도 암호문만 들어간다.
pub fn put(to: &Path, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = to.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(b)?;
    f.sync_all()?;
    drop(f);
    if std::fs::read(&tmp)? != b { return Err(std::io::Error::other(crate::lang::t("쓴 것과 읽은 것이 다릅니다", "the file reads back differently"))) }
    std::fs::rename(&tmp, to)
}
