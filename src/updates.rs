//! What you downloaded last, and everything that has an update: drivers, Windows, programs.
//! Windows itself is asked (Windows Update, winget), and NVIDIA for its driver. Nothing is installed until you click.
use crate::{gfx::wide, json::json, shell};
use std::{fs, mem::{size_of, zeroed}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, ptr::null_mut, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex}, time::SystemTime};
use windows_sys::Win32::{Foundation::*, System::Threading::WaitForSingleObject, UI::{Shell::*, WindowsAndMessaging::*}};

pub const CHANGED: u32 = WM_APP + 3;
static PANEL: AtomicU64 = AtomicU64::new(0);
pub fn tell_to(h: HWND) { PANEL.store(h as u64, Relaxed) }
pub fn tell(what: usize) { unsafe { PostMessageW(PANEL.load(Relaxed) as HWND, CHANGED, what, 0); } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Driver, Windows, App }
#[derive(Clone, PartialEq, Debug)]
pub enum State { Ready, Waits, Works, Done, Restart, Failed(String) }
#[derive(Clone, Debug)]
pub struct Up { pub kind: Kind, pub id: String, pub name: String, pub from: String, pub to: String, pub state: State }
#[derive(Clone)]
pub struct All { pub l: Vec<Up>, pub looked: i64, pub busy: u32, pub wrong: Vec<&'static str>, loaded: bool } // busy = questions still open
static ALL: Mutex<All> = Mutex::new(All { l: vec![], looked: 0, busy: 0, wrong: vec![], loaded: false });
static ONE: Mutex<()> = Mutex::new(()); // one installation at a time

/// A program without a window: went well, what it said
pub fn quiet(exe: &str, args: &[&str]) -> Option<(bool, String)> {
    let mut c = Command::new(exe);
    if exe == "cmd.exe" { c.raw_arg(args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.to_string() }).collect::<Vec<_>>().join(" ")); } else { c.args(args); }
    let o = c.creation_flags(0x0800_0000).stdin(Stdio::null()).output().ok()?;
    Some((o.status.success(), String::from_utf8_lossy(&o.stdout).into()))
}
pub fn code(exe: &str, args: &[&str]) -> Option<i32> { Command::new(exe).args(args).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?.code() }

fn file(dir: &Path) -> PathBuf { dir.join("updates.txt") }
/// What the last look found, also after a restart
pub fn all(dir: &Path) -> All {
    let mut a = ALL.lock().unwrap();
    if !a.loaded {
        a.loaded = true;
        for l in fs::read_to_string(file(dir)).unwrap_or_default().lines() {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() == 1 { a.looked = p[0].parse().unwrap_or(0) }
            if p.len() == 5 { a.l.push(Up { kind: match p[0] { "D" => Kind::Driver, "W" => Kind::Windows, _ => Kind::App }, id: p[1].into(), name: p[2].into(), from: p[3].into(), to: p[4].into(), state: State::Ready }) }
        }
    }
    a.clone()
}
fn save(dir: &Path, a: &All) {
    let mut t = a.looked.to_string();
    for u in a.l.iter().filter(|u| !matches!(u.state, State::Done | State::Restart)) { t += &format!("\n{}\t{}\t{}\t{}\t{}", match u.kind { Kind::Driver => "D", Kind::Windows => "W", Kind::App => "A" }, u.id, u.name, u.from, u.to) }
    let _ = fs::write(file(dir), t);
}

// ---------------------------------------------------------------- looking
const ASK_WINDOWS: &str = "[Console]::OutputEncoding=[Text.Encoding]::UTF8;$s=(New-Object -ComObject Microsoft.Update.Session).CreateUpdateSearcher();$s.Search('IsInstalled=0 and IsHidden=0').Updates|%{\"$($_.Type)`t$($_.Identity.UpdateID)`t$($_.Title)`t$([math]::Round($_.MaxDownloadSize/1MB))\"};'end'";

