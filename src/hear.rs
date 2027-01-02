//! The page HEADPHONES of TOOLS: an equalizer for what you hear, one for every place sound comes out. own.rs brings it into the sound of Windows.
use crate::{eq::{self, Band, Eq, Kind, Step}, gfx::*, lists::{ink, Act}, mic::{self, Mic}, micset::{self, Shelf}, own::{self, Now}, panel::*, shell, sound::Ev, store::{App, Theme}};
use std::{fs, path::{Path, PathBuf}, time::Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum H { Which(usize), Switch, Yes, No, Renew, On, Eq, Low, High, Flat, Less, Loud, More, Room, Preset(usize), Name(usize), Away(usize), Save, Add, Top, Power, Sect(usize) }
const SECTS: [(&str, char); 3] = [("MY SOUNDS", '\u{E8FD}'), ("ADJUST", '\u{E9E9}'), ("SET UP", '\u{E713}')];
#[derive(Clone, PartialEq, Debug)]
pub struct Out { pub m: Mic, pub ours: bool, pub eq: bool }
pub struct View { list: Vec<Out>, me: Option<Out>, now: Now, pre: f64, bands: Vec<Band>, fixed: Option<Vec<Step>>, left: usize, on: bool, stale: bool, rows: Vec<(String, String)>, at: Option<usize>, hold: Option<usize>, wrote: Instant, moves: bool, pub sect: usize, pub note: String }

/// Everything sound comes out of now
pub fn outs() -> Vec<Out> {
    let b = format!(r"{}\Render", own::DEVICES);
    let mut l: Vec<Out> = mic::below(&b).into_iter().filter(|i| mic::number(&format!(r"{b}\{i}"), "DeviceState") == Some(1)).map(|id| {
        let p = format!(r"{b}\{id}\Properties");
        let m = Mic { name: mic::text(&p, "{a45c254e-df1c-4efd-8020-67d146a850e0},2"), dev: mic::text(&p, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6"), id, ..Mic::default() };
        Out { ours: own::on(&m.id), eq: own::has_eq(&m.id), m }
    }).collect();
    l.sort_by_key(|o| (o.m.dev.clone(), o.m.name.clone())); // never by what works on it: they would jump away under your mouse
    l
}
/// The lines of a text for Equalizer APO that are about this device, with the files it asks for in their place
fn gather(t: &str, dir: &Path, m: Option<&Mic>, deep: u8, on: &mut bool, o: &mut Vec<String>) {
    for l in t.trim_start_matches('\u{feff}').lines() {
        let Some((a, b)) = l.split_once(':').filter(|_| !l.trim().starts_with('#')) else { continue };
        let b = b.trim();
        match a.trim().to_lowercase().as_str() {
            "device" => if let Some(m) = m { *on = mic::means(b, m) },
            "include" if *on && deep > 0 && !b.starts_with(r"\\") && !b.starts_with("//") => { let f = dir.join(b); if let Some(t) = micset::read(&f) { gather(&t, f.parent().unwrap_or(dir), m, deep - 1, on, o) } }
            "stage" => {}
            _ if *on => o.push(l.trim().into()),
            _ => {}
        }
    }
}
pub fn about(t: &str, dir: &Path, m: Option<&Mic>) -> Option<String> {
    let (mut on, mut o) = (true, vec![]);
    gather(t, dir, m, 5, &mut on, &mut o);
    let (s, left) = eq::read(&o.join("\n"));
    (!s.is_empty() || !left.is_empty()).then(|| o.join("\r\n"))
}
/// What Equalizer APO does for this one now
fn from_apo(m: &Mic) -> Option<String> { let c = mic::kit().cfg?; about(&micset::read(&c.join("config.txt"))?, &c, Some(m)) }
fn text_for(o: &Out) -> String { own::mine(&o.m.id).or_else(|| from_apo(&o.m).filter(|_| o.eq).map(|t| crate::moving::known(&t))).unwrap_or_default() }

fn say(pre: f64, l: &[Band]) -> String {
    let mut o = format!("Preamp: {} dB\r\n", (pre * 10.0).round() / 10.0);
    for b in l {
        let k = match b.kind { Kind::Peak => "PK", Kind::Low => "LSC", Kind::High => "HSC", Kind::LowPass => "LPQ", Kind::HighPass => "HPQ", Kind::Notch => "NO", Kind::Pass => "BP", Kind::All => "AP" };
        let g = if matches!(b.kind, Kind::Peak | Kind::Low | Kind::High) { format!(" Gain {} dB", (b.g * 10.0).round() / 10.0) } else { String::new() };
        o += &format!("Filter: ON {k} Fc {} Hz{g} Q {}\r\n", (b.f * 10.0).round() / 10.0, (b.q * 1000.0).round() / 1000.0);
    }
    o
}
/// Loudness, points, and the steps when single speakers have their own: then it is used as it is
fn take(t: &str) -> (f64, Vec<Band>, Option<Vec<Step>>, usize) {
    let (s, left) = eq::read(t);
    let fixed = s.iter().any(|s| matches!(s, Step::For(w) if !w.is_empty()));
    let pre = s.iter().map(|s| if let Step::Gain(g) = s { *g } else { 0.0 }).sum::<f64>() + 0.0; // no "-0"
    let l = s.iter().filter_map(|s| if let Step::Band(b) = s { Some(*b) } else { None }).collect();
    (pre, l, fixed.then_some(s), left.len())
}
impl View {
    /// There, but nothing to do for it now
    fn idle(&self, m: H) -> bool { match m { H::Save => self.at.is_some(), H::Low | H::High => self.fixed.is_some(), H::Room => self.fixed.is_some() || self.top() <= 0.05, H::Less | H::More | H::Loud => self.fixed.is_some(), H::Flat => self.fixed.is_none() && self.bands.is_empty() && self.pre == 0.0, _ => false } }
    fn steps(&self) -> Vec<Step> { self.fixed.clone().unwrap_or_else(|| [Step::Gain(self.pre)].into_iter().chain(self.bands.iter().map(|b| Step::Band(*b))).collect()) }
    fn top(&self) -> f64 { let e = Eq::new(&self.steps(), 96000, 2, 3); (0..=240).map(|i| e.at(20.0 * 1000f64.powf(i as f64 / 240.0), 96000.0)).fold(-99.0, f64::max) }
}

impl Panel {
    pub fn sounds(&self) -> Shelf { Shelf::new(self.s.dir.join("sound")) }
    fn hear_me(&self, l: &[Out]) -> Option<Out> { let k = self.s.text("hear_sel"); l.iter().find(|o| o.m.id == k).or_else(|| l.iter().find(|o| o.ours || o.eq)).or(l.first()).cloned() }
    pub fn hear_load(&mut self) {
        self.move_load();
        let list = outs();
        let me = self.hear_me(&list);
        let t = me.as_ref().map(text_for).unwrap_or_default();
        let (pre, bands, fixed, left) = take(&t);
        let s = self.sounds();
        let rows: Vec<(String, String)> = s.names().into_iter().filter(|n| n.1).map(|(n, _)| { let t = s.text(&n).unwrap_or_default(); let (p, l, f, _) = take(&t); let w = format!("{} point{}  \u{b7}  {p:+.1} dB{}", l.len(), if l.len() == 1 { "" } else { "s" }, if f.is_some() { "  \u{b7}  single speakers" } else { "" }); (n, w) }).collect();
        let same = |n: &str| s.text(n).is_some_and(|x| { let y = take(&x); fixed.is_none() && y.2.is_none() && say(y.0, &y.1) == say(pre, &bands) || fixed.is_some() && y.2 == fixed });
        let at = rows.iter().position(|r| same(&r.0));
        self.li.hear = Some(View { now: me.as_ref().map_or(Now::Rest, |m| own::now(&m.m.id)), on: me.as_ref().is_some_and(|m| own::playing(&m.m.id)), stale: own::stale(), hold: self.li.grab.flatten(), wrote: Instant::now(), moves: self.li.moves.is_some(), sect: self.li.sect.1, note: self.li.note.clone(), list, me, pre, bands, fixed, left, rows, at });
    }
    pub unsafe fn hear_page(&mut self) { if self.listed() && self.tab == HEAR { self.hear_load(); self.list_show() } }
    /// Something happened with Duskayde Sound, on this page or on the one of the microphone
    pub unsafe fn own_news(&mut self) {
        if own::shut() { if let Some(t) = &mut self.tray { t.say("Your sound filter needs you once", "Windows does not let Duskayde Sound in any more, maybe Equalizer APO was taken off. Open TOOLS, HEADPHONES and press FIX IT") } }
        if own::left() { if let Some(t) = &mut self.tray { t.say("Does your sound filter sound right?", "The PC was started again before you said so. Open TOOLS, HEADPHONES or MIC FILTER and answer there") } }
        if let Some((id, d)) = own::said() {
            let mic = id.split('+').any(own::is_mic);
            let all = d == own::Done::On && id.contains('+') && !outs().iter().any(|o| o.eq) && !mic::on_apo();
            if d == own::Done::On && mic { self.s.put("mic_did", "1".into()); self.s.put("mic_keep", "1".into()); self.mic_again() }
            self.li.note = match d {
                own::Done::On if all => "Everything works with Duskayde now. You can take Equalizer APO off this PC. A silent program: open it again",
                own::Done::On => "It stays. Is a program silent now? Open that program again",
                own::Done::Off => "The sound is as it was before. Is a program silent now? Open that program again",
                own::Done::No => "Nothing was changed: Windows asks you, and only Yes does it",
                own::Done::Bad => "That did not work, so everything is as it was before",
            }.into();
            self.scroll.to = 0.0;
            self.ga.to = 0.0; // the buttons under your mouse are gone
            if mic { self.mic_guard() }
        }
        self.hear_page();
        self.mic_page();
    }
    /// Asks you first, in plain words. true = go on
    pub unsafe fn own_sure(&self, id: &str, name: &str) -> bool {
        let door = if own::open() { "" } else { "\n\nGood to know: Windows only lets signed parts into its sound. For this Duskayde opens that protection for the whole PC, and closes it again when you switch it off everywhere." };
        let eq = if own::has_eq(id) { "\n\nEqualizer APO steps aside for this one. Its files stay as they are." } else { "" };
        self.sure(&format!("Put Duskayde Sound on {name}?\n\nWindows asks you once, and all sound is gone for some seconds. Best not in a game or a call.{eq}{door}\n\nThen you have 3 minutes to say that it is right. If you do not, the old sound comes back by itself."))
    }
    fn hear_give(&self, x: &View) -> bool { let Some(m) = &x.me else { return false }; x.fixed.is_some() || own::give(&m.m.id, &say(x.pre, &x.bands), x.on || !m.ours) }
    unsafe fn hear_new(&mut self) {
        self.li.note.clear();
        if !self.li.hear.as_ref().is_some_and(|x| self.hear_give(x)) { self.li.note = "Windows did not let Duskayde write the filter".into() }
        self.hear_load();
        self.list_show();
    }
    /// Its key: the filter of everything you hear, on or off
    pub unsafe fn hear_key(&mut self) {
        let l: Vec<String> = own::devices().into_iter().filter(|i| !own::is_mic(i) && own::on(i)).collect();
        let on = !l.iter().any(|i| own::playing(i));
        if on && !own::busy() { for i in &l { own::stays(i) } }
        let ok = !l.is_empty() && l.iter().all(|i| own::play(i, on));
        let (a, b) = if l.is_empty() { ("Headphone filter", "FIRST SWITCH IT ON: TOOLS, HEADPHONES") } else if !ok { ("Headphone filter", "THAT DID NOT WORK") } else if on { ("Headphone filter on", "DUSKAYDE SOUND") } else { ("Headphone filter off", "AS WINDOWS PLAYS IT") };
        self.play(if on { Ev::On } else { Ev::Off });
        if let Some(n) = &mut self.notch { n.say(&self.s, '\u{E7F6}', a.into(), b.into(), None, !on || !ok, true) } else if let Some(t) = &mut self.tray { t.say(a, b) }
        self.hear_page();
    }
    /// Built like MIC FILTER: a card that never changes its size, names under it, and every button in one place
    pub fn build_hear(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32) {
        let Some(x) = &self.li.hear else { return };
        let head = |v: &mut Vec<(Rect, Act)>, y: &mut f32, a: &str, b: &str| { v.push((rect(0.0, *y, w, 28.0), Act::Head(a.into(), b.into()))); *y += 34.0 };
        let row = |v: &mut Vec<(Rect, Act)>, y: &mut f32, l: &[H], h: f32| { let q = (w + 8.0) / l.len() as f32; for (i, m) in l.iter().enumerate() { v.push((rect(i as f32 * q, *y, q - 8.0, h), Act::Hear(*m))) } *y += h + 14.0 };
        v.push((rect(0.0, y, w, 84.0), Act::Hear(H::Top)));
        v.push((rect(w - 60.0, y + 6.0, 52.0, 34.0), Act::Hear(H::Power)));
        match x.now {
            Now::Try(_) => { v.push((rect(w - 170.0, y + 44.0, 74.0, 30.0), Act::Hear(H::Yes))); v.push((rect(w - 92.0, y + 44.0, 78.0, 30.0), Act::Hear(H::No))) }
            Now::Rest if x.me.as_ref().is_some_and(|m| m.ours) && x.stale => v.push((rect(w - 170.0, y + 44.0, 156.0, 30.0), Act::Hear(H::Renew))),
            _ => {}
        }
        y += 94.0;
        let q = w / SECTS.len() as f32;
        for i in 0..SECTS.len() { v.push((rect(i as f32 * q, y, q, 40.0), Act::Hear(H::Sect(i)))) }
        y += 54.0;
        if x.me.is_none() { return v.push((rect(0.0, y, w, 24.0), Act::Note("Nothing that plays sound is plugged in".into(), true))); }
        let wide = w > 560.0;
        match x.sect {
            0 => {
                head(v, &mut y, "MY SOUNDS", if wide { "One click changes to it. Files can also be dropped here" } else { "One click changes to it" });
                row(v, &mut y, &[H::Save, H::Add], 34.0);
                for i in 0..x.rows.len() {
                    v.push((rect(0.0, y, w, 48.0), Act::Hear(H::Preset(i))));
                    v.push((rect(w - 42.0, y + 9.0, 30.0, 30.0), Act::Hear(H::Name(i))));
                    if Some(i) != x.at { v.push((rect(w - 76.0, y + 9.0, 30.0, 30.0), Act::Hear(H::Away(i)))) }
                    y += 53.0;
                }
            }
            1 => {
                head(v, &mut y, "HOW LOUD", if x.top() > 0.05 { "Above 0 dB it can crackle" } else { "" });
                row(v, &mut y, &[H::Less, H::Loud, H::More, H::Room], 34.0);
                head(v, &mut y, "EQUALIZER", if x.fixed.is_some() { "It has lines for single speakers: it is used as it is" } else if wide { "Drag a point. Click: a new one. Right click: away. Wheel: how wide" } else { "Drag, click, right click, wheel" });
                v.push((rect(0.0, y, w, 230.0), Act::Hear(H::Eq)));
                y += 242.0;
                row(v, &mut y, &[H::Low, H::High, H::Flat], 34.0);
                if x.left > 0 { v.push((rect(0.0, y, w, 22.0), Act::Note(format!("{} line{} of the file left out: Duskayde Sound cannot do that yet", x.left, if x.left == 1 { "" } else { "s" }), true))) }
            }
            _ => {
                self.build_move(v, &mut y, w);
                head(v, &mut y, "WHERE YOU HEAR IT", if wide { "Every one has its own filter" } else { "" });
                for i in 0..x.list.len() { v.push((rect(0.0, y, w, 50.0), Act::Hear(H::Which(i)))); y += 56.0 }
                y += 8.0;
                head(v, &mut y, "HOW IT WORKS", "");
                v.push((rect(0.0, y, w, 78.0), Act::Hear(H::Switch)));
            }
        }
    }
    pub unsafe fn hear_click(&mut self, m: H) {
        let Some(x) = &mut self.li.hear else { return };
        if x.idle(m) { return; }
        if let H::Sect(i) = m { if i != x.sect { self.li.sect.1 = i; self.li.note.clear(); self.scroll = Glide::new(0.0); self.play(Ev::Tab); self.hear_load(); self.list_show() } return; }
        let Some(me) = x.me.clone() else { return };
        if m == H::Power { if x.now == Now::Rest { self.hear_click(if me.ours { H::On } else { H::Switch }) } return; }
        self.li.note.clear();
        let id = me.m.id.clone();
        let name = format!("{}, {}", me.m.name, me.m.dev);
        let mut ev = Ev::Tab;
        match m {
            H::Eq | H::Loud | H::Top | H::Power | H::Sect(_) => return,
            H::Which(i) => { let Some(o) = x.list.get(i) else { return }; let k = o.m.id.clone(); self.s.put("hear_sel", k) }
            H::Switch => {
                if x.now != Now::Rest || own::busy() { return; }
                if me.ours {
                    if !self.sure(&format!("Take Duskayde Sound off {name}?\n\nWhat was there before comes back. Windows asks you once, and all sound is gone for some seconds.")) { return; }
                    ev = Ev::Off;
                    own::go("off", &id);
                } else {
                    let t = text_for(&me);
                    if !self.own_sure(&id, &name) { return; }
                    if !own::give(&id, &t, true) { self.li.note = "Windows did not let Duskayde write the filter".into() } else { own::go("try", &id); ev = Ev::On }
                }
            }
            H::Renew => { if own::busy() { return; } own::go("put", &id) }
            H::Yes => { own::keep(true); ev = Ev::On }
            H::No => { own::keep(false); ev = Ev::Off }
            H::On => { let on = !x.on; ev = if on { Ev::On } else { Ev::Off }; if on && !own::busy() { own::stays(&id) } if !own::play(&id, on) { self.li.note = "Windows did not let Duskayde write the filter".into() } }
            H::Low | H::High => { if x.fixed.is_some() || x.bands.len() >= 30 { return; } x.bands.push(if m == H::Low { Band { kind: Kind::Low, f: 105.0, g: 2.0, q: 0.7 } } else { Band { kind: Kind::High, f: 8000.0, g: 2.0, q: 0.7 } }); self.play(Ev::On); return self.hear_new() }
            H::Flat => {
                if x.fixed.is_none() && x.bands.is_empty() && x.pre == 0.0 { return; }
                if x.at.is_none() && !self.sure("Take all points away?\n\nThis filter is not saved under MY SOUNDS, so it is gone then.") { return; }
                let Some(x) = &mut self.li.hear else { return };
                (x.pre, x.bands, x.fixed) = (0.0, vec![], None);
                self.play(Ev::Off);
                return self.hear_new()
            }
            H::Less | H::More => { x.pre = ((x.pre + if m == H::Less { -0.5 } else { 0.5 }) * 10.0).round().clamp(-300.0, 120.0) / 10.0; self.play(ev); return self.hear_new() }
            H::Room => { x.pre = ((x.pre - x.top()) * 10.0).floor() / 10.0; self.play(Ev::On); return self.hear_new() }
            H::Preset(i) => {
                if Some(i) == x.at { return; }
                let n = x.rows[i].0.clone();
                let lose = x.at.is_none() && !(x.bands.is_empty() && x.fixed.is_none());
                if lose { let (t, s) = (own::mine(&id).unwrap_or_else(|| text_for(&me)), self.sounds()); s.put(&s.auto_as("SOUND"), true, &t); } // never lose it
                let Some(t) = self.sounds().text(&n) else { return };
                if !own::give(&id, &t, own::playing(&id) || !me.ours) { self.li.note = "Windows did not let Duskayde write the filter".into() }
            }
            H::Name(i) => { let n = x.rows[i].0.clone(); return self.type_in(Some(App { view: "hear", file: n.clone().into(), name: n.into() })); }
            H::Away(i) => {
                let n = x.rows[i].0.clone();
                if !self.sure(&format!("Take \"{n}\" out of your sounds?\n\nIt is not deleted: the file goes to data\\sound\\Removed.")) { return; }
                ev = Ev::Off;
                if !self.sounds().away(&n, true) { self.li.note = "Windows did not let it go".into() }
            }
            H::Save => {
                let (t, s) = (if x.fixed.is_some() { own::mine(&id).unwrap_or_default() } else { say(x.pre, &x.bands) }, self.sounds());
                let n = s.auto_as("SOUND");
                if !s.put(&n, true, &t) { self.li.note = "Windows did not let Duskayde keep it".into() } else { self.play(Ev::On); self.hear_load(); return self.type_in(Some(App { view: "hear", file: n.clone().into(), name: n.into() })); }
            }
            H::Add => { let l = shell::pick_from(self.h, "Equalizer texts\0*.txt\0All files\0*.*\0", "Add sounds for your headphones", mic::kit().cfg.as_deref()); if l.is_empty() { return; } self.hear_add(l) }
        }
        self.play(ev);
        if !self.li.note.is_empty() { self.scroll.to = 0.0 }
        self.hear_load();
        self.list_show();
    }
    pub unsafe fn hear_named(&mut self, old: &str, new: &str) { self.sounds().rename(old, new); }
    /// Files from outside, picked or dropped on the page. The last one is used
    pub unsafe fn hear_add(&mut self, l: Vec<PathBuf>) {
        let Some(me) = self.li.hear.as_ref().and_then(|x| x.me.clone()) else { return };
        let (s, mut last) = (self.sounds(), None);
        for f in l {
            let dir = f.parent().unwrap_or(Path::new(".")).to_path_buf();
            let small = fs::metadata(&f).is_ok_and(|m| m.len() < 1 << 18);
            // a file that is only about other devices: then it is meant as it is
            let t = micset::read(&f).filter(|_| small).and_then(|t| about(&t, &dir, Some(&me.m)).or_else(|| about(&t, &dir, None)));
            let Some(t) = t.map(|t| crate::moving::known(&t)).filter(|t| !eq::read(t).0.is_empty()) else { self.li.note = format!("{}: nothing in it for Duskayde Sound", f.file_name().unwrap_or_default().to_string_lossy()); continue };
            let n = s.free(&f.file_stem().map_or(String::new(), |n| n.to_string_lossy().into()));
            if s.put(&n, true, &t) { last = Some(n) } else { self.li.note = "Windows did not let Duskayde keep it".into() }
        }
        self.hear_load();
        if let Some(i) = last.and_then(|n| self.li.hear.as_ref()?.rows.iter().position(|r| r.0 == n)) { let note = std::mem::take(&mut self.li.note); self.hear_click(H::Preset(i)); if self.li.note.is_empty() { self.li.note = note } }
    }

    // ------------------------------------------------------------ the points
    fn hear_spot(&self, x: f32, y: f32) -> Option<(Rect, f32, f32)> {
        if !self.listed() || self.tab != HEAR { return None; }
        let a = self.area();
        let r = self.li.rows().iter().find(|r| matches!(r.1, Act::Hear(H::Eq)))?.0;
        Some((field(r), x - a.l, y - a.t + self.scroll.v)).filter(|_| y > a.t && y < a.b)
    }
    fn hear_near(&self, x: f32, y: f32) -> Option<usize> {
        let (r, x, y) = self.hear_spot(x, y)?;
        let v = self.li.hear.as_ref().filter(|v| v.fixed.is_none())?;
        v.bands.iter().map(|b| { let a = dot(r, b); (a.0 - x).hypot(a.1 - y) }).enumerate().filter(|d| d.1 < 15.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|d| d.0)
    }
    pub unsafe fn hear_grab(&mut self, x: f32, y: f32) -> bool {
        let Some((r, px, py)) = self.hear_spot(x, y).filter(|(r, x, y)| *x >= r.l && *x <= r.r && *y >= r.t && *y <= r.b) else { return false };
        let g = self.hear_near(x, y);
        let Some(v) = self.li.hear.as_mut().filter(|v| v.fixed.is_none()) else { return false };
        let i = match g { Some(i) => i, None if v.bands.len() < 30 => { let (f, g) = value(r, px, py); v.bands.push(Band { kind: Kind::Peak, f, g, q: 1.0 }); v.bands.len() - 1 } None => return false };
        self.li.grab = Some(Some(i));
        self.hear_drag(x, y);
        true
    }
    pub unsafe fn hear_drag(&mut self, x: f32, y: f32) {
        let a = self.area();
        let (Some(Some(i)), Some((r, px, py))) = (self.li.grab, self.hear_spot(x, y.clamp(a.t + 1.0, a.b - 1.0))) else { return };
        let Some(v) = &mut self.li.hear else { return };
        let (f, g) = value(r, px, py);
        if let Some(b) = v.bands.get_mut(i) { b.f = f; if matches!(b.kind, Kind::Peak | Kind::Low | Kind::High) { b.g = g } }
        v.hold = Some(i);
        // you hear it while you drag
        if v.wrote.elapsed().as_millis() > 300 { v.wrote = Instant::now(); if let Some(x) = &self.li.hear { self.hear_give(x); } }
        self.list_draw();
        self.g.commit();
    }
    pub unsafe fn hear_drop(&mut self) { self.li.grab = None; self.hear_new() }
    /// Right click: a point goes away; on a sound of yours: another name
    pub unsafe fn hear_menu(&mut self, m: H) {
        if let H::Preset(i) = m { return self.hear_click(H::Name(i)); }
        let (H::Eq, Some(i)) = (m, self.hear_near(self.last_at.0, self.last_at.1)) else { return };
        if let Some(v) = &mut self.li.hear { v.bands.remove(i); }
        self.play(Ev::Off);
        self.hear_new();
    }
    pub unsafe fn hear_wheel(&mut self, d: f32) -> bool {
        if !self.scroll.still() { return false; }
        let Some(i) = self.hear_near(self.last_at.0, self.last_at.1) else { return false };
        if let Some(v) = &mut self.li.hear { v.bands[i].q = ((v.bands[i].q * 1.15f64.powf(d as f64)) * 100.0).round().clamp(20.0, 1200.0) / 100.0 }
        self.hear_new();
        true
    }
}

// ---------------------------------------------------------------- the picture: 20 to 20000 Hz, 15 dB up and down
const TOP: f64 = 15.0;
fn field(r: Rect) -> Rect { rect(r.l + 38.0, r.t + 14.0, r.r - r.l - 54.0, r.b - r.t - 44.0) }
fn spot(r: Rect, f: f64, g: f64) -> (f32, f32) { (r.l + ((f / 20.0).max(0.01).ln() / 1000f64.ln()) as f32 * (r.r - r.l), (r.t + r.b) / 2.0 - (g / TOP) as f32 * (r.b - r.t) / 2.0) }
fn dot(r: Rect, b: &Band) -> (f32, f32) { spot(r, b.f.clamp(20.0, 20000.0), if matches!(b.kind, Kind::Peak | Kind::Low | Kind::High) { b.g.clamp(-TOP, TOP) } else { 0.0 }) }
fn value(r: Rect, x: f32, y: f32) -> (f64, f64) {
    let f = 20.0 * 1000f64.powf(((x - r.l) / (r.r - r.l)).clamp(0.0, 1.0) as f64);
    let s = if f < 100.0 { 1.0 } else if f < 1000.0 { 5.0 } else { 50.0 };
    let g = (((r.t + r.b) / 2.0 - y) / ((r.b - r.t) / 2.0)) as f64 * TOP;
    ((f / s).round() * s, (g * 5.0).round().clamp(-75.0, 75.0) / 5.0)
}
fn hz(f: f64) -> String { if f >= 1000.0 { format!("{} kHz", (f / 10.0).round() / 100.0) } else { format!("{f:.0} Hz") } }
unsafe fn picture(p: &Pen, r: Rect, x: &View, t: Theme) {
    let f = field(r);
    for d in [-10.0, -5.0, 0.0, 5.0, 10.0] { let y = spot(f, 100.0, d).1; p.fill(rect(f.l, y - 0.5, f.r - f.l, 1.0), 0.0, WHITE.a(if d == 0.0 { 0.20 } else { 0.07 })); p.text(&if d > 0.0 { format!("+{d}") } else { format!("{d}") }, rect(r.l + 6.0, y - 8.0, 27.0, 16.0), 10.0, false, t.dim, Al::R) }
    for (h, s) in [(50.0, "50"), (100.0, "100"), (300.0, "300"), (1000.0, "1k"), (3000.0, "3k"), (10000.0, "10k")] { let q = spot(f, h, 0.0).0; p.fill(rect(q - 0.5, f.t, 1.0, f.b - f.t), 0.0, WHITE.a(0.07)); p.text(s, rect(q - 20.0, f.b + 3.0, 40.0, 14.0), 10.0, false, t.dim, Al::C) }
    let e = Eq::new(&x.steps(), 96000, 2, 3);
    let n = 200;
    let l: Vec<[f32; 2]> = (0..=n).map(|i| { let h = 20.0 * 1000f64.powf(i as f64 / n as f64); let q = spot(f, h, e.at(h, 96000.0).clamp(-TOP, TOP)); [q.0, q.1] }).collect();
    let mid = (f.t + f.b) / 2.0;
    let area: Vec<[f32; 2]> = l.iter().copied().chain([[f.r, mid], [f.l, mid]]).collect();
    p.polys(&[area], (0.0, f.t), (0.0, f.b), &[(0.0, t.red.a(0.30)), (0.5, t.red.a(0.06)), (1.0, t.red.a(0.22))]);
    p.line(&l, 5.0, t.red.a(0.18));
    p.line(&l, 2.0, t.red);
    if x.fixed.is_some() { return; }
    for (i, b) in x.bands.iter().enumerate() {
        let a = dot(f, b);
        if x.hold == Some(i) { p.fill(rect(a.0 - 12.0, a.1 - 12.0, 24.0, 24.0), 12.0, t.red.a(0.28)) }
        p.fill(rect(a.0 - 7.0, a.1 - 7.0, 14.0, 14.0), 7.0, t.text);
        p.fill(rect(a.0 - 4.0, a.1 - 4.0, 8.0, 8.0), 4.0, if b.kind == Kind::Peak { t.red } else { t.steel });
    }
    if let Some(b) = x.hold.and_then(|i| x.bands.get(i)) {
        let a = dot(f, b);
        let q = rect((a.0 - 72.0).clamp(f.l, f.r - 144.0), if a.1 > f.t + 34.0 { a.1 - 38.0 } else { a.1 + 16.0 }, 144.0, 22.0);
        p.fill(q, 11.0, t.bg.a(0.92));
        p.stroke(q, 11.0, t.red.a(0.8), 1.0);
        p.text(&format!("{}   {:+.1} dB", hz(b.f), b.g), q, 11.5, true, t.text, Al::C)
    }
}
fn card(p: &Pen, r: Rect, q: f32, t: Theme) { unsafe { p.fill(r, q, t.bg.a(0.42)); p.fill(r, q, WHITE.a(0.06)); p.stroke(r, q, WHITE.a(0.08), 1.0) } }
pub unsafe fn button(p: &Pen, r: Rect, s: &str, full: bool, t: Theme) { p.fill(r, (r.b - r.t) / 2.0, if full { t.red.a(0.9) } else { WHITE.a(0.10) }); p.text(s, r, 11.5, true, if full { ink(t.red) } else { t.text }, Al::C) }
unsafe fn switch(p: &Pen, r: Rect, on: bool, t: Theme) {
    let q = rect(r.r - 44.0, (r.t + r.b) / 2.0 - 9.0, 34.0, 18.0);
    p.fill(q, 9.0, if on { t.red } else { WHITE.a(0.13) });
    p.fill(rect(if on { q.r - 15.5 } else { q.l + 2.5 }, q.t + 2.5, 13.0, 13.0), 6.5, if on { ink(t.red) } else { t.dim });
}
unsafe fn line(p: &Pen, r: Rect, g: char, on: bool, a: &str, b: &str, end: f32, bad: bool, t: Theme) {
    let c = (r.t + r.b) / 2.0;
    p.icon(g, rect(r.l + 12.0, c - 17.0, 34.0, 34.0), 20.0, if on { t.red } else { t.steel });
    p.text(a, rect(r.l + 56.0, c - 20.0, r.r - r.l - 56.0 - end, 20.0), 14.0, true, t.text, Al::L);
    p.text(b, rect(r.l + 56.0, c + 1.0, r.r - r.l - 56.0 - end, 18.0), 11.5, false, if bad { t.red } else { t.dim }, Al::L);
}
/// The big switch, the same on both pages
pub unsafe fn sound_card(p: &Pen, r: Rect, t: Theme, on: bool, now: &Now, eq: bool, stale: bool, mic: bool) {
    card(p, r, 14.0, t);
    let live = on || *now != Now::Rest;
    p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(if live { 0.24 } else { 0.08 })), (1.0, t.steel.a(0.07))]);
    p.stroke(r, 14.0, if live { t.red.a(0.6) } else { WHITE.a(0.10) }, 1.2);
    let (a, b, end) = match now {
        Now::Ask => ("DUSKAYDE SOUND".into(), "Windows asks you now. Press Yes, then wait for the sound", 60.0),
        Now::Try(n) => (format!("{}  \u{b7}  {}:{:02}", if mic { "DO THEY HEAR YOU?" } else { "DOES IT SOUND RIGHT?" }, n / 60, n % 60), if mic { "Answer on the card above. No answer: the old one comes back" } else { "Play something. No answer: the old one comes back" }, 224.0),
        Now::Rest => ("DUSKAYDE SOUND".into(), if on && !own::open() { "Another program shut Windows' sound for it" } else if on && stale { "A newer one came with this Duskayde" } else if on { "Works inside the sound of Windows. Nothing else is needed" } else if eq { "Now Equalizer APO works here. Duskayde can take over" } else { "Your filter, with nothing else to install" }, if on && stale { 160.0 } else { 60.0 }),
    };
    line(p, r, '\u{E995}', live, &a, b, end, false, t);
    if *now == Now::Rest { switch(p, r, on, t) }
}
pub unsafe fn move_card(p: &Pen, r: Rect, t: Theme, b: &str) {
    card(p, r, 14.0, t);
    p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(0.26)), (1.0, t.steel.a(0.16))]);
    p.stroke(r, 14.0, t.red.a(0.8), 1.3);
    line(p, r, '\u{E8AB}', true, "MOVE FROM EQUALIZER APO", b, 126.0, false, t);
}
pub unsafe fn yes_no(p: &Pen, r: Rect, t: Theme, yes: bool) { button(p, r, if yes { "KEEP IT" } else { "GO BACK" }, yes, t) }
pub unsafe fn draw(p: &Pen, r: Rect, m: H, x: &View, t: Theme, key: &str) {
    match m {
        H::Which(i) => if let Some(o) = x.list.get(i) {
            let me = x.me.as_ref().is_some_and(|m| m.m.id == o.m.id);
            card(p, r, 11.0, t);
            if me { p.fill(r, 11.0, t.red.a(0.16)); p.stroke(r, 11.0, t.red.a(0.8), 1.2) }
            line(p, r, '\u{E7F6}', me, &format!("{}  \u{b7}  {}", o.m.dev, o.m.name), if o.ours { "Duskayde Sound works on it" } else if o.eq { "Equalizer APO works on it" } else { "As Windows plays it" }, 14.0, false, t);
        },
        H::Switch => sound_card(p, r, t, x.me.as_ref().is_some_and(|m| m.ours), &x.now, x.me.as_ref().is_some_and(|m| m.eq), x.stale, false),
        H::Yes | H::No => yes_no(p, r, t, m == H::Yes),
        H::Renew => button(p, r, if own::open() { "UPDATE" } else { "FIX IT" }, true, t),
        H::Top => {
            card(p, r, 14.0, t);
            let on = x.on && x.me.as_ref().is_some_and(|m| m.ours);
            p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(if on { 0.24 } else { 0.06 })), (1.0, t.steel.a(0.07))]);
            p.stroke(r, 14.0, if on { t.red.a(0.6) } else { WHITE.a(0.10) }, 1.2);
            p.text("HEADPHONES", rect(r.l + 18.0, r.t + 11.0, 160.0, 20.0), 15.0, true, t.text, Al::L);
            p.text(&format!("{}{}", if on { "ON" } else { "OFF" }, if key.is_empty() { String::new() } else { format!("  \u{b7}  {key}") }), rect(r.r - 300.0, r.t + 8.0, 232.0, 30.0), 11.5, true, t.dim, Al::R);
            let ours = x.me.as_ref().is_some_and(|m| m.ours);
            let say = if !x.note.is_empty() { x.note.clone() } else { match x.now {
                Now::Ask => "Windows asks you now. Press Yes, then wait for the sound".into(),
                Now::Try(n) => format!("Does it sound right?  {}:{:02}   No answer: the old sound comes back", n / 60, n % 60),
                _ if ours && x.stale => if own::open() { "A newer sound engine came with this Duskayde" } else { "Another program shut Windows' sound for it" }.into(),
                _ => match &x.me { None => "Nothing is plugged in".into(), Some(o) => format!("{}  \u{b7}  {}", x.at.and_then(|i| x.rows.get(i)).map_or("Your sound, not saved yet".into(), |r| r.0.clone()), o.m.dev) },
            } };
            p.para(&say, rect(r.l + 18.0, r.t + 35.0, r.r - r.l - 206.0, 34.0), 11.5, false, if !x.note.is_empty() { t.text } else if ours && x.stale { t.red } else { t.dim }, false);
        }
        H::Power => switch(p, rect(r.l, r.t, r.r - r.l + 2.0, r.b - r.t), x.on && x.me.as_ref().is_some_and(|m| m.ours), t),
        H::On => {}
        H::Sect(i) => crate::micui::sect(p, r, SECTS[i], i == x.sect, i == 2 && (x.moves || x.stale && x.me.as_ref().is_some_and(|m| m.ours)), t),
        H::Eq => { card(p, r, 14.0, t); picture(p, r, x, t) }
        H::Low => button(p, r, "+ BASS", false, t),
        H::High => button(p, r, "+ TREBLE", false, t),
        H::Flat => button(p, r, "ALL AWAY", false, t),
        H::Less => button(p, r, "QUIETER", false, t),
        H::More => button(p, r, "LOUDER", false, t),
        H::Loud => p.text(&format!("{:+.1} dB", x.pre), r, 15.0, true, t.text, Al::C),
        H::Room => button(p, r, "MAKE ROOM", true, t),
        H::Preset(i) => if let Some(q) = x.rows.get(i) {
            card(p, r, 11.0, t);
            let on = x.at == Some(i);
            if on { p.fill(r, 11.0, t.red.a(0.16)); p.stroke(r, 11.0, t.red.a(0.8), 1.2) }
            line(p, r, '\u{E9E9}', on, &q.0, &q.1, if on { 50.0 } else { 86.0 }, false, t);
        },
        H::Name(_) => p.icon('\u{E70F}', r, 14.0, t.dim),
        H::Away(_) => p.icon('\u{E711}', r, 12.0, t.dim),
        H::Save => button(p, r, "SAVE", !x.idle(m), t),
        H::Add => button(p, r, "ADD A TEXT FILE", false, t),
    }
    if x.idle(m) { p.fill(r, (r.b - r.t) / 2.0, t.bg.a(0.62)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: &str = "Preamp: -3 dB\nFilter 1: ON LSC Fc 105 Hz Gain 4.1 dB Q 0.70\nFilter 2: ON PK Fc 5072 Hz Gain -4.3 dB Q 5.80\nFilter: ON HPQ Fc 80 Hz Q 0.541";
    #[test]
    fn written_and_read_again() {
        let a = take(T);
        let b = take(&say(a.0, &a.1));
        assert!(a.0 == b.0 && a.1 == b.1 && a.1.len() == 3 && a.2.is_none());
        assert!(take("Channel: L\nPreamp: -3 dB").2.is_some() && take("Channel: all\nPreamp: -3 dB").2.is_none());
    }
    #[test]
    fn only_what_is_about_it() {
        let d = std::env::temp_dir().join("nd-hear");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("dt900.txt"), T).unwrap();
        let m = |n: &str| Mic { name: n.into(), dev: "Sound Blaster GC7".into(), id: "{1}".into(), ..Mic::default() };
        let c = "# mine\nDevice: Speakers Sound Blaster GC7\nInclude: dt900.txt\nDevice:  Headset Earphone Sound Blaster GC7\nPreamp: -6 dB\nDevice: Microphone Sound Blaster GC7\nPreamp: 7 dB\nInclude: \\\\pc\\x.txt";
        assert_eq!(take(&about(c, &d, Some(&m("Speakers"))).unwrap()).1.len(), 3);
        assert_eq!(take(&about(c, &d, Some(&m("Headset Earphone"))).unwrap()).0, -6.0);
        assert!(about(c, &d, Some(&m("TV"))).is_none() && about("hello: you", &d, None).is_none());
    }
    #[test]
    fn where_the_mouse_is() {
        let r = rect(0.0, 0.0, 600.0, 200.0);
        for (f, g) in [(20.0, 0.0), (55.0, 3.4), (500.0, -7.0), (5050.0, 15.0), (20000.0, -15.0)] { let a = spot(r, f, g); assert_eq!(value(r, a.0, a.1), (f, g)) }
    }
}
