//! How long you played each game, as true as this PC can tell: Steam's own count for every game you ever had there, also those you deleted, and what Duskayde counted itself
//! where Steam did not look (a game started by a mod loader, one from another shop). Everything is read from files on this PC, nothing is asked on the internet.
use crate::{card, extra, game::{self, compact}, shell, store::{stem, App, Store}};
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};

/// Steam's test program: mods for playing together run under its number
const NO_GAME: [&str; 1] = ["480"];

// ---------------------------------------------------------------- names, from Steam's own list
static NAMES: Mutex<(Option<Instant>, Option<HashMap<u32, (String, String)>>)> = Mutex::new((None, None));
fn u32_at(b: &[u8], p: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(p..p + 4)?.try_into().ok()?)) }
fn text(b: &[u8], p: usize) -> Option<(&[u8], usize)> { let r = b.get(p..)?; let n = r.iter().position(|c| *c == 0)?; Some((&r[..n], p + n + 1)) }
/// "name" and "type" under "common" in one entry of Steam's binary lists. words = the list its keys are numbers in; without one they stand there as text
fn name_type(b: &[u8], words: Option<&[&[u8]]>) -> Option<(String, String)> {
    let (mut p, mut path, mut name, mut kind) = (0, Vec::<&[u8]>::new(), None, None);
    loop {
        let t = *b.get(p)?;
        p += 1;
        if t == 8 { if path.pop().is_none() || path.is_empty() { break } else { continue } }
        let key = match words { Some(w) => { let k = *w.get(u32_at(b, p)? as usize)?; p += 4; k } None => { let (k, n) = text(b, p)?; p = n; k } };
        match t {
            0 => path.push(key),
            1 => {
                let (v, n) = text(b, p)?;
                p = n;
                if path.last().is_some_and(|x| *x == b"common") && path.len() <= 2 {
                    let v = String::from_utf8_lossy(v).into_owned();
                    if key == b"name" { name = Some(v) } else if key == b"type" { kind = Some(v) }
                    if name.is_some() && kind.is_some() { break }
                }
            }
            2 | 3 | 4 | 6 => p += 4,
            7 | 10 => p += 8,
            _ => return None,
        }
    }
    Some((name?, kind.unwrap_or_default().to_lowercase()))
}
/// One file of Steam's list of programs. Three makes of it are known; another one tells nothing
fn listed(b: &[u8], out: &mut HashMap<u32, (String, String)>) -> Option<()> {
    match u32_at(b, 0)? {
        0x0756_442A => { // many small files
            let (n, eb, sb, db) = (u32_at(b, 16)?, u32_at(b, 20)? as usize, u32_at(b, 28)? as usize, u32_at(b, 32)? as usize);
            let (end, data) = (44 + eb, 44 + eb + sb);
            let words: Vec<&[u8]> = b.get(end..data)?.split(|c| *c == 0).collect();
            let (mut p, mut at) = (44, 0);
            for _ in 0..n {
                let (id, from, size) = (u32_at(b, p)?, u32_at(b, p + 4)? as usize, u32_at(b, p + 8)? as usize);
                if from != at || from + size > db { return None; }
                if let Some(x) = b.get(data + from + 20..data + from + size).and_then(|x| name_type(x, Some(&words))) { out.insert(id, x); }
                at += size;
                // an entry has no fixed length: the next one says that it goes on where this one ends
                match (p + 76..end.saturating_sub(11)).find(|q| u32_at(b, q + 4) == Some(at as u32)) { Some(q) => p = q, None => break }
            }
        }
        m @ (0x0756_4428 | 0x0756_4429) => { // one big file, until 2026
            let new = m == 0x0756_4429;
            let mut words: Vec<&[u8]> = vec![];
            if new { let t = u64::from_le_bytes(b.get(8..16)?.try_into().ok()?) as usize; words = b.get(t.checked_add(4)?..)?.split(|c| *c == 0).collect() }
            let mut p = if new { 16 } else { 8 };
            loop {
                let id = u32_at(b, p)?;
                if id == 0 { break; }
                let size = u32_at(b, p + 4)? as usize;
                if let Some(x) = b.get(p + 68..p + 8 + size).and_then(|x| name_type(x, new.then_some(&words[..]))) { out.insert(id, x); }
                p += 8 + size;
            }
        }
        _ => return None,
    }
    Some(())
}
/// Name and kind ("game", "application", ...) of these; Steam's list is read again at most once an hour
fn names(steam: &Path, want: &[u32]) -> HashMap<u32, (String, String)> {
    let mut l = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let known = l.1.as_ref().is_some_and(|m| want.iter().all(|i| m.contains_key(i)));
    if !known && l.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) {
        let (c, mut m) = (steam.join("appcache"), HashMap::new());
        let mut f: Vec<PathBuf> = vec![c.join("appinfo.vdf")];
        f.extend(fs::read_dir(c.join("appinfo")).into_iter().flatten().flatten().map(|e| e.path())); // these are newer
        for p in f { if let Ok(b) = fs::read(p) { listed(&b, &mut m); } }
        // only yours are kept
        m.retain(|i, _| want.contains(i));
        *l = (Some(Instant::now()), Some(m));
    }
    l.1.clone().unwrap_or_default()
}

