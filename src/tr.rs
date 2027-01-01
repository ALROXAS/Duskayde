//! TRANSLATE: reads the English of a game from the screen and puts it into Arabic or another language you picked, all on this PC.
//! One thread looks, one translates; what is to be shown goes to the window (trwin.rs).
use crate::{mt::{sentences, Mt}, tongues, read::{shoot, Reader, Shot}, updates, smart::{self, Home}, words::*};
use std::{collections::{HashMap, VecDeque}, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Condvar, Mutex}, time::{Duration, Instant, SystemTime}};
use windows_sys::Win32::{System::Threading::*, UI::WindowsAndMessaging::GetForegroundWindow};

pub const NEWS: usize = 15;
pub const SUBS: u8 = 0; // what is said
pub const PICKS: u8 = 1; // answers to choose from: every line for itself
pub const NOT: u8 = 2; // never read
/// A place you picked: what it is, and where, as parts of the screen
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { pub kind: u8, pub r: [f32; 4] }
/// The game it reads
#[derive(Clone, Debug, PartialEq)]
pub struct Game { pub hwnd: isize, pub exe: String, pub at: (i32, i32, i32, i32) } // left, top, width, height of its screen
/// One translation and the place of the text it covers, counted from the corner of the game's screen
#[derive(Clone, Debug, PartialEq)]
pub struct Shown { pub r: [f32; 4], pub high: f32, pub mid: bool, pub pick: bool, pub text: String, pub en: String }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State { Off, Opens, Ready, Broken }

#[derive(Default)]
struct All { game: Option<Game>, places: Vec<Place>, whole: bool, out: Vec<Shown>, want: Vec<String>, said: HashMap<String, String>, last: VecDeque<(String, String)>, state: Option<State>, why: String }
static ALL: Mutex<Option<All>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new(); // a new text to translate, or one is done
static EVERY: AtomicU32 = AtomicU32::new(200); // ms from look to look
static TINT: AtomicBool = AtomicBool::new(false); // coloured writing too, every time
static SMART: AtomicBool = AtomicBool::new(true); // finds the subtitles itself
static SPOKE: AtomicU32 = AtomicU32::new(0); // the language of what is kept
static ROUND: AtomicU32 = AtomicU32::new(0); // odd = on; every start is a new round, the threads of an old one end

fn with<T>(f: impl FnOnce(&mut All) -> T) -> T { f(ALL.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(All::default)) }
pub fn on() -> bool { ROUND.load(Relaxed) % 2 == 1 }
pub fn whole() -> bool { with(|a| a.whole) }
pub fn shown() -> Vec<Shown> { with(|a| a.out.clone()) }
pub fn last() -> Vec<(String, String)> { with(|a| a.last.iter().cloned().collect()) }
pub fn state() -> (State, String) { with(|a| (a.state.unwrap_or(State::Off), a.why.clone())) }

/// Where the translator's files are; None = not here
pub fn files() -> Option<PathBuf> { tongues::find(tongues::at()) }

pub fn start(data: &Path) {
    if on() { return; }
    let Some(dir) = files() else { return };
    let me = ROUND.fetch_add(1, Relaxed) + 1;
    with(|a| { a.out.clear(); a.want.clear(); (a.whole, a.state) = (false, Some(State::Off)); a.why.clear() });
    let tongue = tongues::at();
    if SPOKE.swap(tongue as u32, Relaxed) != tongue as u32 { with(|a| a.said.clear()) }
    let w = words_of(data, tongue);
    std::thread::spawn(move || unsafe { looks(me) });
    std::thread::spawn(move || unsafe { translates(me, &dir, tongue, &w) });
}
/// Your numbers from the settings
pub fn pace(s: &crate::store::Store) {
    tongues::set(s);
    let every = s.num("tr_every", 200.0) as u32;
    EVERY.store(every, Relaxed);
    TINT.store(s.on("tr_tint"), Relaxed);
    SMART.store(s.on("tr_smart"), Relaxed);
    QUICK.store(s.on("tr_smart"), Relaxed);
    CALM.store(s.num("tr_calm", 250.0) as u32, Relaxed);
    HOLD.store((s.num("tr_hold", 800.0) as u32).max(every * 2 + 200), Relaxed); // never shorter than two looks: it would blink
}
pub fn stop() {
    if !on() { return; }
    ROUND.fetch_add(1, Relaxed);
    with(|a| { a.out.clear(); a.want.clear(); (a.game, a.whole, a.state) = (None, false, Some(State::Off)) });
    WAKE.notify_all();
}
/// Everything on the screen, menus too, until you press again
pub fn flip_whole() -> bool { let w = with(|a| { a.whole = !a.whole; a.whole }); WAKE.notify_all(); w }
/// What is in front now and its places. None: it waits.
pub fn game(g: Option<Game>, p: Vec<Place>) { with(|a| { if a.game != g || a.places != p { (a.game, a.places) = (g, p) } }) }

