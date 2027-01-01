//! Every mod on the PC with the program it belongs to. Each program keeps its mods its own way, so each is read, and
//! switched, the way that program does it itself. Nothing is ever deleted.
use crate::{json::json, store::stem};
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}};

/// How a mod goes on and off
#[derive(Clone, Debug)]
pub enum How {
    /// Integrated Mod Manager: a link to the mod in the folder the game reads
    Link(PathBuf),
    /// XXMI / 3DMigoto: folders that begin with DISABLED are skipped
    Name,
    /// ME3: a line in the profile. Which block of the file.
    Me3(PathBuf, String),
    /// Thunderstore / r2modman: the profile, the name of the mod
    Thunder(PathBuf, String),
    /// A folder you picked: a mod that is off waits in a folder next to it
    Move(PathBuf),
    /// Only its own program can do it
    Ask,
}
#[derive(Clone, Debug)]
pub struct Mod { pub name: String, pub sub: String, pub dir: PathBuf, pub on: bool, pub how: How, pub pic: Option<PathBuf>, pub web: String }
#[derive(Clone, Debug)]
pub struct Group { pub name: String, pub mods: Vec<Mod> }
/// A program with its mods, by game. file = its shortcut on the MODS page.
#[derive(Clone, Debug, Default)]
pub struct Prog { pub id: String, pub name: String, pub exe: PathBuf, pub file: Option<String>, pub groups: Vec<Group> }
impl Prog { pub fn count(&self) -> (usize, usize) { let l = || self.groups.iter().flat_map(|g| &g.mods); (l().filter(|m| m.on).count(), l().count()) } }

const STORE: &str = "DISABLED - ALL MODS ARE STORED HERE (Managed by IMM)";
const LIVE: &str = "DO NOT MODIFY (Managed by IMM)";

fn env(k: &str) -> PathBuf { std::env::var(k).map(PathBuf::from).unwrap_or_default() }
fn dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort_by_key(|p| name(p).to_lowercase());
    v
}
fn name(p: &Path) -> String { p.file_name().map_or(String::new(), |n| n.to_string_lossy().into()) }
/// "preview.jpg" of a mod, if it brings one
fn picture(d: &Path) -> Option<PathBuf> { ["preview.jpg", "preview.png", "preview.jpeg", "icon.png"].iter().map(|f| d.join(f)).find(|p| p.is_file()) }

/// "AB_Long_hair_1_CCXL-20388-1-0-1742322606" -> "AB Long hair 1 CCXL": without the numbers a web site adds
pub fn clean(n: &str) -> String {
    let words: Vec<&str> = n.split(' ').collect();
    // "ArchiveXL 4198 1.28.13 2026-11-26T20-15Z G5yE5Cmw7": the time tells where the tail is
    if let Some(i) = words.iter().position(|w| w.len() == 17 && w.ends_with('Z') && w.as_bytes()[10] == b'T') {
        let mut end = i.saturating_sub(1);
        if end > 1 && words[end - 1].chars().all(|c| c.is_ascii_digit()) { end -= 1 }
        if end > 0 { return words[..end].join(" ").replace('_', " "); }
    }
    let parts: Vec<&str> = n.split('-').collect();
    let mut end = parts.len();
    while end > 1 && !parts[end - 1].is_empty() && parts[end - 1].chars().all(|c| c.is_ascii_digit()) { end -= 1 }
    let s = if parts.len() - end >= 2 { parts[..end].join("-") } else { n.into() };
    s.replace('_', " ").trim().into()
}

fn game(k: &str) -> String {
    if let Some(x) = crate::extra::modded(k) { return x.0.into(); }
    match k {
        "eldenring" => "Elden Ring", "nightreign" => "Nightreign", "darksouls3" => "Dark Souls 3", "sekiro" => "Sekiro", "armoredcore6" => "Armored Core 6",
        "cyberpunk2077" => "Cyberpunk 2077", "baldursgate3" => "Baldur's Gate 3", "RiskOfRain2" => "Risk of Rain 2", "LethalCompany" => "Lethal Company", "skyrimse" => "Skyrim", "stardewvalley" => "Stardew Valley",
        x => return x.replace('_', " "),
    }.into()
}