/// Asks everyone at the same time; each answer shows as soon as it is there.
pub fn look(dir: &Path) {
    {
        let mut a = ALL.lock().unwrap();
        if a.busy > 0 || a.l.iter().any(|u| matches!(u.state, State::Waits | State::Works)) { return; }
        (a.busy, a.wrong) = (3, vec![]);
    }
    tell(0);
    let ask: [(&'static str, fn() -> Option<Vec<Up>>); 3] = [("Windows Update", windows), ("winget", programs), ("NVIDIA", nvidia)];
    for (who, f) in ask {
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            let got = f();
            let mut a = ALL.lock().unwrap();
            let from = |u: &Up| match who { "winget" => u.kind == Kind::App, "NVIDIA" => u.id == "nvidia", _ => u.kind != Kind::App && u.id != "nvidia" };
            match got { Some(l) => { a.l.retain(|u| !from(u)); a.l.extend(l) } None => a.wrong.push(who) }
            a.l.sort_by_key(|u| (u.kind as u8, u.name.to_lowercase()));
            a.busy -= 1;
            if a.busy == 0 { a.looked = crate::shell::utc(); save(&dir, &a) }
            let end = a.busy == 0;
            drop(a);
            tell(if end { 1 } else { 0 });
        });
    }
}
fn windows() -> Option<Vec<Up>> {
    let (_, t) = quiet("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", ASK_WINDOWS])?;
    if !t.trim_end().ends_with("end") { return None; }
    Some(t.lines().filter_map(|l| {
        let p: Vec<&str> = l.trim().split('\t').collect();
        (p.len() == 4).then(|| Up { kind: if p[0] == "2" { Kind::Driver } else { Kind::Windows }, id: p[1].into(), name: p[2].into(), from: String::new(), to: if p[3] == "0" { String::new() } else { format!("{} MB", p[3]) }, state: State::Ready })
    }).collect())
}
fn programs() -> Option<Vec<Up>> {
    let (_, t) = quiet("winget.exe", &["upgrade", "--include-unknown", "--accept-source-agreements", "--disable-interactivity"])?;
    table(&t)
}
/// winget's table: the line of names tells where each column begins
fn table(t: &str) -> Option<Vec<Up>> {
    let l: Vec<Vec<char>> = t.lines().map(|l| l.rsplit('\r').find(|x| !x.is_empty()).unwrap_or("").chars().collect()).collect();
    let Some(i) = l.iter().position(|x| x.len() > 20 && x.iter().all(|c| *c == '-')) else { return (t.len() > 10).then(Vec::new) };
    let head = &l[i.checked_sub(1)?];
    let mut col: Vec<usize> = (0..head.len()).filter(|j| head[*j] != ' ' && (*j == 0 || head[j - 1] == ' ')).collect();
    if col.len() < 5 { return None; }
    col.truncate(5);
    // a wide letter (Arabic is not one, Chinese is) takes two places but is one char
    let wide = |c: char| ('\u{1100}'..='\u{115f}').contains(&c) || ('\u{2e80}'..='\u{a4cf}').contains(&c) || ('\u{ac00}'..='\u{d7a3}').contains(&c) || ('\u{ff00}'..='\u{ff60}').contains(&c);
    let cut = |x: &[char], a: usize, b: usize| { let (mut at, mut s) = (0, String::new()); for c in x { if at >= a && at < b { s.push(*c) } at += 1 + wide(*c) as usize } s.trim().to_string() };
    Some(l[i + 1..].iter().take_while(|x| x.len() > col[3]).filter_map(|x| {
        let f = |n: usize| cut(x, col[n], col.get(n + 1).copied().unwrap_or(usize::MAX));
        let (id, to) = (f(1), f(3));
        (!id.is_empty() && !id.contains(' ') && !id.contains('\u{2026}') && to.chars().any(|c| c.is_ascii_digit())).then(|| Up { kind: Kind::App, id, name: f(0), from: f(2), to, state: State::Ready })
    }).collect())
}
/// The newest GeForce driver, next to yours
fn nvidia() -> Option<Vec<Up>> {
    let Some(mine) = crate::readings::nvidia_driver() else { return Some(vec![]) };
    let (_, t) = quiet("curl.exe", &["-s", "-m", "20", "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psfid=131&pfid=1067&osID=135&languageCode=1033&isWHQL=1&dch=1&upCRD=0&numberOfResults=1"])?;
    let j = json(&t);
    let new = j.get("IDS").arr().first()?.get("downloadInfo").get("Version").str().to_string();
    let n = |s: &str| s.parse::<f32>().unwrap_or(0.0);
    if n(&new) == 0.0 { return None; }
    Some(if n(&new) > n(&mine) { vec![Up { kind: Kind::Driver, id: "nvidia".into(), name: "NVIDIA GeForce driver".into(), from: mine, to: new, state: State::Ready }] } else { vec![] })
}