// ---------------------------------------------------------------- your places, a line for every game
pub fn places(data: &Path, exe: &str) -> Vec<Place> {
    let t = fs::read_to_string(data.join("translate").join("places.txt")).unwrap_or_default();
    t.lines().filter_map(|l| l.split_once('=')).find(|x| x.0 == exe).map_or(vec![], |x| x.1.split(';').filter_map(place).collect())
}
/// Every game with places of yours
pub fn games(data: &Path) -> Vec<(String, Vec<Place>)> {
    let t = fs::read_to_string(data.join("translate").join("places.txt")).unwrap_or_default();
    t.lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.to_string(), b.split(';').filter_map(place).collect::<Vec<_>>())).filter(|x| !x.1.is_empty()).collect()
}
/// "2 SUBTITLES, 1 ANSWERS"
pub fn count(l: &[Place]) -> [usize; 3] { [SUBS, PICKS, NOT].map(|k| l.iter().filter(|p| p.kind == k).count()) }
/// The whole picture of the game, to draw on; None = the game does not let itself be seen
pub unsafe fn picture(g: &Game) -> Option<Shot> {
    let mut s = seen(g, [0, 0, g.at.2, g.at.3])?;
    s.d.chunks_exact_mut(4).for_each(|c| c[3] = 255);
    s.d.chunks_exact(4).step_by(997).any(|c| c[..3].iter().any(|x| *x > 10)).then_some(s)
}
fn place(s: &str) -> Option<Place> {
    let v: Vec<f32> = s.split_whitespace().map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [k, l, t, r, b] = v[..] else { return None };
    (k <= 2.0 && l < r && t < b && v.iter().all(|x| x.is_finite())).then(|| Place { kind: k as u8, r: [l, t, r, b].map(|x| x.clamp(0.0, 1.0)) })
}
pub fn places_put(data: &Path, exe: &str, l: &[Place]) {
    let f = data.join("translate").join("places.txt");
    let _ = fs::create_dir_all(f.parent().unwrap());
    let old = fs::read_to_string(&f).unwrap_or_default();
    let mut t: String = old.lines().filter(|x| x.split_once('=').is_some_and(|x| x.0 != exe)).map(|x| format!("{x}\n")).collect();
    if !l.is_empty() { t += &format!("{exe}={}\n", l.iter().map(|p| format!("{} {:.4} {:.4} {:.4} {:.4}", p.kind, p.r[0], p.r[1], p.r[2], p.r[3])).collect::<Vec<_>>().join(";")) }
    let new = f.with_extension("new");
    if fs::write(&new, t).is_ok() { let _ = fs::rename(&new, &f); }
}