// ---------------------------------------------------------------- reading
/// Folders of a 3DMigoto game. DISABLED at the front = off.
fn migoto(d: &Path) -> Vec<Mod> {
    dirs(d).into_iter().filter(|p| !matches!(name(p).as_str(), STORE | LIVE | "BufferValues" | "_MANAGED_") && !name(p).starts_with('.')).map(|p| {
        let n = name(&p);
        let off = n.to_uppercase().starts_with("DISABLED");
        let show = if off { n[8..].trim_start_matches(['_', ' ', '-']) } else { &n };
        Mod { name: if show.is_empty() { n.clone() } else { show.replace('_', " ").trim().into() }, sub: String::new(), pic: picture(&p), dir: p, on: !off, how: How::Name, web: String::new() }
    }).collect()
}

/// XXMI games: what IMM manages, and the rest
fn xxmi() -> (Vec<Group>, Vec<Group>) {
    let (mut imm, mut own) = (vec![], vec![]);
    let cfg = env("LOCALAPPDATA").join("Integrated Mod Manager (IMM)");
    for g in dirs(&env("APPDATA").join("XXMI Launcher")) {
        let m = g.join("Mods");
        let key = name(&g);
        if !m.is_dir() || !key.ends_with("MI") { continue; }
        let mut l = vec![];
        if m.join(STORE).is_dir() {
            let short = crate::extra::modded(&key).map_or("ZZ", |x| x.1);
            let j = json(&fs::read_to_string(cfg.join(format!("config{short}.json"))).unwrap_or_default());
            let about = j.get("data");
            for c in dirs(&m.join(STORE)) { for d in dirs(&c) {
                let (c, n) = (name(&c), name(&d));
                let link = m.join(LIVE).join(&c).join(&n);
                l.push(Mod { on: fs::symlink_metadata(&link).is_ok(), web: about.get(&format!("{c}\\{n}")).get("source").str().into(), pic: picture(&d), name: n.replace('_', " ").trim().into(), sub: c, dir: d, how: How::Link(link) });
            } }
        }
        let rest = migoto(&m);
        if l.is_empty() { if !rest.is_empty() { own.push(Group { name: game(&key), mods: rest }) } }
        else { l.extend(rest); imm.push(Group { name: game(&key), mods: l }) }
    }
    (imm, own)
}

/// One [[packages]] / [[natives]] part of a profile: where it starts, where it ends, its path
fn blocks(t: &str) -> Vec<(usize, usize, String, String, bool)> {
    let l: Vec<&str> = t.lines().collect();
    let mut v = vec![];
    let mut i = 0;
    while i < l.len() {
        let h = l[i].trim();
        if h != "[[packages]]" && h != "[[natives]]" { i += 1; continue; }
        let end = (i + 1..l.len()).find(|j| l[*j].trim_start().starts_with('[')).unwrap_or(l.len());
        let get = |k: &str| l[i + 1..end].iter().find_map(|x| { let (a, b) = x.split_once('=')?; (a.trim() == k).then(|| b.split(" #").next().unwrap_or("").trim().trim_matches(['"', '\'']).to_string()) });
        let path = get("path").or_else(|| get("source")).unwrap_or_default();
        v.push((i, end, get("id").unwrap_or_else(|| name(Path::new(&path))), path, get("enabled").as_deref() != Some("false")));
        i = end;
    }
    v
}
fn me3() -> Vec<Group> {
    let dir = env("LOCALAPPDATA").join(r"garyttierney\me3\config\profiles");
    let mut v = vec![];
    for f in fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "me3")) {
        let t = fs::read_to_string(&f).unwrap_or_default();
        let mods: Vec<Mod> = blocks(&t).into_iter().map(|(_, _, id, path, on)| {
            let full = if Path::new(&path).is_absolute() { PathBuf::from(&path) } else { dir.join(&path) };
            let dll = path.to_lowercase().ends_with(".dll");
            let full = PathBuf::from(full.to_string_lossy().replace('/', "\\"));
            Mod { name: clean(&if dll { stem(&name(&full)).to_string() } else { id }), sub: if dll { format!("DLL in {}", full.parent().map_or(String::new(), name)) } else { "Mod folder".into() }, pic: picture(&full), dir: full, on, how: How::Me3(f.clone(), path), web: String::new() }
        }).collect();
        let n = name(&f);
        if !mods.is_empty() { v.push(Group { name: game(stem(&n).trim_end_matches("-default")), mods }) }
    }
    v
}