// ---------------------------------------------------------------- installing
fn mark(ids: &[String], s: State) {
    for u in ALL.lock().unwrap().l.iter_mut().filter(|u| ids.contains(&u.id)) { u.state = s.clone() }
    tell(0);
}
/// You clicked UPDATE. Programs one after the other, Windows' own all in one go.
pub fn install(dir: &Path, ids: Vec<String>) {
    let l: Vec<Up> = ALL.lock().unwrap().l.iter().filter(|u| ids.contains(&u.id) && matches!(u.state, State::Ready | State::Failed(_))).cloned().collect();
    if l.iter().any(|u| u.id == "nvidia") { // NVIDIA's own program installs it, or its page
        let app = r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe";
        shell::run(if Path::new(app).exists() { app } else { "https://www.nvidia.com/en-us/drivers/" });
    }
    let l: Vec<Up> = l.into_iter().filter(|u| u.id != "nvidia").collect();
    if l.is_empty() { return; }
    mark(&l.iter().map(|u| u.id.clone()).collect::<Vec<_>>(), State::Waits);
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let _one = ONE.lock();
        let (apps, win): (Vec<Up>, Vec<Up>) = l.into_iter().partition(|u| u.kind == Kind::App);
        for u in apps {
            let id = [u.id.clone()];
            mark(&id, State::Works);
            let c = code("winget.exe", &["upgrade", "--id", &u.id, "--exact", "--include-unknown", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]);
            mark(&id, said(c));
            save(&dir, &ALL.lock().unwrap());
        }
        if !win.is_empty() {
            let id: Vec<String> = win.iter().map(|u| u.id.clone()).collect();
            mark(&id, State::Works);
            mark(&id, unsafe { by_windows(&dir, &id) });
            save(&dir, &ALL.lock().unwrap());
        }
        tell(0);
    });
}
/// winget's answer in words
fn said(c: Option<i32>) -> State {
    match c.map(|c| c as u32) {
        Some(0) => State::Done,
        Some(0x8A15_0109 | 3010) => State::Restart,
        Some(0x8A15_0101 | 0x8A15_0102 | 0x8A15_0111) => State::Failed("close the program first".into()),
        Some(0x8A15_002B) => State::Failed("no newer version fits this one".into()),
        Some(0x8A15_010C | 0x8A15_0115 | 1602) => State::Failed("cancelled".into()),
        Some(0x8A15_0011) => State::Failed("the file did not pass its check".into()),
        Some(0x8A15_0104 | 0x8A15_0105) => State::Failed("not enough space".into()),
        Some(x) => State::Failed(format!("the installer stopped ({x:X})")),
        None => State::Failed("winget is missing".into()),
    }
}
/// Windows Update installs them; Windows asks you for permission first.
unsafe fn by_windows(dir: &Path, ids: &[String]) -> State {
    let good = |s: &String| s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if !ids.iter().all(good) { return State::Failed("unknown update".into()); }
    let out = dir.join("update-result.txt");
    let _ = fs::remove_file(&out);
    let list = ids.iter().map(|i| format!("'{i}'")).collect::<Vec<_>>().join(",");
    let cmd = format!("$o='{}';try{{$s=New-Object -ComObject Microsoft.Update.Session;$c=New-Object -ComObject Microsoft.Update.UpdateColl;$s.CreateUpdateSearcher().Search('IsInstalled=0 and IsHidden=0').Updates|?{{@({list}) -contains $_.Identity.UpdateID}}|%{{if(-not $_.EulaAccepted){{$_.AcceptEula()}};[void]$c.Add($_)}};if($c.Count -eq 0){{'gone'|Out-File $o -Encoding ascii;exit}};$d=$s.CreateUpdateDownloader();$d.Updates=$c;[void]$d.Download();$i=$s.CreateUpdateInstaller();$i.Updates=$c;$r=$i.Install();\\\"$($r.ResultCode) $($r.RebootRequired)\\\"|Out-File $o -Encoding ascii}}catch{{'error'|Out-File $o -Encoding ascii}}", out.to_string_lossy().replace('\'', "''"));
    let (verb, exe, args) = (wide("runas"), wide("powershell.exe"), wide(&format!("-NoProfile -NonInteractive -WindowStyle Hidden -Command \"{cmd}\"")));
    let mut i: SHELLEXECUTEINFOW = zeroed();
    (i.cbSize, i.fMask, i.lpVerb, i.lpFile, i.lpParameters, i.nShow) = (size_of::<SHELLEXECUTEINFOW>() as u32, SEE_MASK_NOCLOSEPROCESS, verb.as_ptr(), exe.as_ptr(), args.as_ptr(), SW_HIDE);
    if ShellExecuteExW(&mut i) == 0 || i.hProcess.is_null() { return State::Failed("you said no to Windows' question".into()); }
    WaitForSingleObject(i.hProcess, 3 * 3600 * 1000);
    CloseHandle(i.hProcess);
    let t = fs::read_to_string(&out).unwrap_or_default();
    let _ = fs::remove_file(&out);
    match t.trim() {
        "gone" | "2 False" => State::Done,
        "2 True" | "3 True" => State::Restart,
        "3 False" => State::Failed("only a part of it worked".into()),
        _ => State::Failed("Windows Update could not install it".into()),
    }
}