// ---------------------------------------------------------------- words of games
/// A word, what it becomes, and whether that is already in the language you read
type Word = (String, String, bool);
/// What the translator does not know from films and books, said so that it does
const KNOWN: &[(&str, &str)] = &[
    ("CRIT Rate", "critical hit rate"), ("CRIT DMG", "critical hit damage"), ("Crit Rate", "critical hit rate"), ("Crit Damage", "critical hit damage"), ("CRIT", "critical hit"), ("DMG", "damage"), ("ATK", "attack power"), ("DEF", "defense"),
    ("HP", "health"), ("MP", "mana"), ("EXP", "experience"), ("XP", "experience"), ("AoE", "area"), ("CD", "cooldown time"), ("Lv.", "level"), ("NPC", "character"), ("DLC", "expansion"), ("Quest", "Mission"), ("QUEST", "Mission"), ("quest", "mission"),
    ("Condensed Resin", "\u{631}\u{627}\u{62a}\u{646}\u{62c} \u{645}\u{643}\u{62b}\u{641}"), ("Original Resin", "\u{631}\u{627}\u{62a}\u{646}\u{62c} \u{623}\u{635}\u{644}\u{64a}"), ("Primogems", "\u{628}\u{631}\u{64a}\u{645}\u{648}\u{62c}\u{64a}\u{645}"), ("Deals", "Causes"),
];
/// The file of your own words, with a few lines that say how
pub fn words_file(data: &Path) -> PathBuf {
    let f = words_of(data, tongues::at());
    if !f.exists() {
        let _ = fs::create_dir_all(f.parent().unwrap());
        if tongues::at() > 0 { let n = tongues::now().name; let _ = fs::write(&f, format!("\u{feff}# One word or name a line: English = {n}. Lines with # in front do nothing. Save, and it counts at once.\r\n")); return f; }
        let _ = fs::write(&f, "\u{feff}# \u{643}\u{644}\u{645}\u{629} \u{641}\u{64a} \u{643}\u{644} \u{633}\u{637}\u{631}: \u{627}\u{644}\u{625}\u{646}\u{62c}\u{644}\u{64a}\u{632}\u{64a} = \u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\r\n# One word or name a line: English = Arabic. Lines with # in front do nothing. Save, and it counts at once.\r\n# Moira = \u{645}\u{648}\u{64a}\u{631}\u{627}\r\n");
    }
    f
}
/// Arabic was first; every other language has a file of its own
fn words_of(data: &Path, tongue: usize) -> PathBuf { data.join("translate").join(if tongue == 0 { "words.txt".into() } else { format!("words {}.txt", tongues::ALL[tongue].id) }) }
fn words_read(f: &Path, tongue: usize) -> Vec<Word> {
    let t = fs::read_to_string(f).unwrap_or_default();
    let mut l: Vec<Word> = t.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| l.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string(), tongue > 0 || arabic(b))).filter(|x| !x.0.is_empty() && !x.1.is_empty()).collect();
    for (a, b) in KNOWN { if !l.iter().any(|x| x.0 == *a) && (tongue == 0 || !arabic(b)) { l.push((a.to_string(), b.to_string(), arabic(b))) } }
    l.sort_by_key(|x| std::cmp::Reverse(x.0.len())); // "CRIT Rate" before "CRIT"
    l
}
/// Every place of a whole word gets another one
fn swap(t: &str, a: &str, b: &str, exact: bool) -> (String, bool) {
    let (low, al) = if exact { (t.to_string(), a.to_string()) } else { (t.to_ascii_lowercase(), a.to_ascii_lowercase()) };
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    let (mut o, mut i, mut hit) = (String::new(), 0, false);
    while let Some(p) = low[i..].find(&al).map(|p| p + i) {
        let e = p + al.len();
        if edge(low[..p].chars().next_back()) && edge(low[e..].chars().next()) { o += &t[i..p]; o += b; hit = true } else { o += &t[i..e] }
        i = e;
    }
    o += &t[i..];
    (o, hit)
}
fn arabic(s: &str) -> bool { s.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)) }
/// Whole sentences in big letters are read as names; and two dots are three
fn calm(t: &str) -> String {
    let l: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    if l.len() < 5 || l.iter().any(|c| c.is_lowercase()) { return t.into(); }
    let mut up = true;
    t.chars().map(|c| { let r = if up { c } else { c.to_ascii_lowercase() }; if c.is_alphabetic() { up = false } else if matches!(c, '.' | '!' | '?') { up = true } r }).collect()
}
/// One text into your language, with your words
/// kept: sentences it had before; of a text that grew only the new one is work
fn say(m: &Mt, t: &str, own: &[Word], kept: &mut HashMap<String, String>) -> Result<String, String> {
    if let Some(r) = after_mark(t).filter(|r| !r.is_empty()) { // "1. Who told them?": the number stays as it is
        let mark: String = t[..t.len() - r.len()].trim().into();
        return say(m, r, own, kept).map(|a| format!("{mark} {a}"));
    }
    if let Some((_, b, _)) = own.iter().find(|x| x.0.eq_ignore_ascii_case(t.trim()) && x.2) { return Ok(b.clone()); }
    let known: Vec<_> = own.iter().filter(|x| !x.2).collect();
    let first = known.iter().fold(t.to_string(), |s, (a, b, _)| swap(&s, a, b, true).0); // before the big letters go
    let (plain, mut all) = (calm(&first), vec![]);
    for p in sentences(&plain) {
        if let Some(a) = kept.get(p) { all.push(a.clone()); continue; }
        let a = sentence(m, p, own)?;
        if kept.len() > 3000 { kept.clear() }
        kept.insert(p.into(), a.clone());
        all.push(a);
    }
    Ok(all.join(tongues::gap(m.tongue)))
}
fn sentence(m: &Mt, plain: &str, own: &[Word]) -> Result<String, String> {
    let (mut s, mut marks) = (plain.to_string(), vec![]);
    for (a, b, _) in own.iter().filter(|x| x.2) {
        let k = marks.len() + 7;
        let (n, hit) = swap(&s, a, &format!("X{k}"), false);
        if hit { s = n; marks.push((k, b)) }
    }
    let fix = |a: String| if plain.contains('(') { a } else { a.replace(['(', ')'], "") }; // it likes to put names in brackets
    let mut a = fix(m.say(&s, 4)?);
    for (k, b) in &marks {
        let was = a.len();
        for w in [format!("X{k}"), format!("\u{625}\u{643}\u{633} {k}"), format!("\u{627}\u{643}\u{633} {k}"), format!("\u{625}\u{643}\u{633}{k}"), format!("\u{627}\u{643}\u{633}{k}")] {
            if a.contains(&w) { a = a.replace(&w, b); break; }
        }
        if a.len() == was && !a.contains(b.as_str()) { return m.say(plain, 4).map(fix); } // the mark got lost: better without your word than without a word
    }
    Ok(a)
}

