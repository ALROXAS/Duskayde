//! The pages that are lists: MODS (each program, under it its mods), DOWNLOADS (newest files, updates), OPTIMIZE and MY PC.
use crate::{safe, convert::{self, KINDS}, deep::{self, DEEP, JOBS}, extras, gfx::*, mods::{self, How, Mine, Prog}, panel::*, pc::{self, Part}, shell, sound::Ev, store::App, tune::{self, JUNK, TOOLS, TWEAKS}, updates::{self, Kind, State}};
use std::{collections::{hash_map::DefaultHasher, HashMap, HashSet}, fs, hash::{Hash, Hasher}, path::{Path, PathBuf}, ptr::null, sync::Mutex};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

/// What a place on the page is, and does when you click it
#[derive(Clone, PartialEq, Debug)]
pub enum Act { TrInto, Tongue(usize), TongueDrop(usize), Checked, PutBack, Mic(crate::micui::M), Hear(crate::hear::H), Move(crate::moving::Mv), Get, TrSmart, TrBack, Head(String, String), Note(String, bool), Prog(usize), Open(usize), Fold(String), Group(usize, usize), Mod(usize, usize, usize), Tool(usize), File(usize), Where(usize), Folder, Up(usize), Check, UpAll, Junk(usize), Clean, Best, Ram, RamGo(bool), Cache(usize), Again, TrGo, TrPut, TrKind(u8), TrWhole, TrMore, TrGame(String), TrDrop(String), TrWho, TrWords, TrLine(usize), Deep(usize), Job(usize), Bloat(usize), BloatAll, Boot(usize), Tweak(usize), Go(usize), Part(usize), Copy, Jump(usize), Tip(String, &'static str), Info(&'static str), Explain(&'static str), Lang(bool), Drop, Pick(usize), Unpick(usize), Clear(usize), To(usize, &'static str), Conv(usize), ConvGo(usize), Tidy }
pub struct List {
    v: Visual, rows: Vec<(Rect, Act)>, pub high: f32, band: (f32, f32), pub glow: (f32, f32),
    progs: Option<Vec<Prog>>, pub tools: Vec<App>, pub mine: Mine, every: bool, pub part: usize, // page of OPTIMIZE
    // every = hidden ones too
    files: Vec<updates::File>, ups: updates::All, tune: tune::Found, parts: Vec<Part>, copied: bool, pics: HashMap<PathBuf, Com>, pub note: String,
    pub mic: Option<crate::micui::View>, pub hear: Option<crate::hear::View>, pub moves: Option<crate::moving::View>, pub learned: Option<crate::micui::Learned>, pub stage: usize, pub sect: (usize, usize), // which part of MIC FILTER and of HEADPHONES is open
    pub grab: Option<Option<usize>>, // the point of the equalizer in your hand; no number = the rumble cut
    info: Option<&'static str>, // the explanation that is open
    pub tongues: bool, pub again: bool, // the languages of TRANSLATE are open; it goes on again when the new one is there
}
static FOUND: Mutex<Option<Vec<Prog>>> = Mutex::new(None);
const MANY: usize = 20; // longer lists are closed at first

impl List {
    pub unsafe fn new(g: &Gfx, dir: &Path) -> List {
        List { v: g.visual(), rows: vec![], high: 0.0, band: (0.0, 0.0), glow: (0.0, 0.0), progs: None, tools: vec![], mine: Mine::read(&fs::read_to_string(dir.join("mods.txt")).unwrap_or_default()), every: false, part: 0,
            files: vec![], ups: updates::all(dir), tune: tune::all(), parts: pc::all(), copied: false, pics: HashMap::new(), note: String::new(), mic: None, hear: None, moves: None, learned: None, stage: 0, sect: (0, 0), grab: None, info: None, tongues: false, again: false }
    }
    pub fn visual(&self) -> &Visual { &self.v }
    pub fn rows(&self) -> &[(Rect, Act)] { &self.rows }
    pub fn row(&self, i: usize) -> Option<&(Rect, Act)> { self.rows.get(i) }
    /// What lies at this place of the page; a button on a card comes before the card
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.rows.iter().rposition(|(r, a)| x >= r.l && x < r.r && y >= r.t && y < r.b && !matches!(a, Act::Head(..) | Act::Note(..) | Act::Explain(_)))
    }
    fn open(&self, key: &str, n: usize) -> bool { (n <= MANY) != self.mine.open.contains(key) }
}

/// Where the small picture of a file is kept
fn small(dir: &Path, kind: &str, p: &Path) -> PathBuf {
    let mut h = DefaultHasher::new();
    (p, fs::metadata(p).and_then(|m| m.modified()).ok()).hash(&mut h);
    dir.join("Icons").join(kind).join(format!("{:016x}.png", h.finish()))
}
/// Only files we named ourselves (16 signs of a number) are ever thrown out
fn ours(f: &Path) -> bool { f.extension().is_some_and(|e| e == "png") && f.file_stem().is_some_and(|s| s.len() == 16 && s.to_string_lossy().chars().all(|c| c.is_ascii_hexdigit())) }
/// Makes the small pictures that are missing, and throws out those nobody needs any more. On a thread of its own.
unsafe fn pictures(dir: &Path, kind: &str, l: Vec<PathBuf>) {
    windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
    let d = dir.join("Icons").join(kind);
    let _ = fs::create_dir_all(&d);
    let mut used: HashSet<PathBuf> = HashSet::new();
    for (i, p) in l.iter().enumerate() {
        let to = small(dir, kind, p);
        if !to.exists() { shell::save_thumb(p, &to); if i % 8 == 7 { updates::tell(3) } }
        used.insert(to);
    }
    for f in fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()) { if ours(&f) && !used.contains(&f) { let _ = fs::remove_file(f); } }
    updates::tell(3);
}

impl Panel {
    /// This page is a list, not tiles
    pub fn listed(&self) -> bool { self.page == Page::Tab && (self.tab >= DL || (self.tab == 2 && self.s.on("mods_list"))) }

    /// Opens or refreshes the page's things. What takes time happens elsewhere and comes later.
    pub unsafe fn list_load(&mut self) {
        if self.tab == MIC { return self.mic_load(); }
        if self.tab == HEAR { return self.hear_load(); }
        if matches!(self.tab, CONV | TRANS) { return; }
        if self.tab >= OPT {
            (self.li.tune, self.li.parts, self.li.copied) = (tune::all(), pc::all(), false);
            pc::look();
            if self.tab == OPT { tune::look() }
            return;
        }
        if self.tab == DL {
            self.files_look();
            self.li.ups = updates::all(&self.s.dir);
            if self.s.on("dl_auto") && shell::utc() - self.li.ups.looked > 6 * 3600 { updates::look(&self.s.dir) }
            return;
        }
        let apps = self.s.apps("Mods");
        let vault = self.s.apps("Vault"); // XXMI may be there
        let cuts: Vec<(String, String, String)> = apps.iter().chain(&vault).map(|a| (a.file.clone(), a.name.clone(), shell::link_target(&self.s.path(a)))).collect();
        self.li.tools = apps;
        let (mine, dir, pics) = (self.li.mine.clone(), self.s.dir.clone(), self.s.on("mods_pics"));
        std::thread::spawn(move || {
            let l = mods::scan(&cuts, &mine);
            let p: Vec<PathBuf> = l.iter().flat_map(|p| p.groups.iter().flat_map(|g| g.mods.iter().filter_map(|m| m.pic.clone())).chain(p.file.is_none().then(|| p.exe.clone()))).collect();
            *FOUND.lock().unwrap() = Some(l);
            updates::tell(2);
            if pics { pictures(&dir, "Small mods", p) }
        });
    }
    /// The newest downloads; true = something came or went
    unsafe fn files_look(&mut self) -> bool {
        let l = if self.s.on("dl_files") { updates::newest(&[updates::downloads()], self.s.num("dl_count", 12.0) as usize) } else { vec![] };
        let name = |l: &[updates::File]| l.iter().map(|f| (f.path.clone(), f.size, updates::ago(f.age))).collect::<Vec<_>>();
        if name(&l) == name(&self.li.files) { return false; }
        let fresh = l.iter().any(|f| !self.li.files.iter().any(|x| x.path == f.path));
        self.li.files = l;
        if fresh {
            let (dir, p) = (self.s.dir.clone(), self.li.files.iter().map(|f| f.path.clone()).collect());
            std::thread::spawn(move || pictures(&dir, "Small files", p));
        }
        true
    }
    /// While you look at the page: a new download shows by itself.
    pub unsafe fn list_watch(&mut self) { if self.listed() && self.tab == DL && self.seen && self.files_look() { self.list_show() } }
    /// Something that was looked for is there.
    pub unsafe fn list_news(&mut self, what: usize) {
        match what {
            2 => if let Some(l) = FOUND.lock().unwrap().take() { self.li.progs = Some(l) },
            3 => {}
            4 => {
                (self.li.tune, self.li.parts) = (tune::all(), pc::all());
                if self.tab < OPT { return; }
            }
            _ => {
                self.li.ups = updates::all(&self.s.dir);
                let n = self.shown_ups().len();
                if let (1, true, true, Some(t)) = (what, self.told_ups, self.s.on("dl_tell") && n > 0, &mut self.tray) { t.say(&format!("{n} updates are ready"), "Duskayde \u{b7} DOWNLOADS") }
                if what == 1 { self.told_ups = false }
            }
        }
        if self.listed() { self.list_show() }
    }
    /// Once a day, not while you play
    pub unsafe fn list_daily(&mut self) {
        if self.s.on("dl") && self.s.on("dl_auto") && shell::utc() - updates::all(&self.s.dir).looked > 86400 { self.told_ups = true; updates::look(&self.s.dir) }
    }
    fn shown_ups(&self) -> Vec<usize> {
        let off: Vec<&str> = self.s.text("up_hide").split('|').collect();
        self.li.ups.l.iter().enumerate().filter(|(_, u)| self.s.on(match u.kind { Kind::Driver => "dl_drv", Kind::Windows => "dl_win", Kind::App => "dl_apps" }) && (self.li.every || !off.contains(&u.id.as_str()))).map(|x| x.0).collect()
    }
    fn hides(&self) -> usize { if self.tab == DL { self.s.text("up_hide").split('|').filter(|x| !x.is_empty()).count() } else if self.tab > DL { 0 } else { self.li.mine.hide.len() } }

    pub unsafe fn list_show(&mut self) {
        let under = |p: &Panel| if let Hit::Row(i) = p.hit { p.li.row(i).cloned() } else { None };
        let was = under(self);
        self.list_build();
        if matches!(self.tab, OPT | CONV | MIC | HEAR) && under(self).map(|r| r.0) != was.map(|r| r.0) { self.hover(Hit::None) } // it moved away from under the mouse
        self.scroll.to = self.scroll.to.min(self.max_scroll());
        self.scroll.v = self.scroll.v.min(self.max_scroll());
        self.list_draw();
        // the mouse may lie on another line now
        if let Hit::Row(i) = self.hit { if self.li.row(i).is_none() { self.hover(Hit::None) } }
        self.g.commit();
    }

