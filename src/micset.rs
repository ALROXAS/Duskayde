//! MY PRESETS of the page MIC FILTER: filters of Duskayde that you kept, and text files for Equalizer APO from anywhere. One click or a key
//! goes from one to the other. A kept one never changes by itself: what you change in it is a new one, until you save it.
use crate::{dsp::{Set, MORE}, mic::{self, Kit, Mic, Want}, panel::*, sound::Ev, store::App};
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

/// All that makes a filter of Duskayde what it is
const PARTS: [&str; 13] = ["mic_set", "mic_base", "mic_made", "mic_tone", "mic_round", "mic_fix", "mic_smart", "mic_kind", "mic_far", "mic_noise", "mic_own", "mic_engine", "mic_heard"];
const LAST: &str = "_not saved"; // the one you had not saved when you went to another
#[derive(Clone, PartialEq, Debug)]
pub struct Row { pub name: String, pub what: What, pub sub: String, pub bad: bool }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { New, Open, Ours, Text } // New: nothing made yet; Open: made and not saved

// ---------------------------------------------------------------- text files for Equalizer APO
fn words(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into(),
        _ => match std::str::from_utf8(b) { Ok(s) => s.into(), _ => b.iter().map(|b| *b as char).collect() },
    }
}
pub fn read(f: &Path) -> Option<String> { if fs::metadata(f).ok()?.len() > 2 << 20 { return None; } Some(words(&fs::read(f).ok()?)) }
/// "Filter 3: ON ..." = ("filter", "ON ...")
fn order(l: &str) -> Option<(String, &str)> {
    let l = l.trim();
    if l.starts_with('#') { return None; }
    let (a, b) = l.split_once(':')?;
    let a = a.trim().to_lowercase();
    Some((if a.starts_with("filter") { "filter".into() } else { a }, b.trim()))
}
const KNOWN: [&str; 14] = ["preamp", "filter", "graphiceq", "vstplugin", "convolution", "delay", "copy", "channel", "loudnesscorrection", "eval", "if", "elseif", "else", "endif"];
const WORKS: usize = 7; // the first ones do something to the sound
fn near(p: &str) -> bool { !p.starts_with(r"\\") && !p.starts_with("//") } // nothing from another PC
/// The lines that are for a microphone, with the files they ask for in their place
struct Take { on: bool, devices: usize, mics: usize, all: bool, o: Vec<String>, gone: Vec<String> }
fn gather(t: &str, dir: &Path, m: Option<&Mic>, deep: u8, k: &mut Take) {
    for l in t.lines() {
        if l.trim().starts_with('#') { if k.on && !l.contains(sys!()) { k.o.push(l.trim_end().into()) } continue; }
        let Some((a, b)) = order(l) else { continue };
        match a.as_str() {
            "device" => {
                k.devices += 1;
                let low = b.to_lowercase();
                let mic = low == "all" || low.contains("microphone") || low.contains("mikrofon") || low.split_whitespace().any(|w| w == "mic" || w == "capture") || m.is_some_and(|m| mic::means(b, m));
                if mic && low != "all" { k.mics += 1 }
                k.on = mic || k.all;
            }
            "include" if k.on && deep > 0 => {
                if k.devices == 0 && b.eq_ignore_ascii_case("example.txt") { continue; } // the bass example of Equalizer APO
                match Some(dir.join(b)).filter(|_| near(b)).and_then(|f| Some((read(&f)?, f))) {
                    Some((t, f)) => gather(&t, f.parent().unwrap_or(dir), m, deep - 1, k),
                    None => k.gone.push(b.into()),
                }
            }
            "convolution" if k.on => { let f = dir.join(b); if near(b) && f.is_file() { k.o.push(format!("Convolution: {}", f.display())) } else { k.gone.push(b.into()) } }
            a if k.on && KNOWN.contains(&a) => k.o.push(l.trim().into()),
            _ => {}
        }
    }
}
/// The file of a plug-in in such a line
fn library(l: &str) -> Option<&str> {
    let i = l.to_ascii_lowercase().find("library")? + 7;
    let r = l[i..].trim_start();
    if let Some(r) = r.strip_prefix('"') { r.split('"').next() } else { r.split_whitespace().next() }
}
/// The text between quotes after ChunkData, as it was before it was packed
fn chunk(l: &str) -> Option<Vec<u8>> {
    let c = l.split_once("ChunkData")?.1.trim().trim_matches('"');
    const A: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut o, mut n, mut bits) = (vec![], 0u32, 0);
    for c in c.chars().take_while(|c| *c != '=') { n = n << 6 | A.find(c)? as u32; bits += 6; if bits >= 8 { bits -= 8; o.push((n >> bits) as u8); n &= (1 << bits) - 1 } }
    Some(o)
}
/// A text with RNNoise and ReaPlugs, for Duskayde Sound: the same numbers, done by our own parts. None = there is something else in it, or no plug-in at all
pub fn translate(t: &str) -> Option<Set> { let (s, any) = turned(t)?; if any { Some(s) } else { None } }
/// Any text whose every line our own parts can do, also one without a plug-in: to show it with sliders, and to go on from it
pub fn as_set(t: &str) -> Option<Set> { turned(t).map(|x| x.0) }
fn turned(t: &str) -> Option<(Set, bool)> {
    let db = |x: f32| 20.0 * x.max(1e-6).log10();
    // no shout guard: the text knows nothing of it, and it lets a leak of the headphones through while you talk
    let mut s = Set { pre: 0.0, cut: 20.0, clean: false, vad: 0.5, hold: 20.0, back: 0.0, gate: false, line: -50.0, down: -20.0, eq: vec![], even: false, over: -20.0, ratio: 2.0, up: 0.0, limit: false, loud: false, soft: 0.0, ess: MORE.0, att: MORE.1, rel: MORE.2 };
    let (mut late, mut any) = (false, false); // late: behind the leveler, there loudness is another number
    for l in t.lines() {
        let Some((a, b)) = order(l) else { continue };
        if a == "vstplugin" {
            any = true;
            let n = library(l)?.rsplit(['\\', '/']).next()?.to_lowercase();
            let get = |k: &str| l.split_once(&format!(" {k} ")).and_then(|x| x.1.split_whitespace().next()?.parse::<f32>().ok());
            if n.contains("rnnoise") {
                let x = String::from_utf8_lossy(&chunk(l)?).into_owned();
                let v = |k: &str| x.split_once(&format!("id=\"{k}\" value=\"")).and_then(|x| x.1.split('"').next()?.parse::<f32>().ok());
                (s.clean, s.vad, s.hold, s.back) = (true, v("vad_threshold")?, v("vad_grace_period")?.min(100.0), v("vad_retroactive_grace_period")?.min(10.0));
            } else if n.contains("reagate") { (s.gate, s.line, s.down) = (true, db(get("Thresh")?), db(get("Dry")?).max(-60.0)) }
            else if n.contains("reacomp") {
                let (over, ratio) = (db(get("Thresh")?), get("Ratio")? * 99.0 + 1.0);
                if over > -6.0 && ratio >= 10.0 { s.limit = true } else if s.even { return None } else { (s.even, s.over, s.ratio) = (true, over, ratio) }
                late = true;
            } else { return None }
        } else if !["preamp", "filter"].contains(&a.as_str()) { if a != "channel" || !b.eq_ignore_ascii_case("all") { return None } }
        else { for x in crate::eq::read(l).0 { match x {
            crate::eq::Step::Gain(g) => if late { s.up += g as f32 } else { s.pre += g as f32 },
            crate::eq::Step::Band(b) => match b.kind {
                crate::eq::Kind::HighPass => s.cut = s.cut.max(b.f as f32),
                crate::eq::Kind::Peak => s.eq.push(crate::dsp::band(crate::dsp::Kind::Peak, b.f as f32, b.g as f32, b.q as f32)),
                crate::eq::Kind::Low => s.eq.push(crate::dsp::band(crate::dsp::Kind::Low, b.f as f32, b.g as f32, b.q as f32)),
                crate::eq::Kind::High => s.eq.push(crate::dsp::band(crate::dsp::Kind::High, b.f as f32, b.g as f32, b.q as f32)),
                _ => return None,
            },
            _ => return None,
        } } if !crate::eq::read(l).1.is_empty() { return None } }
    }
    Some((Set::read(&s.save())?, any)) // only numbers our engine takes
}
/// Our own engine in it: then it is a filter of Duskayde
fn ours(l: &str) -> Option<Set> {
    if !library(l)?.contains(concat!(sys_low!(), "_mic_")) { return None; }
    Set::read(std::str::from_utf8(&chunk(l)?).ok()?)
}
pub enum Got { Text(String), Ours(Set) }
/// What the settings of Equalizer APO do for this microphone
pub fn of_config(t: &str, dir: &Path, m: &Mic) -> Option<Got> {
    let mut k = Take { on: true, devices: 0, mics: 0, all: false, o: vec![], gone: vec![] };
    gather(t, dir, Some(m), 5, &mut k);
    if !k.o.iter().any(|l| order(l).is_some_and(|x| KNOWN[..WORKS].contains(&x.0.as_str()))) { return None; }
    Some(match k.o.iter().find_map(|l| ours(l)) { Some(s) => Got::Ours(s), None => Got::Text(k.o.join("\r\n") + "\r\n") })
}
/// Reads a file from outside. The second: files it asks for that are not there
pub fn take(f: &Path, m: Option<&Mic>) -> Result<(Got, Vec<String>), &'static str> {
    let t = read(f).ok_or("This file could not be read")?;
    let dir = f.parent().unwrap_or(Path::new("."));
    let go = |all| { let mut k = Take { on: true, devices: 0, mics: 0, all, o: vec![], gone: vec![] }; gather(&t, dir, m, 5, &mut k); k };
    let works = |k: &Take| k.o.iter().any(|l| order(l).is_some_and(|x| KNOWN[..WORKS].contains(&x.0.as_str())));
    let mut k = go(false);
    if !works(&k) && k.devices == 1 { k = go(true) } // one device with another name: that is what it is about
    if !works(&k) { return Err(if k.devices > 0 { "Nothing in this file is for a microphone" } else if !k.gone.is_empty() { "It only asks for other files, and they are not beside it" } else { "This is no filter for Equalizer APO" }); }
    if let Some(s) = k.o.iter().find_map(|l| ours(l)) { return Ok((Got::Ours(s), k.gone)); }
    let n = |w: &str| k.o.iter().filter(|l| order(l).is_some_and(|x| x.0 == w)).count();
    if n("if") != n("endif") { return Err("Its IF and ENDIF do not fit together"); }
    Ok((Got::Text(k.o.join("\r\n") + "\r\n"), k.gone))
}
/// The same text as Equalizer APO gets it on this PC: plug-ins where they are here, nothing about other devices. The second: what is missing
pub fn live(t: &str, k: &Kit) -> (String, Vec<String>) {
    let (mut o, mut gone) = (vec![], vec![]);
    let pf = [std::env::var("ProgramFiles"), std::env::var("ProgramFiles(x86)")].map(|p| p.unwrap_or(r"C:\Program Files".into()));
    // only from places where not every program may put something: Windows runs it inside its sound
    let safe = |p: &Path| { let s = p.to_string_lossy().to_lowercase(); !s.contains("..") && pf.iter().map(PathBuf::from).chain(k.dir.clone()).chain(k.cfg.clone()).any(|d| s.starts_with(&format!("{}\\", d.to_string_lossy().to_lowercase()))) && p.is_file() };
    for l in t.lines() {
        let Some((a, b)) = order(l) else { if l.trim_start().starts_with('#') { o.push(l.to_string()) } continue };
        if !KNOWN.contains(&a.as_str()) { continue; }
        if a == "convolution" && !(near(b) && Path::new(b).is_file()) { gone.push(b.rsplit(['\\', '/']).next().unwrap_or(b).to_string()); continue; }
        if a != "vstplugin" { o.push(l.to_string()); continue; }
        let Some(p) = library(l) else { continue };
        let n = p.rsplit(['\\', '/']).next().unwrap_or(p);
        let low = n.to_lowercase();
        let here = [Some(PathBuf::from(p)).filter(|p| p.is_absolute()), k.dir.as_ref().map(|d| d.join("VSTPlugins").join(p)), if low.contains("rnnoise") { k.noise.clone() } else { None }, k.rea.as_ref().map(|d| d.join(n))].into_iter().flatten().find(|p| safe(p));
        match here { Some(h) => o.push(l.replacen(p, &h.to_string_lossy(), 1)), None => if !gone.contains(&n.to_string()) { gone.push(n.into()) } }
    }
    if o.iter().any(|l| order(l).is_some_and(|x| x.0 == "channel")) { o.push("Channel: all".into()) } // what comes after is for all of them again
    (o.join("\r\n") + "\r\n", gone)
}

