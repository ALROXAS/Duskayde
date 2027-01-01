//! What is being downloaded right now, for the free place beside the clock: games of Steam, files of your browsers.
//! Looks at files only: Steam's own log, the file that grows, and how big a browser says it will be.
use crate::{game, shell};
use std::{collections::HashMap, ffi::{c_char, c_void, CStr, CString}, fs, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex, Once}, time::{Duration, Instant, SystemTime}};
use windows_sys::Win32::{Foundation::CloseHandle, System::{LibraryLoader::*, Threading::*}};

/// part: 0 - 1, None = nobody says how big it will be. left: seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Load { pub name: String, pub got: f64, pub total: f64, pub part: Option<f32>, pub left: Option<u32>, pub pic: Option<PathBuf>, pub done: bool,
    /// Windows' picture for this kind of file (or of the finished file itself), and where the finished file lies
    pub icon: Option<PathBuf>, pub file: Option<PathBuf> }
pub static WANT: AtomicBool = AtomicBool::new(false);
/// The strip in the taskbar shows them
pub static STRIP: AtomicBool = AtomicBool::new(false);
/// The notch shows them
pub static NOTCH: AtomicBool = AtomicBool::new(false);
static NOW: Mutex<Vec<Load>> = Mutex::new(vec![]);
pub fn now() -> Vec<Load> { NOW.lock().unwrap().clone() }

/// How fast something grows, evened out, so that "5 min" does not jump around
#[derive(Clone, Debug)]
struct Pace { was: f64, at: Instant, v: f64, grew: Instant }
impl Pace {
    fn new(v: f64) -> Pace { let n = Instant::now(); Pace { was: v, at: n, v: 0.0, grew: n } }
    fn add(&mut self, now: f64) {
        let dt = self.at.elapsed().as_secs_f64();
        if now > self.was { self.grew = Instant::now() }
        if dt < 0.3 { return; }
        let v = ((now - self.was) / dt).max(0.0);
        let q = if self.v == 0.0 { 1.0 } else { 1.0 - (-dt / 8.0).exp() };
        self.v += (v - self.v) * q;
        (self.was, self.at) = (now, Instant::now());
    }
    fn left(&self, to_go: f64) -> Option<u32> { (self.v > 0.0).then(|| (to_go / self.v).min(359_999.0) as u32) }
}

/// Pictures for files: while one comes in there is only its kind, once it is there it has its own
struct Icons { dir: PathBuf, kinds: HashMap<String, Option<PathBuf>>, own: Vec<(PathBuf, Option<PathBuf>)>, n: usize }
/// "Mod pack.ZIP" -> "zip". Nothing odd: it becomes part of a file name
fn kind(name: &str) -> Option<String> {
    let k = name.rsplit_once('.')?.1.to_lowercase();
    (!k.is_empty() && k.len() <= 8 && k.bytes().all(|c| c.is_ascii_alphanumeric()) && !["lnk", "url", "pif", "ini"].contains(&k.as_str())).then_some(k)
}
impl Icons {
    fn give(&mut self, l: &mut Load) {
        if l.pic.is_some() { return; }
        if let Some(f) = l.file.as_ref().filter(|_| l.done) {
            if let Some(o) = self.own.iter().find(|o| o.0 == *f) { l.icon.clone_from(&o.1) } else {
                self.n = (self.n + 1) % 8;
                let to = self.dir.join(format!("done{}.png", self.n));
                let _ = fs::create_dir_all(&self.dir);
                let p = unsafe { shell::save_thumb(f, &to) }.then_some(to);
                if self.own.len() >= 8 { self.own.remove(0); }
                self.own.push((f.clone(), p.clone()));
                l.icon = p;
            }
        }
        if l.icon.is_some() { return; }
        let Some(k) = kind(&l.name) else { return };
        let dir = &self.dir;
        l.icon = self.kinds.entry(k.clone()).or_insert_with(|| {
            let to = dir.join(format!("{k}.png"));
            if to.exists() { return Some(to); }
            let _ = fs::create_dir_all(dir);
            let empty = dir.join(format!("kind.{k}")); // Windows only looks at how it ends
            fs::write(&empty, b"").ok()?;
            let ok = unsafe { shell::save_small(&empty, &to) };
            let _ = fs::remove_file(&empty);
            ok.then_some(to)
        }).clone();
    }
}

