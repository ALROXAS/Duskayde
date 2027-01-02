//! Duskayde brings itself up to date. One file on the internet holds the newest version; its first 512 bytes say which one it is.
//! Only a file signed with the key of the one who makes Duskayde is ever installed, wherever it came from.
use crate::{extras::hidden, gfx::wide, start::wrote};
use std::{fs, io::Read, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Child, Command, Stdio}, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, Mutex}, time::Duration};
use windows_sys::Win32::{Security::Cryptography::*, UI::WindowsAndMessaging::*};

/// So that the one who publishes can't mix up program and number
#[used] static MARK: [u8; 14] = *crate::extra::MARK;
const KEY: [u8; 64] = [0x00, 0x27, 0x44, 0xa4, 0x18, 0xc3, 0x75, 0x77, 0xa3, 0xf6, 0x05, 0x3f, 0x26, 0xab, 0xda, 0x2a, 0x7d, 0x09, 0x93, 0xc7, 0xa5, 0x91, 0x53, 0xee, 0x82, 0xea, 0xbb, 0x61, 0xe4, 0x64, 0xe5, 0xaf, 0xc6, 0x7a, 0x10, 0x0c, 0xbd, 0x2e, 0x75, 0xe1, 0xab, 0xc3, 0x02, 0x3b, 0x24, 0xa9, 0x3d, 0xfe, 0x22, 0x15, 0x35, 0x8b, 0x7c, 0x73, 0x00, 0x67, 0x7d, 0xd6, 0x71, 0x96, 0x51, 0x27, 0x0a, 0x01];
pub use crate::extra::VERSION;
use crate::extra::{LINK, LOCK, MAGIC};
pub const NEWS: u32 = WM_APP + 5;
const HEAD: usize = 512;
const MOST: u32 = 80 << 20;

#[derive(Clone, PartialEq, Debug)]
pub enum State { Quiet, Looking, Newest, Ready(u32, String), Loading(u32, u8), Failed(String) }
static NOW: Mutex<State> = Mutex::new(State::Quiet);
static WIN: AtomicUsize = AtomicUsize::new(0);
static WARNED: AtomicBool = AtomicBool::new(false);
pub fn now() -> State { NOW.lock().unwrap().clone() }
pub fn name(v: u32) -> String { format!("{}.{}", v / 100, v % 100) }
fn set(s: State) {
    *NOW.lock().unwrap() = s;
    unsafe { PostMessageW(WIN.load(Relaxed) as *mut _, NEWS, 0, 0); }
}
pub fn on() -> bool { !links().is_empty() }
fn links() -> Vec<String> {
    let t = if std::env::var("DUSKAYDE_DATA").is_ok() { std::env::var("DUSKAYDE_LINK").unwrap_or_default() } else { LINK.into() }; // a test brings its own
    t.lines().map(str::trim).filter(|l| !l.is_empty()).flat_map(direct).collect()
}
/// A link OneDrive gives you opens a page; these are its ways to the file itself
fn direct(l: &str) -> Vec<String> {
    let host = l.split("//").nth(1).unwrap_or("").split('/').next().unwrap_or("");
    if !["1drv.ms", "onedrive.live.com"].contains(&host) { return vec![l.into()]; }
    let mut v = vec![];
    let path: Vec<&str> = l.split('?').next().unwrap_or("").split('/').collect();
    // https://1drv.ms/u/c/<account>/<token>
    if let Some(i) = path.iter().position(|x| *x == "c") { if let (Some(a), Some(t)) = (path.get(i + 1), path.get(i + 2)) { v.push(format!("https://my.microsoftpersonalcontent.com/personal/{a}/_layouts/15/download.aspx?share={t}")) } }
    v.push(format!("{l}{}download=1", if l.contains('?') { '&' } else { '?' }));
    v.push(format!("https://api.onedrive.com/v1.0/shares/u!{}/root/content", base64(l.as_bytes())));
    v
}
pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    b.chunks(3).flat_map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; (0..=c.len()).map(move |i| A[(n >> (18 - 6 * i) & 63) as usize] as char) }).collect()
}

