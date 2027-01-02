//! All of Duskayde's settings in one zip in your Documents, and back again. Nothing of it leaves this PC.
use crate::{extras::hidden, tune, updates};
use std::{fs, io::Write, path::{Path, PathBuf}, sync::Mutex, time::Duration};

pub const NEWS: usize = 16;
pub static SAID: Mutex<(bool, String)> = Mutex::new((false, String::new())); // busy, what to say
/// Only for finding mistakes, and what to put back after the game of right now
const NOT: [&str; 2] = ["start-log.txt", "boost.txt"];

fn say(busy: bool, t: &str) { *SAID.lock().unwrap() = (busy, t.into()); updates::tell(NEWS) }
pub fn folder() -> PathBuf {
    tune::test().map_or_else(|| {
        let (old, new) = (crate::docs().join(concat!(old!(), " Backups")), crate::docs().join("Duskayde Backups"));
        if old.is_dir() && !new.exists() { let _ = fs::rename(&old, &new); } // your backups of before come along
        new
    }, |d| d.with_extension("backups"))
}

/// data = the settings folder, cfg = the small file with the panel's place
pub fn save(data: &Path, cfg: &Path, why: &str) -> Result<PathBuf, String> {
    let to = folder();
    fs::create_dir_all(&to).map_err(|_| "No room for it in Documents")?;
    let now = crate::shell::now().replace('T', " ").replace(':', "-");
    let (part, done) = (to.join("Duskayde-part.zip"), to.join(format!("Duskayde {now}{why}.zip")));
    let mut l = vec![];
    let ok = walk(data, "", &mut l).is_ok() && {
        l.retain(|x| !NOT.contains(&x.0.as_str()));
        if cfg.parent() != Some(data) && cfg.is_file() { l.push(("panel.cfg".into(), cfg.into())) }
        pack(&l, &part).is_ok() && entries(&part).is_some() && fs::rename(&part, &done).is_ok()
    };
    if !ok { let _ = fs::remove_file(&part); return Err("The backup did not work, nothing was changed".into()); }
    Ok(done)
}

