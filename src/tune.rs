//! OPTIMIZE: what can be thrown out, what starts with Windows, the switches that really matter for games.
//! Nothing here runs by itself, and every switch can be put back. Files go only from the fixed places below.
use crate::{deep::{self, Cache}, gfx::wide, shell, updates};
use std::{fs, mem::{size_of, zeroed}, path::{Path, PathBuf}, ptr::{null, null_mut}, sync::Mutex, time::{Duration, SystemTime}};
use windows_sys::Win32::{Storage::FileSystem::*, System::{Com::CoInitializeEx, SystemInformation::GetSystemTimeAsFileTime}, UI::{Shell::*, WindowsAndMessaging::*}};

/// Setting, name, what it is, ticked at first
pub const JUNK: [(&str, &str, &str, bool); 4] = [
    ("cl_temp", "TEMPORARY FILES", "Not used for 2 days or more", true),
    ("cl_crash", "CRASH REPORTS", "Copies of programs that crashed", true),
    ("cl_shader", "GAME SHADER CACHE", "Slower first start after it", false),
    ("cl_bin", "RECYCLE BIN", "What you deleted, on every drive", false),
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From { Run, Folder, Everyone } // Everyone = for all users, only Windows itself may change it
#[derive(Clone, Debug, PartialEq)]
pub struct Boot { pub key: String, pub name: String, pub file: String, pub on: bool, pub from: From }
#[derive(Clone)]
pub struct Found { pub junk: [u64; 4], pub boots: Vec<Boot>, pub busy: bool, pub looked: bool, pub freed: Option<u64>,
    pub caches: Vec<Cache>, pub apps: Option<Vec<(String, String)>>, pub work: Option<usize>, pub said: [String; 4], pub ram: String } // work = number of the job that runs, WAIT = switches that wait for Windows
pub const WAIT: usize = 9;
pub const RAM: usize = 8;
static FOUND: Mutex<Found> = Mutex::new(Found { junk: [0; 4], boots: vec![], busy: false, looked: false, freed: None, caches: vec![], apps: None, work: None, said: [String::new(), String::new(), String::new(), String::new()], ram: String::new() });
pub fn all() -> Found { FOUND.lock().unwrap().clone() }

/// In a test nothing of yours is touched: other folders, other registry keys
pub fn test() -> Option<PathBuf> { std::env::var("DUSKAYDE_DATA").ok().map(PathBuf::from) }
pub fn local() -> PathBuf { test().map_or_else(|| shell::folder(0x1c), |d| d.join(r"fake\Local")) }
fn key(k: &str) -> String { if test().is_some() { format!(r"Software\DuskaydeTest\{k}") } else { k.into() } }

/// The folders of one kind, and how many days a thing in them must have been left alone
fn places(i: usize) -> (Vec<PathBuf>, u64) {
    let l = local();
    if l.as_os_str().is_empty() || l.parent().is_none() { return (vec![], 0); }
    match i {
        0 => (vec![l.join("Temp")], 2),
        1 => (vec![l.join("CrashDumps"), l.join(r"Microsoft\Windows\WER\ReportArchive"), l.join(r"Microsoft\Windows\WER\ReportQueue")], 0),
        2 => ([r"D3DSCache", r"NVIDIA\DXCache", r"NVIDIA\GLCache", r"AMD\DxCache", r"AMD\DxcCache", r"AMD\GLCache", r"AMD\VkCache"].iter().map(|x| l.join(x)).chain(l.parent().map(|p| p.join(r"LocalLow\NVIDIA\PerDriverVersion\DXCache"))).collect(), 0),
        _ => (vec![], 0),
    }
}
/// Size, and when anything in it was last touched. A link is never followed: it counts as in use.
pub fn weigh(p: &Path) -> (u64, SystemTime) {
    let keep = (0, SystemTime::now() + Duration::from_secs(86400));
    let Ok(m) = fs::symlink_metadata(p) else { return keep };
    if m.file_type().is_symlink() { return keep; }
    let t = m.modified().into_iter().chain(m.created()).max().unwrap_or(keep.1);
    if !m.is_dir() { return (m.len(), t); }
    let Ok(d) = fs::read_dir(p) else { return keep };
    d.flatten().map(|e| weigh(&e.path())).fold((0, t), |a, b| (a.0 + b.0, a.1.max(b.1)))
}
/// What may go from these folders: the things directly in them, each as a whole, and only if all inside is old enough
fn old(i: usize) -> Vec<(PathBuf, u64)> {
    let (l, days) = places(i);
    let now = SystemTime::now();
    let far = |t: SystemTime| now.duration_since(t).is_ok_and(|d| d.as_secs() >= days * 86400);
    l.iter().filter(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()))
        .flat_map(|p| fs::read_dir(p).into_iter().flatten().flatten())
        .map(|e| { let w = weigh(&e.path()); (e.path(), w.0, w.1) }).filter(|x| far(x.2)).map(|x| (x.0, x.1)).collect()
}
/// Deletes what is not in use; what a program still holds simply stays. Says how much went.
pub fn wipe(p: &Path) -> u64 {
    let Ok(m) = fs::symlink_metadata(p) else { return 0 };
    if m.file_type().is_symlink() { return 0; }
    if !m.is_dir() { return if fs::remove_file(p).is_ok() { m.len() } else { 0 }; }
    let n = fs::read_dir(p).into_iter().flatten().flatten().map(|e| wipe(&e.path())).sum();
    let _ = fs::remove_dir(p); // works only when it is empty
    n
}
unsafe fn bin_size() -> u64 {
    if test().is_some() { return 0; }
    let mut i: SHQUERYRBINFO = zeroed();
    i.cbSize = size_of::<SHQUERYRBINFO>() as u32;
    if SHQueryRecycleBinW(null(), &mut i) == 0 { i.i64Size.max(0) as u64 } else { 0 }
}
fn measure() -> [u64; 4] {
    let s = |i: usize| old(i).iter().map(|x| x.1).sum::<u64>();
    std::thread::scope(|t| { let (a, b) = (t.spawn(|| s(0)), t.spawn(|| s(2))); [a.join().unwrap_or(0), s(1), b.join().unwrap_or(0), unsafe { bin_size() }] })
}

