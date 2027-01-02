//! The page MIC FILTER of TOOLS: what you say about yours, the preset, hearing yourself, and the guard. mic.rs does the work.
use crate::{gfx::*, lists::Act, micset::{self, Row, What}, mic::{self, Ear, Mic, Said, State, Want, FAR, FIXES, KINDS, NOISE, PAGES}, panel::*, shell, sound::Ev, store::Theme, lists::ink, own::{self, Now}, dsp::{self, Band, Kind, Set}, fit::Found};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum M { Which(usize), Setup, Kind(usize), Far(usize), Noise(usize), Own, Measure, Hear, Use, Back, Fix(usize), Reset, Keep, Page(usize), Zip, Tips, Smart(bool), Learn, Same, Line(usize), Before, After, Eq, Stage(usize), Made, Over, Engine, Preset(usize), Name(usize), Away(usize), Save, Into, Add, Text, Cancel, Free, Sound, Yes, No, Renew, Top, Power, Meter, Voice(usize), Open(usize), Knobs, Slide(usize), Sect(usize), Echo, Told }
/// The parts of the page. The card above them and every button in them have one place, whatever is on or off: what cannot be used now is dim
pub const SECTS: [(&str, char); 4] = [("MY FILTERS", '\u{E8FD}'), ("MAKE ONE", '\u{E9D9}'), ("ADJUST", '\u{E9E9}'), ("SET UP", '\u{E713}')];
/// What the last round found, until Duskayde closes
pub struct Learned { pub tried: usize, pub lines: Vec<Found> }
const STAGES: [&str; 7] = ["NOISE REMOVER", "SHOUT GUARD", "GATE", "EQUALIZER", "LEVELER", "LIMITER", "DE-ESSER"];
const ABOUT: [&str; 7] = ["Fan, air conditioning, keyboard", "A shout is never taken for noise", "Quieter while you do not talk", "Low, middle and high. The curve is below", "Quiet and loud words alike", "Never above -3 dB, also when you shout", "Softer S sounds, only when they are sharp"];
const ORDER: [usize; 7] = [0, 1, 2, 3, 6, 4, 5]; // the way your voice goes
const HELD: usize = 100; // a slider is held, not a point of the equalizer
const TONES: [(Kind, f32); 3] = [(Kind::Low, 120.0), (Kind::Peak, 900.0), (Kind::High, 6000.0)];
/// One slider: name, from, to, value, how it is said
struct Knob { name: &'static str, lo: f32, hi: f32, v: f32, says: String }
/// How much of the noise goes, in percent, and back. 100 = all
fn strength(soft: f32) -> f32 { if soft == 0.0 { 100.0 } else { (100.0 * (1.0 - dsp::amp(soft))).round() } }
fn softly(p: f32) -> f32 { if p >= 99.5 { 0.0 } else { dsp::db(1.0 - p / 100.0).clamp(-40.0, -1.0) } }
/// The sliders of a part. engine = our own does the work, only it knows all of them
fn knobs(i: usize, s: &Set, engine: bool) -> Vec<Knob> {
    let k = |name, lo, hi, v: f32, says: String| Knob { name, lo, hi, v, says };
    let db = |name, lo, hi, v: f32| k(name, lo, hi, v, format!("{v:.0} dB"));
    let ms = |name, lo, hi, v: f32| k(name, lo, hi, v, format!("{v:.0} ms"));
    let part = |name, lo, hi, v: f32| k(name, lo, hi, v, format!("{v:.0} %"));
    let mut l = match i {
        0 => vec![part("HOW MUCH GOES", 50.0, 100.0, strength(s.soft)), part("ONLY VOICES", 10.0, 95.0, s.vad * 100.0), ms("STAYS OPEN", 0.0, 1000.0, s.hold * 10.0)],
        2 => vec![db("OPENS AT", -60.0, -20.0, s.line), db("QUIETER BY", 0.0, 60.0, -s.down), ms("OPENS IN", 1.0, 100.0, s.att), ms("CLOSES IN", 20.0, 1000.0, s.rel)],
        3 => ["BASS", "MIDDLE", "TREBLE"].into_iter().zip(TONES).map(|(n, t)| { let g = tone(s, t).map_or(0.0, |e| if s.eq[e].on { s.eq[e].g } else { 0.0 }); k(n, -12.0, 12.0, g, format!("{g:+.1} dB")) }).collect(),
        4 => vec![k("STRENGTH", 1.0, 8.0, s.ratio, format!("{:.1} : 1", s.ratio)), db("STARTS AT", -40.0, -6.0, s.over), db("THEN LOUDER BY", -6.0, 20.0, s.up)],
        6 => vec![part("STRENGTH", 5.0, 100.0, s.ess * 100.0)],
        _ => vec![],
    };
    if !engine { if i == 0 { l.remove(0); } else if i == 2 { l.truncate(2) } }
    l
}
fn tone(s: &Set, t: (Kind, f32)) -> Option<usize> { s.eq.iter().position(|e| e.kind == t.0 && e.f == t.1) }
/// A slider went there
fn turn(s: &mut Set, i: usize, j: usize, v: f32, engine: bool) {
    let r = v.round();
    match (i, if i == 0 && !engine { j + 1 } else { j }) {
        (0, 0) => (s.soft, s.clean) = (softly(r), true), (0, 1) => (s.vad, s.clean) = (r / 100.0, true), (0, _) => (s.hold, s.clean) = ((v / 10.0).round(), true),
        (2, 0) => (s.line, s.gate) = (r, true), (2, 1) => (s.down, s.gate) = (-r, true), (2, 2) => (s.att, s.gate) = (r, true), (2, _) => (s.rel, s.gate) = ((v / 10.0).round() * 10.0, true),
        (3, j) => { let g = (v * 2.0).round() / 2.0; match tone(s, TONES[j]) { Some(e) => (s.eq[e].g, s.eq[e].on) = (g, true), None if s.eq.len() < 12 && g != 0.0 => s.eq.push(dsp::band(TONES[j].0, TONES[j].1, g, 0.7)), _ => {} } }
        (4, 0) => (s.ratio, s.even) = ((v * 2.0).round() / 2.0, true), (4, 1) => (s.over, s.even) = (r, true), (4, _) => s.up = r,
        (6, _) => s.ess = r / 100.0,
        _ => {}
    }
}
fn works(i: usize, s: &Set) -> bool { match i { 0 => s.clean, 1 => s.loud, 2 => s.gate, 3 => s.eq.iter().any(|e| e.on), 4 => s.even, 5 => s.limit, _ => s.ess > 0.0 } }
fn track(r: Rect) -> Rect { rect(r.l + 14.0, r.t + 29.0, r.r - r.l - 28.0, 6.0) }
const READ: &str = "Talk like you do with friends: loud, soft, and a short laugh";
pub struct View { smart: bool, round: usize, made: bool, play: bool, tone: Vec<f32>, set: Set, lines: Vec<Found>, tried: usize, hold: Option<Option<usize>>, kit: mic::Kit, list: Vec<Mic>, want: Want, me: Option<Mic>, used: bool, own: bool, state: State, keep: bool, zip: bool, ear: (Ear, f32), rows: Vec<Row>, at: usize, text: bool, same: bool, plain: bool, from: String, held: bool, ours: bool, sound: Now, stale: bool, loud: [f32; 2], part: usize, voice: Option<usize>, voices: bool, meter: bool, moves: bool, pub sect: usize, pub note: String }
impl View {
    /// Something has to be done in SET UP or beside the switch
    fn waits(&self) -> bool { self.moves || self.ours && self.stale || (self.ours || self.kit.dir.is_some()) && matches!(self.state, State::Lost | State::Off | State::Hand | State::Broken) }
    /// There, but nothing to do for it now
    fn idle(&self, m: M) -> bool {
        let (open, mine) = (self.rows.get(self.at).is_some_and(|r| r.what == What::Open), self.want.mine.is_some() && !self.plain);
        match m {
            M::Save => !open,
            M::Into => !open || self.from.is_empty(),
            M::Text => !self.text,
            M::Same => !mine,
            M::Before | M::After => !(self.play && mine && self.smart),
            M::Made => !(self.smart && self.made),
            M::Over => !(self.smart && self.round > 0),
            M::Voice(_) => self.plain,
            M::Far(_) => self.want.kind == 2,
            M::Noise(_) => self.want.own,
            M::Reset => self.want.fix == [0; 4],
            M::Meter => !self.ours,
            _ => false,
        }
    }
}
const TIPS: &str = "In Discord: Input Profile > Custom, then Noise Suppression, Echo Cancellation and Automatic Gain off. Two that clean the same voice spoil it.\nKeep the microphone 10 to 15 cm from your mouth, a little to the side: no filter does as much.";

impl Panel {
    fn mic_want(&self) -> Want { let mut w = Want::read(&|k| self.s.text(k).to_string()); w.engine |= self.mic_ours().is_some(); w }
    /// The same for the page: a text file shows its own numbers. None = it has parts nobody but Equalizer APO knows
    fn mic_shown(&self) -> Option<Want> {
        let w = self.mic_want();
        let Some(t) = self.mic_text() else { return Some(w) };
        Some(Want { mine: Some(micset::as_set(&t)?), fix: [0; 4], own: false, ..w })
    }
    /// The microphone, when Duskayde Sound works on it; then Equalizer APO has nothing to do with it
    pub fn mic_ours(&self) -> Option<String> { self.mic_me(&mic::list()).filter(|m| m.ours).map(|m| m.id) }
    /// Is your filter on now, whoever does the work?
    pub fn mic_on(&self) -> bool { match self.mic_ours() { Some(i) => own::playing(&i), None => mic::used(&mic::kit()) } }
    /// What Duskayde Sound gets to do
    pub fn mic_words(&self) -> String { match self.mic_text() { Some(t) if micset::translate(&t).is_none() => crate::moving::known(&t), Some(t) => micset::translate(&t).unwrap().words(), None => self.mic_want().set().words() } }
    /// The one you picked; at first one that Equalizer APO already works on
    pub fn mic_me(&self, l: &[Mic]) -> Option<Mic> { let k = self.s.text("mic_sel"); if k.is_empty() { l.first().cloned() } else { l.iter().find(|m| m.key() == k).cloned() } }
    pub fn mic_load(&mut self) {
        self.move_load();
        let (kit, mut list) = (mic::kit(), mic::list());
        let me = self.mic_me(&list);
        list.sort_by_key(|m| (m.dev.clone(), m.name.clone())); // never by what works on it: they would jump away under your mouse
        let state = me.as_ref().map_or(if kit.dir.is_none() { State::NoApo } else { State::Away }, |m| mic::look(&m.key()).0);
        let text = self.mic_text();
        let ours = me.as_ref().is_some_and(|m| m.ours);
        let used = self.mic_on();
        if let Some(t) = &text { if used && if ours { me.as_ref().and_then(|m| own::mine(&m.id)).as_ref() != Some(&self.mic_words()) } else { mic::now(&kit) != micset::live(t, &kit).0 } { unsafe { self.mic_again() } } } // you changed the file
        let (rows, at) = self.mic_rows(&kit);
        let (text, from) = (text.is_some(), self.mic_from());
        let (shown, l) = (self.mic_shown(), &self.li.learned);
        let (plain, want) = (shown.is_none(), shown.unwrap_or_else(|| self.mic_want()));
        let (part, voice) = (self.li.stage, self.mic_voice(&want));
        self.li.mic = Some(View { loud: mic::level(), part, voice, voices: self.s.on("mic_voices"), moves: self.li.moves.is_some(), sect: self.li.sect.0, note: self.li.note.clone(), meter: self.s.on("mic_meter"), ours, sound: me.as_ref().map_or(Now::Rest, |m| own::now(&m.id)), stale: own::stale(), held: mic::on_any(), rows, at, text, same: self.s.on("mic_same"), plain, from, smart: text || self.s.text("mic_smart") != "0", round: if text { 0 } else { self.s.num("mic_round", 0.0) as usize }, made: !text && !self.s.text("mic_made").is_empty() && self.s.text("mic_made") != self.s.text("mic_set"), play: mic::can_play(),
            tone: if text { "" } else { self.s.text("mic_tone") }.split(' ').filter_map(|x| x.parse().ok()).collect(), set: Want { fix: [0; 4], own: false, ..want.clone() }.set(), lines: l.as_ref().map_or(vec![], |l| l.lines.clone()), tried: l.as_ref().map_or(0, |l| l.tried), hold: self.li.grab, used, own: !ours && me.as_ref().is_some_and(|m| mic::has_own(&kit, m)), zip: kit.noise.is_none() && kit.cfg.is_some() && mic::zip().is_some(), want, keep: self.s.on("mic_keep"), ear: mic::ear(), state, me, kit, list });
    }
    /// Which of the ready voices this is. None = changed by hand after one
    fn mic_voice(&self, w: &Want) -> Option<usize> {
        let Some(base) = Set::read(self.s.text("mic_base")).filter(|_| self.mic_text().is_none()) else { return Some(0) };
        let now = w.mine.as_ref()?.save();
        (0..mic::VOICES.len()).find(|i| mic::voiced(&base, *i).save() == now)
    }
    /// One of them. Your own filter waits below it and comes back with MY VOICE
    unsafe fn mic_voice_to(&mut self, i: usize) {
        self.mic_untext();
        let base = Set::read(self.s.text("mic_base")).unwrap_or_else(|| Want { fix: [0; 4], own: false, ..self.mic_want() }.set());
        let s = mic::voiced(&base, i).save();
        if self.s.text("mic_made").is_empty() || self.s.text("mic_smart") == "0" { self.s.put("mic_made", base.save()); self.s.put("mic_tone", String::new()) }
        self.s.put("mic_base", if i == 0 { String::new() } else { base.save() });
        self.s.put("mic_set", s);
        self.s.put("mic_smart", "1".into());
        self.mic_again()
    }
    /// Its key: the next one, also in the middle of a game
    pub unsafe fn mic_voice_next(&mut self) {
        if mic::busy() { return; }
        let shown = self.mic_shown();
        let (a, b) = if shown.is_none() { ("Ready voices", "NOT WITH THIS TEXT FILE") } else if self.s.text("mic_did") != "1" && !self.mic_on() { ("Ready voices", "First use a filter: TOOLS, MIC FILTER") } else {
            let i = self.mic_voice(&shown.unwrap()).map_or(0, |i| (i + 1) % mic::VOICES.len());
            self.li.note.clear();
            self.mic_voice_to(i);
            (mic::VOICES[i].0, if !self.li.note.is_empty() { "THAT DID NOT WORK" } else if self.mic_on() { "YOUR VOICE NOW" } else { "THE FILTER IS OFF NOW" })
        };
        self.play(Ev::Tab);
        if let Some(n) = &mut self.notch { n.say(&self.s, '\u{E720}', a.into(), b.into(), None, false, true) } else if let Some(t) = &mut self.tray { t.say(a, b) }
        self.mic_page()
    }
    /// The level is only listened to while you can see it
    pub unsafe fn mic_meter(&mut self) {
        let id = self.li.mic.as_ref().filter(|x| x.ours && !mic::busy() && !own::busy()).and_then(|x| x.me.as_ref()).map(|m| m.id.clone());
        match id { Some(i) if self.s.on("mic_meter") && self.s.on("mic") && self.listed() && self.tab == MIC && self.in_view() => mic::meter(&i), _ => mic::meter_off() }
    }
    pub unsafe fn mic_loud(&mut self) {
        self.mic_meter();
        if !mic::metering() || self.li.grab.is_some() { return; }
        let Some(x) = &mut self.li.mic else { return };
        let l = mic::level();
        if x.loud.map(f32::to_bits) == l.map(f32::to_bits) { return; }
        x.loud = l;
        self.list_draw();
        self.g.commit()
    }
    /// The guard follows the switch and the microphone you picked
    pub fn mic_guard(&mut self) {
        let k = mic::kit();
        if self.mic_ours().is_none() && mic::stale(&k, &self.mic_want()) { unsafe { self.mic_again() } } // a newer engine came with this Duskayde
        let ours = own::devices().iter().any(|i| own::is_mic(i)); // also one that is not ready yet
        if ours && self.s.text("mic_auto") != "1" { self.s.put("mic_auto", "1".into()); self.s.put("mic_keep", "1".into()) } // up to 3.18 it was off for everyone who did not look for it
        own::AUTO.store(self.s.on("mic_keep"), std::sync::atomic::Ordering::Relaxed);
        if !self.s.on("mic_keep") || !ours && self.s.text("mic_did") != "1" { return mic::guard(""); }
        if self.s.text("mic_sel").is_empty() { if let Some(m) = self.mic_me(&mic::list()) { self.s.put("mic_sel", m.key()) } }
        mic::was_at(self.s.num("mic_place", 0.0) as u32);
        mic::guard(self.s.text("mic_sel"));
    }
    /// Its key: only taken from Windows while there is something to cancel
    pub unsafe fn mic_cancel(&mut self) { if mic::cancel() { self.play(Ev::Off); self.keep_keys(); self.mic_page() } }
    pub unsafe fn mic_news(&mut self) {
        self.mic_keys();
        if let Some(p) = mic::found_at().filter(|p| *p as f32 != self.s.num("mic_place", 0.0)) { self.s.put("mic_place", p.to_string()) }
        let said = mic::said();
        if let Some(x) = &said {
            let name = self.s.text("mic_sel").replace('|', ", ");
            let (a, b) = match x {
                Said::Back => ("Your microphone filter is back", format!("Windows had forgotten {name}. If a program does not hear it yet, open that program again")),
                Said::Hand => ("Your microphone needs you once", format!("{name}: open TOOLS, MIC FILTER and press FIX IT")),
            };
            // right after the start of the PC it only does its work
            if self.s.on("mic_tell") && self.beat > 360 || *x == Said::Hand { if let Some(t) = &mut self.tray { t.say(a, &b) } }
        }
        let freed = mic::freed();
        if let Some(ok) = freed {
            if ok { mic::was_at(0); self.s.put("mic_place", String::new()) }
            self.li.note = if ok { "Every filter is off your microphone. Close Discord and open it again. Still silent? Restart the PC" } else { "It is not done. Press it again and say Yes to Windows, or untick your microphone in Device Selector" }.into();
        }
        let new = mic::round();
        if let Some(r) = &new {
            // nothing to mend: the text file stays the chosen one
            let fits = self.mic_text().is_some() && self.mic_shown().is_some_and(|w| w.set() == r.t.set);
            if !fits {
            self.mic_untext();
            let (now, n) = (Want { own: false, ..self.mic_want() }.set(), &r.t.set);
            // your sound stayed: then the voice that lies over it stays too, and what is below it is mended the same way
            let base = Set::read(self.s.text("mic_base")).filter(|_| crate::fit::cleaned(&now, n) == *n).map(|b| crate::fit::cleaned(&b, n).save());
            let s = n.save();
            self.s.put("mic_made", base.clone().unwrap_or(s.clone()));
            self.s.put("mic_set", s);
            self.s.put("mic_base", base.unwrap_or_default());
            self.s.put("mic_tone", r.t.look.tone.map(|x| x.round().to_string()).join(" "));
            self.s.put("mic_fix", String::new());
            self.s.put("mic_smart", "1".into());
            self.s.put("mic_round", (self.s.num("mic_round", 0.0) as usize + 1).to_string());
            }
            // later rounds: first what changed, then only what is still wrong with the microphone itself
            let lines = r.more.iter().cloned().chain(r.t.found.iter().filter(|f| r.first || matches!(f.what.as_str(), "TOO LOUD, IT CRACKLES" | "LOUD ROOM")).cloned()).collect();
            self.li.learned = Some(Learned { tried: r.t.tried, lines });
            if !fits { self.mic_again() }
        }
        let heard = mic::heard();
        if let Some(h) = heard {
            self.s.put("mic_heard", format!("{:.1} {:.1} {:.1}", h.noise, h.voice, h.peak));
            self.s.put("mic_noise", match h.voice - h.noise { x if x > 28.0 => "0", x if x > 17.0 => "1", _ => "2" }.into());
            self.s.put("mic_fix", String::new()); // what you corrected before was for the old numbers
            self.mic_again();
        }
        if !self.listed() || self.tab != MIC { return; }
        match &mut self.li.mic { Some(v) if said.is_none() && freed.is_none() && heard.is_none() && new.is_none() && mic::busy() && v.ear.0.works() => v.ear = mic::ear(), _ => self.mic_load() }
        self.list_show();
    }
    /// Your choice changed: when the preset is in use, you hear it at once
    pub unsafe fn mic_again(&mut self) {
        self.mic_settle();
        if !self.mic_on() { return; }
        if let Some(i) = self.mic_ours() { if !own::give(&i, &self.mic_words(), true) { self.li.note = "Windows did not let Duskayde write the filter".into() } return; }
        let k = mic::kit();
        if let Some(m) = self.mic_me(&mic::list()) { if let Err(e) = self.mic_apply(&k, &m) { self.li.note = e.into() } }
    }
    fn mic_apply(&self, k: &mic::Kit, m: &Mic) -> Result<(), &'static str> { mic::apply(k, m, &self.mic_want(), self.mic_text().map(|t| micset::live(&t, k).0).as_deref()) }
    unsafe fn mic_use(&mut self, on: bool) -> Result<(), &'static str> {
        let k = mic::kit();
        if let Some(i) = self.mic_ours() {
            if !own::give(&i, &self.mic_words(), on) { return Err("Windows did not let Duskayde write the filter"); }
            if on { self.s.put("mic_did", "1".into()); if !own::busy() { own::stays(&i) } }
            return Ok(());
        }
        if !on { return if mic::undo(&k) { Ok(()) } else { Err("Windows did not let Duskayde write the settings of Equalizer APO") }; }
        if k.dir.is_none() { return Err("Switch DUSKAYDE SOUND on first"); }
        let m = self.mic_me(&mic::list()).ok_or("Your microphone is not there now")?;
        self.mic_apply(&k, &m)?;
        self.s.put("mic_sel", m.key());
        self.s.put("mic_did", "1".into());
        Ok(())
    }
    /// Its key: the preset on or off, any time
    pub unsafe fn mic_key(&mut self) {
        let on = !self.mic_on();
        let r = if on && self.s.text("mic_did") != "1" { Err("First use it once: TOOLS, MIC FILTER") } else { self.mic_use(on) };
        let (a, b) = match r { Ok(()) if on => ("Microphone filter on", "DUSKAYDE"), Ok(()) => ("Microphone filter off", "AS IT WAS BEFORE"), Err(e) => ("Microphone filter", e) };
        self.play(if on { Ev::On } else { Ev::Off });
        if let Some(n) = &mut self.notch { n.say(&self.s, '\u{E720}', a.into(), b.into(), None, !on || r.is_err(), true) } else if let Some(t) = &mut self.tray { t.say(a, b) }
        if self.listed() && self.tab == MIC { self.mic_load(); self.list_show() }
    }
    pub fn build_mic(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32) {
        let Some(x) = &self.li.mic else { return };
        let (busy, apo) = (x.ear.0.works(), !x.ours && x.kit.dir.is_some()); // apo: Equalizer APO does the work
        // the card: always the same size, its buttons always in the same place
        v.push((rect(0.0, y, w, 118.0), Act::Mic(M::Top)));
        v.push((rect(w - 60.0, y + 6.0, 52.0, 34.0), Act::Mic(M::Power)));
        let b = |i: f32, n: f32, row: f32| { let q = 156.0 / n; rect(w - 170.0 + i * q, y + 44.0 + row * 35.0, q - if n > 1.0 { 4.0 } else { 0.0 }, 30.0) };
        match x.sound {
            Now::Try(_) => { v.push((b(0.0, 2.0, 0.0), Act::Mic(M::Yes))); v.push((b(1.0, 2.0, 0.0), Act::Mic(M::No))) }
            Now::Rest if x.ours && x.stale => v.push((b(0.0, 1.0, 0.0), Act::Mic(M::Renew))),
            _ if (x.ours || apo) && matches!(x.state, State::Lost | State::Off | State::Hand | State::Broken) => v.push((b(0.0, 1.0, 0.0), Act::Mic(M::Setup))),
            _ => v.push((b(0.0, 1.0, 0.0), Act::Mic(M::Meter))),
        }
        v.push((b(0.0, 1.0, 1.0), Act::Mic(if busy { M::Cancel } else { M::Hear })));
        y += 128.0;
        let q = w / SECTS.len() as f32;
        for i in 0..SECTS.len() { v.push((rect(i as f32 * q, y, q, 40.0), Act::Mic(M::Sect(i)))) }
        y += 54.0;
        match x.sect { 0 => self.mic_mine_list(v, y, w, x), 1 => self.mic_make(v, y, w, x), 2 => self.mic_adjust(v, y, w, x), _ => self.mic_setup(v, y, w, x) }
    }
    /// Things side by side, all of one size
    fn mic_row(v: &mut Vec<(Rect, Act)>, y: &mut f32, w: f32, n: usize, h: f32, l: &[M]) {
        let q = (w + 8.0) / n as f32;
        for (i, m) in l.iter().enumerate() { v.push((rect((i % n) as f32 * q, *y + (i / n) as f32 * (h + 8.0), q - 8.0, h), Act::Mic(*m))) }
        *y += l.len().div_ceil(n) as f32 * (h + 8.0) + 6.0;
    }
    fn mic_head(v: &mut Vec<(Rect, Act)>, y: &mut f32, w: f32, a: &str, b: &str) { v.push((rect(0.0, *y, w, 28.0), Act::Head(a.into(), b.into()))); *y += 34.0 }
    /// What only grows or shrinks stands last: the list of yours
    fn mic_mine_list(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32, x: &View) {
        let wide = w > 560.0;
        if x.voices {
            Self::mic_head(v, &mut y, w, "READY VOICES", if x.plain { "Not with this text file" } else { "Laid over the filter you picked below" });
            Self::mic_row(v, &mut y, w, if wide { 5 } else { 3 }, 50.0, &(0..mic::VOICES.len()).map(M::Voice).collect::<Vec<_>>());
        }
        if x.rows.is_empty() { return; }
        Self::mic_head(v, &mut y, w, "MY FILTERS", if wide { "One click changes to it. Files can also be dropped here" } else { "One click changes to it" });
        Self::mic_row(v, &mut y, w, if wide { 4 } else { 2 }, 34.0, &[M::Save, M::Into, M::Add, M::Text]);
        for (i, r) in x.rows.iter().enumerate() {
            v.push((rect(0.0, y, w, 48.0), Act::Mic(M::Preset(i))));
            if matches!(r.what, What::Ours | What::Text) { v.push((rect(w - 42.0, y + 9.0, 30.0, 30.0), Act::Mic(M::Name(i)))); if i != x.at { v.push((rect(w - 76.0, y + 9.0, 30.0, 30.0), Act::Mic(M::Away(i)))) } }
            y += 53.0;
        }
    }
    fn mic_make(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32, x: &View) {
        let busy = x.ear.0.works();
        Self::mic_row(v, &mut y, w, 2, 50.0, &[M::Smart(true), M::Smart(false)]);
        if x.plain { v.push((rect(0.0, y, w, 24.0), Act::Note("This text file works as it is. Pick one above for a new filter, the file stays".into(), false))); return; }
        if x.smart {
            v.push((rect(0.0, y, w, 86.0), Act::Mic(M::Learn)));
            if busy { v.push((rect(w - 104.0, y + 27.0, 90.0, 32.0), Act::Mic(M::Cancel))) }
            y += 94.0;
            v.push((rect(0.0, y, w, 48.0), Act::Mic(M::Same)));
            y += 62.0;
            Self::mic_head(v, &mut y, w, "COMPARE", "What it heard from you, without and with the filter");
            Self::mic_row(v, &mut y, w, 2, 36.0, &[M::Before, M::After]);
            Self::mic_row(v, &mut y, w, 2, 34.0, &[M::Made, M::Over]);
            if !x.lines.is_empty() {
                Self::mic_head(v, &mut y, w, &format!("ROUND {}", x.round.max(1)), &format!("{} settings tried on your voice", x.tried));
                for i in 0..x.lines.len() { v.push((rect(0.0, y, w, 46.0), Act::Mic(M::Line(i)))); y += 51.0 }
            }
            return;
        }
        for (a, f) in [("WHAT KIND IS IT", M::Kind as fn(usize) -> M), ("HOW FAR FROM YOUR MOUTH", M::Far), ("NOISE TO TAKE AWAY", M::Noise)] {
            Self::mic_head(v, &mut y, w, a, "");
            Self::mic_row(v, &mut y, w, 3, 50.0, &[f(0), f(1), f(2)]);
        }
        v.push((rect(0.0, y, w, 74.0), Act::Mic(M::Measure)));
        if busy { v.push((rect(w - 104.0, y + 21.0, 90.0, 32.0), Act::Mic(M::Cancel))) }
    }
    /// Quick answers, every part with its sliders, and the curve
    fn mic_adjust(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32, x: &View) {
        if x.plain { v.push((rect(0.0, y, w, 24.0), Act::Note("This text file has parts without sliders. It works as it is".into(), false))); return; }
        let (engine, wide) = (x.want.engine, w > 560.0);
        Self::mic_head(v, &mut y, w, "PARTS", if x.text { "A change makes a new filter. Your file stays" } else { "Pick one, move its sliders" });
        let some: Vec<usize> = ORDER.into_iter().filter(|i| engine || !matches!(i, 1 | 6)).collect(); // only our own engine has these two
        let lw = if wide { (w * 0.42).round() } else { w };
        let top = y;
        for s in &some {
            v.push((rect(0.0, y, lw, 40.0), Act::Mic(M::Open(*s))));
            v.push((rect(lw - 52.0, y + 4.0, 48.0, 32.0), Act::Mic(M::Stage(*s))));
            y += 46.0;
        }
        let r = if wide { rect(lw + 10.0, top, w - lw - 10.0, (y - top - 6.0).max(276.0)) } else { rect(0.0, y + 4.0, w, 276.0) }; // room for four sliders, also when there are less
        v.push((r, Act::Mic(M::Knobs)));
        for j in 0..knobs(x.part, &x.set, engine).len() { v.push((rect(r.l + 4.0, r.t + 60.0 + j as f32 * 52.0, r.r - r.l - 8.0, 46.0), Act::Mic(M::Slide(j)))) }
        y = y.max(r.b) + 14.0;
        Self::mic_head(v, &mut y, w, "NOT RIGHT YET?", "Press what bothers you, more than once if needed");
        Self::mic_row(v, &mut y, w, if wide { 4 } else { 2 }, 34.0, &(0..FIXES.len()).map(M::Fix).collect::<Vec<_>>());
        y -= 6.0;
        Self::mic_row(v, &mut y, w, 1, 32.0, &[M::Reset]);
        Self::mic_head(v, &mut y, w, "EQUALIZER", if wide { "Drag a point. Click: a new one. Right click: away. Wheel: how wide" } else { "Drag, click, right click, wheel" });
        v.push((rect(0.0, y, w, 230.0), Act::Mic(M::Eq)));
    }
    fn mic_setup(&self, v: &mut Vec<(Rect, Act)>, mut y: f32, w: f32, x: &View) {
        let (engine, apo) = (x.want.engine, !x.ours && x.kit.dir.is_some());
        self.build_move(v, &mut y, w);
        Self::mic_head(v, &mut y, w, "YOUR MICROPHONE", "");
        if x.list.is_empty() { v.push((rect(0.0, y, w, 24.0), Act::Note("No microphone is plugged in".into(), true))); y += 32.0 }
        for i in 0..x.list.len() { v.push((rect(0.0, y, w, 50.0), Act::Mic(M::Which(i)))); y += 56.0 }
        y += 8.0;
        Self::mic_head(v, &mut y, w, "HOW IT WORKS", "");
        v.push((rect(0.0, y, w, 78.0), Act::Mic(M::Sound)));
        y += 86.0;
        if x.ours || apo { v.push((rect(0.0, y, w, 78.0), Act::Mic(M::Keep))); y += 86.0 }
        v.push((rect(0.0, y, w, 58.0), Act::Mic(M::Own)));
        y += 66.0;
        v.push((rect(0.0, y, w, 58.0), Act::Mic(M::Echo)));
        if crate::echo::on() { v.push((rect(w - 170.0, y + 14.0, 100.0, 30.0), Act::Mic(M::Told))) }
        y += 66.0;
        if apo {
            v.push((rect(0.0, y, w, 58.0), Act::Mic(M::Engine)));
            y += 66.0;
            for i in [!engine && x.kit.noise.is_none(), !engine && x.kit.rea.is_none()].iter().enumerate().filter(|m| *m.1).map(|m| m.0 + 1) { // free, opens their own page
                let r = rect(0.0, y, w, 58.0);
                v.push((r, Act::Mic(M::Page(i))));
                if i == 1 && x.zip { v.push((rect(r.r - 218.0, r.t + 14.0, 118.0, 30.0), Act::Mic(M::Zip))) }
                y += 66.0;
            }
        }
        y += 6.0;
        let h = unsafe { self.g.para_height(TIPS, 12.0, false, false, w - 32.0) } + 24.0;
        v.push((rect(0.0, y, w, h), Act::Mic(M::Tips)));
        y += h + 10.0;
        if x.held { v.push((rect(0.0, y, w, 34.0), Act::Mic(M::Free))) }
    }
    pub unsafe fn mic_click(&mut self, m: M) {
        if m == M::Power && self.li.mic.as_ref().is_some_and(|x| x.sound != Now::Rest) { return; }
        if m == M::Power { return self.mic_click(if self.li.mic.as_ref().is_some_and(|x| x.used) { M::Back } else { M::Use }); }
        let Some(x) = &self.li.mic else { return };
        if x.idle(m) { return; }
        let (want, me, used, own) = (x.want.clone(), x.me.clone(), x.used, x.own);
        self.li.note.clear();
        let mut ev = Ev::Tab;
        let mut new = true; // the preset is another one now
        match m {
            M::Which(i) => {
                let Some(k) = x.list.get(i).map(|m| m.key()) else { return };
                if me.as_ref().is_some_and(|m| m.key() == k) { new = false } else {
                    if used && me.as_ref().is_some_and(|m| !m.ours) { mic::undo(&mic::kit()); } // that one was made for the other microphone
                    self.s.put("mic_sel", k);
                    self.mic_over();
                    for k in ["mic_heard", "mic_place", "mic_did"] { self.s.put(k, String::new()) }
                    self.mic_guard();
                    new = false;
                }
            }
            M::Kind(i) | M::Far(i) | M::Noise(i) => self.s.put(match m { M::Kind(_) => "mic_kind", M::Far(_) => "mic_far", _ => "mic_noise" }, i.to_string()),
            M::Own => { self.mic_untext(); self.s.put("mic_own", if want.own { "0" } else { "1" }.into()); ev = if want.own { Ev::Off } else { Ev::On } }
            M::Fix(i) => { self.mic_untext(); let mut f = want.fix; let (_, n, d) = FIXES[i]; f[n] = (f[n] + d).clamp(-4, 4); self.s.put("mic_fix", f.map(|x| x.to_string()).join(" ")) }
            M::Reset => { self.s.put("mic_fix", String::new()); ev = Ev::Off }
            M::Smart(s) if x.text && (x.plain || !s) => { // away from the text, to the filter Duskayde makes. What was not saved there is still there
                if mic::busy() { return; }
                let Some(r) = x.rows.first().cloned() else { return };
                self.mic_go(&r);
                if s != (self.s.text("mic_smart") != "0") { self.s.put("mic_smart", if s { "1" } else { "0" }.into()); self.s.put("mic_fix", String::new()) } else { new = false }
            }
            M::Smart(s) => { if s == x.smart { return; } self.s.put("mic_smart", if s { "1" } else { "0" }.into()); self.s.put("mic_fix", String::new()) }
            M::Learn => {
                new = false;
                if mic::busy() { return; }
                let Some(k) = me else { return };
                ev = Ev::On;
                let kit = mic::kit();
                let can = (!want.own && (want.engine || kit.noise.is_some()), !want.own && (want.engine || kit.rea.is_some()));
                mic::learn(k.id, (k.apo || k.ours) && k.at_end, want.mine.is_some().then(|| want.set()), x.same, used && (k.apo || k.ours), can, want.engine)
            }
            M::Before | M::After => { new = false; if mic::busy() { return; } mic::replay((m == M::After).then(|| want.set()), want.set()) }
            M::Stage(i) => {
                let mut s = x.set.clone();
                let flat = s.eq.iter().any(|e| e.on);
                let on = match i { 0 => { s.clean = !s.clean; s.clean } 1 => { s.loud = !s.loud; s.loud } 2 => { s.gate = !s.gate; s.gate } 3 => { for e in &mut s.eq { e.on = !flat } !flat } 4 => { s.even = !s.even; s.even } 5 => { s.limit = !s.limit; s.limit } _ => { s.ess = if s.ess > 0.0 { 0.0 } else { 0.35 }; s.ess > 0.0 } };
                self.li.stage = i;
                ev = if on { Ev::On } else { Ev::Off };
                self.mic_mine(&s)
            }
            M::Voice(i) => { if x.voice == Some(i) || mic::busy() { return; } self.mic_voice_to(i); new = false }
            M::Open(i) => { new = false; self.li.stage = i }
            M::Same => { new = false; if mic::busy() { return; } self.s.flip("mic_same"); ev = if self.s.on("mic_same") { Ev::On } else { Ev::Off } }
            M::Meter => { new = false; self.s.flip("mic_meter"); ev = if self.s.on("mic_meter") { Ev::On } else { Ev::Off } }
            M::Sect(i) => { if i == x.sect { return; } new = false; self.li.sect.0 = i; self.scroll = Glide::new(0.0) }
            M::Top | M::Power | M::Knobs | M::Slide(_) => return,
            M::Engine => { self.s.put("mic_engine", if want.engine { "0" } else { "1" }.into()); ev = if want.engine { Ev::Off } else { Ev::On } }
            M::Made => { let s = self.s.text("mic_made").to_string(); self.s.put("mic_set", s); self.s.put("mic_base", String::new()); ev = Ev::Off }
            M::Over => {
                if !self.sure("Throw away the filter that was made for your voice, and begin again?\n\nUntil the new one is made, the ready one for your kind of microphone is used.") { return; }
                self.mic_over();
                ev = Ev::Off
            }
            M::Line(_) | M::Eq => return,
            M::Measure | M::Hear => {
                new = false;
                if mic::busy() { return; }
                let Some(k) = me else { return };
                ev = Ev::On;
                if m == M::Hear { mic::mirror(k.id) } else { mic::hear(k.id, (k.apo || k.ours) && k.at_end) }
            }
            M::Use | M::Sound if m == M::Use || !x.ours => {
                new = false;
                if x.sound != Now::Rest || own::busy() || mic::busy() { return; }
                if x.smart && want.mine.is_none() && !x.text { self.li.note = "First let it hear you: press START. Or pick READY".into(); self.li.sect.0 = 1; self.scroll.to = 0.0; self.mic_load(); return self.list_show(); }
                let Some(k) = me else { return };
                if m == M::Sound || !k.ours && x.kit.dir.is_none() { // Duskayde Sound comes, and Equalizer APO steps aside
                    if !self.own_sure(&k.id, &format!("{}, {}", k.name, k.dev)) { return; }
                    self.s.put("mic_sel", k.key());
                    if !own::give(&k.id, &self.mic_words(), true) { self.li.note = "Windows did not let Duskayde write the filter".into() } else { own::go("try", &k.id) }
                    self.play(Ev::On);
                    self.mic_load();
                    return self.list_show();
                }
                if own && !self.sure("You have settings of your own for this microphone in Equalizer APO.\n\nThey are put aside, not deleted: MY OLD SETTINGS brings them back.\n\nUse the filter of Duskayde now?") { return; }
                if let Err(e) = self.mic_use(true) { self.li.note = e.into() } else { ev = Ev::On }
            }
            M::Use => return,
            M::Sound => {
                new = false;
                ev = Ev::Off;
                let Some(k) = me.filter(|_| x.sound == Now::Rest && !own::busy() && !mic::busy()) else { return };
                if !self.sure(&format!("Take Duskayde Sound off {}, {}?\n\nWhat was there before comes back. Windows asks you once, and all sound is gone for some seconds.", k.name, k.dev)) { return; }
                own::go("off", &k.id)
            }
            M::Renew => { new = false; if let Some(k) = me.filter(|_| !own::busy()) { own::go(if own::shallow(&k.id) && own::open() { "try" } else { "put" }, &k.id) } } // another place: listen first
            M::Yes | M::No => { new = false; ev = if m == M::Yes { Ev::On } else { Ev::Off }; own::keep(m == M::Yes); }
            M::Back => { new = false; ev = Ev::Off; if let Err(e) = self.mic_use(false) { self.li.note = e.into() } }
            M::Told => { new = false; let t = crate::echo::report(); if let Some(d) = crate::tune::test() { let _ = std::fs::write(d.join("told.txt"), t); } else if crate::shell::copy(self.h, &t) { self.li.note = "Copied. Do it while you share, and send it to whoever helps you".into() } }
            M::Echo => { new = false; self.s.flip("mic_echo"); ev = if self.s.on("mic_echo") { Ev::On } else { Ev::Off }; crate::echo::follow(&self.s) }
            M::Keep => { new = false; self.s.flip("mic_keep"); ev = if self.s.on("mic_keep") { Ev::On } else { Ev::Off }; self.mic_guard() }
            M::Setup => {
                new = false;
                let k = me.as_ref().map(|m| mic::look(&m.key()).0);
                let ok = matches!((&k, &me), (Some(State::Lost | State::Off), Some(m)) if mic::repair(m));
                if !ok && x.ours && !own::busy() { own::go("put", &me.as_ref().unwrap().id); return self.mic_page(); } // with rights it works, and from then on without the question
                if ok { self.li.note = "It is back. Is a program silent now? Open that program again".into() } else if x.ours { self.li.note = "Something else sits in its place now. Switch DUSKAYDE SOUND off and on again".into() } else { self.li.note = if mic::setup() { "Tick your microphone in the window of Equalizer APO, under Capture devices, then OK".into() } else { "The setup of Equalizer APO was not found".into() } }
            }
            M::Page(i) => { new = false; shell::run(PAGES[i].2) }
            M::Zip => { new = false; if let Some(z) = mic::zip() { if let Err(e) = mic::unpack(&z) { self.li.note = e.into() } else { ev = Ev::On } } }
            M::Tips => return,
            M::Preset(i) => { new = false; if mic::busy() || i == x.at { return; } let r = x.rows[i].clone(); self.mic_go(&r) }
            M::Name(i) => { let n = x.rows[i].name.clone(); return self.mic_name(&n); }
            M::Away(i) => { new = false; ev = Ev::Off; let n = x.rows[i].name.clone(); self.mic_away(&n) }
            M::Save | M::Into => { new = false; if mic::busy() { return; } ev = Ev::On; self.mic_save(m == M::Into) }
            M::Add => {
                new = false;
                let l = shell::pick_from(self.h, "Presets for Equalizer APO\0*.txt\0All files\0*.*\0", "Add presets for your microphone", x.kit.cfg.as_deref());
                if l.is_empty() || mic::busy() { return; }
                self.mic_add(l)
            }
            M::Text => { new = false; self.mic_open() }
            M::Free => {
                new = false;
                if mic::busy() || !self.sure("Nobody hears you any more?\n\nThis takes Equalizer APO and Duskayde Sound off every microphone and puts back what was there before. Headphones stay as they are. Windows asks you once, and the sound is gone for some seconds.\n\nDo it now?") { return; }
                self.s.put("mic_keep", "0".into()); // or it would come back by itself
                self.mic_guard();
                if used { let _ = self.mic_use(false); }
                self.li.note = "Windows asks you now. Press Yes".into();
                mic::free()
            }
            M::Cancel => { new = false; ev = Ev::Off; if !mic::cancel() { return; } }
        }
        if new { self.mic_again() }
        self.play(ev);
        if !self.li.note.is_empty() { self.scroll.to = 0.0 }
        self.mic_load();
        self.mic_meter();
        self.list_show();
    }
}

