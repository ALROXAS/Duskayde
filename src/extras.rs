//! Window edge colour, faster PC while you play, save backups, switch to the plain desktop.
use crate::{game, gfx::{wide, Color}, shell, store::Store};
use std::{ffi::c_void, fs, mem::{size_of, transmute, zeroed}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, ptr::null_mut, sync::Mutex};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::{GetProcAddress, LoadLibraryW}, Registry::*}, UI::{Controls::Dialogs::*, WindowsAndMessaging::*}};

pub fn hidden(exe: &str) -> Command { let mut c = Command::new(exe); c.creation_flags(0x0800_0000); c }

// ---------------------------------------------------------------- window edges
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const ACC: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const DESK: &str = r"Control Panel\Desktop";
const VALUES: [(&str, &str); 6] = [(DWM, "ColorPrevalence"), (DWM, "AccentColor"), (DWM, "ColorizationColor"), (DWM, "ColorizationAfterglow"), (ACC, "AccentColorMenu"), (ACC, "StartColorMenu")];

unsafe fn get(p: &str, n: &str) -> Option<u32> {
    let (mut v, mut l) = (0u32, 4u32);
    (RegGetValueW(HKEY_CURRENT_USER, wide(p).as_ptr(), wide(n).as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as *mut c_void, &mut l) == 0).then_some(v)
}
unsafe fn set(p: &str, n: &str, v: Option<u32>) {
    match v {
        Some(v) => RegSetKeyValueW(HKEY_CURRENT_USER, wide(p).as_ptr(), wide(n).as_ptr(), REG_DWORD, &v as *const u32 as *const c_void, 4),
        None => RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(p).as_ptr(), wide(n).as_ptr()),
    };
}
unsafe fn auto(on: bool) { // Windows picks the colour from the wallpaper
    let v = wide(if on { "1" } else { "0" });
    RegSetKeyValueW(HKEY_CURRENT_USER, wide(DESK).as_ptr(), wide("AutoColorization").as_ptr(), REG_SZ, v.as_ptr() as *const c_void, 4);
}
/// Edges and title bars of all windows in this colour. Off = your own Windows colours come back.
pub unsafe fn borders(dir: &Path, on: bool, c: Color, part: f32) {
    let mix = |a: f32, k: f32| (((a * 255.0).round() * part + 43.0 * (1.0 - part)).round() * k) as u32;
    let abgr = |k: f32| 0xFF00_0000 | mix(c.2, k) << 16 | mix(c.1, k) << 8 | mix(c.0, k);
    let argb = 0xC400_0000 | mix(c.0, 1.0) << 16 | mix(c.1, 1.0) << 8 | mix(c.2, 1.0);
    let want = [1, abgr(1.0), argb, argb, abgr(1.0), abgr(0.6)];
    let before = dir.join("borders-before.txt");
    let now = VALUES.map(|(p, n)| get(p, n));
    let mut changed = false;
    if on {
        if now.iter().zip(want).all(|(a, b)| *a == Some(b)) { return; }
        if !before.exists() && now[1] != Some(want[1]) { // the first time: remember what you had
            let l: Vec<String> = now.iter().map(|v| v.map_or("-".into(), |v| v.to_string())).chain([shell::reg_text(DESK, "AutoColorization")]).collect();
            let _ = fs::write(&before, l.join("\n"));
        }
        for (i, (p, n)) in VALUES.iter().enumerate() { if now[i] != Some(want[i]) { set(p, n, Some(want[i])); changed = true } }
        auto(false);
        type F = unsafe extern "system" fn(*mut u32, u32) -> i32; // what Windows' own colour page uses
        let d = LoadLibraryW(wide("dwmapi.dll").as_ptr());
        if let (Some(g), Some(s)) = (GetProcAddress(d, 127 as _), GetProcAddress(d, 131 as _)) {
            let (g, s): (F, F) = (transmute(g), transmute(s));
            let mut v = [0u32; 8];
            if g(v.as_mut_ptr(), 0) == 0 { (v[0], v[1]) = (argb, argb); s(v.as_mut_ptr(), 0); }
        }
    } else if let Ok(t) = fs::read_to_string(&before) {
        let l: Vec<&str> = t.lines().collect();
        for (i, (p, n)) in VALUES.iter().enumerate() { if let Some(x) = l.get(i) { set(p, n, x.parse().ok()) } }
        auto(l.get(6) == Some(&"1"));
        let _ = fs::remove_file(&before);
        changed = true;
    } else if now[1] == Some(want[1]) && now[0] != Some(0) {
        set(DWM, "ColorPrevalence", Some(0));
        changed = true;
    }
    if changed {
        std::thread::spawn(|| for m in ["ImmersiveColorSet", "WindowsThemeElement"] {
            SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, wide(m).as_ptr() as isize, SMTO_ABORTIFHUNG, 1000, null_mut());
        });
    }
}
/// Windows' own colour window
pub unsafe fn pick_colour(owner: HWND, c: Color) -> Option<u32> {
    let b = |v: f32| (v * 255.0).round() as u32;
    let mut own = [0x00FF_FFFFu32; 16];
    let mut o: CHOOSECOLORW = zeroed();
    (o.lStructSize, o.hwndOwner, o.Flags, o.lpCustColors) = (size_of::<CHOOSECOLORW>() as u32, owner, CC_FULLOPEN | CC_RGBINIT, own.as_mut_ptr());
    o.rgbResult = b(c.0) | b(c.1) << 8 | b(c.2) << 16;
    (ChooseColorW(&mut o) != 0).then(|| (o.rgbResult & 255) << 16 | o.rgbResult & 0xFF00 | o.rgbResult >> 16 & 255)
}