fn busy() -> bool { let mut f = FOUND.lock().unwrap(); if f.busy { return false; } (f.busy, f.freed) = (true, None); true }
fn done(junk: [u64; 4], boots: Vec<Boot>, freed: Option<u64>) {
    let mut f = FOUND.lock().unwrap();
    (f.junk, f.boots, f.busy, f.looked, f.freed) = (junk, boots, false, true, freed);
    drop(f);
    updates::tell(4);
}
/// Counts everything again, on a thread
pub fn look() {
    if !busy() { return; }
    std::thread::spawn(|| unsafe { CoInitializeEx(null(), 2); all_again(None) });
}
unsafe fn all_again(freed: Option<u64>) {
    if FOUND.lock().unwrap().apps.is_none() { // asks PowerShell, so only once
        std::thread::spawn(|| { let l = deep::bloat(); FOUND.lock().unwrap().apps = Some(l); updates::tell(4) });
    }
    let (junk, caches) = std::thread::scope(|t| { let c = t.spawn(deep::caches); (measure(), c.join().unwrap_or_default()) });
    FOUND.lock().unwrap().caches = caches;
    done(junk, boots(), freed)
}
/// Removes apps that came with Windows
pub fn remove(ids: Vec<String>) {
    if FOUND.lock().unwrap().work.replace(WAIT).is_some() { return; }
    updates::tell(4);
    std::thread::spawn(move || {
        deep::remove(&ids);
        let l = deep::bloat();
        let mut f = FOUND.lock().unwrap();
        (f.apps, f.work) = (Some(l), None);
        drop(f);
        updates::tell(4)
    });
}
/// One of the jobs, or switches only an administrator may move. Windows asks you first.
/// Cleans the memory. cache = also what Windows keeps of files, for that it asks you first.
pub fn ram(cache: bool, games: Vec<u32>) {
    if FOUND.lock().unwrap().work.replace(RAM).is_some() { return; }
    updates::tell(4);
    std::thread::spawn(move || unsafe {
        let a = deep::ram();
        let c = if cache { deep::ask("ram:0") } else { Some(deep::OKAY) };
        if c.is_some() { deep::trim(&games); }
        std::thread::sleep(std::time::Duration::from_millis(700)); // programs take back at once what they really need
        let b = deep::ram();
        let mut t = match c {
            None => "You said no to Windows' question".into(),
            Some(_) => format!("{} given back by programs", updates::big(a.used.saturating_sub(b.used))),
        };
        if cache { if let Some(c) = c { t += &if c >= deep::OKAY { format!("  \u{b7}  {} of cache gone", updates::big(a.cache.saturating_sub(b.cache))) } else { "  \u{b7}  Windows kept its cache".into() } } }
        let mut f = FOUND.lock().unwrap();
        (f.work, f.ram) = (None, t);
        drop(f);
        updates::tell(4)
    });
}
pub fn work(n: usize, orders: String) {
    if FOUND.lock().unwrap().work.replace(n).is_some() { return; }
    updates::tell(4);
    std::thread::spawn(move || {
        let c = if orders.is_empty() { Some(if deep::dns() { deep::OKAY } else { 0 }) } else { deep::ask(&orders) };
        let t = match c { None => "You said no to Windows' question".into(), Some(c) if c >= deep::OKAY + 10 && n == 0 => format!("Done  \u{b7}  {} free again", updates::big(((c - deep::OKAY) as u64) << 20)), Some(c) if c >= deep::OKAY => "Done".into(), _ => "Windows did not finish it. Try again after a restart".into() };
        let mut f = FOUND.lock().unwrap();
        f.work = None;
        if n < 4 { f.said[n] = t }
        drop(f);
        updates::tell(4)
    });
}
/// You said yes: these kinds go.
pub fn clean(kinds: Vec<usize>, programs: Vec<String>) {
    if !busy() { return; }
    updates::tell(4);
    std::thread::spawn(move || unsafe {
        CoInitializeEx(null(), 2);
        let mut n = 0;
        for k in kinds {
            if k < 3 { n += old(k).iter().map(|x| wipe(&x.0)).sum::<u64>(); continue; }
            let b = bin_size();
            if b > 0 && SHEmptyRecycleBinW(null_mut(), null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) == 0 { n += b.saturating_sub(bin_size()) }
        }
        if !programs.is_empty() { n += deep::clean(&programs) }
        all_again(Some(n));
    });
}