impl Panel {
    /// Changed by hand: from now on it is a filter of your own
    unsafe fn mic_mine(&mut self, s: &Set) {
        self.mic_untext();
        let mut s = s.clone();
        if self.s.text("mic_engine") == "0" && self.mic_ours().is_none() { if let Some(o) = Set::read(&self.s.text("mic_set")) { (s.loud, s.soft) = (o.loud, o.soft) } else { s.loud = true } } // kept for when ours is back
        self.s.put("mic_set", s.save());
        if self.s.text("mic_smart") == "0" || self.s.text("mic_made").is_empty() { self.s.put("mic_made", s.save()); self.s.put("mic_tone", String::new()) }
        self.s.put("mic_smart", "1".into());
    }
    fn mic_over(&mut self) {
        for k in ["mic_set", "mic_base", "mic_made", "mic_tone", "mic_round", "mic_fix"] { self.s.put(k, String::new()) }
        self.li.learned = None;
        mic::forget();
    }
    /// Where the mouse is in the equalizer, if it is over it
    fn mic_spot(&self, x: f32, y: f32) -> Option<(Rect, f32, f32)> {
        if !self.listed() || self.tab != MIC { return None; }
        let a = self.area();
        let r = self.li.rows().iter().find(|r| matches!(r.1, Act::Mic(M::Eq)))?.0;
        Some((field(r), x - a.l, y - a.t + self.scroll.v)).filter(|_| y > a.t && y < a.b)
    }
    fn mic_near(&self, x: f32, y: f32) -> Option<Option<usize>> {
        let (r, x, y) = self.mic_spot(x, y)?;
        let s = &self.li.mic.as_ref()?.set;
        let d = |a: (f32, f32)| (a.0 - x).hypot(a.1 - y);
        s.eq.iter().enumerate().filter(|e| e.1.kind != Kind::Cut).map(|(i, e)| (Some(i), d(spot(r, e.f, e.g)))).chain([(None, d(spot(r, s.cut, 0.0)))]).filter(|x| x.1 < 15.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
    /// The sliders on the page: which one, and where
    fn mic_slides(&self) -> Vec<(Rect, usize)> { if self.listed() && self.tab == MIC { self.li.rows().iter().filter_map(|r| if let Act::Mic(M::Slide(j)) = r.1 { Some((r.0, j)) } else { None }).collect() } else { vec![] } }
    unsafe fn mic_slide(&mut self, j: usize, x: f32) {
        let Some((r, _)) = self.mic_slides().into_iter().find(|s| s.1 == j) else { return };
        let (q, x) = (track(r), x - self.area().l);
        let Some(v) = &mut self.li.mic else { return };
        let (engine, part) = (v.want.engine, v.part);
        let Some((lo, hi)) = knobs(part, &v.set, engine).get(j).map(|k| (k.lo, k.hi)) else { return };
        turn(&mut v.set, part, j, lo + (hi - lo) * ((x - q.l) / (q.r - q.l)).clamp(0.0, 1.0), engine);
        v.hold = Some(Some(HELD + j));
        self.list_draw();
        self.g.commit()
    }
    pub unsafe fn mic_grab(&mut self, x: f32, y: f32) -> bool {
        let a = self.area();
        let (px, py) = (x - a.l, y - a.t + self.scroll.v);
        if let Some((_, j)) = self.mic_slides().into_iter().find(|(r, _)| y > a.t && y < a.b && px >= r.l && px <= r.r && py >= r.t && py <= r.b) {
            self.li.grab = Some(Some(HELD + j));
            self.mic_slide(j, x);
            return true;
        }
        let Some((r, px, py)) = self.mic_spot(x, y).filter(|(r, x, y)| *x >= r.l && *x <= r.r && *y >= r.t && *y <= r.b) else { return false };
        let g = self.mic_near(x, y);
        let Some(v) = &mut self.li.mic else { return false };
        self.li.grab = match g {
            Some(g) => Some(g),
            None if v.set.eq.len() < 10 => { let (f, g) = value(r, px, py); v.set.eq.push(dsp::band(Kind::Peak, f, g, 1.0)); Some(Some(v.set.eq.len() - 1)) }
            None => return false,
        };
        self.mic_drag(x, y);
        true
    }
    pub unsafe fn mic_drag(&mut self, x: f32, y: f32) {
        if let Some(Some(j)) = self.li.grab.filter(|g| g.is_some_and(|j| j >= HELD)) { return self.mic_slide(j - HELD, x); }
        let (Some(g), Some((r, px, py))) = (self.li.grab, self.mic_spot(x, y.clamp(self.area().t + 1.0, self.area().b - 1.0))) else { return };
        let Some(v) = &mut self.li.mic else { return };
        let (f, d) = value(r, px, py);
        match g { None => v.set.cut = (f / 5.0).round().clamp(4.0, 40.0) * 5.0, Some(i) => if let Some(e) = v.set.eq.get_mut(i) { (e.f, e.g, e.on) = (f, d, true) } }
        v.hold = Some(g);
        self.list_draw();
        self.g.commit();
    }
    pub unsafe fn mic_drop(&mut self) {
        self.li.grab = None;
        let Some(s) = self.li.mic.as_ref().map(|v| v.set.clone()) else { return };
        self.mic_changed(&s);
    }
    unsafe fn mic_changed(&mut self, s: &Set) { self.li.note.clear(); self.mic_mine(s); self.mic_again(); self.mic_load(); self.list_show() }
    /// Right click takes a point away
    pub unsafe fn mic_menu(&mut self, m: M) {
        if let (M::Preset(i), Some(x)) = (m, &self.li.mic) { if let Some(r) = x.rows.get(i).filter(|r| matches!(r.what, What::Ours | What::Text)) { let n = r.name.clone(); self.mic_name(&n) } return; }
        let (M::Eq, Some(Some(i))) = (m, self.mic_near(self.last_at.0, self.last_at.1)) else { return };
        let Some(mut s) = self.li.mic.as_ref().map(|v| v.set.clone()) else { return };
        s.eq.remove(i);
        self.play(Ev::Off);
        self.mic_changed(&s);
    }
    /// The wheel over a point: wider or narrower. Anywhere else it scrolls
    pub unsafe fn mic_wheel(&mut self, d: f32) -> bool {
        if !self.scroll.still() { return false; } // the page is on its way, the point only came by
        let Some(Some(i)) = self.mic_near(self.last_at.0, self.last_at.1) else { return false };
        let Some(mut s) = self.li.mic.as_ref().map(|v| v.set.clone()) else { return false };
        s.eq[i].q = ((s.eq[i].q * 1.15f32.powf(d)) * 100.0).round().clamp(30.0, 600.0) / 100.0;
        self.mic_changed(&s);
        true
    }
}
// ---------------------------------------------------------------- the equalizer: 40 to 16000 Hz, 15 dB up and down
fn field(r: Rect) -> Rect { rect(r.l + 38.0, r.t + 14.0, r.r - r.l - 54.0, r.b - r.t - 44.0) }
const TOP: f32 = 15.0;
fn spot(r: Rect, f: f32, g: f32) -> (f32, f32) { (r.l + (f / 40.0).max(0.01).log2() / 400f32.log2() * (r.r - r.l), (r.t + r.b) / 2.0 - g / TOP * (r.b - r.t) / 2.0) }
fn value(r: Rect, x: f32, y: f32) -> (f32, f32) {
    let f = 40.0 * 400f32.powf(((x - r.l) / (r.r - r.l)).clamp(0.0, 1.0));
    let step = if f < 200.0 { 5.0 } else if f < 1000.0 { 10.0 } else { 50.0 };
    ((f / step).round() * step, ((((r.t + r.b) / 2.0 - y) / ((r.b - r.t) / 2.0) * TOP) * 2.0).round().clamp(-24.0, 24.0) / 2.0)
}
fn hz(f: f32) -> String { if f >= 1000.0 { format!("{} kHz", (f / 100.0).round() / 10.0) } else { format!("{f:.0} Hz") } }
unsafe fn equal(p: &Pen, r: Rect, x: &View, t: Theme) {
    let f = field(r);
    for d in [-10.0, -5.0, 0.0, 5.0, 10.0] { let y = spot(f, 100.0, d).1; p.fill(rect(f.l, y - 0.5, f.r - f.l, 1.0), 0.0, WHITE.a(if d == 0.0 { 0.20 } else { 0.07 })); p.text(&if d > 0.0 { format!("+{d}") } else { format!("{d}") }, rect(r.l + 6.0, y - 8.0, 27.0, 16.0), 10.0, false, t.dim, Al::R) }
    for (h, s) in [(100.0, "100"), (300.0, "300"), (1000.0, "1k"), (3000.0, "3k"), (10000.0, "10k")] { let q = spot(f, h, 0.0).0; p.fill(rect(q - 0.5, f.t, 1.0, f.b - f.t), 0.0, WHITE.a(0.07)); p.text(s, rect(q - 20.0, f.b + 3.0, 40.0, 14.0), 10.0, false, t.dim, Al::C) }
    // your own voice beside a clear one
    if x.tone.len() == dsp_tones().len() {
        let l: Vec<[f32; 2]> = dsp_tones().iter().zip(&x.tone).map(|(h, g)| { let q = spot(f, *h, g.clamp(-TOP, TOP)); [q.0, q.1] }).collect();
        p.line(&l, 1.5, t.steel.a(0.55));
        p.text("thin line: your voice beside a clear one", rect(f.l + 6.0, f.b + 14.0, f.r - f.l - 6.0, 14.0), 10.0, false, t.steel.a(0.9), Al::R);
    }
    let all = Want { mine: Some(x.set.clone()), own: false, ..x.want.clone() }.set();
    let c: Vec<dsp::Biquad> = dsp::curve(&all.eq).into_iter().chain(dsp::curve(&dsp::cuts(all.cut))).collect();
    let n = 160;
    let l: Vec<[f32; 2]> = (0..=n).map(|i| { let h = 40.0 * 400f32.powf(i as f32 / n as f32); let q = spot(f, h, c.iter().map(|c| c.at(h)).sum::<f32>().clamp(-TOP, TOP)); [q.0, q.1] }).collect();
    let mid = (f.t + f.b) / 2.0;
    let area: Vec<[f32; 2]> = l.iter().copied().chain([[f.r, mid], [f.l, mid]]).collect();
    p.polys(&[area], (0.0, f.t), (0.0, f.b), &[(0.0, t.red.a(0.30)), (0.5, t.red.a(0.06)), (1.0, t.red.a(0.22))]);
    p.line(&l, 5.0, t.red.a(0.18));
    p.line(&l, 2.0, t.red);
    let dot = |a: (f32, f32), held: bool, on: bool| { if held { p.fill(rect(a.0 - 12.0, a.1 - 12.0, 24.0, 24.0), 12.0, t.red.a(0.28)) } p.fill(rect(a.0 - 7.0, a.1 - 7.0, 14.0, 14.0), 7.0, if on { t.text } else { t.dim.a(0.5) }); p.fill(rect(a.0 - 4.0, a.1 - 4.0, 8.0, 8.0), 4.0, if on { t.red } else { t.bg }) };
    dot(spot(f, x.set.cut, 0.0), x.hold == Some(None), true);
    for (i, e) in x.set.eq.iter().enumerate().filter(|e| e.1.kind != Kind::Cut) { dot(spot(f, e.f, e.g), x.hold == Some(Some(i)), e.on) }
    let said = match x.hold { Some(None) => Some((spot(f, x.set.cut, 0.0), format!("nothing below {}", hz(x.set.cut)))), Some(Some(i)) => x.set.eq.get(i).map(|e: &Band| (spot(f, e.f, e.g), format!("{}   {:+.1} dB", hz(e.f), e.g))), None => None };
    if let Some((a, s)) = said { let q = rect((a.0 - 66.0).clamp(f.l, f.r - 132.0), if a.1 > f.t + 34.0 { a.1 - 38.0 } else { a.1 + 16.0 }, 132.0, 22.0); p.fill(q, 11.0, t.bg.a(0.92)); p.stroke(q, 11.0, t.red.a(0.8), 1.0); p.text(&s, q, 11.5, true, t.text, Al::C) }
}
fn dsp_tones() -> Vec<f32> { crate::fit::TONE.iter().map(|t| t.0).collect() }

pub unsafe fn draw(p: &Pen, r: Rect, m: M, x: &View, t: Theme, key: &str) {
    let card = |r: Rect, q: f32| { p.fill(r, q, t.bg.a(0.42)); p.fill(r, q, WHITE.a(0.06)); p.stroke(r, q, WHITE.a(0.08), 1.0) };
    let button = |r: Rect, s: &str, full: bool| { p.fill(r, (r.b - r.t) / 2.0, if full { t.red.a(0.9) } else { WHITE.a(0.10) }); p.text(s, r, 11.5, true, if full { ink(t.red) } else { t.text }, Al::C) };
    let switch = |r: Rect, on: bool| {
        let q = rect(r.r - 44.0, (r.t + r.b) / 2.0 - 9.0, 34.0, 18.0);
        p.fill(q, 9.0, if on { t.red } else { WHITE.a(0.13) });
        p.fill(rect(if on { q.r - 15.5 } else { q.l + 2.5 }, q.t + 2.5, 13.0, 13.0), 6.5, if on { ink(t.red) } else { t.dim });
    };
    // sign, name, what it says, room kept free on the right
    let say = |g: char, on: bool, a: &str, b: &str, end: f32, bad: bool| {
        let c = (r.t + r.b) / 2.0;
        p.icon(g, rect(r.l + 12.0, c - 17.0, 34.0, 34.0), 20.0, if on { t.red } else { t.steel });
        p.text(a, rect(r.l + 56.0, c - 20.0, r.r - r.l - 56.0 - end, 20.0), 14.0, true, t.text, Al::L);
        p.text(b, rect(r.l + 56.0, c + 1.0, r.r - r.l - 56.0 - end, 18.0), 11.5, false, if bad { t.red } else { t.dim }, Al::L);
    };
    let pick = |a: &str, b: &str, on: bool| {
        p.fill(r, 10.0, if on { t.red.a(0.26) } else { WHITE.a(0.06) });
        p.stroke(r, 10.0, if on { t.red.a(0.85) } else { WHITE.a(0.10) }, 1.2);
        p.text(a, rect(r.l + 4.0, r.t + 7.0, r.r - r.l - 8.0, 20.0), 13.0, true, t.text, Al::C);
        p.text(b, rect(r.l + 4.0, r.t + 27.0, r.r - r.l - 8.0, 16.0), 10.5, false, t.dim, Al::C);
    };
    let busy = x.ear.0.works();
    match m {
        M::Sect(i) => sect(p, r, SECTS[i], i == x.sect, i == 3 && x.waits(), t),
        M::Page(i) => {
            card(r, 12.0);
            say('\u{E896}', true, PAGES[i].0, PAGES[i].1, if i == 1 && x.zip { 226.0 } else { 104.0 }, false);
            button(rect(r.r - 92.0, r.t + 14.0, 80.0, 30.0), "GET IT", !(i == 1 && x.zip));
        }
        M::Zip => button(r, "USE THE ZIP", true),
        M::Which(i) => {
            let Some(q) = x.list.get(i) else { return };
            let me = x.me.as_ref().is_some_and(|m| m.id == q.id);
            card(r, 11.0);
            if me { p.fill(r, 11.0, t.red.a(0.16)); p.stroke(r, 11.0, t.red.a(0.8), 1.2) }
            let b = if q.ours { "Duskayde Sound works on it".into() } else if !q.apo { "As it is, without a filter".into() } else if !x.want.engine && q.rate != 0 && q.rate != 48000 { format!("Set it to 48000 Hz in Windows, now {}: else the voice sounds like a robot", q.rate) } else { "Equalizer APO works on it".to_string() };
            say('\u{E720}', me, &format!("{}  \u{b7}  {}", q.dev, q.name), &b, 14.0, !q.ours && !x.want.engine && q.apo && q.rate != 0 && q.rate != 48000);
        }
        M::Keep => {
            card(r, 14.0);
            let bad = !matches!(x.state, State::Good | State::Away);
            p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(if x.keep { 0.24 } else { 0.08 })), (1.0, t.steel.a(0.07))]);
            p.stroke(r, 14.0, if x.keep { t.red.a(0.6) } else { WHITE.a(0.10) }, 1.2);
            let b = match (&x.state, x.keep) {
                (State::Away, _) => "It is not plugged in now",
                (State::Good, true) => "It is there. If Windows loses it, Duskayde brings it back",
                (State::Good, false) => "Comes back by itself when a Windows update loses it",
                (State::Lost, _) if x.ours => "Windows has forgotten your filter",
                (State::Lost, _) => "Equalizer APO is not on this microphone",
                (State::Off, _) => "\"Audio enhancements\" are off in Windows",
                (State::Broken, _) => "A part of Equalizer APO is missing in Windows",
                _ => "Its setup has to be opened once",
            };
            say('\u{E72E}', x.keep, "AUTO FIX", b, if bad { 160.0 } else { 60.0 }, bad);
            switch(r, x.keep);
        }
        M::Setup => button(r, "FIX IT", true),
        M::Sound => crate::hear::sound_card(p, r, t, x.ours, &x.sound, x.me.as_ref().is_some_and(|m| m.apo), x.stale, true),
        M::Yes | M::No => crate::hear::yes_no(p, r, t, m == M::Yes),
        M::Renew => button(r, if own::open() { "UPDATE" } else { "FIX IT" }, true),
        M::Preset(i) => if let Some(q) = x.rows.get(i) {
            card(r, 11.0);
            let on = i == x.at;
            if on { p.fill(r, 11.0, t.red.a(0.16)); p.stroke(r, 11.0, t.red.a(0.8), 1.2) }
            say(match q.what { What::New => '\u{E710}', What::Text => '\u{E8A5}', _ => '\u{E9E9}' }, on, &q.name, &q.sub, if matches!(q.what, What::New | What::Open) { 14.0 } else if on { 50.0 } else { 86.0 }, q.bad);
        },
        M::Name(_) => p.icon('\u{E70F}', r, 14.0, t.dim),
        M::Away(_) => p.icon('\u{E711}', r, 12.0, t.dim),
        M::Save => button(r, if x.from.is_empty() { "SAVE" } else { "SAVE AS NEW" }, !x.idle(m)),
        M::Into => button(r, &if x.from.is_empty() || x.from.chars().count() > 10 { "SAVE OVER OLD".into() } else { format!("SAVE OVER {}", x.from.to_uppercase()) }, false),
        M::Add => button(r, "ADD A TEXT FILE", false),
        M::Text => button(r, "OPEN THE TEXT", false),
        M::Free => button(r, "NOBODY HEARS ME", false),
        M::Cancel => { button(r, "CANCEL", false); p.stroke(r, (r.b - r.t) / 2.0, t.red.a(0.8), 1.2) }
        M::Smart(s) => if s { pick("SMART", "It hears you and makes it", x.smart && !x.plain) } else { pick("READY", "By the kind of microphone", !x.smart) },
        M::Learn => {
            card(r, 14.0);
            p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(if busy { 0.30 } else { 0.16 })), (1.0, t.steel.a(0.06))]);
            p.stroke(r, 14.0, t.red.a(if busy { 0.95 } else { 0.5 }), 1.3);
            let n = x.want.mine.as_ref().map_or(1, |_| x.round + 1);
            let mend = x.want.mine.is_some() && x.same;
            let (a, b, bad) = match &x.ear.0 {
                Ear::Quiet(n) => (format!("SAY NOTHING  \u{b7}  {n}"), "It listens to your room", false),
                Ear::Talk(n) => (format!("TALK NOW  \u{b7}  {n}"), READ, false),
                Ear::Shout(n) => (format!("NOW SHOUT  \u{b7}  {n}"), "Like when you win, or laugh loud. Or stay quiet", false),
                Ear::Keys(n) => (format!("NOW TYPE ON YOUR KEYBOARD  \u{b7}  {n}"), "Say nothing", false),
                Ear::Think(n) => (format!("IT TRIES SETTINGS  \u{b7}  {n} %"), "Thousands of them, on what it heard", false),
                Ear::Play(_) => ("LISTEN".into(), "", false),
                Ear::Bad(e) => (if mend { "MEND MY FILTER".into() } else if n > 1 { format!("ROUND {n}") } else { "MAKE MY FILTER".into() }, *e, true),
                _ if mend => ("MEND MY FILTER".into(), "23 seconds. It looks for eaten words and noise, and mends only that", false),
                _ if n > 1 => (format!("ROUND {n}"), if x.used { "Talk with the filter on. It mends what it ate" } else { "It hears if it ate words, and mends that" }, false),
                _ => ("MAKE MY FILTER".into(), "23 seconds: be silent, talk, shout, type. It does the rest", false),
            };
            say('\u{E9D9}', true, &a, b, 116.0, bad);
            if busy {
                let q = rect(r.l + 56.0, r.b - 15.0, r.r - r.l - 176.0, 5.0);
                let k = match x.ear.0 { Ear::Think(n) => n as f32 / 100.0, _ => (x.ear.1 + 70.0) / 70.0 };
                p.fill(q, 2.5, WHITE.a(0.10));
                p.fill(rect(q.l, q.t, k.clamp(0.02, 1.0) * (q.r - q.l), 5.0), 2.5, t.red);
            } else { button(rect(r.r - 104.0, r.t + 27.0, 90.0, 32.0), "START", n == 1 || x.text) }
        }
        M::Line(i) => if let Some(f) = x.lines.get(i) {
            card(r, 11.0);
            let c = (r.t + r.b) / 2.0;
            p.icon(if f.good { '\u{E73E}' } else { '\u{E7BA}' }, rect(r.l + 12.0, c - 14.0, 28.0, 28.0), 16.0, if f.good { t.steel } else { t.red });
            p.text(&f.what, rect(r.l + 50.0, c - 18.0, r.r - r.l - 62.0, 18.0), 12.5, true, t.text, Al::L);
            p.text(&f.more, rect(r.l + 50.0, c, r.r - r.l - 62.0, 17.0), 11.0, false, t.dim, Al::L);
        },
        M::Before => button(r, "WITHOUT FILTER", false),
        M::After => button(r, "WITH FILTER", false),
        M::Eq => { card(r, 14.0); equal(p, r, x, t) }
        M::Stage(i) => switch(rect(r.l, r.t, r.r - r.l + 4.0, r.b - r.t), works(i, &x.set)),
        M::Power => switch(rect(r.l, r.t, r.r - r.l + 2.0, r.b - r.t), x.used),
        M::Open(i) => {
            let (on, me) = (works(i, &x.set), i == x.part);
            card(r, 10.0);
            if me { p.fill(r, 10.0, t.red.a(0.18)); p.stroke(r, 10.0, t.red.a(0.8), 1.2) }
            p.text(STAGES[i], rect(r.l + 14.0, r.t, r.r - r.l - 74.0, r.b - r.t), 13.0, true, if on { t.text } else { t.dim }, Al::L);
        }
        M::Knobs => {
            card(r, 14.0);
            p.text(STAGES[x.part], rect(r.l + 18.0, r.t + 11.0, r.r - r.l - 36.0, 20.0), 14.0, true, t.text, Al::L);
            p.text(ABOUT[x.part], rect(r.l + 18.0, r.t + 32.0, r.r - r.l - 36.0, 18.0), 11.5, false, t.dim, Al::L);
        }
        M::Slide(j) => if let Some(k) = knobs(x.part, &x.set, x.want.engine).get(j) {
            let (q, on, held) = (track(r), works(x.part, &x.set), x.hold == Some(Some(HELD + j)));
            let c = if on { t.red } else { t.dim };
            p.text(k.name, rect(r.l + 14.0, r.t + 3.0, 180.0, 20.0), 11.5, true, t.dim, Al::L);
            p.text(&k.says, rect(r.r - 134.0, r.t + 3.0, 120.0, 20.0), 13.0, true, if on { t.text } else { t.dim }, Al::R);
            let at = |v: f32| q.l + ((v - k.lo) / (k.hi - k.lo)).clamp(0.0, 1.0) * (q.r - q.l);
            let (a, z) = (at(if k.lo < 0.0 && k.hi > 0.0 { 0.0 } else { k.lo }), at(k.v)); // with a middle: filled from there
            p.fill(q, 3.0, WHITE.a(0.10));
            if (a - z).abs() > 1.0 { p.fill(rect(a.min(z), q.t, (a - z).abs(), 6.0), 3.0, c.a(0.9)) }
            if held { p.fill(rect(z - 13.0, q.t - 10.0, 26.0, 26.0), 13.0, c.a(0.28)) }
            p.fill(rect(z - 8.0, q.t - 5.0, 16.0, 16.0), 8.0, t.text);
            p.fill(rect(z - 4.0, q.t - 1.0, 8.0, 8.0), 4.0, c);
        },
        M::Top => {
            card(r, 14.0);
            p.gradient(r, 14.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.red.a(if x.used { 0.24 } else { 0.06 })), (1.0, t.steel.a(0.07))]);
            p.stroke(r, 14.0, if x.used { t.red.a(0.6) } else { WHITE.a(0.10) }, 1.2);