pub fn start(dir: &Path) {
    static ONE: Once = Once::new();
    let dir = dir.join("Small kinds");
    ONE.call_once(|| { std::thread::spawn(|| {
        unsafe { crate::gfx::co_start(); }
        let mut icons = Icons { dir, kinds: HashMap::new(), own: vec![], n: 0 };
        let mut w = Watch::new(Places::of_this_pc());
        loop {
            if !WANT.load(Relaxed) && !NOTCH.load(Relaxed) && !STRIP.load(Relaxed) { std::thread::sleep(Duration::from_millis(700)); continue; }
            let mut l = w.look();
            for x in &mut l { icons.give(x) }
            let busy = !l.is_empty();
            *NOW.lock().unwrap() = l;
            std::thread::sleep(Duration::from_millis(if busy { 1000 } else { 2000 }));
        }
    }); });
}

struct Places { downloads: PathBuf, browsers: Vec<PathBuf>, steam: Option<PathBuf>, io: Option<PathBuf> }
impl Places {
    fn of_this_pc() -> Places {
        if let Ok(d) = std::env::var("DUSKAYDE_DATA") { return Places::under(&PathBuf::from(d).join(r"fake\loads")); }
        Places { downloads: crate::updates::downloads(), browsers: browsers(), steam: shell::steam(), io: None }
    }
    /// Made-up ones for a test
    fn under(d: &Path) -> Places { Places { downloads: d.join("Downloads"), browsers: vec![d.join("History")], steam: Some(d.join("Steam")), io: Some(d.join("io.txt")) } }
}
/// The list of downloads of every browser made from Chromium
fn browsers() -> Vec<PathBuf> {
    let (local, roam) = (shell::folder(0x1c), shell::folder(0x1a));
    let dirs = |p: &Path| fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    let mut v = vec![];
    for b in [r"BraveSoftware\Brave-Browser", r"Google\Chrome", r"Microsoft\Edge", "Vivaldi", "Chromium"] { v.extend(dirs(&local.join(b).join("User Data")).into_iter().map(|p| p.join("History"))) }
    for p in dirs(&roam.join("Opera Software")) { v.push(p.join("History")); v.push(p.join(r"Default\History")) }
    v.retain(|p| p.exists());
    v
}

struct File { pace: Pace, total: f64, name: String, to: PathBuf }
struct Game { name: String, pic: Option<PathBuf>, bytes: f64, from: f64, stage: f64, base: Option<f64>, runs: bool, pace: Pace, part: f32 }
struct Watch { p: Places, sql: Option<Sql>, read: HashMap<PathBuf, SystemTime>, files: HashMap<PathBuf, File>, at: u64, games: HashMap<String, Game>, done: Vec<(Load, Instant)>, steam: u32, tail: String, asked: Option<Instant> }

const ENDS: [&str; 6] = [".crdownload", ".part", ".!qb", ".fdmdownload", ".opdownload", ".download"];
fn coming(p: &Path) -> Option<String> {
    let n = p.file_name()?.to_string_lossy().to_string();
    let low = n.to_lowercase();
    ENDS.iter().find(|x| low.ends_with(*x)).map(|x| n[..n.len() - x.len()].to_string())
}
impl Watch {
    fn new(p: Places) -> Watch { Watch { p, sql: Sql::new(), read: HashMap::new(), files: HashMap::new(), at: u64::MAX, games: HashMap::new(), done: vec![], steam: 0, tail: String::new(), asked: None } }
    fn look(&mut self) -> Vec<Load> {
        let mut l = self.look_files();
        l.extend(self.look_steam());
        self.done.retain(|d| d.1.elapsed().as_secs() < 7);
        l.extend(self.done.iter().map(|d| d.0.clone()));
        l
    }

