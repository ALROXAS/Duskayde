//! Where a game with a launcher of its own really is, and how much room it takes. Its shortcut opens the launcher, often on another drive.
use crate::{extra, game, shell, store::{App, Store}, tune};
use std::{fs, path::{Path, PathBuf}, sync::Mutex};

/// The folders right inside this one
fn dirs(p: &Path) -> Vec<PathBuf> { fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect() }
/// Is one of these programs in here? Not deep, and never for long
fn holds(p: &Path, procs: &[String]) -> bool {
    let (mut l, mut n) = (vec![(p.to_path_buf(), 0)], 0);
    while let Some((d, deep)) = l.pop() {
        n += 1;
        if n > 3000 { return false; }
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() { if deep < 5 { l.push((e.path(), deep + 1)) } continue; }
            let f = e.file_name().to_string_lossy().to_lowercase();
            if f.strip_suffix(".exe").is_some_and(|f| procs.iter().any(|x| x == f)) { return true; }
        }
    }
    false
}
/// Out of the folders of the program itself: D:\Game\Client\Binaries\Win64 -> D:\Game
fn climb(p: &Path) -> &Path {
    let mut p = p;
    while let (Some(n), Some(up)) = (p.file_name(), p.parent()) {
        if up.parent().is_none() || !["win64", "win32", "x64", "bin", "bin64", "binaries", "client"].iter().any(|x| n.eq_ignore_ascii_case(x)) { break; }
        p = up;
    }
    p
}
fn search(name: &str, launcher: &Path, drives: &[PathBuf], procs: &[String]) -> Option<PathBuf> {
    let near = launcher.parent()?;
    let mut l = vec![near.to_path_buf(), near.join("games")]; // first beside its launcher
    for d in drives { l.extend([d.clone(), d.join("Games"), d.join("Program Files")]) }
    l.iter().flat_map(|p| dirs(p)).filter(|p| p.file_name().is_some_and(|n| game::compact(&n.to_string_lossy()).contains(name))).find(|p| holds(p, procs))
}
/// The folder of the game itself. Reads folders: on a thread
unsafe fn home(a: &App, to: &Path, g: &game::Game) -> Option<PathBuf> {
    let name = game::compact(crate::store::stem(&a.file));
    if let Some(d) = extra::folder(&name) { return Some(d); } // its launcher wrote it down
    if let Some(d) = g.dirs.first() { // the shortcut opens the game itself: its folder, written as it is on the disk
        let own = to.parent().filter(|p| p.to_string_lossy().eq_ignore_ascii_case(d)).map_or(PathBuf::from(d), Path::to_path_buf);
        let c = climb(&own);
        return (c.parent().is_some() && c.is_dir()).then(|| c.to_path_buf());
    }
    if to.extension().is_some_and(|e| ["bat", "cmd"].iter().any(|x| e.eq_ignore_ascii_case(x))) { // a mod's own start file, deep in the game's folder
        let near = to.parent()?;
        return Some(climb(near)).filter(|c| *c != near && c.is_dir()).map(Path::to_path_buf);
    }
    if g.procs.is_empty() || name.len() < 4 { return None; }
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    let on = GetLogicalDrives();
    let drives: Vec<PathBuf> = (0..26u8).filter(|i| on >> i & 1 == 1).map(|i| format!("{}:\\", (b'A' + i) as char)).filter(|d| GetDriveTypeW(crate::gfx::wide(d).as_ptr()) == 3).map(PathBuf::from).collect();
    search(&name, to, &drives, &g.procs)
}

/// A game with a launcher of its own, whose launcher is there: is the game? Only one that was seen before can be gone
pub unsafe fn there(s: &Store, a: &App, launcher: &Path, games: &[game::Game]) -> crate::gone::Is {
    use crate::gone::Is::*;
    let key = format!("{}/{}", a.view, a.file);
    let Some(g) = games.iter().find(|g| g.key == key && g.dirs.is_empty() && !g.procs.is_empty()) else { return Here };
    let old = line(s, &key).map(|x| x.0);
    if old.as_ref().is_some_and(|p| holds(p, &g.procs)) { return Here; }
    match home(a, launcher, g).filter(|p| holds(p, &g.procs)) {
        Some(p) => { note(s, &key, &p, 0, 0); Here } // new, or it moved. Its size comes with its card
        None => match old { None => Unknown, Some(p) => if p.ancestors().last().is_some_and(|r| fs::read_dir(r).is_ok()) { Gone } else { Unknown } },
    }
}

