//! HOME is ours: Steam has two switches of its own that listen to that button ("Guide button focuses Steam" and the button combinations with it).
//! Steam writes its settings down when it closes, so they are changed while it is closed. When it runs already, it is closed the way its own
//! menu does it and opened again, small, once; never while a game runs or Steam is in front, and never by force.
use crate::{extras::hidden, game, shell, store::Store, tune};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::{Duration, Instant, SystemTime}};

const KEYS: [&str; 2] = ["Controller_CheckGuideButton", "SteamController_Enable_Chord"];
static WANT: AtomicBool = AtomicBool::new(false);
static MAY: AtomicBool = AtomicBool::new(false); // close and open it
static NEW: Mutex<Option<&'static str>> = Mutex::new(None);
/// Something to tell, once
pub fn news() -> Option<&'static str> { NEW.lock().ok()?.take() }

/// "key" "value" directly in the first bracket of Steam's text; how deep a line is counts
fn find(t: &str, key: &str) -> Option<(usize, usize, String)> {
    let (mut deep, mut at) = (0, 0);
    for l in t.split_inclusive('\n') {
        let x = l.trim();
        match x { "{" => deep += 1, "}" => deep -= 1, _ if deep == 1 => {
            let p: Vec<&str> = x.split('"').collect();
            if p.len() == 5 && p[1].eq_ignore_ascii_case(key) { return Some((at, at + l.len(), p[3].into())); }
        } _ => {} }
        at += l.len();
    }
    None
}
/// None = the line goes away
fn put(t: &str, key: &str, v: Option<&str>) -> Option<String> {
    let end = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let line = v.map_or(String::new(), |v| format!("\t\"{key}\"\t\t\"{v}\"{end}"));
    if let Some((a, b, _)) = find(t, key) { return Some(format!("{}{line}{}", &t[..a], &t[b..])); }
    let mut at = 0;
    for l in t.split_inclusive('\n') { at += l.len(); if l.trim() == "{" { return Some(format!("{}{line}{}", &t[..at], &t[at..])); } }
    None
}
/// A whole file of Steam's, nothing cut off
fn whole(t: &str) -> bool {
    let n = |c: &str| t.lines().filter(|l| l.trim() == c).count();
    t.trim_start_matches('\u{feff}').trim_start().starts_with("\"UserLocalConfigStore\"") && n("{") > 0 && n("{") == n("}")
}

fn root() -> Option<PathBuf> { if let Some(d) = tune::test() { return Some(d.join("steam")); } shell::steam() }
/// One for everybody who signs in here
fn files(r: &Path) -> Vec<PathBuf> { fs::read_dir(r.join("userdata")).into_iter().flatten().flatten().map(|e| e.path().join(r"config\localconfig.vdf")).filter(|p| p.is_file()).collect() }
fn runs() -> bool { if let Some(d) = tune::test() { return d.join("steam-runs.txt").exists(); } unsafe { game::running() }.iter().any(|p| p.1 == "steam") }
fn read(f: &Path) -> Option<String> { String::from_utf8(fs::read(f).ok()?).ok().filter(|t| whole(t)) }
fn write(f: &Path, t: &str) -> bool { let n = f.with_extension("vdf.duskayde"); let ok = whole(t) && fs::write(&n, t).is_ok() && fs::rename(&n, f).is_ok(); if !ok { let _ = fs::remove_file(&n); } ok }