    fn look_files(&mut self) -> Vec<Load> {
        let mut seen: Vec<PathBuf> = fs::read_dir(&self.p.downloads).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| coming(p).is_some()).collect();
        // what the browsers say: how big, and the files they put elsewhere. Only after their list changed.
        let unknown = seen.iter().any(|p| self.files.get(p).is_none_or(|f| f.total == 0.0));
        for b in &self.p.browsers {
            let Ok(t) = fs::metadata(b).and_then(|m| m.modified()) else { continue };
            if self.read.get(b) == Some(&t) && !(unknown && self.asked.is_none_or(|a| a.elapsed().as_secs() >= 3)) { continue; }
            self.read.insert(b.clone(), t);
            let Some(s) = &self.sql else { break };
            for (now, to, total) in s.downloads(b) {
                let p = PathBuf::from(now);
                let Ok(m) = fs::metadata(&p) else { continue }; // stopped long ago
                if !seen.contains(&p) { seen.push(p.clone()) }
                let f = self.files.entry(p).or_insert_with(|| File { pace: Pace::new(m.len() as f64), total: 0.0, name: String::new(), to: PathBuf::new() });
                f.total = total;
                if !to.is_empty() { f.to = to.into(); f.name = f.to.file_name().unwrap_or_default().to_string_lossy().into() }
            }
        }
        if unknown && self.asked.is_none_or(|a| a.elapsed().as_secs() >= 3) { self.asked = Some(Instant::now()) }
        let mut out = vec![];
        for p in self.files.keys().cloned().collect::<Vec<_>>() { if !seen.contains(&p) && fs::metadata(&p).is_ok() { seen.push(p) } }
        for p in &seen {
            let Ok(m) = fs::metadata(p) else { continue };
            let size = m.len() as f64;
            let new = m.created().ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() < 12);
            let f = self.files.entry(p.clone()).or_insert_with(|| {
                let mut f = File { pace: Pace::new(size), total: 0.0, name: String::new(), to: PathBuf::new() };
                if !new { f.pace.grew = Instant::now().checked_sub(Duration::from_secs(60)).unwrap_or(f.pace.grew) } // lies there since long: shown once it grows
                f
            });
            if f.name.is_empty() { if let Some(n) = coming(p) { if !n.starts_with("Unconfirmed ") { f.to = p.with_file_name(&n); f.name = n } } }
            f.pace.add(size);
            if f.pace.grew.elapsed().as_secs() > 15 { continue; } // paused, or left behind
            let part = (f.total > 0.0).then(|| (size / f.total).min(1.0) as f32);
            out.push(Load { name: if f.name.is_empty() { "Download".into() } else { f.name.clone() }, got: size, total: f.total, part, left: part.and_then(|_| f.pace.left((f.total - size).max(0.0))), pic: None, done: false, icon: None, file: None });
        }
        let gone: Vec<PathBuf> = self.files.keys().filter(|p| !seen.contains(p)).cloned().collect();
        for p in gone {
            let f = self.files.remove(&p).unwrap();
            // it has its real name now: finished. Not there: you stopped it.
            if f.pace.grew.elapsed().as_secs() <= 20 && f.to.exists() { self.done.push((Load { name: f.name, got: f.total, total: f.total, part: Some(1.0), left: None, pic: None, done: true, icon: None, file: Some(f.to) }, Instant::now())) }
        }
        out
    }

    /// Steam writes into its log what it begins, how big it is and when it ends. How far it is: what Steam wrote to the drive since.
    fn look_steam(&mut self) -> Vec<Load> {
        let Some(s) = self.p.steam.clone() else { return vec![] };
        let log = s.join(r"logs\content_log.txt");
        let len = fs::metadata(&log).map_or(0, |m| m.len());
        let first = self.at == u64::MAX;
        if first || len < self.at { self.at = len.saturating_sub(if first { 400_000 } else { 0 }) } // a new log: from its start
        if len < self.at { self.at = 0 }
        if len > self.at {
            let mut b = vec![];
            if let Ok(mut f) = fs::File::open(&log) { let _ = f.seek(SeekFrom::Start(self.at)); let _ = f.take(len - self.at).read_to_end(&mut b); }
            self.at += b.len() as u64;
            let t = std::mem::take(&mut self.tail) + &String::from_utf8_lossy(&b);
            let end = t.rfind('\n').map_or(0, |i| i + 1);
            self.tail = t[end..].into();
            for l in t[..end].lines() { self.steam_line(l, first) }
        }
        if !self.games.values().any(|g| g.runs) { self.steam = 0; return vec![]; }
        let Some(io) = self.written() else { self.games.clear(); return vec![] }; // Steam is closed
        let mut out = vec![];
        for (id, g) in &mut self.games {
            if !g.runs || g.bytes < 1.0e6 { continue; }
            if g.name.is_empty() {
                let t = fs::read_to_string(s.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
                let libs = std::iter::once(s.clone()).chain(game::vdf(&t, "path").map(|p| PathBuf::from(p.replace(r"\\", r"\"))));
                let m = libs.into_iter().find_map(|l| fs::read(l.join("steamapps").join(format!("appmanifest_{id}.acf"))).ok()).map_or(String::new(), |b| String::from_utf8_lossy(&b).into());
                let n = |k: &str| game::vdf(&m, k).next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                g.name = game::vdf(&m, "name").next().unwrap_or("Steam game").into();
                if g.base.is_none() && n("BytesToStage") == g.stage { g.from = g.from.max(n("BytesStaged")) } // it ran before Duskayde did
                g.pic = cover(&s.join(r"appcache\librarycache").join(id));
            }
            let base = *g.base.get_or_insert(io);
            let part = ((g.from + (io - base).max(0.0)) / g.stage.max(1.0)).clamp(0.0, 0.99);
            g.part = part as f32;
            g.pace.add(part);
            out.push(Load { name: g.name.clone(), got: part * g.bytes, total: g.bytes, part: Some(g.part), left: g.pace.left(1.0 - part), pic: g.pic.clone(), done: false, icon: None, file: None });
        }
        out
    }
    fn steam_line(&mut self, l: &str, old: bool) {
        let Some((id, t)) = l.split_once("] AppID ").and_then(|x| x.1.split_once(' ')) else { return };
        if let Some(t) = t.strip_prefix("update started : download ") {
            let pair = |s: &str| s.split_once('/').map(|(a, b)| (a.trim().parse::<f64>().unwrap_or(0.0), b.trim().parse::<f64>().unwrap_or(0.0)));
            let (Some((got, bytes)), Some((from, stage))) = (t.split(',').next().and_then(pair), t.split("stage ").nth(1).and_then(pair)) else { return };
            let _ = got;
            let base = if old { None } else { self.written() };
            let keep = self.games.remove(id);
            let (name, pic) = keep.map_or((String::new(), None), |k| (k.name, k.pic));
            self.games.insert(id.into(), Game { name, pic, bytes, from, stage, base, runs: true, pace: Pace::new(from / stage.max(1.0)), part: 0.0 });
        } else if t.starts_with("finished update") {
            if let Some(g) = self.games.remove(id) { if !old && !g.name.is_empty() && g.bytes >= 1.0e6 { self.done.push((Load { name: g.name, got: g.bytes, total: g.bytes, part: Some(1.0), left: None, pic: g.pic, done: true, icon: None, file: None }, Instant::now())) } }
        } else if let Some(t) = t.strip_prefix("state changed : ") { if !t.contains("Update Running") { self.games.remove(id); } } // paused, stopped
    }
    /// Bytes Steam wrote to the drives since it runs
    fn written(&mut self) -> Option<f64> {
        if let Some(f) = &self.p.io { return fs::read_to_string(f).ok()?.trim().parse().ok(); }
        unsafe {
            let ask = |pid: u32| {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if h.is_null() { return None; }
                let mut c: IO_COUNTERS = std::mem::zeroed();
                let ok = GetProcessIoCounters(h, &mut c);
                CloseHandle(h);
                (ok != 0).then_some(c.WriteTransferCount as f64)
            };
            if self.steam == 0 { self.steam = game::running().into_iter().find(|p| p.1 == "steam")?.0 }
            let v = ask(self.steam);
            if v.is_none() { self.steam = 0 }
            v
        }
    }
}
/// The picture Steam keeps of a game, the upright one first
fn cover(d: &Path) -> Option<PathBuf> {
    let l: Vec<PathBuf> = fs::read_dir(d).ok()?.flatten().flat_map(|e| if e.path().is_dir() { fs::read_dir(e.path()).into_iter().flatten().flatten().map(|x| x.path()).collect() } else { vec![e.path()] }).collect();
    ["library_600x900.jpg", "library_capsule.jpg", "library_header.jpg", "header.jpg"].iter().find_map(|n| l.iter().find(|p| p.ends_with(n)).cloned())
}

// ---------------------------------------------------------------- the list of a browser (Windows reads such files itself: winsqlite3.dll)
struct Sql { open: Open, prepare: Prepare, step: One, text: Text, num: Num, finish: One, close: One }
type Open = unsafe extern "system" fn(*const c_char, *mut *mut c_void, i32, *const c_char) -> i32;
type Prepare = unsafe extern "system" fn(*mut c_void, *const c_char, i32, *mut *mut c_void, *mut *const c_char) -> i32;
type One = unsafe extern "system" fn(*mut c_void) -> i32;
type Text = unsafe extern "system" fn(*mut c_void, i32) -> *const c_char;
type Num = unsafe extern "system" fn(*mut c_void, i32) -> i64;
impl Sql {
    fn new() -> Option<Sql> {
        unsafe {
            let m = LoadLibraryExW(crate::gfx::wide("winsqlite3.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if m.is_null() { return None; }
            macro_rules! f { ($n:literal, $t:ty) => { std::mem::transmute::<_, $t>(GetProcAddress(m, $n.as_ptr() as *const u8)?) } }
            Some(Sql { open: f!(c"sqlite3_open_v2", Open), prepare: f!(c"sqlite3_prepare_v2", Prepare), step: f!(c"sqlite3_step", One), text: f!(c"sqlite3_column_text", Text), num: f!(c"sqlite3_column_int64", Num), finish: f!(c"sqlite3_finalize", One), close: f!(c"sqlite3_close", One) })
        }
    }
    /// Files that are on their way: where, what they will be called, how big. Reads nothing else in there, changes nothing.
    fn downloads(&self, f: &Path) -> Vec<(String, String, f64)> {
        let p: String = f.to_string_lossy().replace('\\', "/").replace('%', "%25").replace('?', "%3f").replace('#', "%23");
        let Ok(p) = CString::new(format!("file:///{p}?immutable=1")) else { return vec![] };
        let mut out = vec![];
        unsafe {
            let (mut db, mut st) = (std::ptr::null_mut(), std::ptr::null_mut());
            if (self.open)(p.as_ptr(), &mut db, 0x41, std::ptr::null()) == 0
                && (self.prepare)(db, c"select current_path, target_path, total_bytes from downloads where state = 0".as_ptr(), -1, &mut st, std::ptr::null_mut()) == 0 {
                let text = |i| { let t = (self.text)(st, i); if t.is_null() { String::new() } else { CStr::from_ptr(t).to_string_lossy().to_string() } };
                while out.len() < 50 && (self.step)(st) == 100 { out.push((text(0), text(1), (self.num)(st, 2).max(0) as f64)) }
                (self.finish)(st);
            }
            (self.close)(db);
        }
        out
    }
}

pub fn left(s: u32) -> String {
    match s { 0..=59 => format!("{} sec", s.max(1)), 60..=3599 => format!("{} min", s.div_ceil(60)), _ => format!("{}h {}m", s / 3600, s % 3600 / 60) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds_of_files() {
        assert_eq!(kind("Mod pack.ZIP").as_deref(), Some("zip"));
        for n in ["Download", "x.", "a.b/c", "x.lnk", r"a.\..\x", "x.verylongend"] { assert_eq!(kind(n), None, "{n}") }
    }
    fn place(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("nd-loads-{n}")); let _ = fs::remove_dir_all(&d); for x in ["Downloads", r"Steam\logs", r"Steam\steamapps"] { fs::create_dir_all(d.join(x)).unwrap() } d }
    #[test]
    fn steam_from_start_to_end() {
        let d = place("steam");
        let log = d.join(r"Steam\logs\content_log.txt");
        let say = |t: &str| { use std::io::Write; fs::OpenOptions::new().create(true).append(true).open(&log).unwrap().write_all(t.as_bytes()).unwrap() };
        fs::write(d.join(r"Steam\steamapps\appmanifest_7.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"7\"\n\t\"name\"\t\t\"My Game\"\n\t\"BytesToStage\"\t\t\"200000000\"\n}").unwrap();
        say("[2026-12-19 17:24:54] AppID 5 finished update, 1 mounted depots\n");
        fs::write(d.join("io.txt"), "1000").unwrap();
        let mut w = Watch::new(Places::under(&d));
        assert!(w.look().is_empty());
        say("[2026-12-19 17:24:54] AppID 7 state changed : Update Required,Update Queued,Update Running,Update Started,\n[2026-12-19 17:24:54] AppID 7 update started : download 0/100000000, store 0/0, reuse 0/0, delta 0/0, stage 0/200000000 \n[2026-12-19 17:2");
        assert_eq!(w.look()[0].part, Some(0.0));
        fs::write(d.join("io.txt"), "50001000").unwrap();
        let l = w.look();
        assert_eq!((l.len(), l[0].name.as_str(), l[0].part, l[0].got), (1, "My Game", Some(0.25), 25.0e6));
        say("4:55] AppID 7 state changed : Update Required,Update Queued,Update Started, (Suspended)\n");
        assert!(w.look().is_empty());
        say("[2026-12-19 17:25:54] AppID 7 update started : download 30000000/100000000, store 0/0, reuse 0/0, delta 0/0, stage 60000000/200000000 \n");
        assert_eq!(w.look()[0].part, Some(0.3));
        say("[2026-12-19 17:26:54] AppID 7 finished update, 1 mounted depots (BuildID 1) : 8 (9),\n");
        let l = w.look();
        assert!(l.len() == 1 && l[0].done, "{l:?}");
    }
    #[test]
    fn files_of_a_browser() {
        let d = place("files");
        let f = d.join(r"Downloads\Film.mkv.crdownload");
        fs::write(&f, vec![0; 1000]).unwrap();
        let mut w = Watch::new(Places::under(&d));
        let l = w.look();
        assert_eq!((l.len(), l[0].name.as_str(), l[0].part), (1, "Film.mkv", None));
        fs::rename(&f, d.join(r"Downloads\Film.mkv")).unwrap();
        assert!(w.look()[0].done);
        fs::write(&f, "x").unwrap(); w.look(); fs::remove_file(&f).unwrap(); fs::remove_file(d.join(r"Downloads\Film.mkv")).unwrap();
        assert_eq!(w.look().iter().filter(|l| !l.done).count(), 0); // stopped
    }
    /// The real places of this PC answer, whatever they say
    #[test]
    fn this_pc() {
        let s = Sql::new().expect("winsqlite3");
        for b in browsers() { println!("{} unfinished", s.downloads(&b).len()) }
        let mut w = Watch::new(Places { io: None, ..Places { downloads: crate::updates::downloads(), browsers: browsers(), steam: shell::steam(), io: None } });
        let t = Instant::now(); let n = w.look().len(); let a = t.elapsed(); let t = Instant::now(); w.look();
        println!("{n} now, first look {a:?}, then {:?}", t.elapsed());
    }
}