fn thunder() -> Vec<Group> {
    let mut v = vec![];
    for root in [r"Thunderstore Mod Manager\DataFolder", r"r2modmanPlus-local"] {
        for g in dirs(&env("APPDATA").join(root)) { for p in dirs(&g.join("profiles")) {
            let t = fs::read_to_string(p.join("mods.yml")).unwrap_or_default();
            let mods: Vec<Mod> = entries(&t).into_iter().map(|(_, n, show, on)| {
                let d = p.join(r"BepInEx\plugins").join(&n);
                Mod { name: show, sub: n.split('-').next().unwrap_or("").into(), pic: picture(&d).or_else(|| Some(d.join("icon.png.old")).filter(|p| p.is_file())), dir: if d.is_dir() { d } else { p.clone() }, on, how: How::Thunder(p.clone(), n), web: String::new() }
            }).collect();
            if !mods.is_empty() { v.push(Group { name: format!("{} \u{b7} {}", game(&name(&g)), name(&p)), mods }) }
        } }
    }
    v
}
/// The mods of a mods.yml: first line, name, shown name, on
fn entries(t: &str) -> Vec<(usize, String, String, bool)> {
    let mut v: Vec<(usize, String, String, bool)> = vec![];
    for (i, l) in t.lines().enumerate() {
        if l.starts_with("- ") { v.push((i, String::new(), String::new(), true)) }
        let Some(m) = v.last_mut() else { continue };
        let Some((k, x)) = l.get(2..).and_then(|l| l.split_once(':')) else { continue };
        let x = x.trim().trim_matches(['"', '\'']);
        match k { "name" => m.1 = x.into(), "displayName" => m.2 = x.into(), "enabled" => m.3 = x != "false", _ => {} }
    }
    v.retain(|m| !m.1.is_empty());
    for m in &mut v { if m.2.is_empty() { m.2.clone_from(&m.1) } }
    v
}