// ---------------------------------------------------------------- where they are kept
fn fit(n: &str) -> String {
    let n: String = n.chars().map(|c| if c.is_control() || r#"<>:"/\|?*="#.contains(c) { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    n.trim_matches(['.', ' ', '_']).chars().take(40).collect::<String>().trim_end_matches(['.', ' ']).into()
}
pub struct Shelf(PathBuf);
impl Shelf {
    pub fn new(d: PathBuf) -> Shelf { Shelf(d) }
    /// Another name. None = it stays as it was
    pub fn rename(&self, old: &str, new: &str) -> Option<String> {
        let (text, new) = (self.has(old)?, fit(new));
        if new.is_empty() || new == old { return None; }
        let n = if new.eq_ignore_ascii_case(old) { new } else { self.free(&new) };
        fs::rename(self.file(old, text), self.file(&n, text)).is_ok().then_some(n)
    }
    /// Not deleted: into the folder Removed beside it
    pub fn away(&self, n: &str, text: bool) -> bool {
        let d = Shelf(self.0.join("Removed"));
        let _ = fs::create_dir_all(&d.0);
        fs::rename(self.file(n, text), d.file(&d.free(n), text)).is_ok()
    }
    pub fn auto_as(&self, w: &str) -> String { (1..).map(|i| format!("{w} {i}")).find(|n| self.has(n).is_none()).unwrap() }
    fn file(&self, n: &str, text: bool) -> PathBuf { self.0.join(format!("{n}.{}", if text { "txt" } else { "neon" })) }
    fn has(&self, n: &str) -> Option<bool> { if n.is_empty() { None } else if self.file(n, true).is_file() { Some(true) } else if self.file(n, false).is_file() { Some(false) } else { None } }
    /// A name nobody has yet
    pub fn free(&self, n: &str) -> String {
        let n = Some(fit(n)).filter(|n| !n.is_empty()).unwrap_or("PRESET".into());
        // Windows keeps a few names for itself
        let n = if ["con", "prn", "aux", "nul"].contains(&n.to_lowercase().as_str()) { format!("{n} 1") } else { n };
        (1..).map(|i| if i == 1 { n.clone() } else { format!("{n} {i}") }).find(|n| self.has(n).is_none()).unwrap()
    }
    fn auto(&self) -> String { self.auto_as("FILTER") }
    pub fn put(&self, n: &str, text: bool, t: &str) -> bool { let f = self.file(n, text); let new = f.with_extension("new"); fs::create_dir_all(&self.0).is_ok() && fs::write(&new, t).is_ok() && fs::rename(&new, &f).is_ok() }
    fn parts(&self, n: &str) -> Option<HashMap<String, String>> { Some(fs::read_to_string(self.file(n, false)).ok()?.lines().filter_map(|l| l.split_once('=')).filter(|x| PARTS.contains(&x.0)).map(|(a, b)| (a.into(), b.into())).collect()) }
    pub fn text(&self, n: &str) -> Option<String> { read(&self.file(n, true)) }
    pub fn names(&self) -> Vec<(String, bool)> {
        let mut l: Vec<_> = fs::read_dir(&self.0).into_iter().flatten().flatten().filter_map(|e| { let f = e.path(); let n = f.file_stem()?.to_str()?.to_string(); Some((n, match f.extension()?.to_str()? { "txt" => true, "neon" => false, _ => return None })) }).filter(|x| x.0 != LAST).collect();
        l.sort_by_key(|x| x.0.to_lowercase());
        l
    }
}
fn want(p: &HashMap<String, String>) -> Want { Want::read(&|k| p.get(k).cloned().unwrap_or_default()) }
fn says(w: &Want) -> String {
    format!("Duskayde  \u{b7}  {}", parts_of(&w.set(), w.engine))
}
fn parts_of(s: &Set, guard: bool) -> String {
    let l: Vec<&str> = [(s.clean, "noise remover"), (s.clean && s.loud && guard, "shout guard"), (s.gate, "gate"), (s.eq.iter().any(|e| e.on), "equalizer"), (s.even, "leveler"), (s.limit, "limiter")].iter().filter(|x| x.0).map(|x| x.1).collect();
    if l.is_empty() { "nothing on".into() } else { l.join(", ") }
}
fn told(t: &str, k: &Kit, ours: bool) -> (String, bool) {
    if ours { // Duskayde Sound: no plug-ins of others
        if let Some(s) = translate(t) { return (format!("Text file  \u{b7}  Duskayde does its work: {}", parts_of(&s, false)), false); }
        let (s, left) = crate::eq::read(&crate::moving::known(t));
        return if left.is_empty() { (format!("Text file  \u{b7}  {} step{}", s.len(), if s.len() == 1 { "" } else { "s" }), false) } else { (format!("{} of its lines need Equalizer APO, so they are left out", left.len()), true) };
    }
    let gone = live(t, k).1;
    if !gone.is_empty() { return (format!("Not on this PC, so left out: {}", gone.join(", ")), true); }
    let n = |w: &str| t.lines().filter(|l| order(l).is_some_and(|x| x.0 == w)).count();
    let some = |n: usize, w: &str| if n == 0 { String::new() } else { format!(", {n} {w}{}", if n == 1 { "" } else { "s" }) };
    (format!("Text file  \u{b7}  {}", (some(n("filter") + n("graphiceq"), "filter") + &some(n("vstplugin"), "plug-in") + &some(n("preamp"), "loudness step")).trim_start_matches(", ")), false)
}

impl Panel {
    pub fn shelf(&self) -> Shelf { Shelf(self.s.dir.join("mic")) }
    /// The kept one that is chosen; "" = the one you work on
    pub fn mic_pre(&self) -> &str { let n = self.s.text("mic_pre"); if self.s.on("mic_pres") && self.shelf().has(n).is_some() { n } else { "" } }
    /// The chosen one, if it is a text file
    pub fn mic_text(&self) -> Option<String> { let n = self.mic_pre(); if n.is_empty() { None } else { self.shelf().text(n) } }
    fn mic_kept(&self) -> HashMap<String, String> { PARTS.iter().map(|k| (k.to_string(), self.s.text(k).to_string())).filter(|x| !x.1.is_empty()).collect() }
    fn mic_write(&self, n: &str) -> bool { let mut l: Vec<String> = self.mic_kept().iter().map(|(k, v)| format!("{k}={v}")).collect(); l.sort(); self.shelf().put(n, false, &l.join("\n")) }
    fn mic_load_parts(&mut self, p: &HashMap<String, String>) {
        for k in PARTS { self.s.set.insert(k.into(), p.get(k).cloned().unwrap_or_default()); }
        self.li.learned = None;
    }
    /// Is there a filter at all that could be kept?
    fn mic_is(&self) -> bool { let w = want(&self.mic_kept()); w.mine.is_some() || self.s.text("mic_smart") == "0" }
    /// After every change: a kept one that was changed is a new one from now on
    pub fn mic_settle(&mut self) {
        let n = self.mic_pre().to_string();
        if n.is_empty() || self.shelf().has(&n) != Some(false) { return; }
        let Some(p) = self.shelf().parts(&n) else { return };
        let (a, b) = (want(&p), want(&self.mic_kept()));
        if a.set() == b.set() && a.engine == b.engine { return; }
        self.mic_promote();
        self.s.put("mic_pre", String::new());
        self.s.put("mic_from", n);
    }
    /// Two that are not saved: the older one gets a name of its own, so nothing is lost
    fn mic_promote(&mut self) { let s = self.shelf(); let f = s.file(LAST, false); if f.is_file() { let _ = fs::rename(f, s.file(&s.auto(), false)); } }
    pub fn mic_rows(&self, k: &Kit) -> (Vec<Row>, usize) {
        if !self.s.on("mic_pres") { return (vec![], 0); }
        let (s, now) = (self.shelf(), self.mic_pre());
        let open = if now.is_empty() { self.mic_is().then(|| self.mic_kept()) } else { s.parts(LAST) };
        let mut l = vec![match &open { Some(p) => Row { name: "NOT SAVED YET".into(), what: What::Open, sub: says(&want(p)), bad: false }, None => Row { name: "NEW FILTER".into(), what: What::New, sub: "Duskayde makes it for your voice".into(), bad: false } }];
        for (n, text) in s.names() {
            let (sub, bad) = if text { told(&s.text(&n).unwrap_or_default(), k, self.mic_ours().is_some()) } else { (says(&want(&s.parts(&n).unwrap_or_default())), false) };
            l.push(Row { name: n, what: if text { What::Text } else { What::Ours }, sub, bad });
        }
        let at = if now.is_empty() { 0 } else { l.iter().skip(1).position(|r| r.name == now).map_or(0, |i| i + 1) };
        (l, at)
    }
    /// The chosen text file becomes a filter of Duskayde that is not saved yet, because something in it was changed. The file stays as it is
    pub fn mic_untext(&mut self) {
        let Some(t) = self.mic_text() else { return };
        self.mic_promote();
        let s = as_set(&t).map_or(String::new(), |s| s.save());
        for k in ["mic_base", "mic_tone", "mic_round", "mic_fix", "mic_own", "mic_pre", "mic_from"] { self.s.put(k, String::new()) }
        for k in ["mic_set", "mic_made"] { self.s.put(k, s.clone()) }
        self.s.put("mic_smart", "1".into());
        self.li.learned = None
    }
    /// Goes to another one. When the filter is on, you hear it at once
    pub unsafe fn mic_go(&mut self, r: &Row) {
        let s = self.shelf();
        if self.mic_pre().is_empty() {
            if matches!(r.what, What::New | What::Open) { return; }
            if self.mic_is() && !self.mic_write(LAST) { self.li.note = "Windows did not let Duskayde keep your filter".into(); return; } // never lose it
        }
        match r.what {
            What::Text => { self.li.learned = None; self.s.put("mic_pre", r.name.clone()) }
            What::Ours => { let Some(p) = s.parts(&r.name) else { return }; self.mic_load_parts(&p); self.s.put("mic_pre", r.name.clone()) }
            What::Open => { let Some(p) = s.parts(LAST) else { return }; self.mic_load_parts(&p); self.s.put("mic_pre", String::new()); let _ = fs::remove_file(s.file(LAST, false)); }
            What::New => { let keep = self.mic_kept(); self.mic_load_parts(&keep.into_iter().filter(|x| ["mic_kind", "mic_far", "mic_noise", "mic_own", "mic_engine", "mic_heard"].contains(&x.0.as_str())).collect()); self.s.put("mic_pre", String::new()) }
        }
        self.s.put("mic_from", String::new());
        self.mic_again();
    }
    /// Its key: the next one, also in the middle of a game
    pub unsafe fn mic_next(&mut self) {
        let k = mic::kit();
        let (l, at) = self.mic_rows(&k);
        let real: Vec<usize> = (0..l.len()).filter(|i| l[*i].what != What::New).collect();
        let (a, b) = if mic::busy() { return } else if real.is_empty() || real == [at] { ("Microphone preset".into(), "KEEP A SECOND ONE FIRST: TOOLS, MIC FILTER") } else {
            let r = l[real.iter().copied().find(|i| *i > at).unwrap_or(real[0])].clone();
            self.li.note.clear();
            self.mic_go(&r);
            (r.name, if !self.li.note.is_empty() { "THAT DID NOT WORK" } else if self.mic_on() { "MICROPHONE PRESET" } else { "THE FILTER IS OFF NOW" })
        };
        self.play(Ev::Tab);
        if let Some(n) = &mut self.notch { n.say(&self.s, '\u{E720}', a, b.into(), None, false, true) } else if let Some(t) = &mut self.tray { t.say(&a, b) }
        self.mic_page();
    }
    pub unsafe fn mic_page(&mut self) { if self.listed() && self.tab == MIC { self.mic_load(); self.list_show() } }
    /// Keeps the one you work on; into = over the one it came from
    pub unsafe fn mic_save(&mut self, into: bool) {
        let from = self.s.text("mic_from").to_string();
        let s = self.shelf();
        let n = if into && s.has(&from) == Some(false) { from } else { s.auto() };
        if !self.mic_write(&n) { self.li.note = "Windows did not let Duskayde keep your filter".into(); return; }
        self.s.put("mic_pre", n.clone());
        self.s.put("mic_from", String::new());
        if !into { self.mic_name(&n) }
    }
    pub unsafe fn mic_name(&mut self, n: &str) { self.type_in(Some(App { view: "mic", file: n.into(), name: n.into() })) }
    pub unsafe fn mic_named(&mut self, old: &str, new: &str) {
        let Some(n) = self.shelf().rename(old, new) else { return };
        for k in ["mic_pre", "mic_from"] { if self.s.text(k) == old { self.s.put(k, n.clone()) } }
    }
    /// Files from outside, picked or dropped on the page. The last one is chosen
    pub unsafe fn mic_add(&mut self, l: Vec<PathBuf>) {
        self.li.note.clear();
        let (k, s, mut last) = (mic::kit(), self.shelf(), None);
        let me = self.mic_me(&mic::list());
        for f in l {
            let n = s.free(&f.file_stem().map_or(String::new(), |n| n.to_string_lossy().into()));
            let (ok, gone) = match take(&f, me.as_ref()) {
                Err(e) => { self.li.note = format!("{}: {e}", f.file_name().unwrap_or_default().to_string_lossy()); continue; }
                Ok((Got::Text(t), g)) => (s.put(&n, true, &t), g),
                Ok((Got::Ours(set), g)) => { let t = set.save(); (s.put(&n, false, &format!("mic_set={t}\nmic_made={t}\nmic_smart=1")), g) }
            };
            if !ok { self.li.note = "Windows did not let Duskayde keep it".into(); continue; }
            if !gone.is_empty() { self.li.note = format!("{n} asks for files that are not there: {}", gone.join(", ")) }
            last = Some(n);
        }
        let Some(n) = last else { return };
        let note = std::mem::take(&mut self.li.note);
        if let Some(r) = self.mic_rows(&k).0.iter().find(|r| r.name == n && r.what != What::Open).cloned() { self.mic_go(&r) }
        if self.li.note.is_empty() { self.li.note = note }
    }
    pub unsafe fn mic_open(&self) {
        let f = self.shelf().file(self.mic_pre(), true);
        if crate::tune::test().is_none() && f.is_file() { crate::shell::run(&f.to_string_lossy()) }
    }
    /// Not deleted: it goes to data\mic\Removed
    pub unsafe fn mic_away(&mut self, n: &str) {
        let s = self.shelf();
        let Some(text) = s.has(n).filter(|_| self.mic_pre() != n) else { return };
        if !self.sure(&format!("Take \"{n}\" out of your presets?\n\nIt is not deleted: the file goes to data\\mic\\Removed.")) { return; }
        if !s.away(n, text) { self.li.note = "Windows did not let it go".into() }
        if self.s.text("mic_from") == n { self.s.put("mic_from", String::new()) }
    }
    pub fn mic_from(&self) -> String { let n = self.s.text("mic_from"); if self.mic_pre().is_empty() && self.shelf().has(n) == Some(false) { n.into() } else { String::new() } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join("nd-micset").join(n); let _ = fs::remove_dir_all(&d); fs::create_dir_all(d.join("deep")).unwrap(); d }
    fn text(f: &Path) -> String { match take(f, None) { Ok((Got::Text(t), _)) => t, Ok(_) => "OURS".into(), Err(e) => e.into() } }
    #[test]
    fn from_outside() {
        let d = dir("a");
        let put = |n: &str, t: &[u8]| { fs::write(d.join(n), t).unwrap(); d.join(n) };
        put(r"deep\near.txt", b"# mine\nPreamp: 7 dB\r\nInclude: more.txt\nInclude: lost.txt\n");
        put(r"deep\more.txt", b"Filter 1: ON PK Fc 250 Hz Gain -1.5 dB Q 1.0\nDevice: Speakers\nPreamp: 99 dB\n");
        // a whole config: only what is for the microphone, with the files it asks for
        let c = put("config.txt", b"Include: example.txt\nDevice: Speakers GC7\nPreamp: -6 dB\nDevice: Microphone Sound Blaster GC7 {1}\nStage: capture\nInclude: deep\\near.txt\n# Include: far.txt\n");
        assert_eq!(text(&c), "# mine\r\nPreamp: 7 dB\r\nFilter 1: ON PK Fc 250 Hz Gain -1.5 dB Q 1.0\r\n# Include: far.txt\r\n".replace("# Include: far.txt\r\n", ""));
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain("Preamp: 3 dB\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(text(&put("w.txt", &wide)), "Preamp: 3 dB\r\n");
        assert_eq!(text(&put("one.txt", b"\xEF\xBB\xBFDevice: Fifine\nPreamp: 2 dB")), "Preamp: 2 dB\r\n");
        for (t, e) in [(&b"hello: you\nnothing here"[..], "no filter"), (b"Device: Speakers\nPreamp: 1 dB\nDevice: TV\nPreamp: 1 dB", "Nothing in"), (b"Preamp: 1 dB\nIf: x\n", "IF and"), (b"Include: x.txt", "only asks"), (b"Include: \\\\pc\\x.txt", "only asks"), (b"\x00\xff\x13", "no filter")] { let x = text(&put("bad.txt", t)); assert!(x.contains(e), "{x}") }
        put("round.txt", b"Preamp: 1 dB\nInclude: round.txt");
        assert_eq!(text(&d.join("round.txt")).lines().count(), 6); // a file that asks for itself ends
    }
    #[test]
    fn plugins_of_this_pc() {
        let d = dir("b");
        fs::write(d.join("rnnoise_stereo.dll"), "x").unwrap();
        fs::write(d.join("reacomp-standalone.dll"), "x").unwrap();
        let k = Kit { dir: None, cfg: Some(d.clone()), noise: Some(d.join("rnnoise_stereo.dll")), rea: Some(d.clone()) };
        let (t, gone) = live("Device: all\nChannel: L\nVSTPlugin: Library \"D:\\His\\rnnoise_stereo.dll\" ChunkData \"abc\"\nVSTPlugin: Library Z:\\reacomp-standalone.dll Thresh 1\nVSTPlugin: Library \"\\\\pc\\evil.dll\"\nStage: post-mix\nConvolution: Z:\\no.wav\nPreamp: 1 dB", &k);
        assert_eq!(t, format!("Channel: L\r\nVSTPlugin: Library \"{0}\\rnnoise_stereo.dll\" ChunkData \"abc\"\r\nVSTPlugin: Library {0}\\reacomp-standalone.dll Thresh 1\r\nPreamp: 1 dB\r\nChannel: all\r\n", d.display()));
        assert_eq!(gone, ["evil.dll", "no.wav"]);
        fs::write(d.join("deep").join("x.dll"), "x").unwrap();
        let out = Kit { cfg: Some(d.join("other")), ..k };
        assert_eq!(live(&format!("VSTPlugin: Library \"{}\"", d.join(r"deep\x.dll").display()), &out).1, ["x.dll"]); // it is there, but anybody could have put it there
    }
    #[test]
    fn plugins_become_ours() {
        // what Duskayde writes for the plug-ins comes back with the same numbers
        let s = Set::read("2 7 80 1 0.5 45 3 1 -38 -20 1 -20 2 4 1 1 0 0 250 -1.5 1 1 0 3500 2 1 1").unwrap();
        let w = Want { mine: Some(s.clone()), engine: false, ..Want::read(&|_| String::new()) };
        let k = Kit { noise: Some("C:\\A\\rnnoise_stereo.dll".into()), rea: Some("C:\\A\\ReaPlugs".into()), ..Default::default() };
        let r = translate(&mic::preset(&w, &k)).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < 0.05;
        assert!(!r.loud && r.clean && r.gate && r.even && r.limit && r.eq == s.eq && [(r.pre, 7.0), (r.cut, 80.0), (r.vad, 0.5), (r.hold, 45.0), (r.back, 3.0), (r.line, -38.0), (r.down, -20.0), (r.over, -20.0), (r.ratio, 2.0), (r.up, 4.0)].iter().all(|x| near(x.0, x.1)), "{}", r.save());
        assert!(translate("Preamp: 3 dB\nFilter: ON PK Fc 250 Hz Gain -1 dB Q 1").is_none() && translate("VSTPlugin: Library \"C:\\x\\other.dll\" A 1").is_none());
        assert!(translate(&(mic::preset(&w, &k) + "Convolution: a.wav\r\n")).is_none());
    }
    #[test]
    fn text_with_sliders() {
        let s = as_set("Preamp: 3 dB\nFilter: ON HPQ Fc 80 Hz Q 0.7\nFilter: ON PK Fc 250 Hz Gain -1 dB Q 1").unwrap();
        assert!(s.pre == 3.0 && s.cut == 80.0 && s.eq.len() == 1 && !s.clean && !s.gate && !s.even && !s.limit);
        assert!(as_set("Convolution: a.wav").is_none() && as_set("VSTPlugin: Library \"C:\\x\\other.dll\" A 1").is_none());
    }
    /// EQ_FILES="a;b": what becomes of them
    #[test]
    #[ignore]
    fn my_files() { for f in std::env::var("EQ_FILES").unwrap().split(';') { let t = read(Path::new(f)).unwrap(); println!("{f}\n  {:?}\n  {:?}", translate(&t).map(|s| s.save()), told(&t, &Kit::default(), true)) } }
    #[test]
    fn ours_from_a_text() {
        let s = Set::read("2 3 65 1 0.5 28 2 0 -50 -14 1 -34 2.5 14.5 1 1 -20 0 600 -4.5 1 1").unwrap();
        let w = Want { mine: Some(s.clone()), ..Want::read(&|_| String::new()) };
        let k = Kit { cfg: Some("C:\\A".into()), ..Default::default() };
        let d = dir("c");
        fs::write(d.join("n.txt"), mic::preset(&w, &k)).unwrap();
        assert!(matches!(take(&d.join("n.txt"), None), Ok((Got::Ours(x), _)) if x == s));
    }
    #[test]
    fn names_that_fit() {
        let s = Shelf(dir("d"));
        assert_eq!(s.free(r"a/b:c=  d. "), "a b c d");
        assert_eq!(s.free("_not saved"), "not saved");
        assert_eq!((s.free("..."), s.free("NUL")), ("PRESET".into(), "NUL 1".into()));
        assert!(s.put("a", true, "x") && s.free("A") == "A 2" && s.auto() == "FILTER 1");
        assert_eq!(s.free("فلتر الليل"), "فلتر الليل");
    }
}
