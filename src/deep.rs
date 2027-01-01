//! OPTIMIZE, the second half: the cache of other programs, Windows' extra apps, and the things only an administrator may do.
//! A program that is open is never touched. Windows asks you before anything here gets more rights than you have.
use crate::{gfx::wide, shell, tune::{local, test, weigh, wipe}, updates};
use std::{fs, mem::{size_of, zeroed}, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::GetDiskFreeSpaceExW, Security::*, System::{LibraryLoader::*, ProcessStatus::*, SystemInformation::GetSystemDirectoryW, Threading::*}, UI::{Shell::*, WindowsAndMessaging::SW_HIDE}};

// ---------------------------------------------------------------- what programs keep to load faster
/// id = its name in the settings. open = runs now, so it stays as it is
#[derive(Clone, Debug, PartialEq)]
pub struct Cache { pub id: String, pub name: String, pub sub: &'static str, pub size: u64, pub open: bool, pub tick: bool, pub dirs: Vec<PathBuf> }
const SMALL: u64 = 30 << 20; // smaller ones are shown together
const INNER: [&str; 8] = ["Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "GraphiteDawnCache", "GrShaderCache", "ShaderCache"];

/// Is this the cache of a browser engine (Chrome, Electron, WebView, Firefox)? A folder that is only called so is not enough:
/// mods and games have folders named "cache" too, and those may be yours.
fn is_cache(p: &Path, n: &str) -> bool {
    let has = |x: &str| p.join(x).exists();
    if n.eq_ignore_ascii_case("cache") { return has("Cache_Data"); }
    if n == "cache2" { return has("entries"); }
    INNER.contains(&n) && ["data_0", "index", "js", "wasm", "GPUCache"].iter().any(|x| has(x))
}
fn walk(p: &Path, deep: u32, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(p).into_iter().flatten().flatten() {
        let Ok(t) = e.file_type() else { continue };
        if !t.is_dir() || t.is_symlink() { continue; }
        let (q, n) = (e.path(), e.file_name().to_string_lossy().to_string());
        if is_cache(&q, &n) { out.push(q) } else if deep < 8 { walk(&q, deep + 1, out) }
    }
}
/// Some file in it is held by a program right now
fn held(p: &Path, deep: u32) -> bool {
    fs::read_dir(p).into_iter().flatten().flatten().any(|e| {
        let Ok(t) = e.file_type() else { return false };
        if t.is_dir() { return deep < 2 && held(&e.path(), deep + 1); }
        let n = e.file_name().to_string_lossy().to_string();
        (n.starts_with("data_") || n.starts_with("index")) && fs::OpenOptions::new().read(true).share_mode(0).open(e.path()).is_err_and(|x| x.raw_os_error() == Some(32))
    })
}
/// "com.epicgames.eglv2" -> Epic Games
fn name(folder: &str) -> String {
    let l = folder.to_lowercase();
    let known = [("bravesoftware", "Brave"), ("google", "Chrome"), ("microsoft", "Microsoft Edge"), ("mozilla", "Firefox"), ("discord", "Discord"), ("app.harbor", "Harbor"), ("app.harbor.shipyard", "Harbor Shipyard"),
        ("com.epicgames.eglv2", "Epic Games"), ("epicgameslauncher", "Epic Games"), ("hotspot", "Stream Dock"), ("jp.bhatt.wwmm", "WWMM"), ("wand", "Wand (WeMod)"), ("wemod", "Wand (WeMod)"),
        ("nvidia corporation", "NVIDIA App"), ("com.polarsteam.app", "PolarSteam"), ("polarsteam", "PolarSteam"), ("triforce", "AION 2 launcher")];
    if let Some(k) = known.iter().chain(crate::extra::MAKERS).find(|k| k.0 == l) { return k.1.into(); }
    let parts: Vec<&str> = folder.split('.').filter(|x| !["com", "app", "org", "net", "io", "exe"].contains(&x.to_lowercase().as_str())).collect();
    let n = if parts.len() > 1 && l.starts_with("com.") { parts[parts.len() - 1].to_string() } else { parts.join(" ") };
    let mut c = n.chars();
    c.next().map_or(folder.into(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
fn roaming() -> PathBuf { test().map_or_else(|| shell::folder(0x1a), |d| d.join(r"fake\Roaming")) }
/// Is a program with this name running?
fn runs(exe: &str) -> bool { test().is_none() && unsafe { crate::game::running() }.iter().any(|p| p.1 == exe) }

pub fn caches() -> Vec<Cache> {
    let mut l: Vec<(String, Vec<PathBuf>)> = vec![];
    let mut add = |n: String, d: Vec<PathBuf>| if !d.is_empty() { match l.iter_mut().find(|x| x.0 == n) { Some(x) => x.1.extend(d), None => l.push((n, d)) } };
    let (lo, ro) = (local(), roaming());
    for b in [&lo, &ro] {
        if b.as_os_str().is_empty() { continue; }
        let found: Vec<(String, Vec<PathBuf>)> = std::thread::scope(|t| {
            let all: Vec<_> = fs::read_dir(b).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()))
                .map(|e| (e.path(), e.file_name().to_string_lossy().to_string()))
                .filter(|x| { let n = x.1.to_lowercase(); !n.starts_with("claude") && !["temp", "packages", "programs"].contains(&n.as_str()) }).collect();
            let w: Vec<_> = all.chunks(all.len().div_ceil(4).max(1)).map(|c| { let c = c.to_vec(); t.spawn(move || c.into_iter().map(|(p, n)| { let mut d = vec![]; walk(&p, 1, &mut d); (name(&n), d) }).collect::<Vec<_>>()) }).collect();
            w.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
        });
        for (n, d) in found { add(n, d) }
    }
    let real = |p: PathBuf| if p.is_dir() { vec![p] } else { vec![] };
    add("Harbor".into(), real(lo.join(r"app.harbor\media-images-v1")));
    add("Python downloads".into(), real(lo.join(r"pip\cache")));
    add("npm downloads".into(), real(lo.join(r"npm-cache\_cacache")));
    let mut out = vec![];
    let mut rest = Cache { id: "other".into(), name: "Other programs".into(), sub: "Many small ones together", size: 0, open: false, tick: true, dirs: vec![] };
    for (n, d) in l {
        let size = d.iter().map(|p| weigh(p).0).sum::<u64>();
        let open = d.iter().any(|p| held(p, 0)) || (n == "Harbor" && runs("harbor"));
        if size >= SMALL { out.push(Cache { id: n.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect(), name: n, sub: "Cache. You stay signed in", size, open, tick: true, dirs: d }) }
        else if !open { rest.size += size; rest.dirs.extend(d) }
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.size));
    if rest.size > 1 << 20 { out.push(rest) }
    // films Harbor streamed: they come again when you watch, but you may be in the middle of one. Off at first.
    let e = lo.join(r"app.harbor\engine");
    let own = !fs::read_to_string(lo.join(r"app.harbor\engine.json")).unwrap_or_default().contains("\"dir\":\""); // moved to a folder of yours: not our business
    if own && e.is_dir() {
        let size = weigh(&e).0;
        if size >= SMALL { out.insert(0, Cache { id: "harborfilms".into(), name: "Harbor: films it streamed".into(), sub: "It has to load them again", size, open: runs("harbor") || held(&lo.join(r"app.harbor\EBWebView\Default\Cache"), 0), tick: false, dirs: vec![e] }) }
    }
    out
}
/// These may go. Looked at once more: what was opened since then stays.
pub fn clean(ids: &[String]) -> u64 {
    caches().iter().filter(|c| ids.contains(&c.id) && !c.open).flat_map(|c| &c.dirs)
        .flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).filter(|e| e.file_name() != "dht.json").map(|e| wipe(&e.path())).sum()
}

// ---------------------------------------------------------------- apps that came with Windows
const BLOAT: [(&str, &str); 31] = [
    ("Clipchamp.Clipchamp", "Clipchamp"), ("Microsoft.BingNews", "News"), ("Microsoft.BingWeather", "Weather"), ("Microsoft.BingSearch", "Bing search"), ("Microsoft.MicrosoftSolitaireCollection", "Solitaire"),
    ("Microsoft.GetHelp", "Get Help"), ("Microsoft.Getstarted", "Tips"), ("Microsoft.WindowsFeedbackHub", "Feedback Hub"), ("Microsoft.WindowsMaps", "Maps"), ("Microsoft.People", "People"),
    ("Microsoft.MixedReality.Portal", "Mixed Reality"), ("Microsoft.Copilot", "Copilot"), ("MSTeams", "Teams"), ("MicrosoftTeams", "Teams (old)"), ("Microsoft.MicrosoftOfficeHub", "Office hub"),
    ("Microsoft.Todos", "To Do"), ("Microsoft.PowerAutomateDesktop", "Power Automate"), ("MicrosoftCorporationII.MicrosoftFamily", "Family"), ("Microsoft.OutlookForWindows", "Outlook (new)"), ("microsoft.windowscommunicationsapps", "Mail and Calendar"),
    ("Microsoft.ZuneVideo", "Films & TV"), ("Microsoft.Microsoft3DViewer", "3D Viewer"), ("Microsoft.Print3D", "Print 3D"), ("Microsoft.SkypeApp", "Skype"), ("Microsoft.Windows.DevHome", "Dev Home"),
    ("MicrosoftCorporationII.QuickAssist", "Quick Assist"), ("Microsoft.XboxSpeechToTextOverlay", "Xbox voice to text"), ("7EE7776C.LinkedInforWindows", "LinkedIn"), ("king.com.CandyCrushSaga", "Candy Crush"), ("BytedancePte.Ltd.TikTok", "TikTok"), ("Facebook.Facebook", "Facebook"),
];
fn system(x: &str) -> String {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 260) } as usize;
    format!(r"{}\{x}", String::from_utf16_lossy(&b[..n.min(260)]))
}
fn shell_say(c: &str) -> Option<(bool, String)> { updates::quiet(&system(r"WindowsPowerShell\v1.0\powershell.exe"), &["-NoProfile", "-NonInteractive", "-Command", c]) }
/// Which of them this PC still has: package, name
pub fn bloat() -> Vec<(String, String)> {
    let t = match test() { Some(d) => fs::read_to_string(d.join(r"fake\apps.txt")).unwrap_or_default(), None => shell_say("Get-AppxPackage | ForEach-Object Name").map_or(String::new(), |x| x.1) };
    let l: Vec<&str> = t.lines().map(str::trim).collect();
    BLOAT.iter().filter(|b| l.iter().any(|x| x.eq_ignore_ascii_case(b.0))).map(|b| (b.0.into(), b.1.into())).collect()
}
/// Off this PC, only for you. The Store has all of them.
pub fn remove(ids: &[String]) -> bool {
    let l: Vec<&str> = BLOAT.iter().map(|b| b.0).filter(|b| ids.iter().any(|i| i == b)).collect(); // nothing but names from the list above
    if let Some(d) = test() {
        let f = d.join(r"fake\apps.txt");
        let t = fs::read_to_string(&f).unwrap_or_default();
        return fs::write(&f, t.lines().filter(|x| !l.contains(x)).collect::<Vec<_>>().join("\n")).is_ok();
    }
    l.iter().map(|n| shell_say(&format!("$ErrorActionPreference='Stop'; Get-AppxPackage -Name '{n}' | Remove-AppxPackage")).is_some_and(|x| x.0)).fold(true, |a, b| a & b)
}