/// Folders of games: Steam's, on every drive
fn games() -> Vec<PathBuf> {
    let Some(s) = crate::shell::steam() else { return vec![] };
    let t = fs::read_to_string(s.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let mut l: Vec<PathBuf> = t.lines().filter_map(|l| { let mut p = l.trim().split('"').filter(|x| !x.trim().is_empty()); (p.next()? == "path").then(|| p.next().map(|p| PathBuf::from(p.replace("\\\\", "\\"))))? }).collect();
    if l.is_empty() { l.push(s) }
    l.iter().flat_map(|l| dirs(&l.join(r"steamapps\common"))).collect()
}
fn vortex() -> Vec<Group> {
    let root = env("APPDATA").join("Vortex");
    let mut v = vec![];
    for g in dirs(&root) {
        let l = dirs(&g.join("mods"));
        if l.is_empty() { continue; }
        // what it put into the game: the list it leaves there
        let mut live: HashSet<String> = HashSet::new();
        for d in games() {
            for f in fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| name(p).starts_with("vortex.deployment") && name(p).ends_with(".json")) {
                let j = json(&fs::read_to_string(&f).unwrap_or_default());
                if j.get("gameId").str() == name(&g) { live.extend(j.get("files").arr().iter().map(|x| x.get("source").str().to_string())) }
            }
        }
        let mods = l.into_iter().map(|d| { let n = name(&d); Mod { name: clean(&n), sub: String::new(), on: live.contains(&n), pic: picture(&d), dir: d, how: How::Ask, web: String::new() } }).collect();
        v.push(Group { name: game(&name(&g)), mods });
    }
    v
}
/// A folder you picked for a program: everything in it is a mod.
fn picked(d: &Path) -> Vec<Mod> {
    let off = d.with_file_name(format!("{} (off)", name(d)));
    let mut v: Vec<Mod> = [(d.to_path_buf(), true, off.clone()), (off, false, d.to_path_buf())].into_iter().flat_map(|(from, on, to)| {
        fs::read_dir(from).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !name(p).starts_with('.') && name(p) != "desktop.ini").map(|p| {
            let n = name(&p);
            Mod { name: clean(if p.is_dir() { &n } else { stem(&n) }), sub: if p.is_dir() { String::new() } else { n.rsplit('.').next().unwrap_or("").to_uppercase() }, pic: if p.is_dir() { picture(&p) } else { None }, on, how: How::Move(to.join(&n)), dir: p, web: String::new() }
        }).collect::<Vec<_>>()
    }).collect();
    v.sort_by_key(|m| m.name.to_lowercase());
    v
}

/// What you changed on the MODS page, kept in mods.txt: "hide=IMM/A Game/Name", "open=Vortex", "folder=Name.lnk|C:\..."
#[derive(Clone, Default)]
pub struct Mine { pub hide: HashSet<String>, pub open: HashSet<String>, pub folder: HashMap<String, PathBuf>, pub order: Vec<String> }
impl Mine {
    pub fn read(t: &str) -> Mine {
        let mut m = Mine::default();
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "hide" => { m.hide.insert(v.into()); }
                "open" => { m.open.insert(v.into()); }
                "order" => m.order.push(v.into()),
                "folder" => if let Some((a, b)) = v.split_once('|') { m.folder.insert(a.into(), b.into()); },
                _ => {}
            }
        }
        m
    }
    pub fn text(&self) -> String {
        let mut l: Vec<String> = self.hide.iter().map(|x| format!("hide={x}")).chain(self.open.iter().map(|x| format!("open={x}"))).chain(self.folder.iter().map(|(a, b)| format!("folder={a}|{}", b.display()))).collect();
        l.sort();
        l.extend(self.order.iter().map(|x| format!("order={x}")));
        l.join("\n")
    }
}