/// How it was, and how often Steam was closed for it. In data\steam.txt
#[derive(Default)]
struct Mind { times: u32, old: BTreeMap<String, String> } // user|key -> value, empty = there was none
impl Mind {
    fn read(f: &Path) -> Mind {
        let t = fs::read_to_string(f).unwrap_or_default();
        let mut l = t.lines();
        Mind { times: l.next().and_then(|x| x.parse().ok()).unwrap_or(0), old: l.filter_map(|x| x.split_once('=')).map(|(a, b)| (a.into(), b.into())).collect() }
    }
    fn write(&self, f: &Path) { let _ = fs::write(f, std::iter::once(self.times.to_string()).chain(self.old.iter().map(|(a, b)| format!("{a}={b}"))).collect::<Vec<_>>().join("\n")); }
}
fn name(f: &Path, key: &str) -> String { format!("{}|{key}", f.components().rev().nth(2).map_or(String::new(), |c| c.as_os_str().to_string_lossy().into())) }
fn open_to(t: &str) -> bool { KEYS.iter().any(|k| find(t, k).is_none_or(|x| x.2 != "0")) }
fn answers(r: &Path) -> bool { files(r).iter().any(|f| read(f).is_some_and(|t| open_to(&t))) }
/// Only while Steam is closed. True = something changed
fn off(r: &Path, m: &mut Mind) -> bool {
    let mut did = false;
    for f in files(r) {
        let Some(mut t) = read(&f).filter(|t| open_to(t)) else { continue };
        let mut old = vec![];
        for k in KEYS {
            let was = find(&t, k).map(|x| x.2);
            if was.as_deref() == Some("0") { continue; }
            old.push((name(&f, k), was.unwrap_or_default()));
            if let Some(n) = put(&t, k, Some("0")) { t = n }
        }
        if !write(&f, &t) { continue; }
        for (a, b) in old { m.old.entry(a).or_insert(b); }
        did = true;
    }
    did
}
/// As you had it
fn back(r: &Path, m: &mut Mind) {
    for f in files(r) {
        let mine: Vec<(&str, String)> = KEYS.iter().filter_map(|k| m.old.get(&name(&f, k)).map(|v| (*k, v.clone()))).collect();
        if mine.is_empty() { continue; }
        let Some(mut t) = read(&f) else { continue };
        for (k, v) in &mine { if find(&t, k).is_some_and(|x| x.2 == "0") { if let Some(n) = put(&t, k, Some(v).filter(|v| !v.is_empty()).map(|v| v.as_str())) { t = n } } }
        if write(&f, &t) { for (k, _) in mine { m.old.remove(&name(&f, k)); } }
    }
}

/// No game, and you are not looking at Steam
fn calm() -> bool {
    if let Some(d) = tune::test() { return !d.join("steam-busy.txt").exists(); }
    if crate::start::GAME.load(Relaxed) { return false; }
    unsafe {
        let mut pid = 0;
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow(), &mut pid);
        let l = game::running();
        !l.iter().any(|p| p.0 == pid && p.1.starts_with("steam")) && !l.iter().any(|p| game::is_game(&game::path_of(p.0)))
    }
}
fn steam(r: &Path, what: &str) {
    if let Some(d) = tune::test() { // never the real one
        shell::paper(&format!("steam {what}"));
        let f = d.join("steam-runs.txt");
        if what == "-shutdown" { let _ = fs::remove_file(f); } else { let _ = fs::write(f, ""); }
        return;
    }
    let _ = hidden(&r.join("steam.exe").to_string_lossy()).arg(what).spawn();
}
fn again(r: &Path, m: &mut Mind, dir: &Path) {
    m.times += 1;
    m.write(&dir.join("steam.txt"));
    steam(r, "-shutdown");
    let t = Instant::now();
    while runs() && t.elapsed().as_secs() < 60 { std::thread::sleep(Duration::from_millis(500)) }
    if runs() { crate::start::wrote(dir, "STEAM: it did not close, HOME stays as it is"); return; } // it asks you something: never by force
    std::thread::sleep(Duration::from_millis(if tune::test().is_some() { 100 } else { 1500 })); // its last files
    let did = off(r, m);
    m.write(&dir.join("steam.txt"));
    steam(r, "-silent");
    crate::start::wrote(dir, if did { "STEAM: HOME is ours now" } else { "STEAM: could not be changed" });
    if did { *NEW.lock().unwrap() = Some("Steam no longer opens on it") }
}