// ---------------------------------------------------------------- the zip itself. Windows' own tool stops at names in Arabic, so: our own, without squeezing (pictures are small already)
/// Every file under this folder: its name in the zip, where it is
fn walk(d: &Path, pre: &str, l: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
    for e in fs::read_dir(d)? {
        let e = e?;
        let (t, n) = (e.file_type()?, format!("{pre}{}", e.file_name().to_string_lossy()));
        if t.is_dir() { walk(&e.path(), &format!("{n}/"), l)? } else if t.is_file() { l.push((n, e.path())) }
    }
    Ok(())
}
/// A whole folder in one zip
pub fn zip(d: &Path, to: &Path) -> bool { let mut l = vec![]; walk(d, "", &mut l).is_ok() && pack(&l, to).is_ok() }
fn crc(d: &[u8]) -> u32 {
    let t: Vec<u32> = (0..256u32).map(|i| (0..8).fold(i, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })).collect();
    !d.iter().fold(!0, |c, b| t[((c ^ *b as u32) & 255) as usize] ^ c >> 8)
}
fn pack(l: &[(String, PathBuf)], to: &Path) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(fs::File::create(to)?);
    let (mut at, mut dir) = (0u64, vec![]);
    for (n, p) in l {
        let d = fs::read(p)?;
        // needs 2.0, names in UTF-8, stored as it is, 1 January 2026
        let mut h: Vec<u8> = [20u16, 0x800, 0, 0, 0x5C21].iter().flat_map(|x| x.to_le_bytes()).collect();
        for x in [crc(&d), d.len() as u32, d.len() as u32] { h.extend(x.to_le_bytes()) }
        h.extend((n.len() as u16).to_le_bytes());
        h.extend([0, 0]);
        dir.extend(b"PK\x01\x02\x14\x00");
        dir.extend(&h);
        dir.extend([0; 10]); // no remark, first disk, nothing special
        dir.extend((at as u32).to_le_bytes());
        dir.extend(n.as_bytes());
        for x in [&b"PK\x03\x04"[..], &h, n.as_bytes(), &d] { f.write_all(x)?; at += x.len() as u64 }
        if at + dir.len() as u64 > 0xFFFF_0000 { return Err(std::io::ErrorKind::FileTooLarge.into()); }
    }
    if l.len() > 65000 { return Err(std::io::ErrorKind::FileTooLarge.into()); }
    f.write_all(&dir)?;
    f.write_all(b"PK\x05\x06\0\0\0\0")?;
    for _ in 0..2 { f.write_all(&(l.len() as u16).to_le_bytes())? }
    f.write_all(&(dir.len() as u32).to_le_bytes())?;
    f.write_all(&(at as u32).to_le_bytes())?;
    f.write_all(&[0, 0])?;
    f.flush()
}
/// What is in a backup of ours: nothing in it may be damaged, or want to go outside of its folder. None = not one of ours
fn entries(zip: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let z = fs::read(zip).ok()?;
    let n2 = |i: usize| Some(u16::from_le_bytes(z.get(i..i + 2)?.try_into().ok()?) as usize);
    let n4 = |i: usize| Some(u32::from_le_bytes(z.get(i..i + 4)?.try_into().ok()?) as usize);
    let end = z.len().checked_sub(22)?;
    if z.get(end..end + 4)? != b"PK\x05\x06" { return None; }
    let (mut i, mut l) = (n4(end + 16)?, vec![]);
    for _ in 0..n2(end + 10)? {
        if z.get(i..i + 4)? != b"PK\x01\x02" || n2(i + 10)? != 0 { return None; }
        let (sum, len, nl, at) = (n4(i + 16)?, n4(i + 24)?, n2(i + 28)?, n4(i + 42)?);
        let n = String::from_utf8(z.get(i + 46..i + 46 + nl)?.to_vec()).ok()?;
        if n.contains([':', '\\']) || n.split('/').any(|p| p.is_empty() || p == "." || p == "..") { return None; }
        let from = at + 30 + n2(at + 26)? + n2(at + 28)?;
        let d = z.get(from..from.checked_add(len)?)?;
        if crc(d) as usize != sum { return None; }
        l.push((n, d.to_vec()));
        i += 46 + nl + n2(i + 30)? + n2(i + 32)?;
    }
    l.iter().any(|x| x.0 == "settings.txt" && !x.1.is_empty()).then_some(l)
}
fn unpack(l: &[(String, Vec<u8>)], to: &Path) -> std::io::Result<()> {
    for (n, d) in l {
        let p = to.join(n.replace('/', "\\"));
        if let Some(q) = p.parent() { fs::create_dir_all(q)? }
        fs::write(p, d)?;
    }
    Ok(())
}
pub fn save_now(data: PathBuf, cfg: PathBuf) {
    { let mut s = SAID.lock().unwrap(); if s.0 { return; } *s = (true, "Saving...".into()) }
    updates::tell(NEWS);
    std::thread::spawn(move || match save(&data, &cfg, "") {
        Ok(p) => say(false, &format!("Saved: {}", p.file_name().unwrap_or_default().to_string_lossy())),
        Err(e) => say(false, &e),
    });
}
/// Unpacks it beside your settings; then Duskayde closes, a helper changes the two folders and starts it again.
pub fn bring(data: PathBuf, cfg: PathBuf, zip: PathBuf) {
    { let mut s = SAID.lock().unwrap(); if s.0 { return; } *s = (true, "Bringing it back...".into()) }
    updates::tell(NEWS);
    std::thread::spawn(move || {
        let go = || -> Result<(), String> {
            let l = entries(&zip).ok_or("This is no backup of Duskayde, or it is damaged")?;
            save(&data, &cfg, " before")?; // what you have now, so you can go back
            let new = data.with_extension("new");
            let _ = fs::remove_dir_all(&new);
            fs::create_dir_all(&new).map_err(|_| "No room to unpack it")?;
            if unpack(&l, &new).is_err() {
                let _ = fs::remove_dir_all(&new);
                return Err("No room to unpack it, nothing was changed".into());
            }
            let me = std::env::current_exe().map_err(|_| "Duskayde was not found")?;
            hidden(&me.to_string_lossy()).arg("--bring").arg(std::process::id().to_string()).arg(&data).arg(&cfg).spawn().map_err(|_| "It could not start again, nothing was changed")?;
            Ok(())
        };
        match go() { Ok(()) => { say(true, "Duskayde starts again..."); updates::tell(NEWS + 1) } Err(e) => say(false, &e) }
    });
}
/// The helper: old = the program that is closing
pub fn helper(a: &[String]) {
    let (Ok(pid), data, cfg) = (a[0].parse::<u32>(), PathBuf::from(&a[1]), PathBuf::from(&a[2])) else { return };
    unsafe {
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*};
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() { let r = WaitForSingleObject(h, 20_000); CloseHandle(h); if r != 0 { return; } } // it still runs: everything stays as it is
    }
    let ok = swap(&data, &cfg);
    if let Ok(me) = std::env::current_exe() { let _ = std::process::Command::new(me).arg("--brought").arg(if ok { "1" } else { "0" }).spawn(); }
}
/// The power went in the middle of a swap: there is no data folder, but the one that was coming, or the one of before
pub fn finish(data: &Path) {
    let mark = data.with_extension("swap"); // without it you took the folder away yourself
    if !mark.exists() { return; }
    if !data.exists() {
        if let Some(d) = ["new", "before"].map(|x| data.with_extension(x)).into_iter().find(|d| d.join("settings.txt").is_file()) { mv(&d, data); }
    }
    let _ = fs::remove_file(mark);
}
/// A virus scanner may hold it for a moment
fn mv(a: &Path, b: &Path) -> bool { (0..20).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(250)) } fs::rename(a, b).is_ok() }) }
/// Your settings of before stay in data.before until the next time.
fn swap(data: &Path, cfg: &Path) -> bool {
    let (new, old) = (data.with_extension("new"), data.with_extension("before"));
    if !new.join("settings.txt").is_file() { return false; }
    let _ = fs::remove_dir_all(&old);
    let mark = data.with_extension("swap");
    let _ = fs::write(&mark, "");
    let ok = mv(data, &old) && (mv(&new, data) || { mv(&old, data); false });
    if data.exists() { let _ = fs::remove_file(mark); }
    if !ok { return false; }
    let c = data.join("panel.cfg");
    if c != cfg && c.is_file() { let _ = fs::copy(&c, cfg); let _ = fs::remove_file(&c); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let d = std::env::temp_dir().join("duskayde-test-keep");
        let _ = fs::remove_dir_all(&d);
        let (data, cfg) = (d.join("data"), d.join("panel.cfg"));
        fs::create_dir_all(data.join("Icons")).unwrap();
        let odd = data.join("Icons").join("\u{644}\u{639}\u{628}\u{629} \u{2013} \u{e9}.png"); // names in other letters survive
        for (f, t) in [(data.join("settings.txt"), "a=1"), (odd.clone(), "x"), (data.join("start-log.txt"), "no"), (cfg.clone(), "1 2")] { fs::write(f, t).unwrap() }
        let z = d.join("b.zip");
        let mut l = vec![];
        walk(&data, "", &mut l).unwrap();
        l.retain(|x| !NOT.contains(&x.0.as_str()));
        l.push(("panel.cfg".into(), cfg.clone()));
        pack(&l, &z).unwrap();
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        assert!(entries(&cfg).is_none());
        for (n, ok) in [("a.txt", true), ("../a.txt", false), ("/a", false), ("c:/a", false), ("x/..", false)] { // nothing leaves its folder
            let y = d.join("c.zip");
            pack(&[("settings.txt".into(), data.join("settings.txt")), (n.into(), cfg.clone())], &y).unwrap();
            assert_eq!(entries(&y).is_some(), ok, "{n}");
        }
        let mut hurt = fs::read(&z).unwrap();
        let at = 30 + hurt[26] as usize; // the first byte of the first file
        hurt[at] ^= 1;
        fs::write(d.join("h.zip"), hurt).unwrap();
        assert!(entries(&d.join("h.zip")).is_none());
        fs::write(data.join("settings.txt"), "a=2").unwrap();
        fs::write(&cfg, "9").unwrap();
        let new = d.join("data.new");
        assert_eq!(data.with_extension("new"), new);
        assert!(!swap(&data, &cfg)); // nothing unpacked: nothing happens
        fs::create_dir_all(&new).unwrap();
        unpack(&entries(&z).unwrap(), &new).unwrap();
        assert!(swap(&data, &cfg));
        let r = |p: PathBuf| fs::read_to_string(p).unwrap();
        assert_eq!((r(data.join("settings.txt")), r(cfg.clone()), r(d.join(r"data.before\settings.txt"))), ("a=1".into(), "1 2".into(), "a=2".into()));
        assert!(odd.exists() && !data.join("start-log.txt").exists() && !data.join("panel.cfg").exists());
    }
}

#[test]
fn a_cut_swap_is_finished() {
    let d = std::env::temp_dir().join("duskayde-test-cut");
    let _ = fs::remove_dir_all(&d);
    let data = d.join("data");
    let make = |n: &str| { fs::create_dir_all(d.join(n)).unwrap(); fs::write(d.join(n).join("settings.txt"), n).unwrap() };
    let now = || fs::read_to_string(data.join("settings.txt")).unwrap_or_default();
    let mark = || fs::write(d.join("data.swap"), "").unwrap();
    make("data.before"); finish(&data); // you took it away yourself
    assert_eq!(now(), "");
    mark(); finish(&data);
    assert_eq!(now(), "data.before");
    mark(); make("data.new"); finish(&data); // it is there: nothing to do
    assert_eq!(now(), "data.before");
    fs::rename(&data, d.join("data.before")).unwrap(); mark(); finish(&data);
    assert!(now() == "data.new" && !d.join("data.swap").exists());
    fs::remove_dir_all(&d).unwrap();
}