/// All programs with mods. cuts = the shortcuts of the page: file, name, what they open.
pub fn scan(cuts: &[(String, String, String)], mine: &Mine) -> Vec<Prog> {
    let cut = |has: &str| cuts.iter().find(|c| c.2.to_lowercase().contains(has) || c.1.to_lowercase().contains(has));
    let mut v = vec![];
    let mut add = |id: &str, n: &str, has: &str, exe: PathBuf, groups: Vec<Group>| {
        let c = cut(has);
        if groups.is_empty() || (c.is_none() && !exe.exists()) { return; }
        v.push(Prog { id: id.into(), name: c.map_or(n.into(), |c| c.1.clone()), exe, file: c.map(|c| c.0.clone()), groups });
    };
    let (imm, own) = xxmi();
    let (local, roam) = (env("LOCALAPPDATA"), env("APPDATA"));
    add("IMM", "IMM", "integrated-mod-manager", local.join(r"Integrated Mod Manager (IMM)\integrated-mod-manager.exe"), imm);
    add("ME3", "ME3", "me3_manager", local.join(r"Programs\garyttierney\me3\bin\me3-launcher.exe"), me3());
    add("Thunderstore", "Thunderstore", "thunderstore", PathBuf::new(), thunder());
    add("Vortex", "Vortex", "vortex.exe", PathBuf::from(r"C:\Program Files\Vortex\Vortex.exe"), vortex());
    let xx = roam.join(r"XXMI Launcher\Resources\Bin\XXMI Launcher.exe");
    add("XXMI", "XXMI", "xxmi launcher", xx, own);
    for d in dirs(&crate::shell::folder(0x10)) { // 3DMigoto in a folder on the desktop
        if !d.join("d3dx.ini").is_file() { continue; }
        let mods = migoto(&d.join("Mods"));
        let n = name(&d);
        let what = fs::read_to_string(d.join("d3dx.ini")).unwrap_or_default().to_lowercase();
        let g = crate::extra::by_ini(&what).unwrap_or("Mods");
        if !mods.is_empty() { add(&format!("3DMigoto {n}"), "3DMigoto", "\0", d.join("3DMigoto Loader.exe"), vec![Group { name: g.into(), mods }]) }
    }
    for c in cuts { // folders you picked yourself
        let Some(d) = mine.folder.get(&c.0) else { continue };
        let mods = picked(d);
        let g = Group { name: name(d), mods };
        match v.iter_mut().find(|p| p.file.as_ref() == Some(&c.0)) {
            Some(p) => p.groups.push(g),
            None => v.push(Prog { id: c.0.clone(), name: c.1.clone(), exe: PathBuf::new(), file: Some(c.0.clone()), groups: vec![g] }),
        }
    }
    v.sort_by_key(|p| mine.order.iter().position(|o| *o == p.id).unwrap_or(usize::MAX));
    v
}