// ---------------------------------------------------------------- downloads
#[derive(Clone, Debug, PartialEq)]
pub struct File { pub path: PathBuf, pub name: String, pub size: u64, pub dir: bool, pub age: u64, pub coming: bool }
pub fn downloads() -> PathBuf {
    unsafe {
        let mut p = null_mut();
        let id = windows_sys::core::GUID::from_u128(0x374de290_123f_4565_9164_39c4925e467b);
        if SHGetKnownFolderPath(&id, 0, null_mut(), &mut p) < 0 { return shell::folder(0x28).join("Downloads"); }
        let n = (0..).take_while(|i| *p.add(*i) != 0).count();
        PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
    }
}
/// The newest first. A file that still comes in says so.
pub fn newest(dirs: &[PathBuf], most: usize) -> Vec<File> {
    let now = SystemTime::now();
    let mut v: Vec<File> = dirs.iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).filter_map(|e| {
        let (m, name) = (e.metadata().ok()?, e.file_name().to_string_lossy().to_string());
        let low = name.to_lowercase();
        if low == "desktop.ini" || low.ends_with(".tmp") || name.starts_with('.') { return None; }
        // when it came here, not when someone made it
        let t = m.created().or_else(|_| m.modified()).ok()?;
        let coming = [".crdownload", ".part", ".!qb", ".fdmdownload", ".download", ".opdownload"].iter().any(|x| low.ends_with(x));
        Some(File { path: e.path(), name, size: m.len(), dir: m.is_dir(), age: now.duration_since(t).map_or(0, |d| d.as_secs()), coming })
    }).collect();
    v.sort_by_key(|f| (!f.coming, f.age));
    v.truncate(most);
    v
}
pub fn ago(s: u64) -> String {
    match s { 0..=59 => "now".into(), 60..=3599 => format!("{} min ago", s / 60), 3600..=86399 => format!("{} h ago", s / 3600), 86400..=172799 => "yesterday".into(), _ => format!("{} days ago", s / 86400) }
}
pub fn big(b: u64) -> String {
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1000.0 && i < 4 { v /= 1024.0; i += 1 }
    format!("{v:.*} {}", (i > 1 && v < 100.0) as usize, ["B", "KB", "MB", "GB", "TB"][i])
}
/// To the Recycle Bin, from where it can come back. Windows asks first.
pub unsafe fn bin(owner: HWND, p: &Path) {
    let from = wide(&format!("{}\0", p.display()));
    let mut o: SHFILEOPSTRUCTW = zeroed();
    (o.hwnd, o.wFunc, o.pFrom, o.fFlags) = (owner, FO_DELETE, from.as_ptr(), (FOF_ALLOWUNDO | FOF_WANTNUKEWARNING) as u16);
    SHFileOperationW(&mut o);
}

/// For an address on the internet
pub fn safe(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_winget() {
        let t = "\r   - \r   \\ \rName             Id                  Version  Available Source\n-------------------------------------------------------------\nBlender          BlenderFoundation.B 5.3.0    5.3.1     winget\nMy App 2 (x64)   Me.App              unknown  0.13.0    winget\n2 upgrades available.\n";
        let l = table(t).unwrap();
        assert_eq!(l.iter().map(|u| (u.name.as_str(), u.id.as_str(), u.from.as_str(), u.to.as_str())).collect::<Vec<_>>(), [("Blender", "BlenderFoundation.B", "5.3.0", "5.3.1"), ("My App 2 (x64)", "Me.App", "unknown", "0.13.0")]);
        assert!(table("No installed package found matching input criteria.").unwrap().is_empty());
    }
    #[test]
    fn downloads_are_listed() {
        let l = newest(&[downloads()], 5);
        for f in &l { println!("{} | {} | {}", f.name, big(f.size), ago(f.age)) }
        assert!(l.windows(2).all(|w| w[0].coming || w[0].age <= w[1].age));
    }
    /// UPDATES=1: asks for real (only looks, installs nothing)
    #[test]
    fn everyone_answers() {
        if std::env::var("UPDATES").is_err() { return; }
        std::thread::scope(|s| {
            for (n, f) in [("windows", windows as fn() -> Option<Vec<Up>>), ("winget", programs), ("nvidia", nvidia)] {
                s.spawn(move || { let t = std::time::Instant::now(); let l = f().expect(n); println!("{n} {:.1}s {:?}", t.elapsed().as_secs_f32(), l.iter().map(|u| (&u.name, &u.from, &u.to)).collect::<Vec<_>>()) });
            }
        });
    }
}
