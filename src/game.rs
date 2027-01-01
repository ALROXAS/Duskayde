//! Which program is in front, is it one of your games, and how long you play it.
use crate::{shell, store::{stem, App, Store}};
use std::{fs, mem::{size_of, zeroed}, path::{Path, PathBuf}, ptr::null_mut, time::Instant};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{Diagnostics::ToolHelp::*, Threading::*}, UI::WindowsAndMessaging::*};

/// The window in front. full = it fills its whole screen.
#[derive(Clone)]
pub struct Front { pub hwnd: HWND, pub pid: u32, pub exe: String, pub screen: RECT, pub full: bool }

/// Windows itself and Duskayde: never "a program in front".
const SHELL: [&str; 7] = ["Progman", "WorkerW", "Shell_TrayWnd", "RainmeterMeterWindow", "Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow", "ForegroundStaging"];

pub unsafe fn path_of(pid: u32) -> String {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() { return String::new(); }
    let (mut b, mut n) = ([0u16; 1024], 1024);
    let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n);
    CloseHandle(h);
    if ok == 0 { String::new() } else { String::from_utf16_lossy(&b[..n as usize]) }
}
pub unsafe fn exe_of(pid: u32) -> String { name(&path_of(pid)) }
fn name(path: &str) -> String { path.rsplit('\\').next().unwrap_or("").to_lowercase() }
unsafe fn alive(pid: u32) -> bool {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() { return false; }
    let mut c = 0;
    let ok = GetExitCodeProcess(h, &mut c);
    CloseHandle(h);
    ok != 0 && c == STILL_ACTIVE as u32
}

pub unsafe fn front() -> Option<Front> {
    let mut h = GetForegroundWindow();
    if let Some(d) = crate::tune::test() { if let Ok(t) = fs::read_to_string(d.join("front.txt")) { h = t.trim().parse::<usize>().unwrap_or(0) as HWND } } // a test says what is in front, so nobody's window is disturbed
    if h.is_null() { return None; }
    about(h)
}
/// It has the whole screen for itself. A maximized window with a frame does not, even where no taskbar takes room from it;
/// some games are maximized too, but without any frame
fn fills(zoomed: bool, style: u32, r: &RECT, s: &RECT) -> bool {
    r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom && (!zoomed || style & (WS_CAPTION | WS_THICKFRAME) == 0)
}
#[test]
fn a_maximized_game_fills_the_screen() {
    let r = |l, t, x, b| RECT { left: l, top: t, right: x, bottom: b };
    let s = r(0, 0, 2560, 1440);
    assert!(fills(false, WS_POPUP, &s, &s) && fills(true, WS_POPUP | WS_MAXIMIZE, &s, &s));
    assert!(!fills(true, WS_OVERLAPPEDWINDOW | WS_MAXIMIZE, &r(-8, -8, 2568, 1448), &s)); // a browser over a taskbar that hides
    assert!(!fills(true, WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, &r(-8, -8, 2568, 1448), &s));
    assert!(!fills(true, WS_POPUP | WS_MAXIMIZE, &r(0, 0, 2560, 1392), &s)); // the taskbar has its room
}
pub unsafe fn about(h: HWND) -> Option<Front> {
    let mut b = [0u16; 128];
    let n = GetClassNameW(h, b.as_mut_ptr(), 128).max(0) as usize;
    let class = String::from_utf16_lossy(&b[..n]);
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == 0 || pid == GetCurrentProcessId() || SHELL.contains(&class.as_str()) { return None; }
    if class == "ApplicationFrameWindow" { // Microsoft Store game: Windows' frame is in front, the game is inside it
        let core = crate::gfx::wide("Windows.UI.Core.CoreWindow");
        let mut c = null_mut();
        loop {
            c = FindWindowExW(h, c, core.as_ptr(), std::ptr::null());
            if c.is_null() { break; }
            let mut p = 0;
            GetWindowThreadProcessId(c, &mut p);
            if p != 0 && p != pid { pid = p; break; }
        }
    }
    let (mut r, mut m): (RECT, MONITORINFO) = (zeroed(), zeroed());
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetWindowRect(h, &mut r);
    GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
    let s = m.rcMonitor;
    let full = fills(IsZoomed(h) != 0, GetWindowLongPtrW(h, GWL_STYLE) as u32, &r, &s);
    Some(Front { hwnd: h, pid, exe: name(&path_of(pid)), screen: s, full })
}

