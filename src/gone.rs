//! What you deleted from the PC leaves the panel by itself; its shortcut waits in data\Removed and comes back when the game does.
//! Only what is surely gone counts: a drive that is not there right now says nothing.
use crate::{extra, game, gfx, place, shell, store::{kind, link, App, Store, VIEWS}, updates};
use std::{collections::HashMap, fs, path::Path, sync::Mutex, time::{Duration, Instant}};

pub const NEWS: usize = 14;
const LIST: &str = "gone.txt"; // view|file|its name in Removed
#[derive(PartialEq, Debug)]
pub enum Is { Here, Gone, Unknown }
#[derive(Default)]
struct State { busy: bool, missing: Option<HashMap<String, Instant>>, off: Vec<App>, back: Vec<(App, String)> }
static STATE: Mutex<State> = Mutex::new(State { busy: false, missing: None, off: vec![], back: vec![] });

/// A file that is not there, on a drive that is
fn file(p: &Path) -> Is {
    if !p.is_absolute() || p.to_string_lossy().starts_with(r"\\") { return Is::Unknown; }
    match p.try_exists() {
        Ok(true) => Is::Here,
        Ok(false) if p.ancestors().last().is_some_and(|r| fs::read_dir(r).is_ok()) => Is::Gone,
        _ => Is::Unknown,
    }
}
/// A game of Steam: is it in one of its libraries? A library that can't be read now may hold it
fn steam(root: &Path, id: &str) -> Is {
    if id.parse::<u32>().is_err() { return Is::Unknown; } // a longer number: no game of Steam, only added to it
    let Ok(t) = fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) else { return Is::Unknown };
    let mut all = true;
    for l in std::iter::once(root.to_path_buf()).chain(game::vdf(&t, "path").map(|p| p.replace(r"\\", r"\").into())) {
        let l = l.join("steamapps");
        match l.join(format!("appmanifest_{id}.acf")).try_exists() { Ok(true) => return Is::Here, Ok(false) if fs::read_dir(&l).is_ok() => {} _ => all = false }
    }
    if all { Is::Gone } else { Is::Unknown }
}
unsafe fn state(s: &Store, a: &App, at: &Path, games: &[game::Game]) -> Is {
    if a.file.to_lowercase().ends_with(".url") {
        let id = s.steam_id_of(at);
        return if id.is_empty() { Is::Unknown } else { shell::steam().map_or(Is::Unknown, |r| steam(&r, &id)) };
    }
    let t = shell::link_target(at);
    match file(Path::new(&t)) { Is::Here => place::there(s, a, Path::new(&t), games), x => x }
}
/// Looks on a thread, never twice at a time. Gone = missing for a while, so an update that swaps files is no reason
pub fn look(s: &Store, wait: Duration) {
    { let mut x = STATE.lock().unwrap(); if x.busy { return; } x.busy = true }
    let s = s.clone();
    std::thread::spawn(move || unsafe {
        let com = gfx::co_start();
        let games = game::catalog(&s);
        let (mut off, mut miss) = (vec![], vec![]);
        for a in VIEWS.iter().flat_map(|v| s.apps(v)) { if state(&s, &a, &s.path(&a), &games) == Is::Gone { miss.push(a) } }
        let mut back = vec![];
        for (a, n) in list(&s) {
            let at = s.dir.join("Removed").join(&n);
            let mut g = game::known(&a);
            g.key = format!("{}/{}", a.view, a.file);
            if at.exists() && !s.path(&a).exists() && state(&s, &a, &at, &[g]) == Is::Here { back.push((a, n)) }
        }
        if com { gfx::co_stop() }
        let mut x = STATE.lock().unwrap();
        let old = x.missing.take().unwrap_or_default();
        let mut new = HashMap::new();
        for a in miss {
            let k = format!("{}/{}", a.view, a.file);
            let t = old.get(&k).copied().unwrap_or_else(Instant::now);
            if old.contains_key(&k) && t.elapsed() >= wait { off.push(a) }
            new.insert(k, t);
        }
        let tell = !off.is_empty() || !back.is_empty();
        (x.missing, x.off, x.back, x.busy) = (Some(new), off, back, false);
        drop(x);
        if tell { updates::tell(NEWS) }
    });
}
/// BRING MY APPS BACK: what you took off the panel, or what left it, and what lies on the desktop and is not on the panel.
/// Never one twice, and nothing that is no longer on this PC. Says what came
pub unsafe fn regain(s: &Store) -> Vec<String> {
    let low = |f: &str| f.to_lowercase();
    let have: Vec<App> = VIEWS.iter().flat_map(|v| s.apps(v)).collect();
    let mut names: Vec<String> = have.iter().map(|a| low(&a.file)).collect();
    let mut same: Vec<Vec<u8>> = have.iter().filter_map(|a| fs::read(s.path(a)).ok()).collect(); // renamed ones
    let vault = have.iter().any(|a| a.view == "Vault");
    let tab = |p: &Path, f: &str| if vault && extra::vault(&App::of("Vault", f)) { "Vault" } else { kind(p) };
    let mut out = vec![];
    let d = s.dir.join("Removed");
    let mut l: Vec<String> = fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into()).filter(|f: &String| link(f)).collect();
    l.sort();
    let was = [parsed(&s.read("off.txt")), list(s)].concat();
    for n in l {
        let at = d.join(&n);
        let a = match was.iter().rev().find(|x| x.1 == n) {
            Some(x) => x.0.clone(),
            None => { // taken off before 3.26: "2 Game.lnk" is the second "Game.lnk"
                let f = n.split_once(' ').filter(|x| x.0.parse::<u8>().is_ok() && d.join(x.1).exists()).map_or(n.as_str(), |x| x.1);
                App::of(tab(&at, f), f)
            }
        };
        let Ok(b) = fs::read(&at) else { continue };
        if names.contains(&low(&a.file)) || same.contains(&b) { continue; }
        let mut g = game::known(&a);
        g.key = format!("{}/{}", a.view, a.file);
        if state(s, &a, &at, &[g]) == Is::Gone { continue; }
        let _ = fs::create_dir_all(s.dir.join("Shortcuts").join(a.view));
        if fs::rename(&at, s.path(&a)).is_err() { continue; }
        if !s.icon(&a).exists() { shell::save_icon(&s.path(&a), &s.icon(&a)); }
        names.push(low(&a.file));
        same.push(b);
        out.push(a.name);
    }
    for p in s.on_desktop() {
        let f = p.file_name().unwrap_or_default().to_string_lossy().replace(" - Shortcut.", ".");
        let Ok(b) = fs::read(&p) else { continue };
        if names.contains(&low(&f)) || same.contains(&b) { continue; }
        let v = tab(&p, &f);
        for x in ["Shortcuts", "Icons"] { let _ = fs::create_dir_all(s.dir.join(x).join(v)); }
        if s.add(v, &p) { names.push(low(&f)); same.push(b); out.push(App::of(v, &f).name) }
    }
    out
}
const HAD: &str = "desk-had.txt"; // |view/file, one a line: what came from the desktop
/// What came from the desktop. Until 3.26 nobody wrote it down: the setup copied all of it in one go, so those are the first ones, as old as each other
pub fn had(s: &Store) -> Vec<String> {
    let t = s.read(HAD);
    if s.dir.join(HAD).exists() { return t.lines().filter_map(|l| l.strip_prefix('|')).map(Into::into).collect(); }
    let born = |a: &App| fs::metadata(s.path(a)).and_then(|m| m.created()).ok();
    let l: Vec<(App, std::time::SystemTime)> = VIEWS.iter().flat_map(|v| s.apps(v)).filter_map(|a| born(&a).map(|t| (a, t))).collect();
    let first = l.iter().map(|x| x.1).min();
    let mut out: Vec<String> = l.iter().filter(|x| first.is_some_and(|f| x.1.duration_since(f).is_ok_and(|d| d.as_secs() < 120))).map(|x| format!("{}/{}", x.0.view, x.0.file)).collect();
    // his own way here: what came over from the Rainmeter version
    let moves = s.read("desk-moves.txt");
    if !moves.is_empty() {
        let was: Vec<&str> = moves.lines().filter_map(|l| l.strip_prefix("C|")?.rsplit('|').next()).collect();
        out = l.iter().filter(|x| was.contains(&x.0.file.as_str())).map(|x| format!("{}/{}", x.0.view, x.0.file)).collect();
    }
    s.write(HAD, &out.iter().map(|x| format!("|{x}")).collect::<Vec<_>>().join("\n"));
    out
}
/// One more that came from there
pub fn came(s: &Store, a: &App) {
    let mut l = had(s);
    let k = format!("{}/{}", a.view, a.file);
    if !l.contains(&k) { l.push(k); s.write(HAD, &l.iter().map(|x| format!("|{x}")).collect::<Vec<_>>().join("\n")) }
}
/// The other way: what was on the desktop once and is not there now. The panel keeps its own
pub unsafe fn off_desktop(s: &Store) -> Vec<App> {
    let on = s.on_desktop();
    let mut names: Vec<String> = on.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().replace(" - Shortcut.", ".").to_lowercase()).collect();
    let mut same: Vec<Vec<u8>> = on.iter().filter_map(|p| fs::read(p).ok()).collect();
    let mut out = vec![];
    let had = had(s);
    for a in VIEWS.iter().flat_map(|v| s.apps(v)).filter(|a| had.contains(&format!("{}/{}", a.view, a.file))) {
        let n = a.file.to_lowercase();
        let Ok(b) = fs::read(s.path(&a)) else { continue };
        if names.contains(&n) || same.contains(&b) || ["duskayde", old_low!()].iter().any(|x| n.contains(x)) || s.desktop().join(&a.file).exists() { continue; }
        names.push(n);
        same.push(b);
        out.push(a);
    }
    out
}
/// Copies them there, never over a file that is there. Says which
pub fn to_desktop(s: &Store, l: &[App]) -> Vec<String> {
    let d = s.desktop();
    l.iter().filter(|a| !d.join(&a.file).exists() && fs::copy(s.path(a), d.join(&a.file)).is_ok()).map(|a| a.name.clone()).collect()
}
fn list(s: &Store) -> Vec<(App, String)> { parsed(&s.read(LIST)) }
fn parsed(t: &str) -> Vec<(App, String)> {
    t.lines().filter_map(|l| { let mut p = l.split('|'); let v = p.next()?; Some((App::of(VIEWS.iter().find(|x| **x == v)?, p.next()?), p.next()?.to_string())) }).collect()
}
/// Moves the shortcuts, on the thread of the window. Says what left and what came back
pub fn apply(s: &Store) -> (Vec<String>, Vec<String>) {
    let (off, back) = { let mut x = STATE.lock().unwrap(); (std::mem::take(&mut x.off), std::mem::take(&mut x.back)) };
    let mut l = list(s);
    let (mut a, mut b) = (vec![], vec![]);
    for x in off { if let Some(n) = s.remove(&x) { a.push(x.name.clone()); l.retain(|y| (y.0.view, &y.0.file) != (x.view, &x.file)); l.push((x, n)) } }
    for (x, n) in back { if !s.path(&x).exists() && fs::rename(s.dir.join("Removed").join(&n), s.path(&x)).is_ok() { b.push(x.name.clone()) } }
    l.retain(|x| s.dir.join("Removed").join(&x.1).exists() && !s.path(&x.0).exists());
    s.write(LIST, &l.iter().map(|x| format!("{}|{}|{}", x.0.view, x.0.file, x.1)).collect::<Vec<_>>().join("\n"));
    (a, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Taken off comes back to its tab, the desktop fills the rest, nothing twice
    #[test]
    fn they_come_back() {
        let t = std::env::temp_dir().join("nd-regain");
        let _ = fs::remove_dir_all(&t);
        let desk = t.join("desk");
        for d in ["desk", r"d\Shortcuts\Games", r"d\Shortcuts\Apps", r"d\Shortcuts\Mods", r"d\Shortcuts\Vault", r"d\Removed"] { fs::create_dir_all(t.join(d)).unwrap() }
        fs::write(t.join(r"d\settings.txt"), "more=1").unwrap();
        let s = Store::open(t.join("d"), Path::new(r"C:\no-documents"));
        let url = |p: std::path::PathBuf, x: &str| fs::write(p, format!("[InternetShortcut]\nURL={x}")).unwrap();
        url(t.join(r"d\Shortcuts\Mods\Tool.url"), "https://a.example/1");
        url(t.join(r"d\Shortcuts\Apps\Renamed.url"), "https://a.example/2");
        url(t.join(r"d\Removed\Old.url"), "https://a.example/3");
        s.write(HAD, "");
        url(desk.join("First.url"), "https://a.example/2"); // on the panel under another name
        url(desk.join("New.url"), "https://a.example/4");
        url(desk.join("Tool.url"), "https://a.example/1");
        url(desk.join("Epic.url"), "com.epicgames.launcher://apps/x");
        assert!(s.remove(&App::of("Mods", "Tool.url")).is_some());
        std::env::set_var("DUSKAYDE_DESKTOP", &desk);
        let (a, b) = unsafe { (regain(&s), regain(&s)) };
        // and the other way: only what the desktop does not have
        assert!(unsafe { off_desktop(&s) }.is_empty(), "all of the desktop is still there");
        fs::remove_file(desk.join("New.url")).unwrap(); // came from the desktop; Old and Tool never did
        s.rename(&App::of("Apps", "New.url"), "Newer");
        let l = unsafe { off_desktop(&s) };
        assert_eq!(l.iter().map(|a| a.file.as_str()).collect::<Vec<_>>(), ["Newer.url"]);
        assert_eq!((to_desktop(&s, &l).len(), to_desktop(&s, &l).len(), unsafe { off_desktop(&s) }.len()), (1, 0, 0));
        assert!(desk.join("Newer.url").exists() && t.join(r"d\Shortcuts\Apps\Newer.url").exists());
        // nothing written down: the first ones are those of the setup, what came later is not
        let late = std::time::SystemTime::now() + Duration::from_secs(9000);
        fs::remove_file(s.dir.join(HAD)).unwrap();
        let f = fs::File::options().write(true).open(s.path(&App::of("Mods", "Tool.url"))).unwrap();
        f.set_times(std::os::windows::fs::FileTimesExt::set_created(fs::FileTimes::new(), late)).unwrap();
        let l = had(&s);
        assert!(l.contains(&"Apps/Old.url".into()) && !l.contains(&"Mods/Tool.url".into()), "{l:?}");
        std::env::remove_var("DUSKAYDE_DESKTOP");
        assert_eq!((a.len(), b.len()), (4, 0), "{a:?} {b:?}");
        for f in [r"Mods\Tool.url", r"Apps\Old.url", r"Apps\Newer.url", r"Games\Epic.url", r"Apps\Renamed.url"] { assert!(t.join(r"d\Shortcuts").join(f).exists(), "{f}") }
        assert!(!t.join(r"d\Shortcuts\Apps\First.url").exists());
        fs::remove_dir_all(&t).unwrap();
    }
    #[test]
    fn only_what_is_surely_gone() {
        let t = std::env::temp_dir().join("nd-gone");
        let _ = fs::remove_dir_all(&t);
        fs::create_dir_all(t.join(r"steamapps")).unwrap();
        fs::create_dir_all(t.join(r"lib\steamapps")).unwrap();
        let lib = |p: &str| fs::write(t.join(r"steamapps\libraryfolders.vdf"), format!("\"path\"\t\t\"{}\"", p.replace('\\', r"\\"))).unwrap();
        lib(&t.join("lib").to_string_lossy());
        assert_eq!(steam(&t, "10"), Is::Gone);
        fs::write(t.join(r"lib\steamapps\appmanifest_10.acf"), "x").unwrap();
        assert_eq!(steam(&t, "10"), Is::Here);
        assert_eq!(steam(&t, "12345678901234567890"), Is::Unknown);
        lib(&t.join("not plugged in").to_string_lossy());
        assert_eq!(steam(&t, "10"), Is::Unknown);
        assert_eq!(file(&t.join("a.exe")), Is::Gone);
        let free = ('D'..='Z').map(|c| format!(r"{c}:\")).find(|d| !Path::new(d).exists()).unwrap();
        assert_eq!(file(Path::new(&format!("{free}a.exe"))), Is::Unknown);
        assert_eq!(file(Path::new("")), Is::Unknown);
        fs::remove_dir_all(&t).unwrap();
    }
}