    /// Every line of the page and its place
    pub fn list_build(&mut self) {
        let a = self.area();
        let w = a.r - a.l - 8.0;
        let (mut v, mut y) = (vec![], 2.0);
        // these two have a place for it in their card: nothing moves
        if let Some(x) = &mut self.li.mic { x.note = self.li.note.clone() }
        if let Some(x) = &mut self.li.hear { x.note = self.li.note.clone() }
        if !self.li.note.is_empty() && !matches!(self.tab, MIC | HEAR) { v.push((rect(0.0, y, w, 34.0), Act::Note(self.li.note.clone(), true))); y += 42.0 }
        match self.tab { DL => self.build_dl(&mut v, y, w), OPT => self.build_opt(&mut v, y, w), PC => self.build_pc(&mut v, y, w), CONV => self.build_conv(&mut v, y, w), TRANS => self.build_tr(&mut v, y, w), MIC => self.build_mic(&mut v, y, w), HEAR => self.build_hear(&mut v, y, w), _ => self.build_mods(&mut v, y, w) }
        self.li.high = v.iter().map(|x| x.0.b).fold(0.0, f32::max) + 12.0;
        self.li.rows = v;
    }
    fn build_mods(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32) {
        let li = &self.li;
        let Some(progs) = &li.progs else { v.push((rect(0.0, y, w, 34.0), Act::Note("Looking for your mods...".into(), false))); return };
        let (cw, ch) = (self.s.num("mods_wide", 250.0), self.s.num("mods_high", 46.0));
        let hid = |k: &str| !li.every && li.mine.hide.contains(k);
        for (i, p) in progs.iter().enumerate() {
            if hid(&p.id) { continue; }
            v.push((rect(0.0, y, w, 58.0), Act::Prog(i)));
            v.push((rect(w - 82.0, y + 15.0, 70.0, 28.0), Act::Open(i)));
            y += 64.0;
            if li.mine.open.contains(&p.id) { y += 4.0; continue; } // closed by you
            for (j, g) in p.groups.iter().enumerate() {
                let key = format!("{}/{}", p.id, g.name);
                if hid(&key) { continue; }
                v.push((rect(10.0, y, w - 10.0, 28.0), Act::Group(i, j)));
                y += 32.0;
                if !li.open(&key, g.mods.len()) { continue; }
                let l: Vec<usize> = (0..g.mods.len()).filter(|k| (g.mods[*k].on || self.s.on("mods_off")) && !hid(&format!("{key}/{}/{}", g.mods[*k].sub, g.mods[*k].name))).collect();
                let n = (((w - 10.0) / cw) as usize).max(1);
                let q = (w - 10.0) / n as f32;
                for (c, k) in l.iter().enumerate() { v.push((rect(10.0 + (c % n) as f32 * q, y + (c / n) as f32 * (ch + 6.0), q - 6.0, ch), Act::Mod(i, j, *k))) }
                y += l.len().div_ceil(n) as f32 * (ch + 6.0) + 6.0;
            }
            y += 10.0;
        }
        if progs.is_empty() { v.push((rect(0.0, y, w, 34.0), Act::Note("No mods found. Right-click a tool below: \"Pick its mods folder\"".into(), false))); y += 40.0 }
        let l: Vec<usize> = (0..li.tools.len()).filter(|i| !progs.iter().any(|p| p.file.as_ref() == Some(&li.tools[*i].file))).collect();
        if self.s.on("mods_tools") && !l.is_empty() {
            v.push((rect(0.0, y, w, 26.0), Act::Head("OTHER TOOLS".into(), String::new())));
            y += 32.0;
            let n = ((w / 180.0) as usize).max(1);
            let q = w / n as f32;
            for (c, i) in l.iter().enumerate() { v.push((rect((c % n) as f32 * q, y + (c / n) as f32 * 52.0, q - 6.0, 46.0), Act::Tool(*i))) }
        }
    }
    fn build_dl(&self, v: &mut Vec<(Rect, Act)>, y: f32, w: f32) {
        let (files, ups) = (self.s.on("dl_files"), self.s.on("dl_win") || self.s.on("dl_drv") || self.s.on("dl_apps"));
        let two = files && ups && w > 660.0;
        let cw = if two { (w - 16.0) / 2.0 } else { w };
        let mut t = y;
        if files {
            v.push((rect(0.0, t, cw, 28.0), Act::Head("LATEST DOWNLOADS".into(), String::new())));
            v.push((rect(cw - 108.0, t, 108.0, 26.0), Act::Folder));
            t += 34.0;
            for i in 0..self.li.files.len() {
                v.push((rect(0.0, t, cw, 48.0), Act::File(i)));
                v.push((rect(cw - 40.0, t + 9.0, 30.0, 30.0), Act::Where(i)));
                t += 54.0;
            }
            if self.li.files.is_empty() { v.push((rect(0.0, t, cw, 30.0), Act::Note("The folder is empty".into(), false))); t += 36.0 }
            t += 12.0;
        }
        if !ups { return; }
        let (x, mut t) = if two { (cw + 16.0, y) } else { (0.0, t) };
        let (all, l) = (&self.li.ups, self.shown_ups());
        let open = l.iter().filter(|i| matches!(all.l[**i].state, State::Ready | State::Failed(_))).count();
        let when = if all.busy > 0 { "looking...".into() } else if all.looked == 0 { "not looked yet".into() } else { format!("looked {}", updates::ago((shell::utc() - all.looked).max(0) as u64)).replace(" now", " just now") };
        v.push((rect(x, t, cw, 28.0), Act::Head("UPDATES".into(), when)));
        v.push((rect(x + cw - 108.0, t, 108.0, 26.0), Act::Check));
        t += 34.0;
        for k in [Kind::Driver, Kind::Windows, Kind::App] {
            let l: Vec<usize> = l.iter().copied().filter(|i| all.l[*i].kind == k).collect();
            if l.is_empty() { continue; }
            v.push((rect(x, t, cw, 22.0), Act::Note(format!("{}  \u{b7}  {}", match k { Kind::Driver => "DRIVERS", Kind::Windows => "WINDOWS", Kind::App => "PROGRAMS" }, l.len()), false)));
            t += 26.0;
            for i in l { v.push((rect(x, t, cw, 48.0), Act::Up(i))); t += 54.0 }
            t += 4.0;
        }
        if l.is_empty() && all.busy == 0 && all.looked > 0 { v.push((rect(x, t, cw, 30.0), Act::Note("Everything is up to date".into(), false))); t += 36.0 }
        for x1 in &all.wrong { v.push((rect(x, t, cw, 24.0), Act::Note(format!("{x1} did not answer"), true))); t += 28.0 }
        if open > 1 { v.push((rect(x, t + 2.0, cw, 34.0), Act::UpAll)) }
    }