// ---------------------------------------------------------------- the one that translates
unsafe fn translates(me: u32, dir: &Path, tongue: usize, file: &Path) {
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL); // a sentence takes a quarter of a second; behind a busy game it would take far longer
    let (mut m, mut idle, mut own, mut stamp, mut kept): (Option<Mt>, _, _, Option<Option<SystemTime>>, _) = (None, Instant::now(), vec![], None, HashMap::new());
    while ROUND.load(Relaxed) == me {
        let next = {
            let g = ALL.lock().unwrap_or_else(|e| e.into_inner());
            let waits = m.is_some() && g.as_ref().is_some_and(|a| a.want.iter().any(|w| !a.said.contains_key(w)));
            let mut g = if waits { g } else { WAKE.wait_timeout(g, Duration::from_millis(400)).unwrap_or_else(|e| e.into_inner()).0 };
            g.as_mut().and_then(|a| { if a.game.is_some() { idle = Instant::now() } a.want.iter().find(|w| !a.said.contains_key(*w)).cloned() })
        };
        let now = fs::metadata(file).and_then(|m| m.modified()).ok();
        if stamp != Some(now) { own = words_read(file, tongue); kept.clear(); if stamp.is_some() { with(|a| a.said.clear()) } stamp = Some(now); }
        if idle.elapsed().as_secs() > 90 && m.is_some() { m = None; with(|a| a.state = Some(State::Off)) } // no game: its memory goes back
        let playing = with(|a| a.game.is_some());
        if m.is_none() && playing {
            with(|a| a.state = Some(State::Opens));
            updates::tell(NEWS);
            match Mt::open(dir, tongue, 2) {
                Ok(x) => { m = Some(x); with(|a| a.state = Some(State::Ready)) }
                Err(e) => { with(|a| (a.state, a.why) = (Some(State::Broken), e)); updates::tell(NEWS); return; }
            }
            updates::tell(NEWS);
        }
        let (Some(m), Some(t)) = (&m, next) else { continue };
        let r = say(m, &t, &own, &mut kept).unwrap_or_default(); // nothing came: it is not asked for again and again
        with(|a| {
            if a.said.len() > 3000 { a.said.clear() }
            if !r.is_empty() && !a.last.iter().any(|x| x.0 == t) { a.last.push_front((t.clone(), r.clone())); a.last.truncate(30) }
            if ROUND.load(Relaxed) == me { a.said.insert(t, r); } // else it may be another language by now
        });
        WAKE.notify_all();
    }
}

// ---------------------------------------------------------------- the one that looks
struct Look { kind: u8, r: [i32; 4], l: Vec<Track>, print: Vec<bool>, n: u32, at: Instant, own: Own } // at: the last look that knew what stands there
/// Without places of yours: the lower part of the screen, only real sentences
const FREE: [f32; 4] = [0.0, 0.25, 1.0, 1.0];
const ANY: u8 = 9;
/// The whole screen, and smart.rs says what of it is talk
const OWN: u8 = 8;
/// What it knows of the subtitles of this game: where they stood, when somebody last said something, whether they are coloured
struct Own { home: Option<Home>, live: Option<Instant>, tint: bool, prints: [Vec<bool>; 2], whole: bool }
impl Own { fn new() -> Own { Own { home: None, live: None, tint: false, prints: [vec![], vec![]], whole: false } } fn live(&self) -> bool { self.live.is_some_and(|t| t.elapsed().as_millis() < 3500) } }