// ---------------------------------------------------------------- what Steam counted
/// Every game in its file: number, minutes, last played (seconds, UTC)
fn all_played(t: &str) -> Vec<(String, f64, i64)> {
    let (mut out, mut open): (Vec<(String, f64, i64)>, Vec<(String, f64, i64)>) = (vec![], vec![]);
    let mut last = "";
    for l in t.lines().map(str::trim) {
        if l == "{" { open.push((last.into(), 0.0, 0)); continue; }
        if l == "}" { if let Some(x) = open.pop() { if x.1 >= 1.0 && !x.0.is_empty() && x.0.bytes().all(|c| c.is_ascii_digit()) { out.push(x) } } continue; }
        let mut q = l.split('"');
        let (k, v) = (q.nth(1).unwrap_or(""), q.nth(1));
        match (k, v, open.last_mut()) {
            ("Playtime", Some(v), Some(x)) => x.1 = v.parse().unwrap_or(0.0),
            ("LastPlayed", Some(v), Some(x)) => x.2 = v.parse().unwrap_or(0),
            _ => {}
        }
        last = k;
    }
    out
}
/// Games you hid in Steam: they stay hidden here
fn hidden(user: &Path) -> HashSet<String> {
    let t = fs::read_to_string(user.join("cloudstorage").join("cloud-storage-namespace-1.json")).unwrap_or_default();
    let Some(p) = t.find("\"key\":\"user-collections.hidden\"") else { return HashSet::new() };
    let r = &t[p..];
    let r = &r[..r[1..].find("\"key\":\"").map_or(r.len(), |n| n + 1)];
    let Some(a) = r.find("\\\"added\\\":[") else { return HashSet::new() };
    r[a + 11..].split(']').next().unwrap_or("").split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

// ---------------------------------------------------------------- the two together
/// Where the two counts stood when they last agreed, and what only Duskayde saw before that
#[derive(Clone, Copy, PartialEq, Debug)]
struct Mark { steam: f64, own: f64, extra: f64 }
/// Steam's minutes, plus what it missed. Both count the same evenings, so they are never simply added: only what Duskayde has more since the last mark is.
/// days: yours, day by day. steam_day: the day of Steam's last evening
fn both(steam: f64, steam_day: i64, own: f64, days: &[(i64, f64)], mark: Option<Mark>, today: i64) -> (f64, Mark) {
    let mut m = mark.unwrap_or_else(|| {
        let later: f64 = days.iter().filter(|d| d.0 > steam_day).map(|d| d.1).sum(); // you played, and Steam knows nothing of it
        Mark { steam, own: (own - later).max(0.0), extra: 0.0 }
    });
    if steam < m.steam { m.steam = steam }
    if own < m.own { m.own = own }
    let more = ((own - m.own) - (steam - m.steam)).max(0.0);
    let all = steam + m.extra + more;
    // two days without that game: Steam had time to write down its own count, so this is settled
    if days.iter().all(|d| d.0 < today - 1) { m = Mark { steam, own, extra: m.extra + more } }
    (all, m)
}
fn marks(s: &Store) -> HashMap<String, Mark> {
    s.read("play-steam.txt").lines().filter_map(|l| {
        let mut p = l.splitn(4, '|');
        let mut n = || p.next()?.parse::<f64>().ok().filter(|x| x.is_finite());
        let m = Mark { steam: n()?, own: n()?, extra: n()? };
        Some((p.next()?.to_string(), m))
    }).collect()
}
/// Yours by game: minutes, and each day
type Own = HashMap<String, (f64, Vec<(i64, f64)>)>;
fn own(s: &Store) -> Own {
    let mut o: Own = HashMap::new();
    for l in s.read("play.txt").lines() { let mut p = l.splitn(3, '|'); if let (Some(Ok(m)), Some(k)) = (p.next().map(|x| x.parse::<f64>()), p.nth(1)) { o.entry(k.into()).or_default().0 += m } }
    for l in s.read("play-days.txt").lines() { let mut p = l.splitn(3, '|'); if let (Some(d), Some(Ok(m)), Some(k)) = (p.next().and_then(card::day), p.next().map(|x| x.parse::<f64>()), p.next()) { if let Some(x) = o.get_mut(k) { x.1.push((d, m)) } } }
    o
}
/// This day here, and how far this place is from UTC, in seconds
fn here() -> (i64, i64) { let n = shell::now(); let t = card::secs(&n).unwrap_or(0); (t.div_euclid(86400), ((t - shell::utc()) as f64 / 900.0).round() as i64 * 900) }
fn mark_key(user: &Path, id: &str) -> String { format!("{}/{id}", user.parent().and_then(|p| p.file_name()).map_or(String::new(), |n| n.to_string_lossy().into())) }
/// One game, for its card: minutes
pub fn of(s: &Store, key: &str, id: &str, user: &Path, steam: f64, last: i64) -> f64 {
    let ((today, off), o) = (here(), own(s));
    let (m, d) = o.get(key).cloned().unwrap_or_default();
    both(steam, (last + off).div_euclid(86400), m, &d, marks(s).get(&mark_key(user, id)).copied(), today).0
}
/// Never among the others: those on your VAULT page, whatever they are called
fn secret(s: &Store, a: &App, vault: &HashSet<String>) -> bool { let c = compact(stem(&a.file)); let n = compact(&a.name); extra::apart(s, a) || [c, n].iter().any(|c| vault.contains(c)) }
/// Steam writes ™ and the like into its names
fn plain(n: &str) -> String { n.replace(['™', '®', '©'], "").split_whitespace().collect::<Vec<_>>().join(" ") }

/// The games you played longest: which, minutes, its picture. Never one of the VAULT, a program or one you hid in Steam. Not for the window's thread
/// all = also those you deleted; without it only what is on this PC now
pub fn most(s: &Store, n: usize, all: bool) -> Vec<(App, f64, PathBuf)> {
    let com = unsafe { crate::gfx::co_start() };
    let ((today, off), mut o, old) = (here(), own(s), marks(s));
    let mut new = old.clone();
    let user = if s.on("card_steam") { card::steam_user() } else { None };
    let mut played = user.as_ref().and_then(|u| fs::read(u.join("localconfig.vdf")).ok()).map(|b| all_played(&String::from_utf8_lossy(&b))).unwrap_or_default();
    let vault: HashSet<String> = s.apps("Vault").iter().map(|a| compact(stem(&a.file))).filter(|c| !c.is_empty()).collect();
    let mut add = |steam: &(String, f64, i64), own: &(f64, Vec<(i64, f64)>)| {
        let Some(u) = &user else { return own.0 };
        let k = mark_key(u, &steam.0);
        let (m, x) = both(steam.1, (steam.2 + off).div_euclid(86400), own.0, &own.1, old.get(&k).copied(), today);
        new.insert(k, x);
        m
    };
    let mut l: Vec<(App, f64, PathBuf)> = vec![];
    // ---- those on your page
    for a in s.apps("Games") {
        let (id, mine) = (s.steam_id(&a), o.remove(&format!("Games/{}", a.file)).unwrap_or_default());
        let m = match played.iter().position(|p| !id.is_empty() && p.0 == id) { Some(i) => add(&played.remove(i), &mine), None => mine.0 };
        let i = s.icon(&a);
        l.push((a, m, i));
    }
    // ---- those you deleted, and installed ones that are not on your page
    {
        let hid = user.as_ref().map(|u| hidden(u)).unwrap_or_default();
        played.retain(|p| !NO_GAME.contains(&p.0.as_str()) && !hid.contains(&p.0) && (all || game::manifest(&p.0).is_some()));
        if let Some(root) = shell::steam().filter(|_| !played.is_empty()) {
            let ids: Vec<u32> = played.iter().filter_map(|p| p.0.parse().ok()).collect();
            let names = names(&root, &ids);
            for p in &played {
                let Some((name, _)) = p.0.parse().ok().and_then(|i: u32| names.get(&i)).filter(|x| x.1 == "game") else { continue };
                let name = plain(name);
                let c = compact(&name);
                let key = o.keys().find(|k| k.strip_prefix("Games/").is_some_and(|f| !c.is_empty() && compact(stem(f)) == c)).cloned();
                let mine = key.and_then(|k| o.remove(&k)).unwrap_or_default();
                let m = add(p, &mine);
                l.push((App { view: "Games", file: format!("{name}.url"), name }, m, picture(&root, &p.0)));
            }
        }
        for (k, x) in o.into_iter().filter(|_| all) { // from another shop, and gone
            let Some(f) = k.strip_prefix("Games/") else { continue };
            let a = App { view: "Games", file: f.into(), name: stem(f).into() };
            let i = s.icon(&a);
            l.push((a, x.0, i));
        }
    }
    l.retain(|x| x.1 >= 1.0 && !secret(s, &x.0, &vault));
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    l.truncate(n);
    if new != old {
        let mut t: Vec<String> = new.iter().map(|(k, m)| format!("{:.2}|{:.2}|{:.2}|{k}", m.steam, m.own, m.extra)).collect();
        t.sort();
        s.write("play-steam.txt", &t.join("\n"));
    }
    if com { unsafe { crate::gfx::co_stop() } }
    l
}
/// Steam keeps the cover of a game you deleted
fn picture(root: &Path, id: &str) -> PathBuf {
    let d = root.join("appcache").join("librarycache").join(id);
    let mut l = vec![d.clone()];
    l.extend(fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    l.into_iter().flat_map(|d| ["library_capsule.jpg", "library_600x900.jpg"].map(|n| d.join(n))).find(|p| p.is_file()).unwrap_or_default()
}
/// The window is no game yet, or its launcher
pub fn helper(exe: &str) -> bool { let e = exe.to_lowercase(); ["launcher", "setup", "crash", "update", "install", "config", "settings"].iter().any(|x| e.contains(x)) || game::launcher(&compact(&e)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_twice_never_lost() {
        let m = |steam, own, extra| Some(Mark { steam, own, extra });
        // the first look: 60 min of ours came after Steam's last evening (day 10), 100 on the same evenings
        let (all, k) = both(5000.0, 10, 160.0, &[(9, 40.0), (10, 60.0), (12, 60.0)], None, 12);
        assert_eq!((all, k), (5060.0, Mark { steam: 5000.0, own: 100.0, extra: 0.0 }));
        // Steam writes the same evening down later: the same number, not twice
        assert_eq!(both(5060.0, 12, 160.0, &[(12, 60.0)], Some(k), 12).0, 5060.0);
        // it never does: after two quiet days it is kept for good, also when Steam goes on
        let (all, k) = both(5000.0, 10, 160.0, &[(12, 60.0)], Some(k), 14);
        assert_eq!((all, k), (5060.0, Mark { steam: 5000.0, own: 160.0, extra: 60.0 }));
        assert_eq!(both(5030.0, 15, 190.0, &[(15, 30.0)], Some(k), 15).0, 5090.0);
        // played on another PC, or before Duskayde came: Steam's count alone
        assert_eq!(both(9000.0, 15, 0.0, &[], m(5000.0, 0.0, 0.0), 15).0, 9000.0);
        assert_eq!(both(4000.0, 15, 0.0, &[], m(5000.0, 0.0, 0.0), 15).0, 4000.0);
    }
    #[test]
    fn reads_steams_minutes() {
        let t = "\"a\"\n{\n\t\"apps\"\n\t{\n\t\t\"7\"\n\t\t{\n\t\t\t\"LastPlayed\"\t\t\"5\"\n\t\t\t\"cloud\"\n\t\t\t{\n\t\t\t\t\"x\"\t\t\"1\"\n\t\t\t}\n\t\t\t\"Playtime\"\t\t\"12\"\n\t\t}\n\t\t\"8\"\n\t\t{\n\t\t\t\"LastPlayed\"\t\t\"5\"\n\t\t}\n\t}\n}";
        assert_eq!(all_played(t), vec![("7".to_string(), 12.0, 5)]);
    }
    fn entry(words: bool) -> Vec<u8> { // appinfo { appid 7, common { name, type } }
        let k = |i: u32, t: &str| if words { i.to_le_bytes().to_vec() } else { [t.as_bytes(), &[0]].concat() };
        [vec![0], k(0, "appinfo"), vec![2], k(1, "appid"), 7u32.to_le_bytes().to_vec(), vec![0], k(2, "common"), vec![1], k(3, "name"), b"A Game\0".to_vec(), vec![1], k(4, "type"), b"Game\0".to_vec(), vec![8, 8, 8]].concat()
    }
    #[test]
    fn reads_steams_names() {
        let words = b"appinfo\0appid\0common\0name\0type\0";
        let n = |x: u32| x.to_le_bytes();
        let want = HashMap::from([(7u32, ("A Game".to_string(), "game".to_string()))]);
        let see = |b: &[u8]| { let mut m = HashMap::new(); listed(b, &mut m); m };
        for new in [false, true] {
            let e = entry(new);
            let mut b = [&n(if new { 0x0756_4429 } else { 0x0756_4428 })[..], &n(1)].concat();
            if new { b.extend((16 + 8 + 60 + e.len() as u64 + 4).to_le_bytes()) }
            b.extend([&n(7)[..], &n(60 + e.len() as u32), &[9; 60], &e, &n(0)].concat());
            if new { b.extend([&n(5)[..], words].concat()) }
            assert_eq!(see(&b), want, "{new}");
        }
        let e = entry(true);
        let size = 20 + e.len() as u32;
        let head = |id: u32, at: u32| [&n(id)[..], &n(at), &n(size), &[0xEE; 68]].concat();
        let b = [&n(0x0756_442A)[..], &n(1), &n(0), &n(256), &n(2), &n(160), &n(5), &n(words.len() as u32), &n(size * 2), &[0; 8], &head(7, 0), &head(9, size), words, &[1; 20], &e, &[1; 20], &e].concat();
        let m = see(&b);
        assert!(m[&7] == want[&7] && m[&9] == want[&7]);
        for i in 0..b.len() { see(&b[..i]); } // cut off anywhere: no crash
    }
    /// Your real list; changes nothing
    #[test]
    #[ignore]
    fn show_real() {
        let d = std::env::temp_dir().join("duskayde-hours");
        let _ = fs::remove_dir_all(&d);
        let from = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join(r"Documents\Duskayde\data");
        let docs = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Documents");
        fs::create_dir_all(&d).unwrap();
        for f in ["play.txt", "play-days.txt", "settings.txt"] { let _ = fs::copy(from.join(f), d.join(f)); }
        for v in ["Games", "Vault"] { fs::create_dir_all(d.join("Shortcuts").join(v)).unwrap(); for e in fs::read_dir(from.join("Shortcuts").join(v)).unwrap().flatten() { fs::copy(e.path(), d.join("Shortcuts").join(v).join(e.file_name())).unwrap(); } }
        let s = Store::open(d.clone(), &docs);
        for all in [true, false] { let t = Instant::now(); for (a, m, i) in most(&s, 14, all) { println!("{:7.1} h  {}  {}", m / 60.0, a.name, i.is_file()) } println!("{:?}", t.elapsed()) }
    }
}