// ---------------------------------------------------------------- while you play
static BUSY: Mutex<()> = Mutex::new(());
const HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
fn wallpaper() -> Option<String> {
    if cfg!(test) || crate::tune::test().is_some() { return None } // tests leave the user's wallpaper alone
    unsafe { game::running().into_iter().find(|p| p.1 == "wallpaper64" || p.1 == "wallpaper32").map(|p| game::path_of(p.0)).filter(|p| !p.is_empty()) }
}

/// High performance power plan, Wallpaper Engine paused. boost.txt remembers what to put back, also after a crash.
pub fn boost(dir: &Path, on: bool) -> Option<std::thread::JoinHandle<()>> {
    let f = dir.join("boost.txt");
    if on == f.exists() { return None; }
    if crate::tune::test().is_some() { let _ = if on { fs::write(&f, "\n") } else { fs::remove_file(&f) }; return None; } // a copy of the settings may hold a note of the real one
    Some(std::thread::spawn(move || {
        let _one = BUSY.lock();
        if on {
            let out = |a: &str| hidden("powercfg").arg(a).output().map_or(String::new(), |o| String::from_utf8_lossy(&o.stdout).to_lowercase());
            let plan = out("/getactivescheme").split_whitespace().find(|x| x.len() == 36 && x.matches('-').count() == 4).unwrap_or("").to_string();
            let change = !plan.is_empty() && plan != HIGH && plan != ULTIMATE && out("/list").contains(HIGH);
            let we = wallpaper();
            let _ = fs::write(&f, format!("{}\n{}", if change { &plan } else { "" }, we.as_deref().unwrap_or("")));
            if change { let _ = hidden("powercfg").args(["/setactive", HIGH]).status(); }
            if let Some(w) = we { let _ = hidden(&w).args(["-control", "pause"]).spawn(); }
        } else {
            let t = fs::read_to_string(&f).unwrap_or_default();
            let mut l = t.lines();
            if let Some(p) = l.next().filter(|p| p.len() == 36) { let _ = hidden("powercfg").args(["/setactive", p]).status(); }
            if let Some(w) = l.next().filter(|w| !w.is_empty() && wallpaper().is_some() && Path::new(w).exists()) { let _ = hidden(w).args(["-control", "play"]).spawn(); }
            let _ = fs::remove_file(&f);
        }
    }))
}

/// The game's save folder as a zip with today's date; the last 5 of ours stay.
pub fn backup(s: &Store, key: &str) {
    let t = s.read("saves.txt");
    let Some((src, name)) = t.lines().find_map(|l| { let mut p = l.splitn(3, '|'); let x = (p.next()?, p.next()?); (p.next()? == key).then_some(x) }) else { return };
    let src: String = src.split('%').enumerate().map(|(i, x)| if i % 2 == 1 { std::env::var(x).unwrap_or_default() } else { x.into() }).collect();
    if s.text("save_dir").is_empty() || fs::read_dir(&src).map_or(true, |mut d| d.next().is_none()) { return; }
    let dir = PathBuf::from(s.text("save_dir")).join(name);
    let now = shell::now().replace('T', " ").replace(':', "-");
    std::thread::spawn(move || {
        let (part, done) = ("Duskayde-part.zip", dir.join(format!("{now} - Duskayde.zip")));
        if fs::create_dir_all(&dir).is_err() { return; }
        let ok = hidden(&format!(r"{}\System32\tar.exe", std::env::var("SystemRoot").unwrap_or_default())).current_dir(&dir).args(["-a", "-c", "-f", part, "-C", &src, "."]).status().is_ok_and(|x| x.success())
            || crate::keep::zip(Path::new(&src), &dir.join(part)); // that tool stops at names in Arabic
        if !ok { let _ = fs::remove_file(dir.join(part)); return; }
        if fs::rename(dir.join(part), done).is_err() { return; }
        let mut l: Vec<PathBuf> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| { let p = p.to_string_lossy(); p.ends_with(" - Duskayde.zip") || p.ends_with(concat!(" - ", old!(), ".zip")) }).collect();
        l.sort();
        for p in l.iter().rev().skip(5) { let _ = fs::remove_file(p); }
    });
}