    fn ticked(&self, i: usize) -> bool { let t = self.s.text(JUNK[i].0); if t.is_empty() { JUNK[i].3 } else { t == "1" } }
    fn cache_ticked(&self, i: usize) -> bool {
        let c = &self.li.tune.caches[i];
        !c.open && c.size > 0 && self.s.text("cc").split('|').find(|x| x.get(1..) == Some(&c.id)).map_or(c.tick, |x| x.starts_with('+'))
    }
    /// Kinds, programs, how much
    fn to_clean(&self) -> (Vec<usize>, Vec<usize>, u64) {
        let f = &self.li.tune;
        let l: Vec<usize> = (0..JUNK.len()).filter(|i| self.s.on("opt_clean") && self.ticked(*i) && f.junk[*i] > 0).collect();
        let c: Vec<usize> = (0..f.caches.len()).filter(|i| self.s.on("opt_cache") && self.cache_ticked(*i)).collect();
        let n = l.iter().map(|i| f.junk[*i]).sum::<u64>() + c.iter().map(|i| f.caches[*i].size).sum::<u64>();
        (l, c, n)
    }
    /// What "all at once" would still switch on, and how many there are: our switches, the ones that need an administrator
    fn to_tune(&self) -> (Vec<usize>, Vec<usize>, usize) {
        let me = unsafe { safe::me() }; // only what is safe on this PC
        let good = |k: &str, i: usize| safe::warn(&format!("{k}{i}"), &me).is_none();
        let mine: Vec<usize> = (0..TWEAKS.len()).filter(|i| good("t", *i) && self.s.on(if *i < 5 { "opt_tune" } else { "opt_fast" })).collect();
        let deep: Vec<usize> = (0..DEEP.len()).filter(|i| DEEP[*i].2 && good("d", *i) && self.s.on("opt_fast")).collect();
        let n = mine.len() + deep.len();
        (mine.into_iter().filter(|i| !self.tweaked(*i)).collect(), deep.into_iter().filter(|i| !unsafe { deep::deep(*i) }).collect(), n)
    }
    /// What Duskayde switched on here and is still on: "t3", "d0"
    fn did(&self) -> Vec<String> {
        self.s.text("opt_did").split(' ').filter(|x| x.len() == 2 && x[1..].parse().is_ok_and(|i: usize| match &x[..1] { "t" => i < TWEAKS.len() && self.tweaked(i), "d" => i < DEEP.len() && unsafe { deep::deep(i) }, _ => false })).map(Into::into).collect()
    }
    fn did_put(&mut self, k: &str, on: bool) {
        let mut l: Vec<String> = self.s.text("opt_did").split(' ').filter(|x| !x.is_empty() && *x != k).map(Into::into).collect();
        if on { l.push(k.into()) }
        self.s.put("opt_did", l.join(" "));
    }
    /// Something with a mark asks first, in both languages. true = go on
    unsafe fn marked(&self, w: Option<safe::Warn>, name: &str, ask: &str) -> bool {
        w.is_none_or(|w| self.sure(&format!("{}\n\n{name}\n\n{}\n\n{}\n\n{ask}", w.head(), w.en, w.ar)))
    }
    fn tweaked(&self, i: usize) -> bool { if i == 0 { self.s.on("boost") } else { unsafe { tune::tweak(i) } } }
    /// The pages of OPTIMIZE that have something on them
    pub fn parts(&self) -> Vec<usize> {
        let on = |l: &[&str]| l.iter().any(|x| self.s.on(x));
        let l = [true, on(&["opt_clean", "opt_cache"]), on(&["opt_tune", "opt_fast"]), on(&["opt_start", "opt_bloat"]), on(&["opt_jobs", "opt_tools"])];
        (0..l.len()).filter(|i| l[*i]).collect()
    }
    /// Straight to one of them
    pub unsafe fn list_part(&mut self, i: usize) {
        if self.li.part == i { return; }
        self.play(Ev::Tab);
        self.li.part = i;
        self.li.note.clear();
        self.hover(Hit::None);
        self.scroll = Glide::new(0.0);
        if self.s.on("motion") { self.fade = Glide { v: 0.0, to: 1.0 } }
        self.layout();
        let mut p: POINT = std::mem::zeroed(); // the mouse may lie on something new
        GetCursorPos(&mut p);
        windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.h, &mut p);
        let h = self.at(p.x as f32 / self.k, p.y as f32 / self.k);
        self.hover(h);
    }
    /// CONVERT: where files land, what you picked with the formats it can become, and what is being made
    fn build_conv(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32) {
        if convert::tool().is_none() { v.push((rect(0.0, y, w, 78.0), Act::Get)); return v.push((rect(0.0, y + 90.0, w, 24.0), Act::Note("Then drop files here and make them any format".into(), false))) }
        v.push((rect(0.0, y, w, 84.0), Act::Drop));
        y += 96.0;
        let l = convert::picked();
        for (k, kind) in KINDS.iter().enumerate() {
            let mine: Vec<usize> = (0..l.len()).filter(|i| convert::kind(&l[*i]) == Some(k)).collect();
            if mine.is_empty() { continue; }
            v.push((rect(0.0, y, w, 28.0), Act::Head(kind.name.into(), if mine.len() == 1 { "1 file. Make it:".into() } else { format!("{} files. Make them:", mine.len()) })));
            v.push((rect(w - 84.0, y, 84.0, 26.0), Act::Clear(k)));
            y += 34.0;
            let mut x = 0.0;
            for to in convert::offers(k, &l) {
                if x + 74.0 > w { (x, y) = (0.0, y + 40.0) }
                v.push((rect(x, y, 74.0, 32.0), Act::To(k, to)));
                x += 82.0;
            }
            y += 42.0;
            let cols = if w > 560.0 { 2 } else { 1 };
            let q = (w + 10.0) / cols as f32;
            for (n, i) in mine.iter().take(12).enumerate() {
                let r = rect((n % cols) as f32 * q, y + (n / cols) as f32 * 42.0, q - 10.0, 36.0);
                v.push((r, Act::Pick(*i)));
                v.push((rect(r.r - 34.0, r.t + 4.0, 28.0, 28.0), Act::Unpick(*i)));
            }
            y += mine.len().min(12).div_ceil(cols) as f32 * 42.0;
            if mine.len() > 12 { v.push((rect(0.0, y, w, 24.0), Act::Note(format!("and {} more", mine.len() - 12), false))); y += 26.0 }
            y += 12.0;
        }
        let jobs = convert::jobs();
        if jobs.is_empty() { return; }
        let done = jobs.iter().filter(|j| matches!(j.state, convert::State::Done(_))).count();
        v.push((rect(0.0, y, w, 28.0), Act::Head("NEW FILES".into(), format!("{done} of {} done. They lie next to the old ones", jobs.len()))));
        if jobs.iter().any(|j| matches!(j.state, convert::State::Done(_) | convert::State::Failed(_))) { v.push((rect(w - 84.0, y, 84.0, 26.0), Act::Tidy)) }
        y += 34.0;
        for (n, _) in jobs.iter().enumerate().rev() { // the newest on top
            let r = rect(0.0, y, w, 50.0);
            v.push((r, Act::Conv(n)));
            v.push((rect(r.r - 116.0, r.t + 11.0, 104.0, 28.0), Act::ConvGo(n)));
            y += 56.0;
        }
    }
    fn build_tr(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32) {
        if !self.s.on("tr") { return v.push((rect(0.0, y, w, 78.0), Act::TrBack)); }
        crate::tongues::set(&self.s);
        let here = crate::tr::files().is_some();
        v.push(if here { (rect(0.0, y, w, 92.0), Act::TrGo) } else { (rect(0.0, y, w, 78.0), Act::Get) });
        y += if here { 104.0 } else { 90.0 };
        if here { v.push((rect(0.0, y, w, 44.0), Act::TrInto)); y += 54.0 }
        if !here || self.li.tongues {
            v.push((rect(0.0, y, w, 28.0), Act::Head("TRANSLATE INTO".into(), "Only the one you press is downloaded".into())));
            y += 34.0;
            let n = ((w / 145.0) as usize).clamp(2, 5);
            let q = (w + 8.0) / n as f32;
            for i in 0..crate::tongues::ALL.len() {
                let r = rect((i % n) as f32 * q, y + (i / n) as f32 * 56.0, q - 8.0, 48.0);
                v.push((r, Act::Tongue(i)));
                if i != crate::tongues::at() && crate::tongues::here(i) { v.push((rect(r.r - 30.0, r.t + 11.0, 26.0, 26.0), Act::TongueDrop(i))) }
            }
            y += crate::tongues::ALL.len().div_ceil(n) as f32 * 56.0 + 6.0;
        }
        if !here { return v.push((rect(0.0, y, w, 24.0), Act::Note("Then your games speak your language: over the game, without internet".into(), false))) }
        let two = w > 560.0;
        let q = if two { (w - 10.0) / 2.0 } else { w };
        v.push((rect(0.0, y, w, 66.0), Act::TrSmart));
        y += 78.0;
        if !self.s.on("tr_smart") {
            v.push((rect(0.0, y, w, 118.0), Act::TrPut));
            let b = (w - 28.0 - 16.0) / 3.0;
            for k in 0..3u8 { v.push((rect(14.0 + k as f32 * (b + 8.0), y + 62.0, b, 42.0), Act::TrKind(k))) }
            y += 130.0;
        }
        for (n, a, b) in [(0, Act::TrWhole, None), (1, Act::TrWho, Some(Act::TrWords))] {
            let r = if two { rect(n as f32 * (q + 10.0), y, q, 78.0) } else { rect(0.0, y + n as f32 * 88.0, q, 78.0) };
            v.push((r, a));
            if let Some(b) = b { v.push((rect(r.r - 98.0, r.t + 23.0, 84.0, 32.0), b)) }
        }
        y += if two { 90.0 } else { 178.0 };
        v.push((rect(0.0, y, w, 36.0), Act::TrMore));
        y += 50.0;
        let l = crate::tr::games(&self.s.dir);
        if !l.is_empty() {
            v.push((rect(0.0, y, w, 28.0), Act::Head("YOUR GAMES".into(), "With places you drew".into())));
            y += 34.0;
            for (i, g) in l.iter().enumerate() {
                let c = if two { 2 } else { 1 };
                let r = rect((i % c) as f32 * (q + 10.0), y + (i / c) as f32 * 54.0, q, 46.0);
                v.push((r, Act::TrGame(g.0.clone())));
                v.push((rect(r.r - 38.0, r.t + 9.0, 28.0, 28.0), Act::TrDrop(g.0.clone())));
            }
            y += l.len().div_ceil(if two { 2 } else { 1 }) as f32 * 54.0 + 10.0;
        }
        if !self.s.on("tr_log") { return; }
        let l = crate::tr::last();
        v.push((rect(0.0, y, w, 28.0), Act::Head("LAST LINES".into(), if l.is_empty() { "What they say in your game comes here".into() } else { String::new() })));
        y += 34.0;
        for (i, (a, b)) in l.iter().enumerate() {
            let h = unsafe { self.g.para_height(a, 12.0, false, false, w - 32.0) + self.g.para_height(b, 15.0, false, crate::ar::from_right(b), w - 32.0) } + 24.0;
            v.push((rect(0.0, y, w, h), Act::TrLine(i)));
            y += h + 8.0;
        }
    }
    /// Files dropped on the page or picked
    pub unsafe fn conv_pick(&mut self, l: Vec<PathBuf>) {
        let (n, bad) = (l.len(), convert::pick(l));
        self.li.note = match bad { 0 => String::new(), _ if n == 1 => "Duskayde can't convert this kind of file".into(), _ => format!("{bad} of {n} left out: not a picture, sound or video") };
        self.play(Ev::On);
        self.list_show();
    }
    /// One got further or is done
    pub unsafe fn conv_news(&mut self) {
        if let (Some((a, b)), Some(t)) = (convert::news(), &mut self.tray) { t.say(&a, &b) }
        if self.listed() && self.tab == CONV { self.list_show() }
    }
    /// The explanation box: its title row, then the four parts, each a small title and its text
    fn explain_height(&self, k: &str, w: f32, ar: bool) -> f32 {
        let Some(x) = crate::explain::get(k) else { return 0.0 };
        let t = if ar { &x.ar } else { &x.en };
        let size = if ar { 13.0 } else { 12.5 };
        unsafe { 48.0 + [t.what, t.when, t.risk, t.back].iter().map(|s| 20.0 + self.g.para_height(s, size, false, ar, w - 36.0) + 10.0).sum::<f32>() + 4.0 }
    }
    /// OVERVIEW: how it stands and where to go. The other pages: one kind of thing each
    fn build_opt(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32) {
        let (s, f) = (&self.s, &self.li.tune);
        let me = if self.parts().contains(&self.li.part) { self.li.part } else { 0 };
        if me == 0 && s.on("opt_tips") {
            let l: Vec<&Part> = self.li.parts.iter().filter(|p| !p.tip.is_empty()).collect();
            for p in &l { v.push((rect(0.0, y, w, 34.0), Act::Tip(p.tip.clone(), if p.tip.contains(" Hz") { "ms-settings:display-advanced" } else if p.tip.contains("nearly full") { "clean" } else { "" }))); y += 38.0 }
            if !l.is_empty() { y += 8.0 }
        }
        let cols = if w > 560.0 { 2 } else { 1 };
        let q = (w + 10.0) / cols as f32;
        let head = |v: &mut Vec<(Rect, Act)>, y: &mut f32, n: &str, sub: String| { v.push((rect(0.0, *y, w, 28.0), Act::Head(n.into(), sub))); *y += 34.0 };
        // the i buttons, and the explanation that opens under its row
        let (info, ar) = (s.on("opt_info"), s.text("opt_lang") != "en");
        let open = if info { self.li.info } else { None };
        let ex = |v: &mut Vec<(Rect, Act)>, y: f32, k: &'static str| -> f32 {
            let h = self.explain_height(k, w, ar);
            let r = rect(0.0, y, w, h);
            v.push((r, Act::Explain(k)));
            let [en, a, x] = explain_buttons(r);
            v.extend([(en, Act::Lang(false)), (a, Act::Lang(true)), (x, Act::Info(k))]);
            h + 8.0
        };
        let grid = |v: &mut Vec<(Rect, Act)>, y: &mut f32, l: Vec<Act>| {
            let n = l.len();
            let at = l.iter().position(|a| open.is_some() && explain_key(a) == open);
            let (row, eh) = match at { Some(i) => (i / cols, self.explain_height(open.unwrap_or(""), w, ar) + 8.0), None => (usize::MAX, 0.0) };
            for (i, a) in l.into_iter().enumerate() {
                let r = rect((i % cols) as f32 * q, *y + (i / cols) as f32 * 54.0 + if i / cols > row { eh } else { 0.0 }, q - 10.0, 48.0);
                let k = explain_key(&a);
                v.push((r, a));
                if let (true, Some(k)) = (info, k) { v.push((info_button(r, k), Act::Info(k))) }
            }
            if let (Some(_), Some(k)) = (at, open) { ex(v, *y + (row + 1) as f32 * 54.0, k); }
            *y += n.div_ceil(cols) as f32 * 54.0 + 8.0 + eh;
        };
        // one for a whole kind: next to its title
        let head_info = |v: &mut Vec<(Rect, Act)>, y: &mut f32, k: &'static str, x: f32| {
            if !info { return; }
            v.push((rect(x, *y - 34.0 + 2.0, 24.0, 24.0), Act::Info(k)));
            if open == Some(k) { *y += ex(v, *y, k) }
        };
        if me == 0 && (s.on("opt_tune") || s.on("opt_fast")) { v.push((rect(0.0, y, w, 62.0), Act::Best)); y += 74.0 }
        if (me == 0 || me == 2) && (s.on("opt_tune") || s.on("opt_fast")) { // looked at before anything is pressed
            let back = me == 0 && !self.did().is_empty(); // only there: on SPEED the switches would move away under the mouse
            v.push((rect(0.0, y, w, if back { 66.0 } else { 36.0 }), Act::Checked));
            if back { v.push((rect(w - 214.0, y + 34.0, 206.0, 26.0), Act::PutBack)) }
            y += if back { 78.0 } else { 48.0 };
        }
        if me == 0 && s.on("opt_ram") { // its buttons come after it, so they get the click
            v.push((rect(0.0, y, w, 92.0), Act::Ram));
            v.push((rect(w - 296.0, y + 12.0, 136.0, 30.0), Act::RamGo(false)));
            v.push((rect(w - 152.0, y + 12.0, 138.0, 30.0), Act::RamGo(true)));
            if info && w > 560.0 { v.push((rect(w - 330.0, y + 15.0, 24.0, 24.0), Act::Info("ram"))) } // narrow: no room left of the buttons
            y += 104.0;
            if open == Some("ram") { y += ex(v, y, "ram") }
        }
        if me == 0 { // a card for every page, with what waits there
            for (n, i) in self.parts().into_iter().skip(1).enumerate() { v.push((rect((n % cols) as f32 * q, y + (n / cols) as f32 * 84.0, q - 10.0, 74.0), Act::Jump(i))) }
        }
        let say = || match (f.busy, f.looked, f.freed) { (true, true, _) => "working...".into(), (_, false, _) => "counting...".into(), (_, _, Some(n)) => format!("{} freed", updates::big(n)), _ => String::new() };
        if me == 1 { // the button first: what it does is under it
            v.push((rect(0.0, y, w - 128.0, 38.0), Act::Clean));
            v.push((rect(w - 118.0, y, 118.0, 38.0), Act::Again));
            y += 50.0;
        }
        if me == 1 && s.on("opt_clean") {
            head(v, &mut y, "JUNK FILES", say());
            grid(v, &mut y, (0..JUNK.len()).map(Act::Junk).collect());
        }
        if me == 1 && s.on("opt_cache") {
            let open = f.caches.iter().filter(|c| c.open).count();
            head(v, &mut y, "CACHE OF PROGRAMS", if !f.looked { "counting...".into() } else if open > 0 { format!("{}  \u{b7}  {open} open now: close them first, then LOOK AGAIN", updates::big(f.caches.iter().map(|c| c.size).sum())) } else { updates::big(f.caches.iter().map(|c| c.size).sum()) });
            head_info(v, &mut y, "cache", w - 26.0);
            grid(v, &mut y, (0..f.caches.len()).map(Act::Cache).collect());
        }
        if me == 2 && s.on("opt_tune") {
            head(v, &mut y, "FOR GAMES", String::new());
            grid(v, &mut y, (0..5).map(Act::Tweak).collect());
        }
        if me == 2 && s.on("opt_fast") {
            head(v, &mut y, "FASTER WINDOWS", "shield = Windows asks for your permission".into());
            grid(v, &mut y, vec![Act::Tweak(5), Act::Tweak(6), Act::Deep(2), Act::Deep(3), Act::Deep(4)]);
            head(v, &mut y, "NO ADS, NO TRACKING", String::new());
            grid(v, &mut y, vec![Act::Tweak(7), Act::Tweak(8), Act::Deep(0), Act::Deep(1)]);
        }
        if me == 3 && s.on("opt_start") {
            let l = &f.boots;
            head(v, &mut y, "STARTS WITH WINDOWS", if l.is_empty() { String::new() } else { format!("{} of {}", l.iter().filter(|b| b.on).count(), l.len()) });
            head_info(v, &mut y, "boot", w - 26.0);
            grid(v, &mut y, (0..l.len()).map(Act::Boot).collect());
        }
        if me == 4 && s.on("opt_jobs") {
            head(v, &mut y, "BIG JOBS", "now and then, not every day".into());
            grid(v, &mut y, (0..JOBS.len()).map(Act::Job).collect());
        }
        if me == 3 && s.on("opt_bloat") {
            let n = f.apps.as_ref().map_or(0, Vec::len);
            head(v, &mut y, "EXTRA APPS OF WINDOWS", match &f.apps { None => "looking...".into(), Some(l) if l.is_empty() => "none left, very clean".into(), _ => "click = remove. Most are in the Store".into() });
            let all = f.apps.iter().flatten().filter(|a| safe::app(&a.0).is_none()).count();
            if all > 1 { v.push((rect(w - 108.0, y - 34.0, 108.0, 26.0), Act::BloatAll)) }
            head_info(v, &mut y, "bloat", w - if all > 1 { 140.0 } else { 26.0 });
            if n > 0 { grid(v, &mut y, (0..n).map(Act::Bloat).collect()) }
        }
        if me == 4 && s.on("opt_tools") {
            head(v, &mut y, "WINDOWS TOOLS", String::new());
            let n = ((w / 180.0) as usize).clamp(1, TOOLS.len());
            let q = (w + 6.0) / n as f32;
            for i in 0..TOOLS.len() { v.push((rect((i % n) as f32 * q, y + (i / n) as f32 * 52.0, q - 6.0, 46.0), Act::Go(i))) }
        }
    }
    fn build_pc(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32) {
        if self.li.parts.is_empty() { v.push((rect(0.0, y, w, 34.0), Act::Note("Looking at your PC...".into(), false))); return; }
        let n = ((w / 330.0) as usize).clamp(1, 3);
        let q = (w + 8.0) / n as f32;
        for i in 0..self.li.parts.len() { v.push((rect((i % n) as f32 * q, y + (i / n) as f32 * 78.0, q - 8.0, 70.0), Act::Part(i))) }
        y += self.li.parts.len().div_ceil(n) as f32 * 78.0;
        v.push((rect(0.0, y + 2.0, 200.0, 30.0), Act::Copy));
    }

    /// Scrolled past what is painted? Then the next part.
    pub unsafe fn list_scrolled(&mut self) {
        if !self.listed() { return; }
        let a = self.area();
        let (s, h) = (self.scroll.v, a.b - a.t);
        if s < self.li.band.0 || (s + h > self.li.band.1 && self.li.band.1 < self.li.high) { self.list_draw() }
    }
    /// The small picture of a file, as soon as there is one
    unsafe fn pic(&mut self, kind: &str, p: &Path) {
        let f = small(&self.s.dir, kind, p);
        if !self.li.pics.contains_key(p) { if let Some(b) = self.g.load(&f.to_string_lossy()) { self.li.pics.insert(p.into(), b); } }
    }
    pub unsafe fn list_gone(&mut self) { self.li.v.at(-9000.0, 0.0); self.li.pics.clear(); self.li.note.clear(); self.li.glow = (0.0, 0.0) }
    /// Paints what you see of it and as much above and below.
    pub unsafe fn list_draw(&mut self) {
        let a = self.area();
        let (h, w) = (a.b - a.t, a.r - a.l);
        let from = (self.scroll.v - h).max(0.0).floor();
        let to = (self.scroll.v + h * 2.0).min(self.li.high.max(h));
        self.li.band = (from, to);
        let rows: Vec<(Rect, Act)> = self.li.rows.iter().filter(|x| x.0.b > from && x.0.t < to).cloned().collect();
        let progs = self.li.progs.take().unwrap_or_default();
        // pictures first: they load, the rest only draws
        for (_, a) in &rows {
            match a {
                Act::Prog(i) => match &progs[*i].file {
                    Some(f) => { let p = ["Mods", "Vault"].iter().map(|v| self.s.icon(&App { view: v, file: f.clone(), name: String::new() })).find(|p| p.exists()); if let Some(p) = p { self.own_pic(p, f) } }
                    None => self.pic("Small mods", &progs[*i].exe.clone()),
                },
                Act::Mod(i, j, k) if self.s.on("mods_pics") => if let Some(p) = &progs[*i].groups[*j].mods[*k].pic { self.pic("Small mods", p) },
                Act::Tool(i) => { let t = self.li.tools[*i].clone(); self.own_pic(self.s.icon(&t), &t.file) }
                Act::File(i) => { let p = self.li.files[*i].path.clone(); self.pic("Small files", &p) }
                _ => {}
            }
        }
        let (cp, cj) = if self.tab == CONV { (convert::picked(), convert::jobs()) } else { (vec![], vec![]) };
        let (ts, tl) = if self.tab == TRANS { (crate::tr::state(), crate::tr::last()) } else { ((crate::tr::State::Off, String::new()), vec![]) };
        let tk = |i: usize| { let (m, k) = self.s.hotkey(i); crate::panel::key_name(m, k).unwrap_or_default() };
        let mk = if self.s.on("k_mic") { tk(25) } else { String::new() };
        let hk = if self.s.on("k_ear") { tk(28) } else { String::new() };
        let (t, li, s) = (self.t, &self.li, &self.s);
        let (ticks, go) = ([0, 1, 2, 3].map(|i| self.ticked(i)), self.to_clean());
        let best = if rows.iter().any(|r| matches!(r.1, Act::Best | Act::Jump(_))) { self.to_tune() } else { (vec![], vec![], 1) };
        let did = if rows.iter().any(|r| matches!(r.1, Act::Checked)) { self.did().len() } else { 0 };
        let boxes: Vec<bool> = (0..li.tune.caches.len()).map(|i| self.cache_ticked(i)).collect();
        let (ie, ar) = (if s.on("opt_info") { 30.0 } else { 0.0 }, s.text("opt_lang") != "en"); // room for the i on a card
        let _w = crate::skin::wear(&self.g, &self.s);
        self.g.paint(&li.v, w, to - from, self.k, |p| {
            let card = |r: Rect, q: f32| { p.fill(r, q, t.bg.a(0.42)); p.fill(r, q, WHITE.a(0.06)); p.stroke(r, q, WHITE.a(0.08), 1.0) };
            let pic = |key: &Path, r: Rect, glyph: char| match li.pics.get(key) { Some(b) => p.image(b, r, 1.0), None => { p.fill(r, 7.0, t.steel.a(0.16)); p.icon(glyph, r, (r.r - r.l) * 0.46, t.dim) } };
            let button = |r: Rect, x: &str, full: bool| {
                p.fill(r, (r.b - r.t) / 2.0, if full { t.red.a(0.9) } else { WHITE.a(0.10) });
                p.text(x, r, 11.5, true, if full { ink(t.red) } else { t.text }, Al::C)
            };
            let switch = |r: Rect, on: bool| {
                let q = rect(r.r - 44.0, (r.t + r.b) / 2.0 - 9.0, 34.0, 18.0);
                p.fill(q, 9.0, if on { t.red } else { WHITE.a(0.13) });
                p.fill(rect(if on { q.r - 15.5 } else { q.l + 2.5 }, q.t + 2.5, 13.0, 13.0), 6.5, if on { ink(t.red) } else { t.dim });
            };
            let tick = |r: Rect, on: bool| {
                let b = rect(r.l + 14.0, r.t + 15.0, 18.0, 18.0);
                if on { p.fill(b, 5.0, t.red); p.icon('\u{E73E}', b, 11.0, ink(t.red)) } else { p.stroke(b, 5.0, WHITE.a(0.35), 1.2) }
            };
            let two = |r: Rect, x: f32, end: f32, a: &str, b: &str, c: Color| {
                p.text(a, rect(r.l + x, r.t + 6.0, r.r - r.l - x - end, 19.0), 13.0, true, c, Al::L);
                p.text(b, rect(r.l + x, r.t + 25.0, r.r - r.l - x - end, 16.0), 11.5, false, t.dim, Al::L);
            };
            // orange or red at the edge, and the reason in the place of what it does
            let flag = |r: Rect, w: &safe::Warn| p.fill(rect(r.l + 3.0, r.t + 9.0, 3.5, r.b - r.t - 18.0), 1.7, w.color());
            let pc = safe::me();
            let mark = |r: Rect, x: f32, end: f32, a: &str, b: &str, k: &str| match safe::warn(k, &pc) {
                None => two(r, x, end, a, b, t.text),
                Some(w) => { flag(r, &w); two(r, x, end, a, "", t.text); p.text(&w.line(), rect(r.l + x, r.t + 25.0, r.r - r.l - x - end, 16.0), 11.5, true, w.color(), Al::L) }
            };
            for (r, a) in &rows {
                let r = Rect { t: r.t - from, b: r.b - from, ..*r };
                let h = r.b - r.t;
                match a {
                    Act::Head(x, sub) => {
                        p.fill(rect(r.l + 2.0, r.t + 5.0, 3.0, 16.0), 1.5, t.red);
                        p.text(x, rect(r.l + 12.0, r.t, 230.0, 26.0), 13.5, true, t.text, Al::L);
                        let l = r.l + 22.0 + self.g.width(x, 13.5, true);
                        p.text(sub, rect(l, r.t, r.r - l - 116.0, 26.0), 12.0, false, t.dim, Al::L);
                    }
                    Act::Note(x, bad) => p.text(x, rect(r.l + 2.0, r.t, r.r - r.l - 4.0, h), 12.5, false, if *bad { t.red } else { t.dim }, Al::L),
                    Act::Prog(i) => {
                        let q = &progs[*i];
                        p.fill(r, 12.0, t.bg.a(0.45));
                        p.gradient(r, 12.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.red.a(0.22)), (1.0, t.steel.a(0.07))]);
                        p.stroke(r, 12.0, t.red.a(0.28), 1.0);
                        pic(&q.file.as_ref().map_or(q.exe.clone(), PathBuf::from), rect(r.l + 10.0, r.t + 10.0, 38.0, 38.0), '\u{E90F}');
                        let (on, n) = q.count();
                        let closed = li.mine.open.contains(&q.id);
                        p.text(&q.name, rect(r.l + 60.0, r.t + 9.0, r.r - r.l - 190.0, 23.0), 17.0, true, t.text, Al::L);
                        p.text(&format!("{on} of {n} mods on"), rect(r.l + 60.0, r.t + 31.0, r.r - r.l - 190.0, 17.0), 12.0, false, t.dim, Al::L);
                        p.icon(if closed { '\u{E76C}' } else { '\u{E70D}' }, rect(r.r - 116.0, r.t, 26.0, 58.0), 11.0, t.dim);
                    }
                    Act::Open(_) => button(r, "OPEN", true),
                    Act::Group(i, j) => {
                        let g = &progs[*i].groups[*j];
                        let on = g.mods.iter().filter(|m| m.on).count();
                        p.icon(if li.open(&format!("{}/{}", progs[*i].id, g.name), g.mods.len()) { '\u{E70D}' } else { '\u{E76C}' }, rect(r.l + 2.0, r.t, 18.0, h), 9.0, t.dim);
                        p.text(&g.name.to_uppercase(), rect(r.l + 26.0, r.t, r.r - r.l - 130.0, h), 12.5, true, t.steel, Al::L);
                        p.text(&format!("{on} / {}", g.mods.len()), rect(r.r - 100.0, r.t, 92.0, h), 12.0, true, t.dim, Al::R);
                    }
                    Act::Mod(i, j, k) => {
                        let m = &progs[*i].groups[*j].mods[*k];
                        card(r, 10.0);
                        let mut x = r.l + 12.0;
                        if let (true, Some(f)) = (s.on("mods_pics"), &m.pic) { let q = h - 10.0; pic(f, rect(r.l + 6.0, r.t + 5.0, q, q), '\u{E91B}'); x = r.l + 14.0 + q }
                        let tw = r.r - x - 52.0;
                        let c = if m.on { t.text } else { t.dim };
                        if m.sub.is_empty() || h < 40.0 { p.text(&m.name, rect(x, r.t, tw, h), 13.0, true, c, Al::L) }
                        else { p.text(&m.name, rect(x, r.t + h / 2.0 - 17.0, tw, 18.0), 13.0, true, c, Al::L); p.text(&m.sub, rect(x, r.t + h / 2.0 + 1.0, tw, 15.0), 11.0, false, t.dim, Al::L) }
                        if matches!(m.how, How::Ask) { p.fill(rect(r.r - 22.0, r.t + h / 2.0 - 4.0, 8.0, 8.0), 4.0, if m.on { t.red } else { WHITE.a(0.16) }) }
                        else { switch(r, m.on) }
                    }
                    Act::Tool(i) => {
                        let q = &li.tools[*i];
                        card(r, 10.0);
                        pic(Path::new(&q.file), rect(r.l + 8.0, r.t + 8.0, 30.0, 30.0), '\u{E90F}');
                        p.text(&q.name, rect(r.l + 48.0, r.t, r.r - r.l - 54.0, h), 13.0, true, t.text, Al::L);
                    }
                    Act::File(i) => {
                        let f = &li.files[*i];
                        card(r, 10.0);
                        pic(&f.path, rect(r.l + 8.0, r.t + 8.0, 32.0, 32.0), if f.dir { '\u{E8B7}' } else { '\u{E7C3}' });
                        let tw = r.r - r.l - 100.0;
                        p.text(&f.name, rect(r.l + 50.0, r.t + 6.0, tw, 19.0), 13.0, true, t.text, Al::L);
                        let size = if f.dir { "folder".into() } else { updates::big(f.size) };
                        p.text(&if f.coming { format!("downloading  \u{b7}  {size}") } else { format!("{size}  \u{b7}  {}", updates::ago(f.age)) }, rect(r.l + 50.0, r.t + 25.0, tw, 16.0), 11.5, false, if f.coming { t.red } else { t.dim }, Al::L);
                    }
                    Act::Where(_) => p.icon('\u{E838}', r, 14.0, t.dim),
                    Act::Folder => button(r, "OPEN FOLDER", false),
                    Act::Check => button(r, if li.ups.busy > 0 { "LOOKING..." } else { "LOOK AGAIN" }, false),
                    Act::UpAll => button(r, "UPDATE ALL", true),
                    Act::Up(i) => {
                        let u = &li.ups.l[*i];
                        card(r, 10.0);
                        let tw = r.r - r.l - 126.0;
                        p.text(&u.name, rect(r.l + 14.0, r.t + 6.0, tw, 19.0), 13.0, true, t.text, Al::L);
                        let sub = match &u.state { State::Failed(x) => x.clone(), State::Restart => "ready after a restart of the PC".into(), _ if u.from.is_empty() => u.to.clone(), _ => format!("{}  \u{2192}  {}", u.from, u.to) };
                        p.text(&sub, rect(r.l + 14.0, r.t + 25.0, tw, 16.0), 11.5, false, if matches!(u.state, State::Failed(_)) { t.red } else { t.dim }, Al::L);
                        let b = rect(r.r - 100.0, r.t + 10.0, 90.0, 28.0);
                        match &u.state {
                            State::Ready => button(b, if u.id == "nvidia" { "GET IT" } else { "UPDATE" }, true),
                            State::Failed(_) => button(b, "TRY AGAIN", false),
                            x => p.text(match x { State::Waits => "WAITS", State::Works => "UPDATING...", State::Done => "\u{2713}  DONE", _ => "RESTART" }, b, 11.5, true, if *x == State::Done { t.steel } else { t.dim }, Al::C),
                        }
                    }
                    Act::Junk(i) => {
                        card(r, 10.0);
                        tick(r, ticks[*i]);
                        mark(r, 44.0, 96.0 + ie, JUNK[*i].1, JUNK[*i].2, &format!("j{i}"));
                        let n = li.tune.junk[*i];
                        p.text(&if !li.tune.looked { "...".into() } else if n == 0 { "clean".into() } else { updates::big(n) }, rect(r.r - 94.0, r.t, 82.0, h), 13.5, true, if n > 1 << 30 { t.red } else { t.dim }, Al::R);
                    }
                    Act::Clean => button(r, &if li.tune.busy { if li.tune.looked { "WORKING..." } else { "COUNTING..." }.into() } else if go.2 == 0 { "NOTHING TO CLEAN".into() } else { format!("CLEAN {}", updates::big(go.2)) }, go.2 > 0 && !li.tune.busy),
                    Act::Again => button(r, "LOOK AGAIN", false),
                    Act::Cache(i) => {
                        let c = &li.tune.caches[*i];
                        card(r, 10.0);
                        if c.open { p.icon('\u{E72E}', rect(r.l + 14.0, r.t + 15.0, 18.0, 18.0), 13.0, t.dim) } else { tick(r, boxes[*i]) }
                        two(r, 44.0, 96.0, &c.name, if c.open { "Open now. Close it first" } else { c.sub }, if c.open { t.dim } else { t.text });
                        p.text(&updates::big(c.size), rect(r.r - 94.0, r.t, 82.0, h), 13.5, true, if c.size > 1 << 30 { t.red } else { t.dim }, Al::R);
                    }
                    Act::Ram => {
                        let m = deep::ram();
                        let all = m.all.max(1) as f32;
                        card(r, 12.0);
                        p.icon('\u{E950}', rect(r.l + 12.0, r.t + 10.0, 34.0, 34.0), 20.0, t.steel);
                        p.text("MEMORY (RAM)", rect(r.l + 54.0, r.t + 9.0, r.r - r.l - 360.0, 20.0), 14.5, true, t.text, Al::L);
                        let said = if li.tune.work == Some(tune::RAM) { "Cleaning..." } else if li.tune.ram.is_empty() { "Nothing closes. Running games are left alone" } else { &li.tune.ram };
                        p.text(said, rect(r.l + 54.0, r.t + 29.0, r.r - r.l - 360.0, 17.0), 11.5, false, if li.tune.ram.is_empty() { t.dim } else { t.text }, Al::L);
                        let b = rect(r.l + 14.0, r.t + 53.0, r.r - r.l - 28.0, 8.0);
                        let (u, c) = ((b.r - b.l) * m.used as f32 / all, (b.r - b.l) * (m.used + m.cache) as f32 / all);
                        p.fill(b, 4.0, WHITE.a(0.08));
                        p.fill(rect(b.l, b.t, c.max(8.0), 8.0), 4.0, t.steel.a(0.55));
                        p.fill(rect(b.l, b.t, u.max(8.0), 8.0), 4.0, t.red);
                        let mut x = b.l;
                        for (c, n, v) in [(t.red, "Programs", m.used), (t.steel.a(0.55), "Cache of Windows", m.cache), (WHITE.a(0.2), "Empty", m.all.saturating_sub(m.used + m.cache))] {
                            p.fill(rect(x, r.t + 72.0, 8.0, 8.0), 4.0, c);
                            p.text(&format!("{n}  {}", updates::big(v)), rect(x + 13.0, r.t + 67.0, (b.r - b.l) / 3.0 - 14.0, 18.0), 11.5, true, t.dim, Al::L);
                            x += (b.r - b.l) / 3.0;
                        }
                    }
                    Act::RamGo(all) => {
                        button(r, if *all { "      CLEAN + CACHE" } else { "CLEAN RAM" }, !all && li.tune.work.is_none());
                        if *all { p.icon('\u{E83D}', rect(r.l + 9.0, r.t, 18.0, h), 12.0, t.steel) }
                    }
                    Act::Info(k) => {
                        let close = r.r - r.l > 26.0; // the one in the box closes it
                        let o = li.info == Some(*k) && !close;
                        p.fill(r, (r.r - r.l) / 2.0, if o { t.red } else { WHITE.a(if close { 0.08 } else { 0.10 }) });
                        if close { p.icon('\u{E711}', r, 11.0, t.text) } else { p.text("i", rect(r.l, r.t + 1.0, r.r - r.l, r.b - r.t), 13.5, true, if o { ink(t.red) } else { t.steel }, Al::C) }
                    }
                    Act::Lang(a) => {
                        let on = *a == ar;
                        p.fill(r, 12.0, if on { t.red.a(0.9) } else { WHITE.a(0.08) });
                        p.text(if *a { "\u{639}\u{631}\u{628}\u{64a}" } else { "EN" }, r, 11.5, true, if on { ink(t.red) } else { t.dim }, Al::C);
                    }
                    Act::Explain(k) => {
                        let Some(x) = crate::explain::get(k) else { continue };
                        p.fill(r, 12.0, t.bg.a(0.62));
                        p.gradient(r, 12.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(0.16)), (1.0, t.steel.a(0.06))]);
                        p.stroke(r, 12.0, t.red.a(0.40), 1.0);
                        p.icon('\u{E946}', rect(r.l + 12.0, r.t + 12.0, 24.0, 24.0), 14.0, t.red);
                        p.text(explain_name(k), rect(r.l + 42.0, r.t + 12.0, r.r - r.l - 220.0, 24.0), 14.0, true, t.text, Al::L);
                        let (txt, heads) = if ar { (&x.ar, &crate::explain::HEADS[1]) } else { (&x.en, &crate::explain::HEADS[0]) };
                        let size = if ar { 13.0 } else { 12.5 };
                        let mut y = r.t + 48.0;
                        let wd = r.r - r.l - 36.0;
                        for (n, s) in [txt.what, txt.when, txt.risk, txt.back].iter().enumerate() {
                            p.para(heads[n], rect(r.l + 18.0, y, wd, 18.0), 11.0, true, if n == 2 { t.red } else { t.steel }, ar);
                            let h = self.g.para_height(s, size, false, ar, wd);
                            p.para(s, rect(r.l + 18.0, y + 20.0, wd, h + 4.0), size, false, t.text, ar);
                            y += 20.0 + h + 10.0;
                        }
                    }
                    Act::Get => {
                        let tr = self.tab == TRANS;
                        let g = if tr { crate::trget::getting() } else { convert::getting() };
                        let miss = format!("The translator into {}, free, {} MB, once", crate::tongues::now().name, crate::trget::missing(crate::tongues::at()));
                        card(r, 14.0);
                        p.stroke(r, 14.0, t.red.a(0.45), 1.2);
                        p.text("ONE THING IS MISSING", rect(r.l + 18.0, r.t + 16.0, r.r - r.l - 176.0, 24.0), 15.0, true, t.text, Al::L);
                        let (x, bad) = match &g { convert::Get::No => (if tr { &*miss } else { "ffmpeg, free, 114 MB, once" }, false), convert::Get::Comes(_) => ("You can go on using Duskayde", false), convert::Get::Bad(e) => (*e, true) };
                        p.text(x, rect(r.l + 18.0, r.t + 40.0, r.r - r.l - 176.0, 20.0), 12.0, false, if bad { t.red } else { t.dim }, Al::L);
                        let b = rect(r.r - 146.0, r.t + 23.0, 130.0, 32.0);
                        match g { convert::Get::Comes(n) => button(b, &format!("{n} %"), false), convert::Get::Bad(_) => button(b, "TRY AGAIN", true), _ => button(b, "DOWNLOAD", true) }
                    }
                    Act::Mic(m) => if let Some(x) = &li.mic { crate::micui::draw(p, r, *m, x, t, &mk) }
                    Act::Hear(m) => if let Some(x) = &li.hear { crate::hear::draw(p, r, *m, x, t, &hk) }
                    Act::Move(m) => if let Some(x) = &li.moves { crate::moving::draw(p, r, *m, x, t) }
                    Act::TrBack => {
                        card(r, 14.0);
                        p.stroke(r, 14.0, t.red.a(0.45), 1.2);
                        p.text("THE TRANSLATOR IS SWITCHED OFF", rect(r.l + 18.0, r.t + 16.0, r.r - r.l - 176.0, 24.0), 15.0, true, t.text, Al::L);
                        p.text("In its settings. Your languages and places are still here", rect(r.l + 18.0, r.t + 40.0, r.r - r.l - 176.0, 20.0), 12.0, false, t.dim, Al::L);
                        button(rect(r.r - 146.0, r.t + 23.0, 130.0, 32.0), "SWITCH IT ON", true)
                    }
                    Act::TrGo => {
                        let on = crate::tr::on();
                        card(r, 14.0);
                        p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(if on { 0.26 } else { 0.10 })), (1.0, t.steel.a(0.08))]);
                        p.stroke(r, 14.0, if on { t.red.a(0.7) } else { WHITE.a(0.10) }, 1.2);
                        p.icon('\u{E8C1}', rect(r.l + 18.0, r.t + 24.0, 44.0, 44.0), 28.0, if on { t.red } else { t.dim });
                        let name = self.tr_seen.as_ref().map(|g| self.tr_name(&g.exe));
                        p.text(name.as_deref().unwrap_or("NO GAME YET"), rect(r.l + 76.0, r.t + 14.0, r.r - r.l - 140.0, 24.0), 17.0, true, t.text, Al::L);
                        use crate::tr::State as S;
                        let x = match (on, ts.0) { (false, _) => "Off".into(), (_, S::Opens) => "Gets ready...".into(), (_, S::Broken) => format!("Does not work: {}", ts.1), _ if self.tr_seen.is_none() => "On. Waits for a game that fills the screen".into(), _ if crate::tr::whole() => "On, reads the whole screen".into(), _ => format!("On. Over the game, into {}", crate::tongues::now().name) };
                        p.text(&x, rect(r.l + 76.0, r.t + 38.0, r.r - r.l - 140.0, 18.0), 12.5, false, if ts.0 == S::Broken { t.red } else { t.dim }, Al::L);
                        if s.on("k_tr") { p.text(&format!("While you play:  {}{}", tk(6), if s.on("k_trall") { format!("     {}:  {}", crate::ar::get("whole screen").map_or("whole screen".into(), |x| x.to_string()), tk(7)) } else { String::new() }), rect(r.l + 76.0, r.t + 60.0, r.r - r.l - 140.0, 18.0), 12.0, true, t.steel, Al::L) }
                        switch(r, on);
                    }
                    Act::TrSmart => {
                        let on = self.s.on("tr_smart");
                        card(r, 14.0);
                        p.icon('\u{E721}', rect(r.l + 14.0, r.t + 14.0, 38.0, 38.0), 21.0, if on { t.red } else { t.dim });
                        p.text("FINDS THE SUBTITLES BY ITSELF", rect(r.l + 62.0, r.t + 13.0, r.r - r.l - 130.0, 20.0), 14.5, true, t.text, Al::L);
                        p.text(if on { "Nothing to draw. Answers you choose from too" } else { "Off: it reads only the places you draw" }, rect(r.l + 62.0, r.t + 34.0, r.r - r.l - 130.0, 18.0), 12.0, false, t.dim, Al::L);
                        switch(r, on);
                    }
                    Act::TrPut => {
                        card(r, 14.0);
                        p.icon('\u{E7C9}', rect(r.l + 14.0, r.t + 12.0, 38.0, 38.0), 22.0, t.red);
                        let x = r.r - r.l - 80.0;
                        p.text("SHOW IT WHERE THE SUBTITLES ARE", rect(r.l + 62.0, r.t + 11.0, x, 20.0), 14.5, true, t.text, Al::L);
                        let k = if s.on("k_trput") { format!("  \u{b7}  in the game:  {}", tk(8)) } else { String::new() };
                        p.text(&if self.tr_seen.is_none() { format!("Open your game first{k}") } else { format!("Click, then draw boxes on a picture of the game{k}") }, rect(r.l + 62.0, r.t + 32.0, x, 18.0), 12.0, false, t.dim, Al::L);
                    }
                    Act::TrKind(k) => {
                        let c = crate::store::hex(crate::trwin::NAMES[*k as usize].2);
                        let n = crate::tr::count(&self.tr_places)[*k as usize];
                        p.fill(r, 10.0, c.a(if n > 0 { 0.24 } else { 0.10 }));
                        p.stroke(r, 10.0, c.a(if n > 0 { 0.9 } else { 0.45 }), 1.3);
                        let x = crate::trwin::NAMES[*k as usize];
                        p.text(&if n > 0 { format!("{}  \u{b7}  {n}", x.0) } else { format!("+  {}", x.0) }, rect(r.l + 4.0, r.t + 4.0, r.r - r.l - 8.0, 20.0), 12.5, true, t.text, Al::C);
                        p.text(x.1, rect(r.l + 4.0, r.t + 23.0, r.r - r.l - 8.0, 15.0), 10.5, false, t.dim, Al::C);
                    }
                    Act::TrWhole => {
                        card(r, 12.0);
                        p.icon('\u{E740}', rect(r.l + 12.0, r.t + 22.0, 34.0, 34.0), 19.0, t.steel);
                        p.text("THE WHOLE SCREEN", rect(r.l + 54.0, r.t + 19.0, r.r - r.l - 110.0, 20.0), 14.0, true, t.text, Al::L);
                        p.text("Menus and quests too, until you switch it off", rect(r.l + 54.0, r.t + 40.0, r.r - r.l - 104.0, 18.0), 11.5, false, t.dim, Al::L);
                        switch(r, crate::tr::whole());
                    }
                    Act::TrWho => {
                        card(r, 12.0);
                        p.icon('\u{E7F8}', rect(r.l + 12.0, r.t + 22.0, 34.0, 34.0), 20.0, t.steel);
                        p.text("TRANSLATOR", rect(r.l + 54.0, r.t + 19.0, r.r - r.l - 160.0, 20.0), 14.0, true, t.text, Al::L);
                        p.text("On this PC. No internet, no limit", rect(r.l + 54.0, r.t + 40.0, r.r - r.l - 160.0, 18.0), 11.5, false, t.dim, Al::L);
                    }
                    Act::TrInto => {
                        card(r, 12.0);
                        p.icon('\u{E774}', rect(r.l + 12.0, r.t + 7.0, 30.0, 30.0), 17.0, t.steel);
                        p.text(&format!("Into: {}", crate::tongues::now().name), rect(r.l + 54.0, r.t, r.r - r.l - 220.0, 44.0), 14.0, true, t.text, Al::L);
                        button(rect(r.r - 158.0, r.t + 7.0, 146.0, 30.0), if li.tongues { "CLOSE" } else { "OTHER LANGUAGE" }, false);
                    }
                    Act::Tongue(i) => {
                        let (me, here) = (*i == crate::tongues::at(), crate::tongues::here(*i));
                        card(r, 10.0);
                        if me { p.fill(r, 10.0, t.red.a(0.22)); p.stroke(r, 10.0, t.red, 1.4) }
                        p.text(crate::tongues::ALL[*i].name, rect(r.l + 12.0, r.t + 6.0, r.r - r.l - 40.0, 20.0), 13.0, true, t.text, Al::L);
                        let x = match crate::trget::getting() { convert::Get::Comes(n) if crate::trget::which() == *i => format!("{n} %"), _ if here => "On this PC".into(), _ => format!("{} MB", crate::tongues::size(*i)) };
                        p.text(&x, rect(r.l + 12.0, r.t + 25.0, r.r - r.l - 40.0, 16.0), 11.0, false, if here { t.steel } else { t.dim }, Al::L);
                    }
                    Act::TongueDrop(_) => p.icon('\u{E74D}', r, 12.0, t.dim),
                    Act::TrMore => button(r, "FONT, SIZE, COLOURS, PLACE, SPEED, KEYS   \u{203A}", false),
                    Act::TrGame(e) => {
                        card(r, 10.0);
                        let l = crate::tr::games(&s.dir).into_iter().find(|g| g.0 == *e).map_or([0; 3], |g| crate::tr::count(&g.1));
                        p.text(&self.tr_name(e), rect(r.l + 14.0, r.t + 5.0, r.r - r.l - 60.0, 19.0), 13.0, true, t.text, Al::L);
                        let x: Vec<String> = l.iter().zip(["Subtitles", "Answers", "Left out"]).filter(|x| *x.0 > 0).map(|(n, k)| format!("{k}: {n}")).collect();
                        p.text(&x.join("  \u{b7}  "), rect(r.l + 14.0, r.t + 24.0, r.r - r.l - 60.0, 16.0), 11.0, false, t.dim, Al::L);
                    }
                    Act::TrDrop(_) => p.icon('\u{E711}', r, 10.0, t.dim),
                    Act::TrWords => button(r, "WORDS", false),
                    Act::TrLine(i) => if let Some((a, b)) = tl.get(*i) {
                        card(r, 10.0);
                        let ha = self.g.para_height(a, 12.0, false, false, w - 32.0);
                        p.para(a, rect(r.l + 16.0, r.t + 8.0, w - 32.0, ha + 2.0), 12.0, false, t.dim, false);
                        p.para(b, Rect { l: r.l + 16.0, t: r.t + 12.0 + ha, r: r.r - 16.0, b: r.b }, 15.0, false, t.text, crate::ar::from_right(b));
                    }
                    Act::Drop => {
                        card(r, 14.0);
                        p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(0.20)), (1.0, t.steel.a(0.10))]);
                        p.stroke(r, 14.0, t.red.a(0.45), 1.2);
                        p.icon('\u{E8AB}', rect(r.l + 18.0, r.t + 20.0, 44.0, 44.0), 28.0, t.red);
                        p.text("DROP FILES HERE", rect(r.l + 76.0, r.t + 19.0, r.r - r.l - 90.0, 24.0), 17.0, true, t.text, Al::L);
                        p.text("Or click to pick them. Pictures, GIFs, sound and video", rect(r.l + 76.0, r.t + 44.0, r.r - r.l - 90.0, 18.0), 12.0, false, t.dim, Al::L);
                    }
                    Act::Pick(i) => if let Some(f) = cp.get(*i) {
                        card(r, 9.0);
                        p.icon(KINDS[convert::kind(f).unwrap_or(0)].glyph, rect(r.l + 6.0, r.t, 30.0, h), 14.0, t.steel);
                        p.text(&convert::name(f), rect(r.l + 40.0, r.t, r.r - r.l - 78.0, h), 12.5, true, t.text, Al::L);
                    }
                    Act::Unpick(_) => p.icon('\u{E711}', r, 10.0, t.dim),
                    Act::Clear(_) | Act::Tidy => button(r, "CLEAR", false),
                    Act::To(_, x) => button(r, &x.to_uppercase(), true),
                    Act::Conv(i) => if let Some(j) = cj.get(*i) {
                        use convert::State as S;
                        card(r, 10.0);
                        p.icon(match j.state { S::Done(_) => '\u{E73E}', S::Failed(_) => '\u{E7BA}', _ => KINDS[convert::kind(&j.from).unwrap_or(0)].glyph }, rect(r.l + 8.0, r.t, 32.0, h), 15.0, if matches!(j.state, S::Failed(_)) { t.red } else { t.steel });
                        let tw = r.r - r.l - 170.0;
                        let (a, b) = match &j.state {
                            S::Done(n) => (convert::name(n), std::fs::metadata(n).map_or("not there any more".into(), |m| updates::big(m.len()))),
                            S::Failed(x) => (convert::name(&j.from), x.clone()),
                            S::Waits => (convert::name(&j.from), format!("{}  \u{b7}  waits", j.to.to_uppercase())),
                            S::Works => (convert::name(&j.from), if j.part > 0.0 { format!("{}  \u{b7}  {:.0}%", j.to.to_uppercase(), j.part * 100.0) } else { format!("{}  \u{b7}  working...", j.to.to_uppercase()) }),
                        };
                        p.text(&a, rect(r.l + 46.0, r.t + 7.0, tw, 19.0), 13.0, true, t.text, Al::L);
                        p.text(&b, rect(r.l + 46.0, r.t + 25.0, tw, 16.0), 11.5, false, if matches!(j.state, S::Failed(_)) { t.red } else { t.dim }, Al::L);
                        if j.state == S::Works {
                            let b = rect(r.l + 46.0, r.b - 7.0, tw, 3.0);
                            p.fill(b, 1.5, WHITE.a(0.10));
                            p.fill(rect(b.l, b.t, (tw * j.part).max(3.0), 3.0), 1.5, t.red);
                        }
                    }
                    Act::ConvGo(i) => if let Some(j) = cj.get(*i) {
                        button(r, match j.state { convert::State::Done(_) => "OPEN FOLDER", convert::State::Failed(_) => "TRY AGAIN", convert::State::Waits => "REMOVE", _ => "STOP" }, false)
                    }
                    Act::Tip(x, go) => {
                        p.fill(r, 10.0, t.bg.a(0.42));
                        p.fill(r, 10.0, t.red.a(0.13));
                        p.icon('\u{E7BA}', rect(r.l + 8.0, r.t, 22.0, h), 13.0, t.red);
                        p.text(x, rect(r.l + 38.0, r.t, r.r - r.l - if go.is_empty() { 48.0 } else { 110.0 }, h), 12.5, false, t.text, Al::L);
                        if !go.is_empty() { p.text("SHOW ME  \u{203A}", rect(r.r - 92.0, r.t, 80.0, h), 11.5, true, t.red, Al::R) }
                    }
                    Act::Jump(i) => {
                        let (name, glyph, sub) = PARTS[*i];
                        card(r, 12.0);
                        let b = rect(r.l + 14.0, r.t + 16.0, 42.0, 42.0);
                        p.gradient(b, 11.0, (b.l, b.t), (b.r, b.b), &[(0.0, t.red.a(0.34)), (1.0, t.steel.a(0.14))]);
                        p.icon(glyph, b, 18.0, t.text);
                        let f = &li.tune;
                        let (said, calls) = match i {
                            1 if !f.looked => ("counting...".into(), false),
                            1 if go.2 == 0 => ("Nothing to clean".into(), false),
                            1 => (format!("{} can go", updates::big(go.2)), true),
                            2 => { let n = best.2 - best.0.len() - best.1.len(); (format!("{n} of {} safe switches on", best.2), n < best.2) }
                            3 => { let n = f.apps.as_ref().map_or(0, Vec::len); (format!("{} start with Windows{}", f.boots.iter().filter(|b| b.on).count(), if n > 0 { format!("  \u{b7}  {n} extra apps") } else { String::new() }), false) }
                            _ => ("Now and then, or when something is wrong".into(), false),
                        };
                        let tw = r.r - r.l - 100.0;
                        p.text(name, rect(r.l + 68.0, r.t + 10.0, tw, 20.0), 15.0, true, t.text, Al::L);
                        p.text(&said, rect(r.l + 68.0, r.t + 30.0, tw, 17.0), 12.5, true, if calls { t.red } else { t.steel }, Al::L);
                        p.text(sub, rect(r.l + 68.0, r.t + 47.0, tw, 16.0), 11.5, false, t.dim, Al::L);
                        p.icon('\u{E76C}', rect(r.r - 30.0, r.t, 20.0, h), 12.0, t.dim);
                    }
                    Act::Checked => {
                        card(r, 10.0);
                        p.icon('\u{E73E}', rect(r.l + 10.0, r.t + 4.0, 26.0, 28.0), 13.0, safe::GREEN());
                        p.text(&format!("Checked for this PC: {}", safe::says(&pc)), rect(r.l + 40.0, r.t, r.r - r.l - 50.0, 36.0), 12.5, true, t.text, Al::L);
                        let mut x = r.r - 14.0;
                        if r.r - r.l > 620.0 { for (c, s) in [(safe::RED(), "not for this PC"), (safe::ORANGE(), "read first"), (safe::GREEN(), "no mark = safe")] { // what the colours mean
                            x -= self.g.width(s, 11.5, false) + 2.0;
                            p.text(s, rect(x, r.t, r.r - x, 36.0), 11.5, false, t.dim, Al::L);
                            x -= 14.0;
                            p.fill(rect(x, r.t + 14.0, 8.0, 8.0), 4.0, c);
                            x -= 14.0;
                        } }
                        if h > 40.0 { p.text(&format!("Switched on by you here: {}", did), rect(r.l + 40.0, r.t + 36.0, r.r - r.l - 264.0, 22.0), 12.0, false, t.dim, Al::L) }
                    }
                    Act::PutBack => button(r, "PUT ALL OF THEM BACK", false),
                    Act::Best => {
                        let (left, n) = (best.0.len() + best.1.len(), best.2);
                        let part = (n - left) as f32 / n.max(1) as f32;
                        p.fill(r, 12.0, t.bg.a(0.45));
                        p.gradient(r, 12.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.red.a(0.24)), (1.0, t.steel.a(0.08))]);
                        p.stroke(r, 12.0, t.red.a(0.35), 1.0);
                        p.ring(r.l + 34.0, r.t + 31.0, 20.0, 4.5, 1.0, WHITE.a(0.10));
                        if part > 0.0 { p.ring(r.l + 34.0, r.t + 31.0, 20.0, 4.5, part, t.red) }
                        p.text(&format!("{}", n - left), rect(r.l + 14.0, r.t + 11.0, 40.0, 40.0), 15.0, true, t.text, Al::C);
                        let wait = li.tune.work.is_some();
                        let end = if left > 0 || wait { 170.0 } else { 20.0 };
                        p.text(if left == 0 { "THIS PC IS OPTIMIZED" } else { "OPTIMIZE THIS PC" }, rect(r.l + 68.0, r.t + 10.0, r.r - r.l - 68.0 - end, 22.0), 16.0, true, t.text, Al::L);
                        p.text(&if left == 0 { format!("All {n} switches that are safe here are on") } else { format!("{} of {n} safe switches are on. Each one can go back", n - left) }, rect(r.l + 68.0, r.t + 33.0, r.r - r.l - 68.0 - end, 17.0), 12.0, false, t.dim, Al::L);
                        if left > 0 || wait { button(rect(r.r - 156.0, r.t + 15.0, 142.0, 32.0), if wait { "WORKING..." } else { "TURN ON SAFE ONES" }, !wait) }
                    }
                    Act::Deep(i) => {
                        card(r, 10.0);
                        p.icon('\u{E83D}', rect(r.l + 10.0, r.t, 22.0, h), 13.0, t.steel);
                        mark(r, 40.0, 56.0 + ie, DEEP[*i].0, DEEP[*i].1, &format!("d{i}"));
                        switch(r, deep::deep(*i));
                    }
                    Act::Job(i) => {
                        let j = &JOBS[*i];
                        card(r, 10.0);
                        p.icon(j.2, rect(r.l + 8.0, r.t, 30.0, h), 16.0, t.steel);
                        let (now, said) = (li.tune.work == Some(*i), &li.tune.said[*i]);
                        if !now && said.is_empty() { mark(r, 46.0, 92.0 + ie, j.0, j.1, &format!("b{i}")) } else { two(r, 46.0, 92.0 + ie, j.0, if now { "Use the PC as always" } else { said }, t.text) }
                        if !now && !said.is_empty() { p.fill(rect(r.l + 2.0, r.t + 14.0, 3.0, h - 28.0), 1.5, t.red) }
                        button(rect(r.r - 84.0, r.t + 10.0, 74.0, 28.0), if now { "WORKS..." } else { "START" }, !now && li.tune.work.is_none());
                    }
                    Act::Bloat(i) => { if let Some(a) = li.tune.apps.as_ref().and_then(|l| l.get(*i)) {
                        card(r, 10.0);
                        if let Some(w) = safe::app(&a.0) { flag(r, &w); p.text(&a.1, rect(r.l + 14.0, r.t + 6.0, r.r - r.l - 110.0, 19.0), 13.0, true, t.text, Al::L); p.text(w.short, rect(r.l + 14.0, r.t + 25.0, r.r - r.l - 110.0, 16.0), 11.5, false, w.color(), Al::L) }
                        else { p.text(&a.1, rect(r.l + 14.0, r.t, r.r - r.l - 110.0, h), 13.0, true, t.text, Al::L) }
                        button(rect(r.r - 88.0, r.t + 10.0, 78.0, 28.0), "REMOVE", false) } }
                    Act::BloatAll => button(r, "REMOVE ALL", true),
                    Act::Tweak(i) => { card(r, 10.0); mark(r, 14.0, 62.0 + ie, TWEAKS[*i].0, TWEAKS[*i].1, &format!("t{i}")); switch(r, if *i == 0 { s.on("boost") } else { tune::tweak(*i) }) }
                    Act::Boot(i) => {
                        let b = &li.tune.boots[*i];
                        card(r, 10.0);
                        let pc = b.from == tune::From::Everyone;
                        two(r, 14.0, 62.0, &b.name, &if pc { format!("{}  \u{b7}  only Windows can change it", b.file) } else { b.file.clone() }, if b.on { t.text } else { t.dim });
                        if let Some(w) = safe::boot(&b.name, &b.file) { flag(r, &w) }
                        if pc { p.fill(rect(r.r - 24.0, r.t + h / 2.0 - 4.0, 8.0, 8.0), 4.0, if b.on { t.red } else { WHITE.a(0.16) }) } else { switch(r, b.on) }
                    }
                    Act::Go(i) => { card(r, 10.0); p.icon(TOOLS[*i].2, rect(r.l + 6.0, r.t, 34.0, h), 15.0, t.steel); p.text(TOOLS[*i].0, rect(r.l + 46.0, r.t, r.r - r.l - 50.0, h), 12.5, true, t.text, Al::L) }
                    Act::Part(i) => {
                        let q = &li.parts[*i];
                        card(r, 12.0);
                        let b = rect(r.l + 12.0, r.t + 14.0, 42.0, 42.0);
                        p.gradient(b, 11.0, (b.l, b.t), (b.r, b.b), &[(0.0, t.red.a(0.34)), (1.0, t.steel.a(0.14))]);
                        if q.kind == "WINDOWS" { for (x, y) in [(-9.0, -9.0), (1.0, -9.0), (-9.0, 1.0), (1.0, 1.0)] { p.fill(rect(b.l + 21.0 + x, b.t + 21.0 + y, 8.0, 8.0), 0.5, t.text) } } else { p.icon(q.glyph, b, 19.0, t.text) }
                        let (x, tw) = (r.l + 66.0, r.r - r.l - 78.0);
                        p.text(q.kind, rect(x, r.t + 8.0, tw, 15.0), 10.5, true, t.red, Al::L);
                        p.text(&q.name, rect(x, r.t + 22.0, tw, 21.0), 15.0, true, t.text, Al::L);
                        p.text(&q.more, rect(x, r.t + 43.0, tw, 16.0), 11.5, false, t.dim, Al::L);
                        if let Some(f) = q.part {
                            p.fill(rect(x, r.b - 8.0, tw, 3.0), 1.5, WHITE.a(0.10));
                            p.fill(rect(x, r.b - 8.0, (tw * f).max(3.0), 3.0), 1.5, if f > 0.9 { t.red } else { t.steel });
                        }
                    }
                    Act::Copy => button(r, if li.copied { "\u{2713}  COPIED" } else { "COPY ALL AS TEXT" }, false),
                    Act::Fold(_) => {}
                }
            }
        });
        self.li.progs = Some(progs).filter(|p| !p.is_empty() || !rows.iter().any(|r| matches!(&r.1, Act::Note(n, _) if n.starts_with("Looking for"))));
        self.li.v.at(0.0, from * self.k);
    }
    /// An icon that is already a picture
    unsafe fn own_pic(&mut self, f: PathBuf, key: &str) {
        if !self.li.pics.contains_key(Path::new(key)) { if let Some(b) = self.g.load(&f.to_string_lossy()) { self.li.pics.insert(key.into(), b); } }
    }

    fn mine_save(&self) { self.s.write("mods.txt", &self.li.mine.text()) }
    unsafe fn fold(&mut self, key: String) {
        if !self.li.mine.open.remove(&key) { self.li.mine.open.insert(key); }
        self.mine_save();
        self.list_show();
    }
    pub fn prog(&self, i: usize) -> Option<&Prog> { self.li.progs.as_ref()?.get(i) }
    /// Switches these mods; what went wrong is said at the top.
    unsafe fn switch(&mut self, l: Vec<mods::Mod>) {
        self.li.note.clear();
        for m in l { if let Err(e) = mods::flip(&m, &self.s.dir.join("Mod Backups")) { self.li.note = format!("{}: {e}", m.name); break; } }
        if !self.li.note.is_empty() { self.scroll.to = 0.0; self.list_show() }
        self.list_load();
    }
    /// Another language for the translation: it comes first when it is not here
    unsafe fn tongue(&mut self, i: usize) {
        let (here, comes) = (crate::tongues::here(i), matches!(crate::trget::getting(), convert::Get::Comes(_)));
        if !here && comes { if crate::trget::which() != i { self.li.note = "One language is still coming. Then the next".into() } return self.list_show(); }
        self.play(Ev::Tab);
        let was = crate::tr::on() || self.li.again;
        if crate::tr::on() { crate::tr::stop() }
        self.s.put("tr_lang", crate::tongues::ALL[i].id.into());
        crate::tongues::set(&self.s);
        self.li.again = was && !here;
        if !here { crate::trget::fetch(i) } else if was { self.tr_switch(true) }
        self.list_show()
    }
    pub unsafe fn sure(&self, t: &str) -> bool {
        if let Some(d) = tune::test() { return fs::write(d.join(r"fake\asked.txt"), t).is_ok(); } // a test shows no window
        MessageBoxW(self.h, crate::ar::wide(t).as_ptr(), crate::ar::wide("Duskayde").as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND | crate::ar::side()) == IDYES
    }
    pub unsafe fn list_click(&mut self, i: usize) {
        let Some((_, a)) = self.li.row(i).cloned() else { return };
        match a {
            Act::Prog(i) => { let Some(k) = self.prog(i).map(|p| p.id.clone()) else { return }; self.fold(k) }
            Act::Group(i, j) => { let Some(k) = self.prog(i).map(|p| format!("{}/{}", p.id, p.groups[j].name)) else { return }; self.fold(k) }
            Act::Open(i) => {
                let Some(p) = self.prog(i).cloned() else { return };
                let app = p.file.as_ref().and_then(|f| self.s.apps("Mods").into_iter().chain(self.s.apps("Vault")).find(|a| a.file == *f));
                match app { Some(a) => self.launch_app(&a), None => shell::run(&p.exe.to_string_lossy()) }
            }
            Act::Mod(i, j, k) => {
                let Some(m) = self.prog(i).map(|p| p.groups[j].mods[k].clone()) else { return };
                self.play(if m.on { Ev::Off } else { Ev::On });
                self.switch(vec![m]);
            }
            Act::Tool(i) => { let a = self.li.tools[i].clone(); self.launch_app(&a) }
            Act::File(i) => { let f = &self.li.files[i]; if !f.coming { shell::run(&f.path.to_string_lossy()) } }
            Act::Where(i) => shell::show_in_folder(&self.li.files[i].path),
            Act::Folder => shell::run(&updates::downloads().to_string_lossy()),
            Act::Junk(i) => { let v = !self.ticked(i); self.play(if v { Ev::On } else { Ev::Off }); self.s.put(JUNK[i].0, (v as u8).to_string()); self.list_show() }
            Act::Clean => {
                let (l, c, n) = self.to_clean();
                if n == 0 || self.li.tune.busy { return; }
                let f = &self.li.tune;
                let what = l.iter().map(|i| (JUNK[*i].1.to_string(), f.junk[*i])).chain(c.iter().map(|i| (f.caches[*i].name.clone(), f.caches[*i].size))).map(|x| format!("{}:  {}", x.0, updates::big(x.1))).collect::<Vec<_>>().join("\n");
                let ids = c.iter().map(|i| f.caches[*i].id.clone()).collect();
                if self.sure(&format!("Delete {} now?\n\n{what}\n\nThis can't be undone. Files a program uses right now stay.", updates::big(n))) { tune::clean(l, ids) }
            }
            Act::Again => tune::look(),
            Act::Cache(i) => {
                let c = self.li.tune.caches[i].clone();
                if c.open || c.size == 0 { return; }
                let on = !self.cache_ticked(i);
                self.play(if on { Ev::On } else { Ev::Off });
                let mut l: Vec<String> = self.s.text("cc").split('|').filter(|x| x.len() > 1 && x.get(1..) != Some(&c.id)).map(Into::into).collect();
                l.push(format!("{}{}", if on { '+' } else { '-' }, c.id));
                self.s.put("cc", l.join("|"));
                self.list_show();
            }
            Act::Jump(i) => self.list_part(i),
            Act::Info(k) => {
                let open = self.li.info != Some(k);
                self.play(if open { Ev::On } else { Ev::Off });
                self.li.info = open.then_some(k);
                self.list_show();
            }
            Act::Lang(ar) => { self.play(Ev::Tab); self.s.put("opt_lang", if ar { "ar" } else { "en" }.to_string()); self.list_show() }
            Act::Explain(_) | Act::TrWho | Act::TrGame(_) => {}
            Act::TrKind(k) => { self.play(Ev::Tab); if !self.places_ask(k) { self.li.note = "Open your game first, then come back here".into(); self.scroll.to = 0.0; self.list_show() } }
            Act::TrWhole => { if !crate::tr::on() { self.tr_switch(true) } let w = crate::tr::flip_whole(); self.play(if w { Ev::On } else { Ev::Off }); self.list_show() }
            Act::TrBack => { if !self.s.on("tr") { self.s.flip("tr") } self.play(Ev::On); self.keep_keys(); self.panel_on(); self.set_redraw(); self.list_show() }
            Act::TrMore => { self.play(Ev::Open); self.settings(15) }
            Act::TrDrop(e) => if self.sure(&format!("Forget the places of {}?\n\nThe game itself is not touched. You can draw them again.", self.tr_name(&e))) {
                crate::tr::places_put(&self.s.dir, &e, &[]);
                if self.tr_seen.as_ref().is_some_and(|g| g.exe == e) { self.tr_places.clear() }
                self.play(Ev::Off);
                self.list_show();
            }
            Act::TrSmart => { self.s.flip("tr_smart"); self.play(if self.s.on("tr_smart") { Ev::On } else { Ev::Off }); crate::tr::pace(&self.s); self.list_show() }
            Act::Mic(m) => self.mic_click(m),
            Act::Hear(m) => self.hear_click(m),
            Act::Move(m) => self.move_click(m),
            Act::TrInto => { self.li.tongues = !self.li.tongues; self.play(Ev::Tab); self.list_show() }
            Act::Tongue(i) => self.tongue(i),
            Act::TongueDrop(i) => {
                let t = &crate::tongues::ALL[i];
                if self.sure(&format!("Take {} off this PC?\n\nThat gives you {} MB back. You can download it again.", t.name, crate::tongues::size(i))) { let ok = crate::tongues::forget(i); if !ok { self.li.note = "It could not be deleted".into() } self.play(Ev::Off) }
                self.list_show()
            }
            Act::TrGo => self.tr_switch(!crate::tr::on()),
            Act::TrPut => if self.places_ask(0) {} else { self.li.note = "Open your game first, then come back here".into(); self.list_show() },
            Act::TrWords => { self.play(Ev::On); shell::run(&crate::tr::words_file(&self.s.dir).to_string_lossy()) }
            Act::TrLine(i) => if let Some((a, b)) = crate::tr::last().get(i) { self.play(Ev::On); shell::copy(self.h, &format!("{a}\r\n{b}")); }
            Act::Get if self.tab == TRANS => { self.play(Ev::On); crate::trget::fetch(crate::tongues::at()); self.list_show() }
            Act::Get => { self.play(Ev::On); convert::fetch(self.s.on("conv_menu")); self.list_show() }
            Act::Drop => {
                let all = KINDS.iter().flat_map(|k| k.takes).map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
                let l = shell::pick_of(self.h, &format!("Pictures, sound and video\0{all}\0"), "Files to convert");
                if !l.is_empty() { self.conv_pick(l) }
            }
            Act::Unpick(i) => { convert::unpick(i); self.play(Ev::Off); self.list_show() }
            Act::Clear(k) => { convert::unpick_kind(k); self.play(Ev::Off); self.list_show() }
            Act::To(k, to) => { self.play(Ev::On); convert::go(k, to); self.list_show() }
            Act::Conv(i) => if let Some(convert::State::Done(f)) = convert::jobs().get(i).map(|j| j.state.clone()) { if f.is_file() { shell::run(&f.to_string_lossy()) } }
            Act::ConvGo(i) => {
                let Some(j) = convert::jobs().get(i).cloned() else { return };
                match &j.state { convert::State::Done(f) => shell::show_in_folder(f), convert::State::Failed(_) => convert::again(j.id), _ => convert::stop(j.id) }
                self.list_show();
            }
            Act::Tidy => { convert::tidy(); self.play(Ev::Off); self.list_show() }
            Act::Tip(_, go) => if go == "clean" { self.list_part(1) } else if !go.is_empty() { shell::run(go) },
            Act::Ram => self.list_show(), // the numbers of this moment
            Act::RamGo(all) => {
                if self.li.tune.work.is_some() { return; }
                self.play(Ev::On);
                tune::ram(all, crate::game::busy(&self.s));
            }
            Act::Checked => {}
            Act::PutBack => {
                let l = self.did();
                if l.is_empty() || self.li.tune.work.is_some() { return; }
                let n = |x: &String| x[1..].parse::<usize>().unwrap_or(0);
                let names = l.iter().map(|x| if x.starts_with('t') { TWEAKS[n(x)].0 } else { DEEP[n(x)].0 }).collect::<Vec<_>>().join("\n");
                if !self.sure(&format!("Put these back?\n\n{names}\n\nThey go back to Windows' own setting.")) { return; }
                self.play(Ev::Off);
                for x in l.iter().filter(|x| x.starts_with('t')) { let i = n(x); if i == 0 { self.s.flip("boost"); extras::boost(&self.s.dir, false); } else { tune::tweak_set(i, false); } self.did_put(x, false) }
                let d: Vec<String> = l.iter().filter(|x| x.starts_with('d')).map(|x| format!("off:{}", n(x))).collect(); // they stay in the list until Windows has done it
                if !d.is_empty() { tune::work(tune::WAIT, d.join(",")) }
                self.set_layout();
                self.list_show();
            }
            Act::Best => {
                let (mine, deep, _) = self.to_tune();
                if mine.len() + deep.len() == 0 || self.li.tune.work.is_some() { return; }
                let names = mine.iter().map(|i| TWEAKS[*i].0).chain(deep.iter().map(|i| DEEP[*i].0)).collect::<Vec<_>>().join("\n");
                if !self.sure(&format!("Turn these on?\n\n{names}\n\nEach one can be switched back here.{}", if deep.is_empty() { "" } else { " For some of them Windows asks for your permission." })) { return; }
                self.play(Ev::On);
                for k in mine.iter().map(|i| format!("t{i}")).chain(deep.iter().map(|i| format!("d{i}"))) { self.did_put(&k, true) }
                for i in mine { if i == 0 { self.s.flip("boost") } else { tune::tweak_set(i, true); } }
                if !deep.is_empty() { tune::work(tune::WAIT, deep.iter().map(|i| format!("on:{i}")).collect::<Vec<_>>().join(",")) }
                self.set_layout();
                self.list_show();
            }
            Act::Deep(i) => {
                if self.li.tune.work.is_some() { return; }
                let on = !deep::deep(i);
                if on && !self.marked(safe::warn(&format!("d{i}"), &safe::me()), DEEP[i].0, "Switch it on anyway?") { return; }
                self.did_put(&format!("d{i}"), on);
                self.play(if on { Ev::On } else { Ev::Off });
                tune::work(tune::WAIT, format!("{}:{i}", if on { "on" } else { "off" }));
            }
            Act::Job(i) => {
                if self.li.tune.work.is_some() { return; }
                let w = safe::warn(&format!("b{i}"), &safe::me());
                if w.is_some_and(|w| w.red) && !self.marked(w, JOBS[i].0, "Start it anyway?") { return; }
                if i == 0 && !self.sure("Start the deep clean of Windows?\n\nIt throws out downloaded and replaced Windows updates and old files of Windows' own Temp folder. Updates you have now can then no longer be uninstalled.\n\nIt takes some minutes. You can go on using the PC.") { return; }
                tune::work(i, if JOBS[i].3 { format!("do:{i}") } else { String::new() });
            }
            Act::Bloat(_) | Act::BloatAll => {
                let Some(l) = self.li.tune.apps.clone() else { return };
                let l: Vec<(String, String)> = if let Act::Bloat(i) = a { l.into_iter().skip(i).take(1).collect() } else { l.into_iter().filter(|x| safe::app(&x.0).is_none()).collect() };
                if l.is_empty() || self.li.tune.work.is_some() { return; }
                let note = if let [x] = &l[..] { safe::app(&x.0).map_or(String::new(), |w| format!("\n\n{}\n\n{}", w.en, w.ar)) } else { String::new() };
                if self.sure(&format!("Remove from this PC?\n\n{}{note}\n\nYou can get most of them again from the Microsoft Store.", l.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join("\n"))) { tune::remove(l.into_iter().map(|x| x.0).collect()) }
            }
            Act::Tweak(i) => {
                let on = !self.tweaked(i);
                if on && !self.marked(safe::warn(&format!("t{i}"), &safe::me()), TWEAKS[i].0, "Switch it on anyway?") { return; }
                self.did_put(&format!("t{i}"), on);
                self.play(if if i == 0 { self.s.on("boost") } else { tune::tweak(i) } { Ev::Off } else { Ev::On });
                if i == 0 { self.s.flip("boost"); if !self.s.on("boost") { extras::boost(&self.s.dir, false); } self.set_layout() }
                else if !tune::tweak_set(i, !tune::tweak(i)) { self.li.note = "Windows did not allow it".into() }
                self.list_show();
            }
            Act::Boot(i) => {
                let b = self.li.tune.boots[i].clone();
                if b.from == tune::From::Everyone { shell::run("ms-settings:startupapps"); return; }
                if b.on && !self.marked(safe::boot(&b.name, &b.file), &b.name, "Stop it from starting with Windows anyway?") { return; }
                self.play(if b.on { Ev::Off } else { Ev::On });
                if !tune::boot_flip(&b) { self.li.note = "Windows did not allow it".into() }
                self.li.tune = tune::all();
                self.list_show();
            }
            Act::Go(i) => shell::run(TOOLS[i].1),
            Act::Part(_) | Act::Copy => {
                let t = if let Act::Part(i) = a { pc::text(&self.li.parts[i..=i]) } else { pc::text(&self.li.parts) };
                self.li.copied = shell::copy(self.h, &t) && a == Act::Copy;
                self.list_show();
            }
            Act::Check => updates::look(&self.s.dir),
            Act::Up(i) => { let u = &self.li.ups.l[i]; if matches!(u.state, State::Ready | State::Failed(_)) { updates::install(&self.s.dir, vec![u.id.clone()]) } }
            Act::UpAll => {
                let l: Vec<&updates::Up> = self.shown_ups().into_iter().map(|i| &self.li.ups.l[i]).filter(|u| matches!(u.state, State::Ready | State::Failed(_))).collect();
                let ids = l.iter().map(|u| u.id.clone()).collect();
                let t = format!("Update all {} now?\n\n{}", l.len(), l.iter().map(|u| u.name.as_str()).collect::<Vec<_>>().join("\n"));
                if MessageBoxW(self.h, crate::ar::wide(&t).as_ptr(), crate::ar::wide("Duskayde").as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND | crate::ar::side()) == IDYES { updates::install(&self.s.dir, ids) }
            }
            _ => {}
        }
    }

    /// Program: one place up or down
    pub unsafe fn prog_move(&mut self, i: usize, up: bool) {
        let Some(l) = &mut self.li.progs else { return };
        let j = if up { i.wrapping_sub(1) } else { i + 1 };
        if j >= l.len() { return; }
        l.swap(i, j);
        self.li.mine.order = l.iter().map(|p| p.id.clone()).collect();
        self.mine_save();
        self.list_show();
    }
    pub unsafe fn prog_hide(&mut self, key: String) {
        if !self.li.mine.hide.remove(&key) { self.li.mine.hide.insert(key); }
        self.mine_save();
        self.list_show();
    }
    /// The folder where a program keeps its mods
    pub unsafe fn prog_folder(&mut self, file: &str) {
        if self.li.mine.folder.remove(file).is_none() {
            let Some(d) = shell::pick_folder(self.h, "The folder with the mods of this program. Duskayde shows everything in it as a mod.") else { return };
            self.li.mine.folder.insert(file.into(), d);
        }
        self.mine_save();
        self.list_load();
    }
    pub fn has_hidden(&self) -> Option<String> { let n = self.hides(); (self.listed() && n > 0).then(|| if self.li.every { "Hide the hidden ones again".into() } else { format!("Show hidden ({n})") }) }
    pub unsafe fn show_hidden(&mut self) { self.li.every = !self.li.every; self.list_show() }

    /// Right click on a line. False = nothing of ours, the usual menu.
    pub unsafe fn list_menu(&mut self, a: Act) -> bool {
        if let Act::Mic(m) = a { self.mic_menu(m); return true; }
        if let Act::Hear(m) = a { self.hear_menu(m); return true; }
        let mut l: Vec<&str> = vec![];
        let (mut m, mut key) = (None, String::new());
        let (mut file, mut all) = (PathBuf::new(), vec![]); // what was under the mouse: the list goes on while the menu is open
        match a {
            Act::Mod(i, j, k) => {
                let Some(p) = self.prog(i) else { return true };
                let g = &p.groups[j];
                let x = g.mods[k].clone();
                key = format!("{}/{}/{}/{}", p.id, g.name, x.sub, x.name);
                l = vec![if matches!(x.how, How::Ask) { "" } else if x.on { "Turn off" } else { "Turn on" }, "Open its folder", if x.web.starts_with("http") { "Its web page" } else { "" }, if self.li.mine.hide.contains(&key) { "Show in the list" } else { "Hide from the list" }];
                m = Some(x);
            }
            Act::Group(i, j) => {
                let Some(p) = self.prog(i) else { return true };
                key = format!("{}/{}", p.id, p.groups[j].name);
                l = if matches!(p.groups[j].mods[0].how, How::Ask) { vec!["", ""] } else { vec!["Turn all on", "Turn all off"] };
                all = p.groups[j].mods.clone();
                l.push(if self.li.mine.hide.contains(&key) { "Show in the list" } else { "Hide from the list" });
            }
            Act::File(i) | Act::Where(i) => { let Some(f) = self.li.files.get(i) else { return true }; file = f.path.clone(); l = vec!["Open", "Show in folder", "To the Recycle Bin"] }
            Act::Up(i) => { key = self.li.ups.l[i].id.clone(); l = vec!["Update", if self.s.text("up_hide").split('|').any(|x| x == key) { "Show this update" } else { "Hide this update" }] }
            _ => return false,
        }
        let mn = CreatePopupMenu();
        for (i, t) in l.iter().enumerate().filter(|x| !x.1.is_empty()) { AppendMenuW(mn, MF_STRING, i + 1, crate::ar::wide(t).as_ptr()); }
        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(self.h);
        let c = TrackPopupMenu(mn, TPM_RETURNCMD, pt.x, pt.y, 0, self.h, null());
        DestroyMenu(mn);
        match (a, c) {
            (_, 0) => {}
            (Act::Mod(..), 1) => self.switch(m.into_iter().collect()),
            (Act::Mod(..), 2) => { let d = m.unwrap().dir; shell::run(&if d.is_dir() { d } else { d.parent().unwrap_or(&d).into() }.to_string_lossy()) }
            (Act::Mod(..), 3) => shell::run(&m.unwrap().web),
            (Act::Mod(..), _) | (Act::Group(..), 3) => self.prog_hide(key),
            (Act::Group(..), c) => self.switch(all.into_iter().filter(|m| m.on != (c == 1)).collect()),
            (Act::File(_) | Act::Where(_), c) => {
                let f = file;
                match c { 1 => shell::run(&f.to_string_lossy()), 2 => shell::show_in_folder(&f), _ => { updates::bin(self.h, &f); self.files_look(); self.list_show() } }
            }
            (Act::Up(_), 1) => updates::install(&self.s.dir, vec![key]),
            (Act::Up(_), _) => {
                let mut h: Vec<String> = self.s.text("up_hide").split('|').filter(|x| !x.is_empty()).map(Into::into).collect();
                if let Some(i) = h.iter().position(|x| *x == key) { h.remove(i); } else { h.push(key) }
                self.s.put("up_hide", h.join("|"));
                self.list_show();
            }
            _ => {}
        }
        true
    }
}
/// Text on this colour: dark on a light one
pub fn ink(c: Color) -> Color { if c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11 > 0.62 { Color(0.05, 0.05, 0.08, 1.0) } else { WHITE } }