p.text("MIC FILTER", rect(r.l + 18.0, r.t + 11.0, 160.0, 20.0), 15.0, true, t.text, Al::L);
            p.text(&format!("{}{}", if x.used { "ON" } else { "OFF" }, if key.is_empty() { String::new() } else { format!("  \u{b7}  {key}") }), rect(r.r - 300.0, r.t + 8.0, 232.0, 30.0), 11.5, true, t.dim, Al::R);
            let bad = !matches!(x.state, State::Good | State::Away | State::NoApo) && (x.ours || x.kit.dir.is_some());
            let say = if !x.note.is_empty() { x.note.clone() } else { match x.sound {
                Now::Ask => "Windows asks you now. Press Yes, then wait for the sound".into(),
                Now::Try(n) => format!("Do they hear you?  {}:{:02}   No answer: the old sound comes back", n / 60, n % 60),
                _ if x.ours && x.stale => if own::open() && x.me.as_ref().is_some_and(|m| own::shallow(&m.id)) { "Some games go past the filter. UPDATE closes that way" } else if own::open() { "A newer sound engine came with this Duskayde" } else { "Another program shut Windows' sound for it" }.into(),
                _ if bad => "Windows has forgotten it, or something else is in its place".into(),
                _ => match &x.me { None => "No microphone is plugged in".into(), Some(m) => format!("{}  \u{b7}  {}", x.rows.get(x.at).map_or("Your filter".into(), |r| match r.what { What::Open => "Your filter, not saved yet".into(), What::New => "The ready filter".to_string(), _ => r.name.clone() }), m.dev) },
            } };
            let narrow = r.r - r.l < 500.0 && say.chars().count() > 60; // little room: the words get the place of the level
            p.para(&say, rect(r.l + 18.0, r.t + 33.0, r.r - r.l - 206.0, if narrow { 76.0 } else { 32.0 }), 11.5, false, if !x.note.is_empty() { t.text } else if bad || x.ours && x.stale { t.red } else { t.dim }, false);
            if !narrow { for (i, n) in ["Before", "After"].into_iter().enumerate() {
                let y = r.t + 71.0 + i as f32 * 21.0;
                let (q, l) = (rect(r.l + 72.0, y + 5.0, (r.r - r.l - 316.0).max(20.0), 6.0), x.loud[i]);
                p.text(n, rect(r.l + 18.0, y - 1.0, 52.0, 18.0), 11.5, false, t.dim, Al::L);
                p.fill(q, 3.0, WHITE.a(0.10));
                let f = if x.meter && l.is_finite() { ((l + 60.0) / 60.0).clamp(0.0, 1.0) } else { 0.0 };
                if f > 0.01 { p.fill(rect(q.l, q.t, f * (q.r - q.l), 6.0), 3.0, if i == 0 { t.steel } else { t.red }) }
                p.text(&if !x.meter { String::new() } else if l.is_nan() { "not here".into() } else if l < -75.0 { "quiet".into() } else { format!("{l:.0} dB") }, rect(q.r + 4.0, y - 1.0, 50.0, 18.0), 11.0, true, t.dim, Al::R);
            } }
        }
        M::Same => { card(r, 11.0); say('\u{E72E}', x.same, "KEEP MY SOUND", if x.same { "START does not touch your tone or how loud you are" } else { "START may make tone and loudness new too" }, 60.0, false); switch(r, x.same) }
        M::Meter => button(r, if x.meter { "HIDE LEVEL" } else { "SHOW LEVEL" }, !x.meter),
        M::Made => button(r, "BACK TO WHAT DUSKAYDE MADE", false),
        M::Over => button(r, "START OVER WITH ROUND 1", false),
        M::Kind(i) => pick(KINDS[i].0, KINDS[i].1, x.want.kind == i),
        M::Far(i) => pick(FAR[i].0, FAR[i].1, x.want.far == i),
        M::Noise(i) => pick(NOISE[i].0, NOISE[i].1, x.want.noise == i),
        M::Echo => { card(r, 12.0); let (on, (b, bad)) = (crate::echo::on(), crate::echo::says()); say('\u{E72D}', on, "NO ECHO WHEN YOU SHARE", &b, if on { 184.0 } else { 60.0 }, bad); switch(r, on) }
        M::Told => button(r, "COPY REPORT", true),
        M::Own => { card(r, 12.0); say('\u{E9F5}', x.want.own, "I USE KRISP OR NVIDIA BROADCAST", "Leave it off if you do not: two of them spoil the voice", 60.0, false); switch(r, x.want.own) }
        M::Engine => { card(r, 12.0); say('\u{E945}', x.want.engine, "DUSKAYDE'S OWN ENGINE", if x.want.engine { "Noise, shouts and loudness in one. Nothing else to install" } else { "RNNoise and ReaPlugs do the work now, without the shout guard" }, 60.0, false); switch(r, x.want.engine) }
        M::Voice(i) => pick(mic::VOICES[i].0, mic::VOICES[i].1, x.voice == Some(i)),
        M::Measure => {
            card(r, 14.0);
            p.stroke(r, 14.0, t.red.a(if busy { 0.9 } else { 0.35 }), 1.2);
            let (a, b, bad) = match &x.ear.0 {
                Ear::Quiet(n) => (format!("SAY NOTHING  \u{b7}  {n}"), "It listens to your room".to_string(), false),
                Ear::Talk(n) => (format!("TALK NOW  \u{b7}  {n}"), "Like you talk to your friends".into(), false),
                Ear::Play(_) => ("THIS IS HOW THEY HEAR YOU".into(), String::new(), false),
                e => ("MEASURE MY VOICE".into(), match (e, x.want.heard) {
                    (Ear::Bad(e), _) => (*e).into(),
                    (_, Some(h)) => match h.voice - h.noise { d if d > 28.0 => "Measured: your voice is clear, the room is quiet".into(), d if d > 17.0 => "Measured: good. The room can be heard a little".into(), _ => "Measured: the room is loud. Nearer to the microphone helps most".to_string() },
                    _ => "10 seconds, then it fits your own voice".into() }, matches!(e, Ear::Bad(_))),
            };
            say('\u{E9D9}', true, &a, &b, 116.0, bad);
            if busy {
                let q = rect(r.l + 56.0, r.b - 13.0, r.r - r.l - 176.0, 4.0);
                p.fill(q, 2.0, WHITE.a(0.10));
                p.fill(rect(q.l, q.t, ((x.ear.1 + 70.0) / 70.0).clamp(0.02, 1.0) * (q.r - q.l), 4.0), 2.0, t.red);
            } else { button(rect(r.r - 104.0, r.t + 21.0, 90.0, 32.0), if x.want.heard.is_some() { "AGAIN" } else { "START" }, x.want.heard.is_none()) }
        }
        M::Use => button(r, "USE THIS FILTER", x.text || x.want.mine.is_some() || !x.smart),
        M::Back => { let a = if x.ours { "FILTER OFF FOR NOW" } else { "BACK TO MY OLD SETTINGS" }; button(r, &if key.is_empty() { a.into() } else { format!("{a}   {key}") }, false) }
        M::Hear => button(r, "HEAR MYSELF", false),
        M::Fix(i) => {
            let (a, n, d) = FIXES[i];
            let many = x.want.fix[n] * d;
            p.fill(r, 17.0, if many > 0 { t.red.a(0.26) } else { WHITE.a(0.08) });
            if many > 0 { p.stroke(r, 17.0, t.red.a(0.8), 1.0) }
            p.text(&if many > 0 { format!("{a}  \u{b7}  {many}") } else { a.into() }, r, 11.5, true, t.text, Al::C);
        }
        M::Reset => button(r, "AS IT WAS AT FIRST", false),
        M::Tips => { card(r, 12.0); p.para(TIPS, rect(r.l + 16.0, r.t + 12.0, r.r - r.l - 32.0, r.b - r.t - 16.0), 12.0, false, t.dim, false) }
    }
    if x.idle(m) { p.fill(r, ((r.b - r.t) / 2.0).min(if r.b - r.t > 40.0 { 11.0 } else { 18.0 }), t.bg.a(0.62)) }
}
/// One name of the row that changes what is under it
pub unsafe fn sect(p: &Pen, r: Rect, s: (&str, char), me: bool, waits: bool, t: Theme) {
    p.fill(rect(r.l, r.b - 1.0, r.r - r.l, 1.0), 0.0, WHITE.a(0.12));
    if me { p.gradient(r, 0.0, (0.0, r.t), (0.0, r.b), &[(0.0, t.red.a(0.0)), (1.0, t.red.a(0.20))]); p.fill(rect(r.l, r.b - 3.0, r.r - r.l, 3.0), 1.5, t.red) }
    let c = if me { t.text } else { t.dim };
    let icon = r.r - r.l > 136.0;
    if icon { p.icon(s.1, rect(r.l + 12.0, r.t, 20.0, r.b - r.t - 2.0), 14.0, if me { t.text } else { t.dim }) }
    p.text(s.0, rect(r.l + if icon { 38.0 } else { 4.0 }, r.t, r.r - r.l - if icon { 46.0 } else { 8.0 }, r.b - r.t - 2.0), 12.5, true, c, if icon { Al::L } else { Al::C });
    if waits { p.fill(rect(r.r - 14.0, r.t + 8.0, 7.0, 7.0), 3.5, t.red) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> Set { mic::ready(&Want::read(&|_| String::new())) }
    /// Every slider goes from end to end, says what it is, and what it makes can be kept and read
    #[test]
    fn sliders_do_what_they_say() {
        for engine in [true, false] { for i in 0..STAGES.len() { for j in 0..knobs(i, &ready(), engine).len() { for f in [0.0, 0.3, 1.0] {
            let mut s = ready();
            if i == 6 { s.ess = 0.35 }
            let (lo, hi) = { let k = &knobs(i, &s, engine)[j]; assert!(k.v >= k.lo && k.v <= k.hi, "{i} {j} {}", k.v); (k.lo, k.hi) };
            let v = lo + (hi - lo) * f;
            turn(&mut s, i, j, v, engine);
            let k = &knobs(i, &s, engine)[j];
            assert!((k.v - v).abs() <= (hi - lo) * 0.04 + 0.6, "{} {}: {} instead of {v}", STAGES[i], k.name, k.v);
            let r = Set::read(&s.save()).unwrap();
            assert!((knobs(i, &r, engine)[j].v - k.v).abs() < 0.2);
        } } } }
    }
    #[test]
    fn voices_lie_over_yours() {
        let mut b = ready();
        for i in 0..10 { b.eq.push(dsp::band(Kind::Peak, 300.0 + i as f32, 1.0, 1.0)) }
        let all: Vec<String> = (0..mic::VOICES.len()).map(|i| mic::voiced(&b, i).save()).collect();
        assert_eq!(all[0], b.save());
        for (i, a) in all.iter().enumerate() { assert!(Set::read(a).is_some_and(|s| s.eq.len() <= 12) || i == 0); assert_eq!(all.iter().filter(|x| *x == a).count(), 1) }
    }
}