// ---------------------------------------------------------------- is it really from us
pub fn sha(b: &[u8]) -> [u8; 32] {
    let mut o = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, b.as_ptr(), b.len() as u32, o.as_mut_ptr(), 32) };
    o
}
fn signed(head: &[u8]) -> bool {
    let h = sha(&head[..HEAD - 64]);
    let mut blob = [0x45u8, 0x43, 0x53, 0x31, 32, 0, 0, 0].to_vec(); // a public key, P-256
    blob.extend(KEY);
    unsafe {
        let (mut a, mut k) = (null_mut(), null_mut());
        if BCryptOpenAlgorithmProvider(&mut a, wide("ECDSA_P256").as_ptr(), null(), 0) != 0 { return false; }
        let ok = BCryptImportKeyPair(a, null_mut(), wide("ECCPUBLICBLOB").as_ptr(), &mut k, blob.as_ptr(), blob.len() as u32, 0) == 0
            && BCryptVerifySignature(k, null(), h.as_ptr(), 32, head[HEAD - 64..].as_ptr(), 64, 0) == 0;
        if !k.is_null() { BCryptDestroyKey(k); }
        BCryptCloseAlgorithmProvider(a, 0);
        ok
    }
}
struct Head { ver: u32, size: u32, sha: [u8; 32], notes: String }
fn head(b: &[u8]) -> Option<Head> {
    if b.len() < HEAD || &b[..8] != MAGIC || !signed(&b[..HEAD]) { return None; }
    let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let h = Head { ver: n(8), size: n(12), sha: b[16..48].try_into().unwrap(), notes: String::from_utf8_lossy(&b[48..448]).trim_end_matches(['\0', '\u{fffd}']).into() };
    (h.size > 0 && h.size < MOST).then_some(h)
}

/// What comes from the internet. An edition that is not for everybody may lie there locked (AES-256, its first 16 bytes start it): then this opens it on the way
struct Flow { c: Child, first: Vec<u8>, key: BCRYPT_KEY_HANDLE, iv: [u8; 16] }
impl Flow {
    fn new(mut c: Child) -> Option<Flow> {
        let mut b = vec![0u8; 16];
        if c.stdout.as_mut().is_none_or(|o| o.read_exact(&mut b).is_err()) { let _ = c.kill(); let _ = c.wait(); return None; }
        let mut f = Flow { c, first: vec![], key: null_mut(), iv: [0; 16] };
        if b.starts_with(MAGIC) { f.first = b; return Some(f); }
        f.iv.copy_from_slice(&b);
        let (k, m) = (LOCK?, wide("ChainingModeCBC"));
        unsafe {
            if BCryptGenerateSymmetricKey(BCRYPT_AES_CBC_ALG_HANDLE, &mut f.key, null_mut(), 0, k.as_ptr(), 32, 0) != 0 { return None; }
            BCryptSetProperty(f.key, wide("ChainingMode").as_ptr(), m.as_ptr() as _, m.len() as u32 * 2, 0);
        }
        Some(f)
    }
    /// The next part, as much as there is room for; less only at the end. Room goes by sixteens
    fn read(&mut self, b: &mut [u8]) -> usize {
        let mut n = self.first.len();
        b[..n].copy_from_slice(&self.first);
        self.first.clear();
        let Some(o) = self.c.stdout.as_mut() else { return 0 };
        while n < b.len() { match o.read(&mut b[n..]) { Ok(0) | Err(_) => break, Ok(k) => n += k } }
        if self.key.is_null() { return n; }
        n -= n % 16;
        let (from, mut got) = (b[..n].to_vec(), 0);
        if n > 0 && unsafe { BCryptDecrypt(self.key, from.as_ptr(), n as u32, null(), self.iv.as_mut_ptr(), 16, b.as_mut_ptr(), n as u32, &mut got, 0) } != 0 { return 0; }
        n
    }
}
impl Drop for Flow { fn drop(&mut self) { let _ = self.c.kill(); let _ = self.c.wait(); if !self.key.is_null() { unsafe { BCryptDestroyKey(self.key); } } } }