/// Which explanation belongs to a card
fn explain_key(a: &Act) -> Option<&'static str> {
    const J: [&str; 4] = ["j0", "j1", "j2", "j3"];
    const T: [&str; 9] = ["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8"];
    const D: [&str; 5] = ["d0", "d1", "d2", "d3", "d4"];
    const B: [&str; 4] = ["b0", "b1", "b2", "b3"];
    match a { Act::Junk(i) => J.get(*i), Act::Tweak(i) => T.get(*i), Act::Deep(i) => D.get(*i), Act::Job(i) => B.get(*i), _ => None }.copied()
}
/// The name an explanation has on top
fn explain_name(k: &str) -> &'static str {
    let n = |s: &str| s[1..].parse::<usize>().unwrap_or(0);
    match k.as_bytes().first() {
        _ if k == "cache" => "CACHE OF PROGRAMS",
        _ if k == "ram" => "MEMORY (RAM)",
        _ if k == "boot" => "STARTS WITH WINDOWS",
        _ if k == "bloat" => "EXTRA APPS OF WINDOWS",
        Some(b'j') => JUNK[n(k)].1,
        Some(b't') => TWEAKS[n(k)].0,
        Some(b'd') => DEEP[n(k)].0,
        Some(b'b') => JOBS[n(k)].0,
        _ => "",
    }
}
/// The little i on a card: left of its switch, its size or its button
fn info_button(r: Rect, k: &str) -> Rect {
    let end = match k.as_bytes()[0] { b'j' => 126.0, b'b' => 116.0, _ => 78.0 };
    rect(r.r - end, (r.t + r.b) / 2.0 - 12.0, 24.0, 24.0)
}
/// EN, Arabic and close, at the top right of the box
fn explain_buttons(r: Rect) -> [Rect; 3] {
    [rect(r.r - 160.0, r.t + 12.0, 44.0, 24.0), rect(r.r - 110.0, r.t + 12.0, 62.0, 24.0), rect(r.r - 40.0, r.t + 10.0, 28.0, 28.0)]
}