// ---------------------------------------------------------------- plain desktop and back
pub fn plain(s: &Store) -> bool { s.dir.join("desk-now.txt").exists() }
/// The shortcuts that came from your desktop go back there as copies; the second press takes exactly those away again.
pub fn desk(s: &Store) {
    let (list, now, sc) = (s.read("desk-moves.txt"), s.dir.join("desk-now.txt"), s.dir.join("Shortcuts"));
    if let Ok(t) = fs::read_to_string(&now) {
        for l in t.lines() {
            match l.split('|').collect::<Vec<_>>()[..] {
                // changed by you: it stays
                ["C", file, from] => if fs::read(file).ok().is_some_and(|a| fs::read(sc.join(from)).is_ok_and(|b| a == b)) { let _ = fs::remove_file(file); },
                ["M", out, home] => if !Path::new(home).exists() { let _ = fs::rename(out, home); },
                _ => {}
            }
        }
        let _ = fs::remove_file(&now);
        return;
    }
    let desktop = s.desktop();
    let mut done: Vec<String> = vec![];
    for l in list.lines() {
        match l.split('|').collect::<Vec<_>>()[..] {
            ["C", name, view, file] => {
                let from = [view, "Games", "Apps", "Mods", "Vault"].iter().map(|v| format!("{v}\\{file}")).find(|f| sc.join(f).exists());
                let to = desktop.join(name);
                if let Some(f) = from.filter(|_| !to.exists()) { if fs::copy(sc.join(&f), &to).is_ok() { done.push(format!("C|{}|{f}", to.display())) } }
            }
            ["M", out, home] => if Path::new(home).exists() && !Path::new(out).exists() && fs::rename(home, out).is_ok() { done.push(l.into()) },
            _ => {}
        }
    }
    let _ = fs::write(&now, done.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread::sleep, time::Duration};
    fn store(n: &str) -> Store {
        let d = std::env::temp_dir().join(format!("duskayde-test-{n}"));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("settings.txt"), "more=1").unwrap();
        fs::write(d.join("play.txt"), "").unwrap();
        Store::open(d, Path::new(r"C:\no-documents"))
    }
    #[test]
    fn saves_are_copied() {
        let mut s = store("save");
        let (src, to) = (s.dir.join("my saves"), s.dir.join("out").join("Game (\u{628}\u{62f}\u{648}\u{646})"));
        fs::create_dir_all(src.join("slot 1")).unwrap();
        fs::write(src.join(r"slot 1\a.sav"), "hello").unwrap();
        fs::create_dir_all(&to).unwrap();
        for i in 1..=6 { fs::write(to.join(format!(concat!("2025-01-0{} 10-00-00 - ", old!(), ".zip"), i)), "old").unwrap() }
        fs::write(to.join("my own.zip"), "mine").unwrap();
        s.put("save_dir", s.dir.join("out").to_string_lossy().into());
        s.write("saves.txt", &format!("{}|{}|Games/G.url", src.display(), to.file_name().unwrap().to_string_lossy()));
        backup(&s, "Games/Other.url");
        backup(&s, "Games/G.url");
        sleep(Duration::from_secs(3));
        let mut l: Vec<String> = fs::read_dir(&to).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into()).collect();
        l.sort();
        println!("{l:?}");
        assert!(l.len() == 6 && l.contains(&"my own.zip".to_string()) && l[0].starts_with("2025-01-03"));
        let z = to.join(&l[4]);
        let t = hidden(r"C:\Windows\System32\tar.exe").current_dir(&to).arg("-tf").arg(&l[4]).output().unwrap();
        println!("{}", String::from_utf8_lossy(&t.stdout));
        assert!(fs::read(&z).unwrap().starts_with(b"PK") && String::from_utf8_lossy(&t.stdout).contains("slot 1/a.sav"));
    }
    #[test]
    fn power_goes_up_and_back() {
        let s = store("boost");
        let plan = || String::from_utf8_lossy(&hidden("powercfg").arg("/getactivescheme").output().unwrap().stdout).to_lowercase();
        let before = plan();
        boost(&s.dir, true).unwrap().join().unwrap();
        let (during, file) = (plan(), s.read("boost.txt"));
        boost(&s.dir, false).unwrap().join().unwrap();
        println!("{before}{during}{file}\n{}", plan());
        assert!(during.contains(HIGH) && plan() == before && !s.dir.join("boost.txt").exists());
    }
}