// ---------------------------------------------------------------- only for an administrator
/// name, what it does, part of "all at once"
pub const DEEP: [(&str, &str, bool); 5] = [
    ("NO TELEMETRY", "Windows stops collecting and sending data", true),
    ("NO UPLOADS FOR OTHERS", "Your internet sends no updates to others", true),
    ("NO WEB IN SEARCH", "Windows search finds only what is on this PC", true),
    ("EDGE STAYS CLOSED", "It does not run before or after you use it", true),
    ("NO HIBERNATE FILE", "Frees gigabytes on C:. Not for laptops", false),
];
const DATA: &str = r"SOFTWARE\Policies\Microsoft\Windows\DataCollection";
const SHARE: &str = r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization";
const FIND: &str = r"SOFTWARE\Policies\Microsoft\Windows\Explorer";
const EDGE: &str = r"SOFTWARE\Policies\Microsoft\Edge";
pub unsafe fn deep(i: usize) -> bool {
    if let Some(d) = test() { return fs::read_to_string(d.join(r"fake\admin.txt")).unwrap_or_default().lines().rev().flat_map(|l| l.split(',').rev()).find_map(|x| x.strip_suffix(&format!(":{i}")).filter(|x| matches!(*x, "on" | "off")).map(|x| x == "on")).unwrap_or(false); }
    let n = |k: &str, v: &str| shell::reg_pc_num(k, v);
    match i {
        0 => n(DATA, "AllowTelemetry") == Some(0) && n(r"SYSTEM\CurrentControlSet\Services\DiagTrack", "Start").map_or(true, |x| x == 4),
        1 => n(SHARE, "DODownloadMode") == Some(0),
        2 => n(FIND, "DisableSearchBoxSuggestions") == Some(1),
        3 => n(EDGE, "StartupBoostEnabled") == Some(0) && n(EDGE, "BackgroundModeEnabled") == Some(0),
        _ => n(r"SYSTEM\CurrentControlSet\Control\Power", "HibernateEnabled") == Some(0),
    }
}
/// name, what it does, glyph, needs an administrator
pub const JOBS: [(&str, &str, char, bool); 4] = [
    ("DEEP CLEAN OF WINDOWS", "Old updates and leftovers", '\u{EA99}', true),
    ("REFRESH DRIVE C:", "Keeps an SSD or disk fast", '\u{EDA2}', true),
    ("REPAIR WINDOWS FILES", "Takes some minutes", '\u{E90F}', true),
    ("CLEAR DNS CACHE", "When games do not connect", '\u{E774}', false),
];
/// Runs Duskayde once more with rights, after Windows asked you. orders: "on:2,off:0,do:1". None = you said no.
pub fn ask(orders: &str) -> Option<u32> {
    if let Some(d) = test() { // a test never gets rights, it only writes down what it would do
        let f = d.join(r"fake\admin.txt");
        let t = fs::read_to_string(&f).unwrap_or_default();
        return fs::write(f, format!("{t}{orders}\n")).ok().map(|_| OKAY);
    }
    unsafe {
        let (verb, exe, args) = (wide("runas"), wide(&std::env::current_exe().ok()?.to_string_lossy()), wide(&format!("--admin {orders}")));
        let mut i: SHELLEXECUTEINFOW = zeroed();
        (i.cbSize, i.fMask, i.lpVerb, i.lpFile, i.lpParameters, i.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, verb.as_ptr(), exe.as_ptr(), args.as_ptr(), SW_HIDE);
        if ShellExecuteExW(&mut i) == 0 || i.hProcess.is_null() { return None; }
        WaitForSingleObject(i.hProcess, INFINITE);
        let mut c = 0;
        GetExitCodeProcess(i.hProcess, &mut c);
        CloseHandle(i.hProcess);
        Some(c)
    }
}
/// The answer of an order: OKAY + megabytes that became free, anything less = it went wrong
pub const OKAY: u32 = 1000;
fn free() -> u64 {
    let mut n = 0u64;
    unsafe { GetDiskFreeSpaceExW(wide(r"C:\").as_ptr(), &mut n, null_mut(), null_mut()) };
    n
}
/// "on:2" -> what to do, with which number; everything else is refused
fn order(x: &str) -> Option<(&str, usize)> {
    let (a, i) = x.split_once(':')?;
    let i: usize = i.parse().ok()?;
    (match a { "on" | "off" => i < DEEP.len(), "ram" | "mic" => i == 0, "do" => i < JOBS.len() && JOBS[i].3, _ => false }).then_some((a, i))
}
/// The part with rights. Knows only the orders below.
pub fn obey(orders: &str) -> u32 {
    if test().is_some() { return 1; }
    if let Some((a, id)) = crate::own::order(orders) { return match crate::own::obey(a, id, std::time::Duration::from_secs(crate::own::TRIAL)) { 1 => OKAY, x => x + 2 }; } // 2 = not done, 4 = nobody said yes
    let before = free();
    let mut ok = true;
    for x in orders.split(',') {
        let Some((a, i)) = order(x) else { return 1 };
        ok &= if a == "ram" { unsafe { purge() } } else if a == "mic" { sound() } else if a == "do" { job(i) } else { switch(i, a == "on") };
    }
    if ok { OKAY + (free().saturating_sub(before) >> 20).min(4_000_000) as u32 } else { 2 }
}
/// Equalizer APO off the microphones, then the sound of Windows starts again. It has to run in the end, whatever went wrong
fn sound() -> bool {
    let ok = crate::mic::release();
    silence();
    sound_again();
    ok
}
/// The sound of Windows stops and starts; a test never does that
pub fn silence() { if test().is_none() { say("net.exe", &["stop", "AudioEndpointBuilder", "/y"]); } }
pub fn sound_again() { if test().is_none() { say("net.exe", &["start", "AudioEndpointBuilder"]); say("net.exe", &["start", "Audiosrv"]); } }
fn say(exe: &str, args: &[&str]) -> bool { updates::quiet(&system(exe), args).is_some_and(|x| x.0) }
fn put(k: &str, n: &str, v: Option<u32>) -> bool {
    let k = format!(r"HKLM\{k}");
    match v {
        Some(v) => say("reg.exe", &["add", &k, "/v", n, "/t", "REG_DWORD", "/d", &v.to_string(), "/f"]),
        None => { say("reg.exe", &["delete", &k, "/v", n, "/f"]); true } // not there = as good as deleted
    }
}
fn switch(i: usize, on: bool) -> bool {
    let v = |x: u32| on.then_some(x);
    match i {
        0 => {
            for (s, normal) in [("DiagTrack", "auto"), ("dmwappushservice", "demand")] {
                if on { say("sc.exe", &["stop", s]); }
                say("sc.exe", &["config", s, "start=", if on { "disabled" } else { normal }]);
            }
            for t in [r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator", r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip"] { say("schtasks.exe", &["/change", "/tn", t, if on { "/disable" } else { "/enable" }]); }
            put(DATA, "AllowTelemetry", v(0))
        }
        1 => put(SHARE, "DODownloadMode", v(0)),
        2 => put(FIND, "DisableSearchBoxSuggestions", v(1)),
        3 => put(EDGE, "StartupBoostEnabled", v(0)) & put(EDGE, "BackgroundModeEnabled", v(0)),
        _ => say("powercfg.exe", &["/hibernate", if on { "off" } else { "on" }]),
    }
}
/// 3010 = done, the rest at the next restart
fn dism(what: &str) -> bool { matches!(updates::code(&system("Dism.exe"), &["/Online", "/Cleanup-Image", what, "/Quiet", "/NoRestart"]), Some(0 | 3010)) }
fn job(i: usize) -> bool {
    match i {
        0 => {
            let s = PathBuf::from(system(""));
            let Some(w) = s.parent() else { return false };
            // only when Windows Update is not busy with them
            let was = updates::quiet(&system("sc.exe"), &["query", "wuauserv"]).is_some_and(|x| x.1.contains("RUNNING"));
            if say("sc.exe", &["stop", "wuauserv"]) || !was {
                std::thread::sleep(std::time::Duration::from_secs(3));
                for e in fs::read_dir(w.join(r"SoftwareDistribution\Download")).into_iter().flatten().flatten() { wipe(&e.path()); }
                if was { say("sc.exe", &["start", "wuauserv"]); }
            }
            let now = std::time::SystemTime::now();
            for e in fs::read_dir(w.join("Temp")).into_iter().flatten().flatten() { if now.duration_since(weigh(&e.path()).1).is_ok_and(|d| d.as_secs() > 2 * 86400) { wipe(&e.path()); } }
            dism("/StartComponentCleanup")
        }
        1 => say("defrag.exe", &["C:", "/O"]),
        _ => dism("/RestoreHealth") & say("sfc.exe", &["/scannow"]),
    }
}
// ---------------------------------------------------------------- memory
/// Bytes: all there is, what programs hold, what Windows keeps of files it has read (it gives that back by itself)
#[derive(Clone, Copy, Default, Debug)]
pub struct Ram { pub all: u64, pub used: u64, pub cache: u64 }
pub unsafe fn ram() -> Ram {
    let mut p: PERFORMANCE_INFORMATION = zeroed();
    p.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
    if K32GetPerformanceInfo(&mut p, p.cb) == 0 { return Ram::default(); }
    let (all, free) = (p.PhysicalTotal, p.PhysicalAvailable);
    let z = p.PageSize as u64;
    Ram { all: all as u64 * z, used: all.saturating_sub(free) as u64 * z, cache: p.SystemCache.min(free) as u64 * z }
}
/// Asks programs to give back the memory they do not use right now. Nothing closes; what they need again they take again.
/// not = the games that run: they would stutter.
pub unsafe fn trim(not: &[u32]) -> u32 {
    if test().is_some() { return 0; }
    crate::game::running().into_iter().filter(|p| p.0 > 4 && p.0 != GetCurrentProcessId() && !not.contains(&p.0)).map(|p| trim_one(p.0) as u32).sum()
}
unsafe fn trim_one(pid: u32) -> bool {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
    if h.is_null() { return false; } // Windows' own, or one that protects itself
    let ok = K32EmptyWorkingSet(h) != 0;
    CloseHandle(h);
    ok
}
/// With rights: Windows forgets the files it kept in memory
unsafe fn purge() -> bool {
    let mut t = null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) == 0 { return false; }
    let mut p: TOKEN_PRIVILEGES = zeroed();
    p.PrivilegeCount = 1;
    p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
    let ok = LookupPrivilegeValueW(null_mut(), wide("SeProfileSingleProcessPrivilege").as_ptr(), &mut p.Privileges[0].Luid) != 0 && AdjustTokenPrivileges(t, 0, &p, 0, null_mut(), null_mut()) != 0 && GetLastError() == 0;
    CloseHandle(t);
    let Some(f) = GetProcAddress(GetModuleHandleW(wide("ntdll.dll").as_ptr()), c"NtSetSystemInformation".as_ptr().cast()) else { return false };
    let set: unsafe extern "system" fn(i32, *const i32, u32) -> i32 = std::mem::transmute(f);
    ok && set(80, &4, 4) >= 0 // SystemMemoryListInformation, MemoryPurgeStandbyList
}

/// The one that needs nobody's permission
pub fn dns() -> bool { test().is_some() || say("ipconfig.exe", &["/flushdns"]) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders_are_strict() {
        assert_eq!(order("on:2"), Some(("on", 2)));
        for x in ["", "on:5", "do:3", "do:9", "rm:0", "on:-1", "on:1 & calc", "on"] { assert_eq!(order(x), None, "{x}") }
        assert!(Path::new(&system("reg.exe")).exists());
    }
    #[test]
    fn memory_goes_back() {
        assert_eq!((order("ram:0"), order("ram:1")), (Some(("ram", 0)), None));
        unsafe {
            let r = ram();
            println!("{r:?}");
            assert!(r.all > 1 << 30 && r.used + r.cache <= r.all);
            // only this test's own helper is asked
            let py = "python";
            if !Path::new(py).exists() { return; }
            let mut c = crate::extras::hidden(py).args(["-c", "import time; b=bytearray(b'x')*200000000; time.sleep(20)"]).spawn().unwrap();
            for _ in 0..50 { if crate::game::memory(c.id()) > 190_000_000 { break; } std::thread::sleep(std::time::Duration::from_millis(100)) }
            let a = crate::game::memory(c.id());
            let ok = trim_one(c.id());
            let b = crate::game::memory(c.id());
            let alive = c.try_wait().unwrap().is_none();
            let _ = c.kill();
            let _ = c.wait();
            println!("{a} -> {b}");
            assert!(ok && alive && a > 190_000_000 && b < 50_000_000);
        }
    }
    #[test]
    fn only_real_caches() {
        let d = std::env::temp_dir().join("duskayde-test-cache");
        let _ = fs::remove_dir_all(&d);
        for x in [r"app\Cache\Cache_Data", r"app\EBWebView\Default\Code Cache\js", r"game\cache", r"mods\ShaderCache", r"app\Local Storage"] { fs::create_dir_all(d.join(x)).unwrap() }
        fs::write(d.join(r"app\Cache\Cache_Data\data_0"), "x").unwrap();
        fs::write(d.join(r"mods\ShaderCache\mine.bin"), "x").unwrap();
        let mut l = vec![];
        walk(&d, 1, &mut l);
        l.sort();
        assert_eq!(l, [d.join(r"app\Cache"), d.join(r"app\EBWebView\Default\Code Cache")]);
        assert!(!held(&l[0], 0));
        let f = fs::File::open(d.join(r"app\Cache\Cache_Data\data_0")).unwrap();
        assert!(held(&l[0], 0), "a file in use must be noticed");
        drop(f);
        let _ = fs::remove_dir_all(&d);
        assert_eq!((name("com.recomplauncher.app"), name("app.harbor"), name("Melty"), name("andreh.downloader.app")), ("Recomplauncher".into(), "Harbor".into(), "Melty".into(), "Andreh downloader".into()));
    }
    /// Only counts, changes nothing
    #[test]
    fn this_pcs_caches() {
        let t = std::time::Instant::now();
        for c in caches() { println!("{:>9} {:<28} open={} tick={} {}", updates::big(c.size), c.name, c.open, c.tick, c.dirs.len()) }
        println!("{:?}; {:?}; {:?}", t.elapsed(), bloat(), (0..5).map(|i| unsafe { deep(i) }).collect::<Vec<_>>());
    }
}