/// The game you see while something else has the keyboard, like a chat on the other screen: it fills its screen and nothing lies over it.
/// first: the process of the game you play; it wins over others.
pub unsafe fn seen(first: u32, no: &[&str]) -> Option<Front> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 { (*(l as *mut Vec<HWND>)).push(h); 1 }
    let mut all: Vec<HWND> = vec![];
    EnumWindows(Some(each), &mut all as *mut _ as LPARAM); // from the top down
    let (mut over, mut found): (Vec<RECT>, Vec<Front>) = (vec![], vec![]);
    for h in all {
        let mut r = zeroed();
        if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 || hides(h) || GetWindowRect(h, &mut r) == 0 { continue; }
        if let Some(f) = about(h).filter(|f| f.full && !no.contains(&f.exe.as_str()) && !over.iter().any(|o| covers(o, &f.screen))) { if !is_tool(&path_of(f.pid).to_lowercase()) { found.push(f) } }
        over.push(r);
    }
    let i = found.iter().position(|f| f.pid == first).unwrap_or(0);
    (i < found.len()).then(|| found.swap_remove(i))
}
/// Everything that fills a screen, from the top down, also when windows lie over it
pub unsafe fn all_full() -> Vec<Front> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
        if IsWindowVisible(h) != 0 && IsIconic(h) == 0 && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 && !hides(h) { if let Some(f) = about(h).filter(|f| f.full) { (*(l as *mut Vec<Front>)).push(f) } }
        1
    }
    let mut v: Vec<Front> = vec![];
    EnumWindows(Some(each), &mut v as *mut _ as LPARAM);
    v
}
/// Does this program fill a screen right now, whatever lies over it? Not when it is minimized
pub unsafe fn on_screen(pid: u32) -> bool {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
        let x = &mut *(l as *mut (u32, bool));
        let mut p = 0;
        GetWindowThreadProcessId(h, &mut p);
        x.1 |= p == x.0 && IsWindowVisible(h) != 0 && IsIconic(h) == 0 && !hides(h) && about(h).is_some_and(|f| f.full);
        !x.1 as i32
    }
    let mut x = (pid, false);
    EnumWindows(Some(each), &mut x as *mut _ as LPARAM);
    x.1
}
/// Windows keeps some windows "visible" that nobody sees: sleeping apps, other desktops
pub unsafe fn hides(h: HWND) -> bool {
    let mut c = 0u32;
    windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows_sys::Win32::Graphics::Dwm::DWMWA_CLOAKED as u32, &mut c as *mut _ as *mut _, 4);
    c != 0
}
/// More than a small corner of it
fn covers(o: &RECT, s: &RECT) -> bool {
    let (w, h) = (o.right.min(s.right) - o.left.max(s.left), o.bottom.min(s.bottom) - o.top.max(s.top));
    w > 0 && h > 0 && w as i64 * h as i64 * 100 > (s.right - s.left) as i64 * (s.bottom - s.top) as i64 * 5
}

/// The programs that have a window now, the one you used last first
pub unsafe fn opened() -> Vec<String> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
        if IsWindowVisible(h) != 0 && GetWindowTextLengthW(h) > 0 && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 {
            let l = &mut *(l as *mut Vec<String>);
            if let Some(f) = about(h) { if !f.exe.is_empty() && f.exe != "applicationframehost.exe" && f.exe != "duskayde.exe" && f.exe != concat!(old_low!(), ".exe") && !l.contains(&f.exe) { l.push(f.exe) } }
        }
        1
    }
    let mut l: Vec<String> = vec![];
    EnumWindows(Some(each), &mut l as *mut _ as LPARAM);
    l
}