const LIST: &str = "sizes.txt"; // key|folder|bytes|when
static BUSY: Mutex<Vec<String>> = Mutex::new(vec![]);
fn line(s: &Store, key: &str) -> Option<(PathBuf, u64, i64)> {
    s.read(LIST).lines().find_map(|l| { let mut p = l.split('|'); (p.next()? == key).then_some(())?; Some((p.next()?.into(), p.next()?.parse().ok()?, p.next()?.parse().ok()?)) })
}
/// What was measured last time: folder and bytes, if it is still there
pub fn known(s: &Store, key: &str) -> Option<(PathBuf, u64)> { line(s, key).map(|x| (x.0, x.1)).filter(|x| x.1 > 0 && x.0.is_dir()) }
/// Measures it again when that is a day ago. True: there is something new to show. Takes seconds
pub unsafe fn measure(s: &Store, a: &App) -> bool {
    let key = format!("{}/{}", a.view, a.file);
    let old = line(s, &key).filter(|x| x.0.is_dir());
    if old.as_ref().is_some_and(|x| (0..86400).contains(&(shell::utc() - x.2))) { return false; }
    { let mut b = BUSY.lock().unwrap(); if b.contains(&key) { return false; } b.push(key.clone()) }
    let new = game::catalog(s).iter().find(|g| g.key == key).and_then(|g| home(a, &PathBuf::from(shell::link_target(&s.path(a))), g)).map(|p| { let n = tune::weigh(&p).0; (p, n) }).filter(|x| x.1 > 0);
    if let Some((p, n)) = &new {
        note(s, &key, p, *n, shell::utc());
    }
    BUSY.lock().unwrap().retain(|x| *x != key);
    new.is_some_and(|n| old.is_none_or(|o| (o.0, o.1) != n))
}
fn note(s: &Store, key: &str, p: &Path, bytes: u64, when: i64) {
    let _one = SAVE.lock().unwrap();
    let mut l: Vec<String> = s.read(LIST).lines().filter(|l| l.split('|').next() != Some(key)).map(Into::into).collect();
    l.push(format!("{key}|{}|{bytes}|{when}", p.display()));
    s.write(LIST, &l.join("\n"));
}
static SAVE: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_game_away_from_its_launcher() {
        assert_eq!(climb(Path::new(r"D:\Some Game\Client\Binaries\Win64")), Path::new(r"D:\Some Game"));
        assert_eq!(climb(Path::new(r"D:\bin")), Path::new(r"D:\bin"));
        let t = std::env::temp_dir().join("nd-place");
        let _ = fs::remove_dir_all(&t);
        let far = t.join(r"disk\My Game Files\Client\Win64");
        fs::create_dir_all(&far).unwrap();
        fs::create_dir_all(t.join(r"pc\My Game\My Game")).unwrap(); // the launcher's own empty folder of that name
        fs::write(far.join("MyGame-Shipping.exe"), [0u8; 700]).unwrap();
        let go = || search("mygame", &t.join(r"pc\My Game\launcher.exe"), &[t.join("disk")], &["mygame-shipping".into()]);
        assert_eq!(go(), Some(t.join(r"disk\My Game Files")));
        assert_eq!(tune::weigh(&go().unwrap()).0, 700);
        fs::remove_dir_all(&t).unwrap();
    }
    /// Only when asked: the games of a real folder, where they are and how long measuring takes
    #[test]
    fn real_games() {
        let Ok(d) = std::env::var("DUSKAYDE_REAL") else { return };
        unsafe {
            windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 2);
            let s = Store::open(d.into(), Path::new(r"C:\no such"));
            for a in s.apps("Vault") {
                let t = std::time::Instant::now();
                let to = PathBuf::from(shell::link_target(&s.path(&a)));
                let h = game::catalog(&s).iter().find(|g| g.key == format!("Vault/{}", a.file)).and_then(|g| home(&a, &to, g));
                let found = t.elapsed();
                println!("REAL {} | {:?} in {found:?} | {} in {:?}", a.name, h, h.as_ref().map_or(String::new(), |h| crate::updates::big(tune::weigh(h).0)), t.elapsed());
            }
        }
    }
}