// ---------------------------------------------------------------- looking and bringing it
/// curl is part of Windows. It sends nothing but the address.
fn open(l: &str) -> Option<Child> {
    hidden("curl.exe").args(["-s", "-f", "-L", "-b", "", "--connect-timeout", "15", "-m", "600", "--proto-redir", "=https,http", "--", l]).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).spawn().ok()
}
/// The first link that gives a real Duskayde file: what it is, and the rest still to come
fn find() -> Option<(Head, Flow)> {
    for l in links() {
        let Some(mut c) = open(&l).and_then(Flow::new) else { continue };
        let mut b = vec![0u8; HEAD];
        if c.read(&mut b) == HEAD { if let Some(h) = head(&b) { return Some((h, c)); } }
    }
    None
}
fn busy() -> bool { matches!(now(), State::Looking | State::Loading(..)) }
/// asked = you pressed the button: then it also says when there is nothing
pub fn look(win: usize, dir: &Path, asked: bool) {
    if !on() || busy() { return; }
    WIN.store(win, Relaxed);
    let (dir, was) = (dir.to_path_buf(), now());
    set(State::Looking);
    std::thread::spawn(move || {
        let Some((h, c)) = find() else { set(if asked { State::Failed("No connection, or the update can't be reached".into()) } else { was }); return };
        drop(c);
        let bad = fs::read_to_string(dir.join("update-bad.txt")).ok().and_then(|t| t.trim().parse::<u32>().ok()) == Some(h.ver); // did not run here: only when you ask, and then you hear why first
        if bad && asked && h.ver > VERSION && !WARNED.swap(true, Relaxed) { return set(State::Failed(format!("{} did not run on this PC. Press again to try it once more", name(h.ver)))); }
        set(if h.ver > VERSION && (asked || !bad) { State::Ready(h.ver, h.notes) } else { State::Newest });
    });
}
/// Brings the new version, checks every byte, puts it in place of this one and starts it.
pub fn install(win: usize, dir: &Path) {
    let State::Ready(ver, _) = now() else { return };
    WIN.store(win, Relaxed);
    let dir = dir.to_path_buf();
    set(State::Loading(ver, 0));
    std::thread::spawn(move || {
        let r = bring(ver).and_then(|b| place(&b));
        wrote(&dir, &format!("UPDATE {} -> {}: {}", name(VERSION), name(ver), r.as_ref().map_or_else(|e| *e, |_| "in its place")));
        match r {
            Ok(old) => {
                let me = std::process::id().to_string();
                if hidden(&old.to_string_lossy()).arg("--guard").arg(me).arg(ver.to_string()).arg(&dir).spawn().is_ok() { unsafe { PostMessageW(WIN.load(Relaxed) as *mut _, WM_CLOSE, 0, 0); } }
                else { back(&exe()); set(State::Failed("It could not be started".into())) }
            }
            Err(e) => set(State::Failed(e.into())),
        }
    });
}
fn bring(ver: u32) -> Result<Vec<u8>, &'static str> {
    let (h, mut c) = find().ok_or("No connection, or the update can't be reached")?;
    let mut b: Vec<u8> = Vec::with_capacity(h.size as usize);
    let (mut part, mut said) = (vec![0u8; 64 << 10], 0);
    while b.len() < h.size as usize {
        let n = c.read(&mut part);
        if n == 0 { break; }
        b.extend(&part[..n.min(h.size as usize - b.len())]); // a locked one is filled up to sixteens at its end
        let p = (b.len() as u64 * 100 / h.size as u64).min(100) as u8;
        if p >= said + 4 { said = p; set(State::Loading(ver, p)) }
    }
    drop(c);
    if h.ver <= VERSION { return Err("It is not newer than this one"); }
    if b.len() != h.size as usize { return Err("The connection broke. Nothing was changed"); }
    if sha(&b) != h.sha || !b.starts_with(b"MZ") { return Err("The file is damaged. Nothing was changed"); }
    Ok(b)
}
pub fn exe() -> PathBuf { std::env::current_exe().unwrap_or_default() }
/// Duskayde.exe -> Duskayde.old.exe. Who came here by updates still has Duskayde.exe, so: whatever the program is called
fn side(e: &Path, w: &str) -> PathBuf { e.with_extension(format!("{w}.exe")) }
fn old(e: &Path) -> PathBuf { side(e, "old") }
/// And back from it
fn of_old(o: &Path) -> PathBuf { let n = o.file_name().unwrap_or_default().to_string_lossy().to_string(); o.with_file_name(format!("{}.exe", n.trim_end_matches(".exe").trim_end_matches(".old"))) }
/// A virus scanner may hold a new file for a moment
fn soon(f: impl Fn() -> bool) -> bool { (0..12).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(300)) } f() }) }
/// A running program can't be written over, but it can step aside under another name
fn place(b: &[u8]) -> Result<PathBuf, &'static str> {
    let e = exe();
    let (new, old) = (side(&e, "new"), old(&e));
    const NO: &str = "The folder of Duskayde can't be written. Nothing was changed";
    soon(|| !old.exists() || fs::remove_file(&old).is_ok());
    fs::write(&new, b).map_err(|_| NO)?;
    if !soon(|| fs::rename(&e, &old).is_ok()) { let _ = fs::remove_file(&new); return Err(NO); }
    if !soon(|| fs::rename(&new, &e).is_ok()) { let _ = fs::rename(&old, &e); let _ = fs::remove_file(&new); return Err(NO); }
    Ok(old)
}
/// The version before comes back
fn back(e: &Path) -> bool {
    let bad = side(e, "bad");
    let _ = fs::remove_file(&bad);
    if !soon(|| fs::rename(e, &bad).is_ok()) { return false; }
    let ok = fs::copy(old(e), e).is_ok();
    if !ok { let _ = fs::rename(&bad, e); } else { let _ = fs::remove_file(&bad); }
    ok
}
/// The old program stays a moment: it starts the new one and sees that it runs. If that falls over, it takes its place again.
pub fn guard(a: &[String]) {
    use windows_sys::Win32::System::Threading::*;
    let (pid, ver, dir) = (a[0].parse().unwrap_or(0), a[1].clone(), Path::new(&a[2]));
    let e = of_old(&exe());
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
        // it hangs on its way out: while it is there the new one would think it runs already, and go again
        if !h.is_null() && WaitForSingleObject(h, 20_000) != 0 { let p = PathBuf::from(crate::game::path_of(pid)); if p == e || p == exe() { wrote(dir, "UPDATE: the one before did not close, ended"); TerminateProcess(h, 0); WaitForSingleObject(h, 5_000); } }
    }
    let start = |arg: &str| Command::new(&e).arg(arg).arg(&ver).creation_flags(0x0800_0000).spawn();
    // None = it runs. 25 s: longer than fell.rs leaves a fall to us
    let run = || match start("--updated") {
        Err(e) => Some(format!("could not be started: {e}")),
        Ok(mut c) => (0..100).find_map(|_| { std::thread::sleep(Duration::from_millis(250)); c.try_wait().ok().flatten().filter(|s| !s.success()).map(|s| format!("ended with {:#x}", s.code().unwrap_or(0))) }),
    };
    for last in [false, true] {
        let Some(why) = run() else { wrote(dir, "UPDATE: the new one runs"); return };
        wrote(dir, &format!("UPDATE: the new one {why}"));
        if !last { std::thread::sleep(Duration::from_secs(2)) } // a scanner, or a graphics driver that was busy: once more
    }
    if back(&e) { let _ = fs::write(dir.join("update-bad.txt"), &ver); let _ = start("--went-back"); }
}
/// What the last update left
pub fn tidy() { std::thread::spawn(|| for _ in 0..8 { std::thread::sleep(Duration::from_secs(5)); let o = old(&exe()); if !o.exists() || fs::remove_file(&o).is_ok() { let _ = fs::remove_file(side(&exe(), "bad")); return; } }); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_lead_to_the_file() {
        let l = direct("https://1drv.ms/u/c/abc123/IQDtok_en-1?e=x1");
        assert_eq!(l[0], "https://my.microsoftpersonalcontent.com/personal/abc123/_layouts/15/download.aspx?share=IQDtok_en-1");
        assert_eq!(l[1], "https://1drv.ms/u/c/abc123/IQDtok_en-1?e=x1&download=1");
        assert_eq!(direct("http://127.0.0.1:9/a").len(), 1);
        assert_eq!((base64(b"a"), base64(b"ab"), base64(b"abc?")), ("YQ".into(), "YWI".into(), "YWJjPw".into()));
    }
    #[test]
    fn steps_aside_under_any_name() {
        for n in ["Another", "Duskayde"] {
            let e = PathBuf::from(format!(r"C:\A b\{n}.exe"));
            assert_eq!(old(&e), PathBuf::from(format!(r"C:\A b\{n}.old.exe")));
            assert_eq!(of_old(&old(&e)), e);
        }
    }
    #[test]
    fn only_ours() {
        assert!(String::from_utf8_lossy(&MARK).contains(&VERSION.to_string()));
        assert_eq!(sha(b"abc")[..4], [0xba, 0x78, 0x16, 0xbf]);
        let mut b = vec![7u8; HEAD]; b[..8].copy_from_slice(MAGIC);
        assert!(head(&b).is_none() && head(b"<!doctype html>").is_none());
    }
}