unsafe fn looks(me: u32) {
    let Some(rd) = Reader::new() else { with(|a| (a.state, a.why) = (Some(State::Broken), "Windows has no English to read with".into())); return updates::tell(NEWS) };
    let (mut now_for, mut looks): (Option<(Game, Vec<Place>, bool, bool)>, Vec<Look>) = (None, vec![]);
    let test = std::env::var("DUSKAYDE_SEEN").is_ok();
    while ROUND.load(Relaxed) == me {
        let t0 = Instant::now();
        let (g, p, whole) = with(|a| (a.game.clone(), a.places.clone(), a.whole));
        let g = g.filter(|g| test || GetForegroundWindow() as isize == g.hwnd);
        let Some(g) = g else {
            if now_for.take().is_some() { looks.clear(); show(vec![]) }
            std::thread::sleep(Duration::from_millis(150));
            continue;
        };
        let key = (g.clone(), p.clone(), whole, SMART.load(Relaxed));
        if now_for.as_ref() != Some(&key) {
            let (w, h) = (g.at.2 as f32, g.at.3 as f32);
            let dots = |r: [f32; 4]| [(r[0] * w) as i32, (r[1] * h) as i32, (r[2] * w) as i32, (r[3] * h) as i32];
            looks = if whole { vec![(PICKS + 10, [0.0, 0.0, 1.0, 1.0])] } else if key.3 { vec![(OWN, [0.0, 0.06, 1.0, 1.0])] } else if p.iter().any(|p| p.kind != NOT) { p.iter().filter(|p| p.kind != NOT).map(|p| (p.kind, p.r)).collect() } else { vec![(ANY, FREE)] }
                .into_iter().map(|(kind, r)| Look { kind, r: dots(r), l: vec![], print: vec![], n: 0, at: Instant::now(), own: Own::new() }).collect();
            show(vec![]);
            now_for = Some(key);
        }
        let not: Vec<[i32; 4]> = p.iter().filter(|p| p.kind == NOT && !whole).map(|p| [(p.r[0] * g.at.2 as f32) as i32, (p.r[1] * g.at.3 as f32) as i32, (p.r[2] * g.at.2 as f32) as i32, (p.r[3] * g.at.3 as f32) as i32]).collect();
        for k in &mut looks {
            let own = k.kind == OWN;
            let part = own && !std::mem::take(&mut k.own.whole) && k.n % if k.own.live() { 4 } else { 10 } != 0; // mostly only where subtitles stand, that is quick
            let Some(mut s) = seen(&g, if part { band(k, g.at.2, g.at.3) } else { k.r }) else { continue };
            for n in &not { s.black(n[0], n[1], n[2], n[3]) }
            if own { step_own(k, &rd, &s, g.at.2 as f32, g.at.3 as f32, part) } else { step(k, &rd, &s, g.at.2 as f32) }
        }
        let want = answer(&mut looks);
        let new = with(|a| { let n = want.iter().any(|w| !a.want.contains(w)); a.want = want.clone(); n });
        if new { WAKE.notify_all() }
        // until the next look; a finished translation is shown at once
        let every = EVERY.load(Relaxed);
        let every = match looks.first() { Some(k) if k.kind == OWN => every.min(120), _ => every };
        let end = Instant::now() + Duration::from_millis(every as u64).saturating_sub(t0.elapsed()).max(Duration::from_millis(60));
        let mut open = want;
        while ROUND.load(Relaxed) == me {
            let was = open.len();
            let rest = end.saturating_duration_since(Instant::now());
            {
                let mut g = ALL.lock().unwrap_or_else(|e| e.into_inner());
                let mut left = |g: &Option<All>| { if let Some(a) = g { open.retain(|w| !a.said.contains_key(w)) } open.len() < was };
                if !left(&g) && !rest.is_zero() { g = WAKE.wait_timeout(g, rest).unwrap_or_else(|e| e.into_inner()).0; left(&g); }
            }
            if open.len() < was { answer(&mut looks); } else if rest.is_zero() { break; }
        }
    }
}
/// Gives every text its Arabic, as far as it is there, and shows it; back comes what still has to be translated
fn answer(looks: &mut [Look]) -> Vec<String> {
        let (mut want, mut out, mut early) = (vec![], vec![], vec![]);
        for k in looks {
            let own = k.kind == OWN;
            let now = Instant::now();
            with(|a| for t in &mut k.l {
                if t.shown.is_some() && t.of == t.text { continue; }
                if !(t.ready(t.seen) && now.duration_since(t.seen).as_millis() < 400) {
                    // it looks finished: translated already while it is watched a moment longer
                    if own && (ends(&t.text) || t.times >= 2) && neat(&t.text) >= 0.85 && !a.said.contains_key(&t.text) { early.push(t.text.clone()) }
                    // the first sentence is there, the next one is still typed: show that one already
                    if let (true, Some(p)) = (own && t.seen == k.at && !t.choice, first_part(&t.text).filter(|p| neat(p) >= 0.85 && t.of != *p)) {
                        match a.said.get(p) { Some(x) if !x.is_empty() => { (t.shown, t.of, t.stale) = (Some(x.clone()), p.to_string(), None) } None => early.push(p.to_string()), _ => {} }
                    }
                    continue;
                }
                match a.said.get(&t.text) { Some(x) => { t.shown = Some(x.clone()); t.of = t.text.clone(); t.stale = None } None => want.push(t.text.clone()) }
            });
            for t in &k.l { if let (None, Some(o)) = (&t.shown, t.stale.as_ref().filter(|o| own && o.at.elapsed().as_millis() < 2500)) { out.push(Shown { r: o.area, high: o.high, mid: o.mid && !o.choice, pick: o.choice, text: o.shown.clone(), en: o.en.clone() }) } else if let Some(x) = t.shown.as_ref().filter(|x| !x.is_empty()) { out.push(Shown { r: t.area, high: t.high, mid: t.mid && !t.choice, pick: t.choice, text: x.clone(), en: t.text.clone() }) } }
        }
        want.append(&mut early);
        show(out);
        want
}
fn show(l: Vec<Shown>) { if with(|a| if a.out != l { a.out = l; true } else { false }) { updates::tell(NEWS) } }
/// The picture of a place; a test gives its own picture of the screen: width, height, dots
unsafe fn seen(g: &Game, r: [i32; 4]) -> Option<Shot> {
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let Ok(f) = std::env::var("DUSKAYDE_SEEN") else { return shoot(g.at.0, g.at.1, r[0], r[1], w, h) };
    let d = fs::read(f).ok()?;
    let n = |i: usize| Some(i32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
    let (pw, ph) = (n(0)?, n(4)?);
    if d.len() < 8 + (pw * ph * 4) as usize || r[2] > pw || r[3] > ph || w < 8 || h < 8 { return None; }
    Some(Shot { x: r[0], y: r[1], w, h, d: (r[1]..r[3]).flat_map(|y| { let a = 8 + ((y * pw + r[0]) * 4) as usize; d[a..a + (w * 4) as usize].iter().copied() }).collect() })
}
/// Where subtitles stand: around the last ones, else the lower half
fn band(k: &Look, w: i32, h: i32) -> [i32; 4] {
    let (wf, hf) = (w as f32, h as f32);
    match k.own.home.filter(|_| k.own.live()) {
        Some(o) => [(wf * 0.04) as i32, ((o.t - o.high * 5.0) as i32).max(k.r[1]), (wf * 0.96) as i32, ((o.b + o.high * 4.0) as i32).min(h)],
        None => [(wf * 0.1) as i32, (hf * 0.55) as i32, (wf * 0.9) as i32, h],
    }
}
unsafe fn step_own(k: &mut Look, rd: &Reader, s: &Shot, w: f32, h: f32, part: bool) {
    let now = Instant::now();
    k.n += 1;
    // what stands outside of this picture stays as it is until the next whole one
    for t in &mut k.l { let y = (t.area[1] + t.area[3]) / 2.0; if part && !t.lost && (y < s.y as f32 || y > (s.y + s.h) as f32) { t.seen = now } }
    let p = print(s);
    // nobody talks: now and then a look for coloured writing too, the print does not show that
    let hunt = !k.own.live() && if part { k.n % 10 == 5 } else { k.n % 30 == 1 };
    if !hunt && same_print(&p, &k.own.prints[part as usize]) && k.n % 24 > 1 {
        let at = std::mem::replace(&mut k.at, now);
        for t in &mut k.l { if t.seen == at && !t.lost { (t.seen, t.times) = (now, t.times + 1) } }
        if k.l.iter().any(|t| t.seen == now) { k.own.live = k.own.live.map(|_| now) }
        return k.l.retain(|t| now.duration_since(t.seen).as_millis() <= gone());
    }
    let tint = TINT.load(Relaxed) || k.own.tint || hunt;
    let mut lines: Vec<_> = rd.screen(s, tint, 1440).iter().filter_map(tidy).collect();
    for l in &mut lines { l.col = colour(s, l) }
    let (b, home) = smart::pick(&lines, w, h, k.own.home);
    if let Some(o) = home {
        (k.own.home, k.own.live) = (Some(o), Some(now));
        if let Some(c) = b[0].lines[0].col { k.own.tint = c.iter().max().unwrap() - c.iter().min().unwrap() >= 70 }
    }
    // the talk is over: look at once whether its answers are gone too
    k.own.whole = part && home.is_none() && !k.l.is_empty() && k.own.live();
    follow(&mut k.l, b, s, now, w);
    for t in &mut k.l { if t.seen == now { t.lost = false } else if !part { t.lost = true } }
    // somebody began to talk, or an answer was seen once: the next look is at the whole screen again
    k.own.whole |= k.l.iter().any(|t| t.seen == now && t.times == 1 && if t.choice { !part } else { part && t.born == now });
    (k.own.prints[part as usize], k.at) = (p, now);
}
unsafe fn step(k: &mut Look, rd: &Reader, s: &Shot, screen: f32) {
    let now = Instant::now();
    k.n += 1;
    let p = print(s);
    let same = same_print(&p, &k.print);
    // nothing moved and all of it is known: no need to read it again
    if same && k.n % 8 != 0 && k.l.iter().all(|t| t.times >= 2) {
        let at = std::mem::replace(&mut k.at, now);
        for t in &mut k.l { if t.seen == at { t.seen = now } } // only what the last look still found
        return k.l.retain(|t| now.duration_since(t.seen).as_millis() <= gone());
    }
    // nothing white there and nothing known: now and then a look for coloured writing is enough
    let tint = TINT.load(Relaxed);
    if !tint && k.l.is_empty() && k.n % 4 != 0 && !p.iter().any(|x| *x) { return; }
    let big = matches!(k.kind, ANY) || k.kind > ANY;
    let lines = rd.screen(s, tint || k.n % 3 == 0 || k.kind > ANY, if big { 1000 } else { 700 });
    let mut lines: Vec<_> = lines.iter().filter_map(tidy).collect();
    for l in &mut lines { l.col = colour(s, l) }
    let b = group(&lines, k.kind == PICKS).into_iter().filter(|b| { let t = b.text(); if k.kind == ANY { talk_like(&t) } else { text_like(&t) } }).collect();
    follow(&mut k.l, b, s, now, screen);
    (k.print, k.at) = (p, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swaps_whole_words() {
        assert_eq!(swap("CRIT Rate and CRITICAL", "CRIT", "x", true), ("x Rate and CRITICAL".into(), true));
        assert_eq!(swap("moira's hat, Moira", "Moira", "X7", false), ("X7's hat, X7".into(), true));
        assert_eq!(swap("\u{2026}Moirai", "Moira", "X7", false), ("\u{2026}Moirai".into(), false));
    }
    #[test]
    fn big_letters_calm_down() {
        assert_eq!(calm("GET OUT! WE ARE LATE."), "Get out! We are late.");
        assert_eq!(calm("Get OUT"), "Get OUT");
    }
    #[test]
    fn places_come_back() {
        let d = std::env::temp_dir().join(format!("ndplaces{}", std::process::id()));
        let p = [Place { kind: SUBS, r: [0.2, 0.8, 0.75, 0.95] }, Place { kind: NOT, r: [0.0, 0.0, 0.25, 0.5] }];
        places_put(&d, "a.exe", &p);
        places_put(&d, "b.exe", &p[..1]);
        assert_eq!(places(&d, "a.exe"), p);
        places_put(&d, "a.exe", &[]);
        assert!(places(&d, "a.exe").is_empty() && places(&d, "b.exe").len() == 1);
        for s in ["0 0.5 0 0.2 1", "7 0 0 1 1", "0 0 0 1", "0 nan 0 1 1"] { assert!(place(s).is_none(), "{s}") }
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn your_words_first() {
        let f = std::env::temp_dir().join(format!("ndwords{}.txt", std::process::id()));
        fs::write(&f, "\u{feff}# Moira = x\r\nCondensed Resin = \u{631}\u{627}\u{62a}\u{646}\u{62c}\r\nHP = health points\r\nbroken\r\n").unwrap();
        let l = words_read(&f, 0);
        assert!(l.iter().any(|x| x.0 == "Condensed Resin") && !l.iter().any(|x| x.0.contains("Moira")));
        assert_eq!(l.iter().filter(|x| x.0 == "HP").map(|x| x.1.as_str()).collect::<Vec<_>>(), ["health points"]);
        let _ = fs::remove_file(f);
    }
    /// TR_COST = two pictures of a screen: what a look costs while the game moves
    #[test]
    fn cost() {
        let Ok(f) = std::env::var("TR_COST") else { return };
        unsafe {
            let rd = Reader::new().unwrap();
            let g = Game { hwnd: 0, exe: String::new(), at: (0, 0, 2560, 1440) };
            for (name, kind, r) in [("place", SUBS, [560, 1110, 2000, 1330]), ("free", ANY, [0, 360, 2560, 1440])] {
                let p: Vec<Shot> = f.split('|').map(|x| { std::env::set_var("DUSKAYDE_SEEN", x); seen(&g, r).unwrap() }).collect();
                let mut k = Look { kind, r, l: vec![], print: vec![], n: 0, at: Instant::now(), own: Own::new() };
                let (t, c) = (Instant::now(), cpu());
                for i in 0..20 { step(&mut k, &rd, &p[i % p.len()], 2560.0) }
                let (a, b) = (t.elapsed().as_millis() / 20, (cpu() - c) / 20);
                let t = Instant::now();
                for _ in 0..20 { shoot(0, 0, r[0], r[1], r[2] - r[0], r[3] - r[1]); }
                println!("COST {name}: read {a} ms, processor {b} ms; picture {} ms", t.elapsed().as_millis() / 20);
            }
        }
    }
    fn cpu() -> u64 { unsafe { let mut t: [windows_sys::Win32::Foundation::FILETIME; 4] = std::mem::zeroed(); let [a, b, k, u] = &mut t; GetProcessTimes(GetCurrentProcess(), a, b, k, u); let n = |f: &windows_sys::Win32::Foundation::FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; (n(k) + n(u)) / 10_000 } }
    /// MT_DIR: sentences with words of games
    #[test]
    fn real_words() {
        let (Ok(d), Ok(o)) = (std::env::var("MT_DIR"), std::env::var("MT_WORDS")) else { return };
        let m = Mt::open(Path::new(&d), 0, 1).unwrap();
        let mut own = words_read(Path::new("nothing"), 0);
        own.splice(0..0, [("Condensed Resin".to_string(), "\u{631}\u{627}\u{62a}\u{646}\u{62c} \u{645}\u{643}\u{62b}\u{641}".to_string(), true), ("Moira".into(), "\u{645}\u{648}\u{64a}\u{631}\u{627}".into(), true)]);
        let l = ["This attack's CRIT Rate is increased by 20%.", "Use 1 Condensed Resin to claim 3 times the rewards.", "If only I had listened to Ms. Moira and gone back...", "Moira", "Deals DMG equal to 120% of ATK.", "GET OUT! WE ARE LATE.", "Restores 50 HP to all allies."];
        fs::write(o, l.iter().map(|t| format!("{t}\n    {}\n", say(&m, t, &own, &mut HashMap::new()).unwrap())).collect::<String>()).unwrap();
    }
    /// Pictures of a moving talk one after the other, as the screen would give them: LOOK_PICS = a folder of 0.raw, 1.raw...
    #[test] #[ignore]
    fn a_moving_talk() {
        unsafe {
            crate::gfx::co_start();
            QUICK.store(true, Relaxed);
            let (rd, d) = (Reader::new().unwrap(), std::env::var("LOOK_PICS").unwrap());
            let mut k = Look { kind: OWN, r: [0, 86, 2560, 1440], l: vec![], print: vec![], n: 0, at: Instant::now(), own: Own::new() };
            let g = Game { hwnd: 0, exe: String::new(), at: (0, 0, 2560, 1440) };
            let t = Instant::now();
            for i in 0.. {
                let f = format!("{d}\\{}.raw", (t.elapsed().as_millis() / 100).max(i / 1000));
                if !std::path::Path::new(&f).exists() { break; }
                std::env::set_var("DUSKAYDE_SEEN", &f);
                let part = !std::mem::take(&mut k.own.whole) && k.n % if k.own.live() { 4 } else { 10 } != 0;
                let t1 = Instant::now();
                let s = seen(&g, if part { band(&k, 2560, 1440) } else { k.r }).unwrap();
                let t2 = Instant::now();
                step_own(&mut k, &rd, &s, 2560.0, 1440.0, part);
                println!("LOOK {:4} part {part} get {} read {} tint {}", t.elapsed().as_millis(), (t2 - t1).as_millis(), t2.elapsed().as_millis(), k.own.tint);
                for x in &k.l { println!("LOOK        {} times {} calm {} lost {} {:?}", if x.ready(x.seen) { "READY" } else { "-" }, x.times, x.seen.duration_since(x.changed).as_millis(), x.lost, x.text) }
                std::thread::sleep(Duration::from_millis(120).saturating_sub(t1.elapsed()).max(Duration::from_millis(60)));
            }
        }
    }
}