/// Big Picture goes, Steam stays: its own address for that
pub fn small() { if let Some(r) = root() { steam(&r, "steam://close/bigpicture") } }
/// As the settings say
pub fn follow(s: &Store, on: bool) {
    WANT.store(on, Relaxed);
    MAY.store(s.on("notch_joysteam"), Relaxed);
    static RUNS: AtomicBool = AtomicBool::new(false);
    let dir = s.dir.clone();
    if !on && !dir.join("steam.txt").exists() || RUNS.swap(true, Relaxed) { return; }
    std::thread::spawn(move || {
        let (f, test) = (dir.join("steam.txt"), tune::test().is_some());
        let (mut m, mut tried, mut seen, mut quiet) = (Mind::read(&f), false, None::<Vec<Option<SystemTime>>>, 0);
        loop {
            std::thread::sleep(Duration::from_millis(if test { 300 } else { 3000 }));
            let Some(r) = root() else { continue };
            let (on, runs) = (WANT.load(Relaxed), runs());
            if !on {
                (tried, seen) = (false, None);
                if !runs && !m.old.is_empty() { back(&r, &mut m); }
                if m.old.is_empty() && f.exists() { m = Mind::default(); let _ = fs::remove_file(&f); }
                continue;
            }
            if !crate::joy::seen() { continue; } // no controller: nothing of Steam is touched
            // read again only when Steam wrote something
            let now: Vec<_> = files(&r).iter().map(|p| fs::metadata(p).and_then(|x| x.modified()).ok()).collect();
            if seen.as_ref() == Some(&now) { continue; }
            if !answers(&r) { seen = Some(now); continue; }
            if !runs { if off(&r, &mut m) { m.write(&f) } else { seen = Some(now) } continue; }
            // it runs: closed and opened again, once a day at most and three times in all
            if tried || m.times >= 3 || !MAY.load(Relaxed) { continue; }
            quiet = if calm() { quiet + 1 } else { 0 };
            if quiet >= if test { 3 } else { 10 } { tried = true; again(&r, &mut m, &dir) }
        }
    });
}
/// Duskayde leaves this PC: as it was, when Steam is closed
pub fn away(dir: &Path) { if let Some(r) = root().filter(|_| dir.join("steam.txt").exists() && !runs()) { back(&r, &mut Mind::read(&dir.join("steam.txt"))) } }

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "\"UserLocalConfigStore\"\n{\n\t\"Broadcast\"\n\t{\n\t\t\"Controller_CheckGuideButton\"\t\t\"7\"\n\t}\n\t\"Controller_CheckGuideButton\"\t\t\"1\"\n\t\"x\"\t\t\"a \\\" { b\"\n}\n";
    #[test]
    fn only_these_lines() {
        assert_eq!(find(T, KEYS[0]).unwrap().2, "1"); // not the one deeper inside
        assert!(find(T, KEYS[1]).is_none() && open_to(T) && whole(T) && !whole(&T[..60]) && !whole(""));
        let a = put(&put(T, KEYS[0], Some("0")).unwrap(), KEYS[1], Some("0")).unwrap();
        assert!(!open_to(&a) && whole(&a) && a.contains("\"7\""));
        assert_eq!(put(&put(&a, KEYS[0], Some("1")).unwrap(), KEYS[1], None).unwrap(), T); // to the letter
    }
    #[test]
    fn there_and_back() {
        let r = std::env::temp_dir().join(format!("nd-steam-{}", std::process::id()));
        for u in ["11", "22"] { fs::create_dir_all(r.join("userdata").join(u).join("config")).unwrap(); fs::write(r.join("userdata").join(u).join(r"config\localconfig.vdf"), T).unwrap(); }
        let g = r.join(r"userdata\22\config\localconfig.vdf");
        let mut m = Mind::default();
        assert!(answers(&r) && off(&r, &mut m) && !answers(&r) && !off(&r, &mut m));
        assert_eq!(m.old.len(), 4);
        m.write(&r.join("s.txt"));
        let mut m = Mind::read(&r.join("s.txt"));
        fs::write(&g, "half a file {").unwrap();
        back(&r, &mut m);
        assert_eq!(fs::read_to_string(r.join(r"userdata\11\config\localconfig.vdf")).unwrap(), T);
        assert_eq!((fs::read_to_string(&g).unwrap().as_str(), m.old.len()), ("half a file {", 2)); // not touched, it waits
        fs::remove_dir_all(&r).unwrap();
    }
    /// By hand, only reads: the real files of this PC, and what would become of them
    #[test]
    #[ignore]
    fn real() {
        let r = shell::steam().unwrap();
        for f in files(&r) { let t = read(&f); println!("STEAM whole {} open {:?} same {}", t.is_some(), t.as_ref().map(|t| open_to(t)), t.is_some_and(|t| KEYS.iter().all(|k| find(&t, k).is_none_or(|x| put(&t, k, Some(&x.2)).unwrap() == t)))) }
        println!("STEAM runs {} calm {}", runs(), calm());
    }
}