/// A program and everything it started: some games draw in a helper process.
pub unsafe fn family(pid: u32) -> Vec<u32> {
    let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    let mut e: PROCESSENTRY32W = zeroed();
    e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let (mut all, mut ok) = (vec![], Process32FirstW(s, &mut e));
    while ok != 0 { all.push((e.th32ParentProcessID, e.th32ProcessID)); ok = Process32NextW(s, &mut e); }
    CloseHandle(s);
    let (mut out, mut i) = (vec![pid], 0);
    while i < out.len() {
        for (p, c) in &all { if *p == out[i] && *c != 0 && !out.contains(c) { out.push(*c) } }
        i += 1;
    }
    out
}

/// Every program that runs: number, name without .exe in small letters
pub unsafe fn running() -> Vec<(u32, String)> {
    let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    let mut e: PROCESSENTRY32W = zeroed();
    e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let (mut l, mut ok) = (vec![], Process32FirstW(s, &mut e));
    while ok != 0 {
        let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
        l.push((e.th32ProcessID, stem(&String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase()).to_string()));
        ok = Process32NextW(s, &mut e);
    }
    CloseHandle(s);
    l
}

// ---------------------------------------------------------------- your games
pub struct Game { pub key: String, pub name: String, pub dirs: Vec<String>, pub procs: Vec<String> }

use crate::extra::PROCS as KNOWN;
/// Launchers: never counted as a game
pub fn launcher(c: &str) -> bool { ["steam", "epicgameslauncher", "ubisoftconnect"].contains(&c) || crate::extra::LAUNCHERS.contains(&c) }

pub fn compact(s: &str) -> String {
    let s = s.to_lowercase().replace(" - shortcut", "").replace(".exe", "");
    s.split(" (").next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}