// ---------------------------------------------------------------- what starts with Windows
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const OKAY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
/// The program in a command line
fn program(c: &str) -> PathBuf {
    let c = c.trim();
    if let Some(x) = c.strip_prefix('"') { return x.split('"').next().unwrap_or("").into(); }
    let i = c.to_ascii_lowercase().find(".exe").map_or(c.len(), |i| i + 4);
    c[..i].into()
}
/// "Parsec.App.0" says little: then what the program calls itself
pub unsafe fn told(p: &Path, what: &str) -> String {
    let f = wide(&p.to_string_lossy());
    let n = GetFileVersionInfoSizeW(f.as_ptr(), null_mut());
    let mut b = vec![0u8; n as usize];
    if n == 0 || GetFileVersionInfoW(f.as_ptr(), 0, n, b.as_mut_ptr() as *mut _) == 0 { return String::new(); }
    let (mut q, mut l) = (null_mut(), 0);
    if VerQueryValueW(b.as_ptr() as *const _, wide(r"\VarFileInfo\Translation").as_ptr(), &mut q, &mut l) == 0 || l < 4 { return String::new(); }
    let (a, c) = (*(q as *const u16), *(q as *const u16).add(1));
    if VerQueryValueW(b.as_ptr() as *const _, wide(&format!(r"\StringFileInfo\{a:04x}{c:04x}\{what}")).as_ptr(), &mut q, &mut l) == 0 || l < 2 { return String::new(); }
    String::from_utf16_lossy(std::slice::from_raw_parts(q as *const u16, l as usize)).split('\0').next().unwrap_or("").trim().to_string()
}
unsafe fn boots() -> Vec<Boot> {
    let mut v: Vec<Boot> = vec![];
    // an even first number = on, odd = switched off (here or in the Task Manager)
    let on = |pc: bool, list: &str, n: &str| {
        let k = format!(r"{OKAY}\{list}");
        if pc { shell::reg_bytes(true, &k, n) } else { shell::reg_bytes(false, &key(&k), n) }.first().map_or(true, |b| b % 2 == 0)
    };
    for (pc, k, list) in [(false, RUN, "Run"), (true, RUN, "Run"), (true, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", "Run32")] {
        for (n, c) in shell::reg_list(pc, k) {
            if n == shell::RUN_NAME || n == shell::RUN_OLD || c.is_empty() { continue; } // that one has its own switch
            let p = program(&c);
            let name = if n.contains(['.', '_']) || !n.contains(char::is_uppercase) { Some(told(&p, "FileDescription")).filter(|x| !x.is_empty()).unwrap_or(n.clone()) } else { n.clone() };
            v.push(Boot { on: on(pc, list, &n), key: n, name, file: p.file_name().map_or(String::new(), |x| x.to_string_lossy().into()), from: if pc { From::Everyone } else { From::Run } });
        }
    }
    for (pc, id) in [(false, 0x07), (true, 0x18)] {
        for e in fs::read_dir(shell::folder(id)).into_iter().flatten().flatten() {
            let (n, p) = (e.file_name().to_string_lossy().to_string(), e.path());
            if n.eq_ignore_ascii_case("desktop.ini") { continue; }
            v.push(Boot { on: on(pc, "StartupFolder", &n), name: p.file_stem().map_or(n.clone(), |x| x.to_string_lossy().into()), file: n.clone(), key: n, from: if pc { From::Everyone } else { From::Folder } });
        }
    }
    v.sort_by_key(|b| (b.from == From::Everyone, b.name.to_lowercase()));
    v
}
/// The same switch as in the Task Manager: the program stays, it only does not start by itself.
pub unsafe fn boot_flip(b: &Boot) -> bool {
    let list = match b.from { From::Run => "Run", From::Folder => "StartupFolder", From::Everyone => return false };
    let mut d = [0u8; 12];
    d[0] = if b.on { 3 } else { 2 };
    if b.on { let mut t = zeroed(); GetSystemTimeAsFileTime(&mut t); d[4..8].copy_from_slice(&t.dwLowDateTime.to_le_bytes()); d[8..].copy_from_slice(&t.dwHighDateTime.to_le_bytes()) }
    let ok = shell::reg_put_raw(&key(&format!(r"{OKAY}\{list}")), &b.key, 3, &d);
    if ok { if let Some(x) = FOUND.lock().unwrap().boots.iter_mut().find(|x| x.key == b.key && x.from == b.from) { x.on = !b.on } }
    ok
}

// ---------------------------------------------------------------- switches for games
pub const TWEAKS: [(&str, &str); 9] = [
    ("GAME BOOST", "While you play: full power, wallpaper paused"),
    ("GAME MODE", "Windows puts your game first"),
    ("NO BACKGROUND RECORDING", "Windows stops filming your games"),
    ("WINDOWED GAMES FASTER", "Less delay in windowed and borderless games"),
    ("NO MOUSE ACCELERATION", "Same hand move = same way. Better for aiming"),
    ("NO WAIT AFTER START", "Your startup programs open right away"), // from here: Windows itself
    ("QUICK MENUS", "They open without the little pause"),
    ("NO ADS IN WINDOWS", "No tips, offers and apps that install themselves"),
    ("NO PROFILE OF YOU", "No advertising number, no typing history"),
];
const BAR: &str = r"Software\Microsoft\GameBar";
const DVR: [(&str, &str); 2] = [(r"System\GameConfigStore", "GameDVR_Enabled"), (r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled")];
const GPU: (&str, &str) = (r"Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings");
const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const ADS: [(&str, &str); 12] = [(CDM, "SilentInstalledAppsEnabled"), (CDM, "SystemPaneSuggestionsEnabled"), (CDM, "SoftLandingEnabled"), (CDM, "SubscribedContent-310093Enabled"), (CDM, "SubscribedContent-338388Enabled"),
    (CDM, "SubscribedContent-338389Enabled"), (CDM, "SubscribedContent-338393Enabled"), (CDM, "SubscribedContent-353694Enabled"), (CDM, "SubscribedContent-353696Enabled"), (ADV, "Start_IrisRecommendations"), (ADV, "ShowSyncProviderNotifications"),
    (r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement", "ScoobeSystemSettingEnabled")];
/// place, name, value with the switch on, Windows' own
const TRACK: [(&str, &str, u32, u32); 5] = [(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0, 1), (r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0, 1),
    (r"Software\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", 1, 0), (r"Software\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", 1, 0), (r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", 0, 1)];
/// Windows waits before your startup programs: a time of its own, and (newer ones) until the PC has nothing to do
const START: (&str, [&str; 2]) = (r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", ["StartupDelayInMSec", "WaitForIdleState"]);
const MENU: (&str, &str) = (r"Control Panel\Desktop", "MenuShowDelay");
const SWAP: &str = "SwapEffectUpgradeEnable=";
/// How it is in Windows right now. Number 0 is Duskayde's own switch, asked elsewhere
pub unsafe fn tweak(i: usize) -> bool {
    match i {
        1 => shell::reg_num(&key(BAR), "AutoGameModeEnabled") != Some(0),
        2 => DVR.iter().all(|x| shell::reg_num(&key(x.0), x.1) == Some(0)),
        3 => shell::reg_text(&key(GPU.0), GPU.1).contains("SwapEffectUpgradeEnable=1"),
        5 => START.1.iter().all(|x| shell::reg_num(&key(START.0), x) == Some(0)),
        6 => shell::reg_text(&key(MENU.0), MENU.1).parse().is_ok_and(|x: u32| x <= 50),
        7 => ADS.iter().all(|x| shell::reg_num(&key(x.0), x.1) == Some(0)),
        8 => TRACK.iter().all(|x| shell::reg_num(&key(x.0), x.1) == Some(x.2)),
        _ => { let mut m = [0i32; 3]; SystemParametersInfoW(SPI_GETMOUSE, 0, m.as_mut_ptr() as *mut _, 0) != 0 && m[2] == 0 }
    }
}
pub unsafe fn tweak_set(i: usize, on: bool) -> bool {
    match i {
        1 => shell::reg_put(&key(BAR), "AutoGameModeEnabled", Some(on as u32)),
        2 => DVR.iter().all(|x| shell::reg_put(&key(x.0), x.1, Some(!on as u32))),
        3 => {
            let t: Vec<u8> = wide(&swap(&shell::reg_text(&key(GPU.0), GPU.1), on)).iter().flat_map(|c| c.to_le_bytes()).collect();
            shell::reg_put_raw(&key(GPU.0), GPU.1, 1, &t)
        }
        5 => START.1.iter().map(|x| shell::reg_put(&key(START.0), x, on.then_some(0))).fold(true, |a, b| a & b),
        6 => {
            let n = if on { 20u32 } else { 400 };
            if test().is_none() { SystemParametersInfoW(SPI_SETMENUSHOWDELAY, n, null_mut(), 0); } // at once; the line below is for the next start
            shell::reg_put_raw(&key(MENU.0), MENU.1, 1, &wide(&n.to_string()).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>())
        }
        7 => ADS.iter().map(|x| shell::reg_put(&key(x.0), x.1, Some(!on as u32))).fold(true, |a, b| a & b),
        8 => TRACK.iter().map(|x| shell::reg_put(&key(x.0), x.1, Some(if on { x.2 } else { x.3 }))).fold(true, |a, b| a & b),
        _ => {
            if test().is_some() { return true; }
            let mut m = if on { [0i32; 3] } else { [6, 10, 1] }; // Windows' own numbers
            SystemParametersInfoW(SPI_SETMOUSE, 0, m.as_mut_ptr() as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) != 0
        }
    }
}
/// Only our word in that line changes, the rest stays.
fn swap(t: &str, on: bool) -> String { t.split(';').filter(|x| !x.is_empty() && !x.starts_with(SWAP)).map(|x| format!("{x};")).collect::<String>() + &format!("{SWAP}{};", on as u8) }

/// Windows' own places for the rest
pub const TOOLS: [(&str, &str, char); 5] = [
    ("OPTIMIZE DRIVES", "dfrgui.exe", '\u{EDA2}'), ("WINDOWS CLEANUP", "ms-settings:storagesense", '\u{E74D}'), ("GRAPHICS", "ms-settings:display-advancedgraphics", '\u{E7F4}'),
    ("POWER", "ms-settings:powersleep", '\u{E945}'), ("STARTUP APPS", "ms-settings:startupapps", '\u{E768}'),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_are_not_followed() {
        let d = std::env::temp_dir().join("duskayde-test-wipe");
        let out = std::env::temp_dir().join("duskayde-test-outside");
        fs::create_dir_all(d.join(r"a\b")).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(d.join(r"a\b\x.bin"), vec![0; 5000]).unwrap();
        fs::write(out.join("mine.txt"), "mine").unwrap();
        // a folder link inside: what it points to must live
        let _ = updates::quiet("cmd.exe", &["/c", "mklink", "/J", &d.join(r"a\link").to_string_lossy(), &out.to_string_lossy()]);
        assert!(d.join(r"a\link\mine.txt").exists(), "link was not made");
        assert!(weigh(&d).1 > SystemTime::now(), "a link counts as in use");
        assert_eq!(wipe(&d.join("a")), 5000);
        assert!(out.join("mine.txt").exists() && !d.join(r"a\b").exists());
        let _ = fs::remove_dir(d.join(r"a\link"));
        let _ = (fs::remove_dir_all(&d), fs::remove_dir_all(&out));
    }
    #[test]
    fn words_are_kept() {
        assert_eq!(swap("SwapEffectUpgradeEnable=0;VRROptimizeEnable=1;", true), "VRROptimizeEnable=1;SwapEffectUpgradeEnable=1;");
        assert_eq!(program("\"C:\\a b\\c.exe\" --x"), PathBuf::from("C:\\a b\\c.exe"));
        assert_eq!(program("C:\\a b\\c.exe /s"), PathBuf::from("C:\\a b\\c.exe"));
    }
    /// Only counts and reads, changes nothing
    #[test]
    fn this_pc_is_weighed() {
        let t = std::time::Instant::now();
        println!("{:?} in {:?}", measure().map(updates::big), t.elapsed());
        for b in unsafe { boots() } { println!("{b:?}") }
        for i in 1..TWEAKS.len() { println!("{} {}", TWEAKS[i].0, unsafe { tweak(i) }) }
    }
}