// ---------------------------------------------------------------- on and off
fn swap(p: &Path, t: &str) -> std::io::Result<()> {
    let tmp = p.with_extension("nd-tmp");
    fs::write(&tmp, t)?;
    fs::rename(&tmp, p)
}
/// A copy of the file as it was, once a day, before it is changed.
fn keep(p: &Path, safe: &Path) {
    let _ = fs::create_dir_all(safe);
    let to = safe.join(format!("{} {}", &crate::shell::now()[..10], name(p)));
    if !to.exists() { let _ = fs::copy(p, to); }
}
/// Switches a mod. safe = where copies of changed files go.
pub fn flip(m: &Mod, safe: &Path) -> Result<(), String> {
    let e = |x: std::io::Error| match x.raw_os_error() { Some(32) | Some(5) => "Close the game first, it is using this mod".to_string(), _ => x.to_string() };
    match &m.how {
        How::Link(l) => {
            if m.on {
                let d = fs::symlink_metadata(l).map_err(e)?;
                if !d.file_type().is_symlink() { return Err("This one is a real folder, not a link: use IMM for it".into()); }
                return fs::remove_dir(l).map_err(e); // the link only, the mod stays in its folder
            }
            fs::create_dir_all(l.parent().unwrap()).map_err(e)?;
            if std::os::windows::fs::symlink_dir(&m.dir, l).is_ok() { return Ok(()); }
            // Windows allows links only in developer mode; a junction does the same and needs no permission
            let ok = crate::updates::quiet("cmd.exe", &["/d", "/c", "mklink", "/J", &l.to_string_lossy(), &m.dir.to_string_lossy()]).is_some_and(|o| o.0);
            if ok { Ok(()) } else { Err("Windows did not allow the link: switch it on in IMM".into()) }
        }
        How::Name => {
            let n = name(&m.dir);
            let to = if m.on { format!("DISABLED_{n}") } else { n[8..].trim_start_matches(['_', ' ', '-']).to_string() };
            if to.is_empty() { return Err("Its folder has no name of its own".into()); }
            let to = m.dir.with_file_name(to);
            if to.exists() { return Err("There is another folder with that name".into()); }
            fs::rename(&m.dir, to).map_err(e)
        }
        How::Move(to) => {
            fs::create_dir_all(to.parent().unwrap()).map_err(e)?;
            if to.exists() { return Err("There is another one with that name".into()); }
            fs::rename(&m.dir, to).map_err(e)
        }
        How::Me3(f, path) => {
            let t = fs::read_to_string(f).map_err(e)?;
            let (a, b, ..) = blocks(&t).into_iter().find(|b| b.3 == *path).ok_or("It is not in the profile any more")?;
            keep(f, safe);
            let mut l: Vec<&str> = t.lines().collect();
            if let Some(i) = (a + 1..b).find(|i| l[*i].split('=').next().is_some_and(|k| k.trim() == "enabled")) { l[i] = if m.on { "enabled = false" } else { "enabled = true" } }
            else if m.on { l.insert(a + 1, "enabled = false") }
            swap(f, &(l.join("\n") + "\n")).map_err(e)
        }
        How::Thunder(p, n) => {
            let f = p.join("mods.yml");
            let t = fs::read_to_string(&f).map_err(e)?;
            let (a, ..) = entries(&t).into_iter().find(|x| x.1 == *n).ok_or("It is not in the profile any more")?;
            let mut l: Vec<String> = t.lines().map(Into::into).collect();
            let i = (a + 1..l.len()).take_while(|i| !l[*i].starts_with("- ")).find(|i| l[*i].starts_with("  enabled:")).ok_or("This profile looks different, use Thunderstore for it")?;
            keep(&f, safe);
            // off = every file of the mod ends with .old, as Thunderstore does it
            let mut todo: Vec<PathBuf> = ["plugins", "patchers", "monomod", "core"].iter().map(|d| p.join("BepInEx").join(d).join(n)).filter(|d| d.is_dir()).collect();
            let mut done: Vec<(PathBuf, PathBuf)> = vec![];
            while let Some(d) = todo.pop() {
                for x in fs::read_dir(&d).into_iter().flatten().flatten().map(|x| x.path()) {
                    if x.is_dir() { todo.push(x); continue; }
                    let n = name(&x);
                    let to = if m.on { if n.ends_with(".old") { continue } format!("{n}.old") } else { match n.strip_suffix(".old") { Some(s) => s.into(), None => continue } };
                    let to = x.with_file_name(to);
                    if let Err(x) = fs::rename(&x, &to) { for (a, b) in done { let _ = fs::rename(b, a); } return Err(e(x)); } // all or nothing
                    done.push((x, to));
                }
            }
            l[i] = format!("  enabled: {}", !m.on);
            swap(&f, &(l.join("\n") + "\n")).map_err(e)
        }
        How::Ask => Err("It switches its mods itself: open it".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_clean() {
        assert_eq!(clean("AB_Long_hair_1_CCXL-20388-1-0-1742322606"), "AB Long hair 1 CCXL");
        assert_eq!(clean("ArchiveXL 4198 1.28.13 2026-11-26T20-15Z G5yE5Cmw7"), "ArchiveXL");
        assert_eq!(clean("Codeware"), "Codeware");
        assert_eq!(clean("More Map Variations 2.1.8-hotfix3"), "More Map Variations 2.1.8-hotfix3");
    }
    /// Off and on again gives exactly what was there, for every kind of program. Only in a folder of its own.
    #[test]
    fn mods_switch() {
        let r = std::env::temp_dir().join("nd-mods-test");
        let _ = fs::remove_dir_all(&r);
        let safe = r.join("safe");
        // ME3
        let f = r.join("p.me3");
        fs::create_dir_all(&r).unwrap();
        let t = "profileVersion = \"v1\"\n\n[[natives]]\npath = \"a/x.dll\"\nload_early = true\n\n[[packages]]\nid = \"B\"\nenabled = false\npath = \"b\"\n";
        fs::write(&f, t).unwrap();
        let get = |p: &str| { let b = blocks(&fs::read_to_string(&f).unwrap()).into_iter().find(|b| b.3 == p).unwrap(); Mod { name: b.2, sub: String::new(), dir: r.clone(), on: b.4, how: How::Me3(f.clone(), p.into()), pic: None, web: String::new() } };
        assert!(get("a/x.dll").on && !get("b").on);
        flip(&get("a/x.dll"), &safe).unwrap();
        flip(&get("b"), &safe).unwrap();
        assert!(!get("a/x.dll").on && get("b").on);
        flip(&get("a/x.dll"), &safe).unwrap();
        flip(&get("b"), &safe).unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), t.replace("[[natives]]\n", "[[natives]]\nenabled = true\n"));
        assert!(safe.read_dir().unwrap().count() == 1);
        // Thunderstore
        let p = r.join("prof");
        let d = p.join(r"BepInEx\plugins\a-B\in");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("b.dll"), "x").unwrap();
        let t = "- manifestVersion: 1\n  name: z-Z\n  displayName: Z\n  enabled: true\n- manifestVersion: 1\n  name: a-B\n  displayName: Bee\n  description: is enabled\n  enabled: true\n";
        fs::write(p.join("mods.yml"), t).unwrap();
        let get = || { let e = entries(&fs::read_to_string(p.join("mods.yml")).unwrap()).into_iter().find(|e| e.1 == "a-B").unwrap(); Mod { name: e.2, sub: String::new(), dir: d.clone(), on: e.3, how: How::Thunder(p.clone(), "a-B".into()), pic: None, web: String::new() } };
        flip(&get(), &safe).unwrap();
        assert!(!get().on && d.join("b.dll.old").is_file() && !d.join("b.dll").exists());
        flip(&get(), &safe).unwrap();
        assert!(d.join("b.dll").is_file());
        assert_eq!(fs::read_to_string(p.join("mods.yml")).unwrap(), t);
        // 3DMigoto
        let m = r.join("Mods");
        fs::create_dir_all(m.join("Skin")).unwrap();
        flip(&migoto(&m)[0], &safe).unwrap();
        assert!(m.join("DISABLED_Skin").is_dir() && !migoto(&m)[0].on && migoto(&m)[0].name == "Skin");
        flip(&migoto(&m)[0], &safe).unwrap();
        assert!(m.join("Skin").is_dir());
        // a folder you picked
        flip(&picked(&m)[0], &safe).unwrap();
        assert!(r.join(r"Mods (off)\Skin").is_dir() && !picked(&m)[0].on);
        flip(&picked(&m)[0], &safe).unwrap();
        assert!(m.join("Skin").is_dir());
        // IMM: only the link comes and goes
        let l = r.join(r"live\Cat\Skin");
        let get = |on| Mod { name: "Skin".into(), sub: String::new(), dir: m.join("Skin"), on, how: How::Link(l.clone()), pic: None, web: String::new() };
        fs::write(m.join(r"Skin\a.ini"), "1").unwrap();
        flip(&get(false), &safe).unwrap();
        assert!(l.join("a.ini").is_file());
        flip(&get(true), &safe).unwrap();
        assert!(!l.exists() && m.join(r"Skin\a.ini").is_file());
        let _ = fs::remove_dir_all(&r);
    }
    /// What is on this PC (only reads)
    #[test]
    fn programs_are_found() {
        for p in scan(&[("v.lnk".into(), "Vortex".into(), "vortex.exe".into()), ("t.lnk".into(), "Thunderstore".into(), "thunderstore".into()), ("m.lnk".into(), "Me3".into(), "me3_manager.exe".into())], &Mine::default()) {
            println!("{} {:?}", p.name, p.count());
            for g in &p.groups { println!("   {}: {} mods, {} pictures, e.g. {:?}", g.name, g.mods.len(), g.mods.iter().filter(|m| m.pic.is_some()).count(), g.mods.iter().take(4).map(|m| (&m.name, m.on)).collect::<Vec<_>>()) }
        }
    }
}