/// Value of "key" in Steam's text files
pub fn vdf<'a>(t: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    t.lines().filter_map(move |l| { let mut p = l.trim().split('"'); p.next()?; (p.next()? == key).then(|| p.nth(1))? })
}
/// What Steam knows about an installed game, and the library it is in
pub fn manifest(id: &str) -> Option<(String, PathBuf)> {
    let s = shell::steam()?;
    let t = fs::read_to_string(s.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let libs: Vec<PathBuf> = vdf(&t, "path").map(|p| PathBuf::from(p.replace(r"\\", r"\"))).collect();
    std::iter::once(s).chain(libs).find_map(|l| Some((String::from_utf8_lossy(&fs::read(l.join("steamapps").join(format!("appmanifest_{id}.acf"))).ok()?).into(), l)))
}
/// Memory a program uses now
pub unsafe fn memory(pid: u32) -> u64 {
    use windows_sys::Win32::System::ProcessStatus::*;
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() { return 0; }
    let mut m: PROCESS_MEMORY_COUNTERS = zeroed();
    let ok = K32GetProcessMemoryInfo(h, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
    CloseHandle(h);
    if ok == 0 { 0 } else { m.WorkingSetSize as u64 }
}
/// Programs of this PC: name, its program files, in small letters. From your shortcuts, Steam and the start menu. Takes a moment: not for the window's thread.
pub unsafe fn every(s: &Store) -> Vec<(String, Vec<String>)> {
    let mut l: Vec<(String, Vec<String>)> = vec![];
    let mut add = |n: &str, mut e: Vec<String>| {
        e.retain(|x| x.ends_with(".exe") && !["duskayde.exe", concat!(old_low!(), ".exe"), "node.exe", "python.exe", "pythonw.exe", "wscript.exe"].contains(&x.as_str()) && !l.iter().any(|y| y.1.contains(x)));
        if !e.is_empty() && !l.iter().any(|y| y.0.eq_ignore_ascii_case(n)) { l.push((n.into(), e)) }
    };
    let steam = steam_dirs();
    for a in ["Games", "Vault", "Apps", "Mods"].into_iter().flat_map(|v| s.apps(v)) {
        let c = compact(stem(&a.file));
        let mut e: Vec<String> = KNOWN.iter().filter(|k| k.0 == c).flat_map(|k| k.1.iter().map(|x| format!("{x}.exe"))).collect();
        if a.file.to_lowercase().ends_with(".url") {
            let id = s.steam_id(&a);
            for d in steam.iter().filter(|x| x.0 == id) { exes(Path::new(&d.1), 0, &mut e) }
        } else if e.is_empty() { e.push(started(&shell::link_target(&s.path(&a)))) }
        add(&a.name, e);
    }
    let mut files = vec![];
    for d in [0x17, 2] { links(&shell::folder(d), 0, &mut files) }
    for f in files {
        let n = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let t = shell::link_target(&f).to_lowercase();
        if t.contains(r"\windows\") || ["uninst", "readme", "help", "setup", "website", "repair"].iter().any(|x| n.to_lowercase().contains(x)) { continue; }
        add(&n, vec![started(&t)]);
    }
    l.sort_by_key(|x| x.0.to_lowercase());
    l
}
/// The program a shortcut really opens: Discord and others start through an Update.exe in the folder above
fn started(target: &str) -> String {
    let n = name(target);
    if n != "update.exe" { return n; }
    Path::new(target).parent().and_then(Path::file_name).map_or(String::new(), |d| format!("{}.exe", d.to_string_lossy().to_lowercase()))
}
fn links(d: &Path, deep: u32, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { if deep < 4 { links(&p, deep + 1, out) } } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) { out.push(p) }
    }
}
/// Program files of a game, without the helpers that come along
fn exes(d: &Path, deep: u32, out: &mut Vec<String>) {
    for e in fs::read_dir(d).into_iter().flatten().flatten() {
        let Ok(t) = e.file_type() else { continue };
        let n = e.file_name().to_string_lossy().to_lowercase();
        if t.is_dir() { if deep < 4 && !n.contains("redist") && !n.starts_with('_') { exes(&e.path(), deep + 1, out) } }
        else if n.ends_with(".exe") && out.len() < 40 && !out.contains(&n) && !["crash", "redist", "runtime", "setup", "unins", "install", "report", "helper", "dotnet"].iter().any(|x| n.contains(x)) { out.push(n) }
    }
}

/// Draws a lot and is no game: players, recorders, remote screens, editors, launchers
fn is_tool(p: &str) -> bool {
    let n = stem(p.rsplit('\\').next().unwrap_or(""));
    p.contains(r":\windows\") || ["wallpaper", "soundpad", "steamvr", "launcher", "unrealeditor", "obs-studio", "obs studio", "streamlabs"].iter().any(|x| p.contains(x))
        || ["potplayer", "mpc-", "mpv", "vlc", "teamviewer", "anydesk", "rustdesk", "moonlight", "parsec", "adobe", "vmware", "virtualbox"].iter().any(|x| n.starts_with(x))
        || ["obs64", "wmplayer", "steam", "steamwebhelper", "mstsc", "blender", "resolve", "afterfx", "photoshop", "handbrake", "spotify", "taskmgr", "capcut", "davinci resolve", "msiafterburner", "rtss", "unity"].contains(&n)
}
/// Files that only lie next to a game
fn game_files(path: &str) -> bool {
    Path::new(path).parent().is_some_and(|d| ["UnityPlayer.dll", "GameAssembly.dll", "steam_api64.dll", "steam_api.dll", "data.win", "nvngx_dlss.dll", "sl.interposer.dll"].iter().any(|f| d.join(f).exists()))
}
/// Windows only game engines make
const ENGINES: [&str; 6] = ["UnityWndClass", "UnrealWindow", "YYGameMakerYY", "Valve001", "LWJGL", "CryENGINE"];
/// Browsers, web apps, Explorer, consoles, Windows' own kinds: pictures may move in them, a game it is not
const NO_GAME: [&str; 10] = ["Chrome_WidgetWin", "Mozilla", "CabinetWClass", "ApplicationFrame", "CASCADIA", "ConsoleWindow", "HwndWrapper", "WinUIDesktop", "Zed::", "Notepad"];
unsafe fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = GetClassNameW(h, b.as_mut_ptr(), 128).max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
/// Where only games live, whoever installed them
fn game_place(path: &str) -> bool {
    let p = path.to_lowercase().replace('/', r"\");
    !is_tool(&p) && [r"\steamapps\common\", r"\xboxgames\", r"\gog games\", r"\gog galaxy\games\", r"\recomp library\", r"\epic games\"].iter().any(|x| p.contains(x))
}
pub fn is_game(path: &str) -> bool { game_place(path) || (!is_tool(&path.to_lowercase()) && game_files(path)) }
/// Tells a game from any other program, also when it runs in a window. Asks nothing of the program itself.
pub struct Known { list: Vec<Game>, windows: Vec<String>, read: Option<Instant>, last: (u32, bool), steady: u32, since: Instant }
impl Known {
    pub fn new() -> Known { Known { list: vec![], windows: vec![], read: None, last: (0, false), steady: 0, since: Instant::now() } }
    /// A program we know nothing about: does it draw all the time, as only games do? Watched for a while, and again a little later.
    pub unsafe fn unsure(&self, f: &Front) -> bool {
        let c = class(f.hwnd);
        !self.last.1 && f.pid == self.last.0 && self.since.elapsed().as_secs() % 40 < 12 && !is_tool(&path_of(f.pid).to_lowercase()) && !NO_GAME.iter().any(|x| c.starts_with(x))
    }
    /// rate = pictures in the last second, asked twice a second. True = six seconds without a pause: a game. It is remembered.
    pub fn watch(&mut self, rate: usize) -> bool {
        self.steady = if rate >= 24 { self.steady + 1 } else { 0 };
        if self.steady >= 12 { self.last.1 = true }
        self.last.1
    }
    pub unsafe fn game(&mut self, s: &Store, f: &Front) -> bool {
        let pid = f.pid;
        if pid == self.last.0 { return self.last.1; }
        let p = path_of(pid);
        let tool = is_tool(&p.to_lowercase());
        let mut yes = game_place(&p) || (!tool && (ENGINES.contains(&class(f.hwnd).as_str()) || game_files(&p) || s.text("ov_found").split('|').any(|x| x == f.exe)));
        if !yes && !p.is_empty() {
            if self.read.is_none_or(|t| t.elapsed().as_secs() > 300) {
                let k = r"System\GameConfigStore\Children"; // the games Windows itself has noticed
                self.windows = shell::reg_keys(k).iter().map(|x| shell::reg_text(&format!(r"{k}\{x}"), "MatchedExeFullPath").to_lowercase()).filter(|x| !x.is_empty()).collect();
                (self.list, self.read) = (catalog(s), Some(Instant::now()));
            }
            yes = self.windows.contains(&p.to_lowercase()) || find(&self.list, &p).is_some();
        }
        (self.last, self.steady, self.since) = ((pid, yes), 0, Instant::now());
        yes
    }
}

/// What must not be slowed down now: your games that run, and whatever fills a screen, with all they started
pub unsafe fn busy(s: &Store) -> Vec<u32> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
        if IsWindowVisible(h) != 0 && GetWindowTextLengthW(h) > 0 { if let Some(f) = about(h).filter(|f| f.full) { (*(l as *mut Vec<u32>)).push(f.pid) } }
        1
    }
    let mut l: Vec<u32> = vec![];
    EnumWindows(Some(each), &mut l as *mut _ as LPARAM);
    let games = catalog(s);
    for (pid, _) in running() { if !l.contains(&pid) && find(&games, &path_of(pid)).is_some() { l.push(pid) } }
    l.into_iter().flat_map(|p| family(p)).collect()
}
/// Steam game number -> its folder
fn steam_dirs() -> Vec<(String, String)> {
    let Some(s) = shell::steam() else { return vec![] };
    let mut libs = vec![s.clone()];
    let t = fs::read_to_string(s.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    libs.extend(vdf(&t, "path").map(|p| PathBuf::from(p.replace(r"\\", r"\"))));
    let mut out = vec![];
    for l in libs {
        for e in fs::read_dir(l.join("steamapps")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.starts_with("appmanifest_") { continue; }
            let t = String::from_utf8_lossy(&fs::read(e.path()).unwrap_or_default()).to_string();
            let found = (vdf(&t, "appid").next(), vdf(&t, "installdir").next());
            if let (Some(id), Some(d)) = found { out.push((id.into(), l.join(r"steamapps\common").join(d).to_string_lossy().replace('/', r"\").to_lowercase())) }
        }
    }
    out
}

/// A game by its name alone, when its shortcut is not on the panel
/// One of the game files we know by name
pub fn of_games(proc: &str) -> bool { KNOWN.iter().any(|k| k.1.contains(&proc)) }
pub fn known(a: &App) -> Game {
    let c = compact(stem(&a.file));
    Game { key: String::new(), name: a.name.clone(), dirs: vec![], procs: KNOWN.iter().filter(|k| k.0 == c).flat_map(|k| k.1.iter().map(|x| x.to_string())).collect() }
}
pub unsafe fn catalog(s: &Store) -> Vec<Game> {
    let steam = steam_dirs();
    let one = |a: App| {
        let c = compact(stem(&a.file));
        if launcher(&c) { return None; }
        let (mut dirs, mut procs) = (vec![], vec![]);
        if a.file.to_lowercase().ends_with(".url") {
            let id = s.steam_id(&a);
            dirs.extend(steam.iter().filter(|x| x.0 == id).map(|x| x.1.clone()));
        } else {
            let t = shell::link_target(&s.path(&a)).to_lowercase();
            let f = name(&t);
            if f.ends_with(".exe") && !f.contains("launcher") {
                procs.push(stem(&f).to_string());
                if let Some(d) = Path::new(&t).parent() { dirs.push(d.to_string_lossy().into()) }
            }
        }
        procs.extend(KNOWN.iter().filter(|k| k.0 == c).flat_map(|k| k.1.iter().map(|x| x.to_string())));
        Some(Game { key: format!("{}/{}", a.view, a.file), name: a.name, dirs, procs })
    };
    ["Games", "Vault"].into_iter().flat_map(|v| s.apps(v)).filter_map(one).collect()
}
pub fn find<'a>(l: &'a [Game], path: &str) -> Option<&'a Game> {
    let p = path.to_lowercase();
    let n = name(&p);
    l.iter().find(|g| g.procs.iter().any(|x| x == stem(&n)) || g.dirs.iter().any(|d| p.strip_prefix(d.as_str()).is_some_and(|r| r.starts_with('\\'))))
}

/// Counts play time: starts when a game of yours fills the screen, ends when it closes.
/// What just happened: a game of yours started (its key), or closed (key, name, seconds, hottest graphics card and processor)
pub enum Event { None, Start(String), End(String, String, u64, f32, f32) }
/// Seconds this PC was awake: a night of sleep with a game open is no play time
fn awake() -> f64 {
    #[link(name = "windows.0.52.0")]
    extern "system" { fn QueryUnbiasedInterruptTime(t: *mut u64) -> i32; }
    let mut t = 0;
    unsafe { QueryUnbiasedInterruptTime(&mut t); }
    t as f64 / 1e7
}
/// Its window has more than a third of the screen
unsafe fn large(f: &Front) -> bool {
    let mut r: RECT = zeroed();
    let area = |r: &RECT| (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
    !f.hwnd.is_null() && IsIconic(f.hwnd) == 0 && GetClientRect(f.hwnd, &mut r) != 0 && area(&r) * 3 > area(&f.screen)
}
pub struct Tracker { hot: (f32, f32), cat: Vec<Game>, read: Option<Instant>, now: Option<(u32, String, String)>, start: f64, saved: f64, small: Option<(u32, f64)> }
impl Tracker {
    pub fn new() -> Tracker { Tracker { hot: (0.0, 0.0), cat: vec![], read: None, now: None, start: awake(), saved: awake(), small: None } }
    /// The game you play: its process, its name
    pub fn playing(&self) -> Option<(u32, &str)> { self.now.as_ref().map(|n| (n.0, n.2.as_str())) }
    /// Apps were added, renamed or moved
    pub fn forget(&mut self) { self.read = None }
    pub unsafe fn save(&mut self, s: &Store) {
        if let Some((_, key, _)) = &self.now { if s.on("playtime") { s.add_minutes(key, (awake() - self.saved) / 60.0) } self.saved = awake() }
    }
    pub unsafe fn tick(&mut self, s: &mut Store, f: Option<&Front>) -> Event {
        if let Some((pid, key, name)) = &self.now {
            let secs = (awake() - self.start) as u64;
            let m = secs / 60;
            if !alive(*pid) { let (key, name) = (key.clone(), name.clone()); self.save(s); self.now = None; s.playing.clear(); return Event::End(key, name, secs, self.hot.0, self.hot.1); }
            let r = crate::readings::now();
            self.hot = (self.hot.0.max(r.gpu_temp.unwrap_or(0.0)), self.hot.1.max(r.cpu_temp.unwrap_or(0.0)));
            s.playing = if !s.on("playtime") { String::new() } else if m >= 60 { format!("{name}  ·  {} h {} min", m / 60, m % 60) } else { format!("{name}  ·  {m} min") };
            if awake() - self.saved >= 60.0 { self.save(s) }
            return Event::None;
        }
        // in a window it is a game too: a big one, in front for 20 seconds, so no launcher that comes up before it
        let small = f.filter(|f| !f.full && !crate::hours::helper(&f.exe) && large(f)).map(|f| f.pid);
        if small != self.small.map(|x| x.0) { self.small = small.map(|p| (p, awake())) }
        let long = self.small.is_some_and(|x| awake() - x.1 >= 20.0);
        let Some(f) = f.filter(|f| f.full || long) else { return Event::None };
        if self.read.is_none_or(|t| t.elapsed().as_secs() > 300) { self.cat = catalog(s); self.read = Some(Instant::now()) }
        if let Some(g) = find(&self.cat, &path_of(f.pid)) {
            let (now, key) = (Some((f.pid, g.key.clone(), g.name.clone())), g.key.clone());
            self.now = now;
            (self.start, self.saved, self.hot) = (awake(), awake(), (0.0, 0.0));
            return Event::Start(key);
        }
        Event::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store(n: &str) -> Store {
        let d = std::env::temp_dir().join(format!("duskayde-test-{n}"));
        let _ = fs::remove_dir_all(&d);
        Store::open(d, &PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Documents"))
    }
    #[test]
    fn games_are_found() {
        unsafe {
            windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 2);
            let s = store("cat");
            for g in catalog(&s) { println!("{} {:?} {:?}", g.key, g.dirs, g.procs) }
        }
    }
    #[test]
    fn time_is_counted() {
        unsafe {
            let mut s = store("time");
            fs::write(s.dir.join("play.txt"), "0||Games/X.url\n5|2026-01-01|Games/Y.url").unwrap();
            fs::write(s.dir.join("play-days.txt"), "2026-01-01|5|Games/Y.url").unwrap();
            let mut c = crate::extras::hidden("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
            let mut t = Tracker::new();
            t.cat = vec![Game { key: "Games/X.url".into(), name: "X".into(), dirs: vec![r"c:\windows\system32".into()], procs: vec![] }];
            t.read = Some(Instant::now());
            let mut f = Front { hwnd: null_mut(), pid: c.id(), exe: "ping.exe".into(), screen: zeroed(), full: false };
            assert!(matches!(t.tick(&mut s, Some(&f)), Event::None) && t.now.is_none()); // a window: not counted
            // a big window counts after 20 seconds in front, a small one or a launcher never
            let make = |w, h| CreateWindowExW(0, crate::gfx::wide("STATIC").as_ptr(), null_mut(), WS_POPUP, 0, 0, w, h, null_mut(), null_mut(), null_mut(), null_mut());
            f.screen = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
            for (w, h, exe, yes) in [(600, 400, "ping.exe", false), (1280, 720, "GameLauncher.exe", false), (1280, 720, "ping.exe", true)] {
                (f.hwnd, f.exe) = (make(w, h), exe.into());
                t.small = None;
                assert!(matches!(t.tick(&mut s, Some(&f)), Event::None) && t.now.is_none());
                if let Some(x) = &mut t.small { x.1 -= 25.0 }
                assert_eq!(matches!(t.tick(&mut s, Some(&f)), Event::Start(_)), yes, "{w} {exe}");
                DestroyWindow(f.hwnd);
            }
            (t.now, t.small, f.hwnd) = (None, None, null_mut());
            f.full = true;
            t.tick(&mut s, Some(&f));
            assert!(t.now.is_some());
            t.saved -= 90.0;
            t.tick(&mut s, None); // looked away: still playing, saved once a minute
            assert!(s.playing.starts_with("X  ·  "));
            c.kill().unwrap();
            c.wait().unwrap();
            assert!(matches!(t.tick(&mut s, None), Event::End(..)) && s.playing.is_empty());
            s.add_minutes("Games/X.url", 2.0);
            let p = fs::read_to_string(s.dir.join("play.txt")).unwrap();
            let l: Vec<&str> = p.lines().filter(|l| l.ends_with("|Games/X.url")).collect();
            println!("{l:?}\n{p}");
            assert!(l.len() == 1 && l[0].starts_with("3.5"));
            let d = fs::read_to_string(s.dir.join("play-days.txt")).unwrap();
            assert!(d.lines().filter(|l| l.ends_with("|Games/X.url")).count() == 1 && d.lines().count() == 2);
        }
    }
}
#[cfg(test)]
mod every_test {
    #[test]
    fn unknown_games() {
        use super::*;
        let d = std::env::temp_dir().join("duskayde-test-engine");
        let _ = fs::create_dir_all(&d);
        let p = d.join("thing.exe").to_string_lossy().to_string();
        let _ = fs::remove_file(d.join("UnityPlayer.dll"));
        assert!(!game_files(&p) && !is_tool(&p.to_lowercase()));
        fs::write(d.join("UnityPlayer.dll"), "").unwrap();
        assert!(game_files(&p));
        for x in [r"c:\program files\videolan\vlc\vlc.exe", r"c:\x\obs64.exe", r"c:\windows\system32\mspaint.exe", r"c:\a\parsecd.exe"] { assert!(is_tool(x), "{x}") }
        let mut k = Known::new();
        for _ in 0..11 { assert!(!k.watch(60)) }
        assert!(!k.watch(3)); // one pause: it starts over
        for _ in 0..11 { assert!(!k.watch(60)) }
        assert!(k.watch(60));
    }
    #[test]
    fn games_in_a_window() {
        for p in [r"C:\Recomp Library\superwonders\wonder.exe", r"A:\SteamLibrary\steamapps\common\Absolum\x64.steam\Absolum.exe"] { assert!(super::game_place(p), "{p}") }
        for p in [r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe", r"C:\Program Files\Notepad++\notepad++.exe", r"C:\Program Files (x86)\Epic Games\Launcher\Portal\EpicGamesLauncher.exe", ""] { assert!(!super::game_place(p), "{p}") }
        println!("windows knows {}", unsafe { crate::shell::reg_keys(r"System\GameConfigStore\Children").len() });
    }
    /// Only reads
    #[test]
    fn programs_of_this_pc() {
        unsafe {
            let own = crate::gfx::co_start();
            let t = std::time::Instant::now();
            for p in super::every(&crate::store::Store::open("data".into(), std::path::Path::new("data"))) { println!("prog {} {:?}", p.0, p.1) }
            println!("prog took {:?}", t.elapsed());
            if own { crate::gfx::co_stop() }
        }
    }
}
