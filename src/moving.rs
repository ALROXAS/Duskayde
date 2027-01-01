//! MOVE FROM EQUALIZER APO: every filter somebody has there comes along with one press, for the headphones and the microphone, and Duskayde Sound
//! takes over on the same devices. Nothing in the folder of Equalizer APO is changed.
use crate::{eq::{self, Band, Eq, Kind, Step}, gfx::*, hear::{self, Out}, lists::Act, mic::{self, Mic}, micset::{self, Got, What}, own::{self, Now}, panel::*, sound::Ev, store::Theme};
use std::{collections::HashSet, fs, path::{Path, PathBuf}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mv { Card, Go, Yes, No }
pub struct View { heads: usize, mic: bool, files: usize, now: Now }
struct File { name: String, text: String, mic: bool }
pub struct Plan { heads: Vec<(Out, String, String)>, mic: Option<(Mic, String, Option<Got>)>, files: Vec<File>, left: Vec<String> }

/// Every line in the words Duskayde Sound knows: curves become points, shelves with a steepness get their width as a number
pub fn known(t: &str) -> String {
    t.trim_start_matches('\u{feff}').lines().map(|l| {
        let Some((a, b)) = l.split_once(':').filter(|_| !l.trim().starts_with('#')) else { return l.to_string() + "\r\n" };
        let a = a.trim().to_lowercase();
        if a == "graphiceq" { return curve(b).unwrap_or_else(|| l.to_string() + "\r\n"); }
        if a.starts_with("filter") { if let Some(x) = shelf(b) { return x; } }
        l.to_string() + "\r\n"
    }).collect()
}
fn num(s: &str) -> Option<f64> { s.trim().replace(',', ".").parse().ok().filter(|x: &f64| x.is_finite()) }
/// "ON LS 12dB Fc 100 Hz Gain 5 dB": x dB per octave, 12 is the steepest. Without a C the number is the corner, not the middle
fn shelf(b: &str) -> Option<String> {
    let w: Vec<String> = b.split_whitespace().map(str::to_uppercase).collect();
    let k = w.get(1).filter(|k| ["LS", "HS", "LSC", "HSC"].contains(&k.as_str()))?;
    if w[0] != "ON" || w.iter().any(|x| x == "Q") { return None; }
    let after = |n: &str| w.iter().position(|x| x == n).and_then(|i| num(w.get(i + 1)?));
    let (f, g) = (after("FC").filter(|f| *f > 0.0)?, after("GAIN")?);
    let given = w.get(2).filter(|x| *x != "FC").and_then(|x| num(x.trim_end_matches("DB")));
    let s = (given.unwrap_or(10.8) / 12.0).clamp(0.05, 1.0);
    let (low, a) = (k.starts_with('L'), 10f64.powf(g / 40.0));
    let q = 1.0 / ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).sqrt();
    let move_ = if given.is_some() && !k.ends_with('C') { 10f64.powf(g.abs() / 80.0 / s) } else { 1.0 };
    let f = if low { f * move_ } else { f / move_ };
    Some(format!("Filter: ON {} Fc {f:.1} Hz Gain {g} dB Q {q:.4}\r\n", if low { "LSC" } else { "HSC" }))
}
/// A drawn curve, "25 6; 40 4.5; ...": forty points that together sound like it
fn curve(b: &str) -> Option<String> {
    let mut l: Vec<(f64, f64)> = b.split(';').filter(|x| !x.trim().is_empty()).map(|x| { let mut w = x.split_whitespace(); Some((num(w.next()?)?, num(w.next()?)?)) }).collect::<Option<_>>()?;
    l.retain(|x| x.0 > 0.0);
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    if l.is_empty() || l.iter().any(|x| x.1.abs() > 100.0) { return None; }
    let want = |f: f64| match l.iter().position(|x| x.0 >= f) { Some(0) => l[0].1, None => l[l.len() - 1].1, Some(i) => { let (a, b) = (l[i - 1], l[i]); a.1 + (b.1 - a.1) * (f / a.0).ln() / (b.0 / a.0).ln().max(1e-9) } };
    const N: usize = 40;
    const RATE: f64 = 48000.0;
    let mut at: Vec<f64> = (0..N).map(|i| 20.0 * 900f64.powf(i as f64 / (N - 1) as f64)).collect(); // to 18000
    // every hill and valley gets a point right on it
    for x in l.windows(3).filter(|x| (x[1].1 - x[0].1) * (x[2].1 - x[1].1) < 0.0 && x[1].0 > 20.0 && x[1].0 < 18000.0) {
        let i = ((x[1].0 / 20.0).ln() / 900f64.ln() * (N - 1) as f64).round() as usize;
        at[i] = x[1].0;
    }
    // high up a point gets narrower than its number says
    let q: Vec<f64> = at.iter().map(|f| { let w = 2.0 * std::f64::consts::PI * f / RATE; (4.0 * w.sin() / w).max(2.0) }).collect();
    let base = ((0..N).map(|i| want(at[i])).sum::<f64>() / N as f64 * 10.0).round() / 10.0;
    let one = |i: usize, g: f64| Step::Band(Band { kind: Kind::Peak, f: at[i], g, q: q[i] });
    let shape = |g: &[f64]| { let e = Eq::new(&(0..N).map(|i| one(i, g[i])).collect::<Vec<_>>(), RATE as usize, 1, 4); at.iter().map(|f| e.at(*f, RATE)).collect::<Vec<_>>() };
    // how much each point moves the others, then a few rounds until all of it fits
    let m: Vec<Vec<f64>> = (0..N).map(|i| { let mut g = [0.0; N]; g[i] = 1.0; shape(&g) }).collect();
    let mut g = [0.0; N];
    for _ in 0..8 {
        let have = shape(&g);
        let mut a: Vec<Vec<f64>> = (0..N).map(|r| (0..N).map(|c| m[c][r]).chain([want(at[r]) - base - have[r]]).collect()).collect();
        for c in 0..N {
            let p = (c..N).max_by(|x, y| a[*x][c].abs().total_cmp(&a[*y][c].abs()))?;
            a.swap(c, p);
            if a[c][c].abs() < 1e-9 { return None; }
            for r in 0..N { if r != c { let k = a[r][c] / a[c][c]; for q in c..=N { let x = a[c][q]; a[r][q] -= k * x } } }
        }
        for i in 0..N { g[i] = (g[i] + a[i][N] / a[i][i]).clamp(-30.0, 30.0) }
    }
    Some(format!("Preamp: {base} dB\r\n") + &(0..N).filter(|i| g[*i].abs() >= 0.05).map(|i| format!("Filter: ON PK Fc {:.1} Hz Gain {:.1} dB Q {:.2}\r\n", at[i], g[i], q[i])).collect::<String>())
}

/// The files the settings ask for, also the ones that are switched off with a #: whose, file, is it on
fn asked(t: &str) -> Vec<(String, String, bool)> {
    let (mut d, mut o) = (String::new(), vec![]);
    for l in t.trim_start_matches('\u{feff}').lines() {
        let on = !l.trim_start().starts_with('#');
        let Some((a, b)) = l.trim_start_matches(['#', ' ', '\t']).split_once(':') else { continue };
        match a.trim().to_lowercase().as_str() { "device" if on => d = b.trim().to_lowercase(), "include" if b.trim().to_lowercase().ends_with(".txt") => o.push((d.clone(), b.trim().to_string(), on)), _ => {} }
    }
    o
}
fn mic_like(d: &str) -> bool { d.contains("mic") || d.contains("mikro") || d.contains("capture") }
fn stem(f: &str) -> String { Path::new(f).file_stem().map_or(String::new(), |n| n.to_string_lossy().into()) }
/// What comes with Equalizer APO, or was written by Duskayde
fn stock(n: &str) -> bool { let n = n.to_lowercase(); ["example", "demo", "iir_lowpass", "multichannel", "selective_delay"].contains(&n.as_str()) || n.starts_with("config") || n.contains(sys_low!()) }
/// Without the lines nobody here can do, and those
fn clean(t: &str) -> (String, Vec<String>) {
    let l = eq::read(t).1;
    (t.lines().filter(|x| !l.iter().any(|y| y.trim() == x.trim())).map(|x| format!("{x}\r\n")).collect(), l)
}
fn same(a: &str, b: &str) -> bool { let f = |t: &str| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect::<Vec<_>>(); f(a) == f(b) }

pub fn plan(me: Option<&Mic>, moved: bool, mic_too: bool, old: &dyn Fn(bool, &str) -> bool) -> Option<Plan> {
    let k = mic::kit();
    let dir = k.cfg.clone()?;
    let t = micset::read(&dir.join("config.txt")).unwrap_or_default();
    let ask = asked(&t);
    let name = |m: &Mic| ask.iter().find(|x| x.2 && !x.0.is_empty() && mic::means(&x.0, m) && !stock(&stem(&x.1))).map_or_else(|| m.name.clone(), |x| stem(&x.1));
    let mut left = vec![];
    let mut heads = vec![];
    for o in hear::outs().into_iter().filter(|o| o.eq && !o.ours) {
        let Some(x) = hear::about(&t, &dir, Some(&o.m)) else { continue };
        let x = known(&x);
        let (x, l) = clean(&x);
        left.extend(l);
        let n = name(&o.m);
        heads.push((o, n, x));
    }
    let mic = me.filter(|m| mic_too && m.apo && !m.ours).and_then(|m| {
        if mic::used(&k) { return Some((m.clone(), String::new(), None)); } // it is a filter of Duskayde already
        let g = micset::of_config(&t, &dir, m)?;
        if let Got::Text(t) = &g { if micset::translate(t).is_none() { left.extend(eq::read(&known(t)).1) } }
        Some((m.clone(), name(m), Some(g)))
    });
    let mut files: Vec<File> = vec![];
    if !moved {
        let mut seen = HashSet::new();
        let mut l: Vec<(PathBuf, Option<bool>)> = ask.iter().map(|x| (dir.join(&x.1), (!x.0.is_empty()).then(|| mic_like(&x.0)))).collect();
        let mut loose: Vec<PathBuf> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"))).collect();
        loose.sort();
        l.extend(loose.into_iter().map(|p| (p, None)));
        for (p, whose) in l {
            let s = p.to_string_lossy().to_string();
            let n = stem(&s);
            if s.starts_with(r"\\") || stock(&n) || !seen.insert(s.to_lowercase()) || files.len() >= 40 || !fs::metadata(&p).is_ok_and(|m| m.len() < 1 << 18) { continue; }
            let Some(t) = micset::read(&p) else { continue };
            let is_mic = whose.unwrap_or_else(|| mic_like(&n.to_lowercase()) || t.to_lowercase().contains("rnnoise") || t.to_lowercase().contains("reagate") || t.lines().any(|l| l.trim().to_lowercase().starts_with("device:") && mic_like(&l.to_lowercase())));
            if is_mic && !mic_too { continue; }
            let text = if is_mic { match micset::take(&p, me) { Ok((Got::Text(t), _)) => t, _ => continue } } else { match hear::about(&t, p.parent().unwrap_or(&dir), None) { Some(t) => clean(&known(&t)).0, None => continue } };
            if eq::read(&known(&text)).0.is_empty() && !(is_mic && micset::translate(&text).is_some()) || old(is_mic, &text) || files.iter().any(|f| f.mic == is_mic && same(&f.text, &text)) { continue; }
            files.push(File { name: n, text, mic: is_mic });
        }
    }
    let mut once = HashSet::new();
    left.retain(|l| once.insert(l.clone()));
    (!heads.is_empty() || mic.is_some() || !files.is_empty()).then_some(Plan { heads, mic, files, left })
}

impl Panel {
    fn move_plan(&self) -> Option<Plan> {
        if !self.s.on("eq_move") { return None; }
        let l = mic::list();
        let me = self.mic_me(&l).filter(|m| m.apo && !m.ours).or_else(|| l.iter().find(|m| m.apo && !m.ours).cloned());
        let (a, b) = (self.sounds(), self.shelf());
        let has: Vec<(bool, String)> = [(false, &a), (true, &b)].iter().flat_map(|(m, s)| s.names().into_iter().filter(|n| n.1).filter_map(|n| Some((*m, s.text(&n.0)?))).collect::<Vec<_>>()).collect();
        plan(me.as_ref(), self.s.text("eq_moved") == "1", self.s.on("mic"), &|m, t| has.iter().any(|h| h.0 == m && same(&h.1, t)))
    }
    pub fn move_load(&mut self) {
        let now = own::moving();
        self.li.moves = if now != Now::Rest { Some(View { heads: 0, mic: false, files: 0, now }) } else { self.move_plan().map(|p| View { heads: p.heads.len(), mic: p.mic.is_some(), files: p.files.len(), now }) };
    }
    pub fn build_move(&self, v: &mut Vec<(Rect, Act)>, y: &mut f32, w: f32) {
        let Some(x) = &self.li.moves else { return };
        v.push((rect(0.0, *y, w, 78.0), Act::Move(Mv::Card)));
        match x.now {
            Now::Try(_) => { v.push((rect(w - 214.0, *y + 23.0, 96.0, 32.0), Act::Move(Mv::Yes))); v.push((rect(w - 110.0, *y + 23.0, 96.0, 32.0), Act::Move(Mv::No))) }
            Now::Rest => v.push((rect(w - 118.0, *y + 23.0, 104.0, 32.0), Act::Move(Mv::Go))),
            Now::Ask => {}
        }
        *y += 92.0;
    }
    pub unsafe fn move_click(&mut self, m: Mv) {
        match m {
            Mv::Card => return,
            Mv::Yes | Mv::No => { own::keep(m == Mv::Yes); self.play(if m == Mv::Yes { Ev::On } else { Ev::Off }) }
            Mv::Go => { self.li.note.clear(); self.move_go() }
        }
        if !self.li.note.is_empty() { self.scroll.to = 0.0 }
        self.hear_page();
        self.mic_page();
    }
    unsafe fn move_go(&mut self) {
        let Some(p) = self.move_plan().filter(|_| !own::busy() && !mic::busy()) else { return };
        let mut who: Vec<String> = p.heads.iter().map(|h| format!("  \u{2022} {}, {}: {}", h.0.m.name, h.0.m.dev, h.1)).collect();
        if let Some((m, n, _)) = &p.mic { who.push(format!("  \u{2022} {}, {}: {}", m.name, m.dev, if n.is_empty() { "your filter of Duskayde" } else { n })) }
        let mut t = String::from("Move from Equalizer APO?\n");
        if !who.is_empty() { t += &format!("\nDuskayde Sound takes over here, with the same filter:\n{}\n", who.join("\n")) }
        if !p.files.is_empty() { t += &format!("\n{} filter{} from its folder come{} to MY SOUNDS and MY FILTERS.\n", p.files.len(), if p.files.len() == 1 { "" } else { "s" }, if p.files.len() == 1 { "s" } else { "" }) }
        if !p.left.is_empty() { t += &format!("\nThese lines cannot come along, so it may sound different:\n{}\n", p.left.iter().take(5).map(|l| format!("  \u{2022} {}", l.chars().take(60).collect::<String>())).collect::<Vec<_>>().join("\n")) }
        t += "\nThe files of Equalizer APO stay as they are.";
        if !who.is_empty() { t += " Windows asks you once, and all sound is gone for some seconds. Best not in a game or a call.\n\nThen you have 3 minutes to say that it is right. If you do not, the old sound comes back by itself." }
        if !who.is_empty() && !own::open() { t += "\n\nGood to know: Windows only lets signed parts into its sound. For this Duskayde opens that protection for the whole PC." }
        if !self.sure(&t) { return; }
        // first all of them are kept, then the ones that are in use now go to work
        let keep = |s: &micset::Shelf, n: &str, t: &str| -> Option<String> { if let Some(x) = s.names().into_iter().filter(|x| x.1).find(|x| s.text(&x.0).is_some_and(|o| same(&o, t))) { return Some(x.0); } let n = s.free(n); s.put(&n, true, t).then_some(n) };
        let (a, b) = (self.sounds(), self.shelf());
        let mut ok = p.files.iter().all(|f| keep(if f.mic { &b } else { &a }, &f.name, &f.text).is_some());
        let mut ids = vec![];
        for (o, n, t) in &p.heads { ok &= keep(&a, n, t).is_some() && own::give(&o.m.id, t, true); ids.push(o.m.id.clone()) }
        if let Some((m, n, g)) = &p.mic {
            self.s.put("mic_sel", m.key());
            let row = match g {
                None => None,
                Some(Got::Text(t)) => keep(&b, n, t).map(|n| (n, What::Text)),
                Some(Got::Ours(s)) => { let (n, t) = (b.free(n), s.save()); b.put(&n, false, &format!("mic_set={t}\nmic_made={t}\nmic_smart=1")).then_some((n, What::Ours)) }
            };
            ok &= g.is_none() || row.is_some();
            if let Some((n, what)) = row { self.mic_go(&micset::Row { name: n, what, sub: String::new(), bad: false }) }
            ok &= own::give(&m.id, &self.mic_words(), true);
            ids.push(m.id.clone());
        }
        if !ok { self.li.note = "Windows did not let Duskayde keep all of them, so nothing was switched".into(); return; }
        self.s.put("eq_moved", "1".into());
        self.play(Ev::On);
        if ids.is_empty() { self.li.note = "Your filters are here now: MY SOUNDS for headphones, MY FILTERS for the microphone".into() } else { own::MOVES.store(true, std::sync::atomic::Ordering::Relaxed); own::go("try", &ids.join("+")) }
    }
}
pub unsafe fn draw(p: &Pen, r: Rect, m: Mv, x: &View, t: Theme) {
    match m {
        Mv::Card if x.now != Now::Rest => hear::sound_card(p, r, t, true, &x.now, true, false, false),
        Mv::Card => {
            let mut l = vec![];
            if x.heads > 0 { l.push(format!("{} headphone{}", x.heads, if x.heads == 1 { "" } else { "s" })) }
            if x.mic { l.push("your microphone".into()) }
            if x.files > 0 { l.push(format!("{} filter{}", x.files, if x.files == 1 { "" } else { "s" })) }
            hear::move_card(p, r, t, &format!("One press brings {}", l.join(", ")))
        }
        Mv::Go => hear::button(p, r, "MOVE", true, t),
        Mv::Yes | Mv::No => hear::yes_no(p, r, t, m == Mv::Yes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(t: &str, f: f64) -> f64 { let (s, l) = eq::read(t); assert!(l.is_empty(), "{l:?}"); Eq::new(&s, 48000, 1, 4).at(f, 48000.0) }
    #[test]
    fn a_curve_becomes_points() {
        for (c, max) in [("GraphicEQ: 25 6; 40 4.5; 63 3; 100 1.5; 160 0; 250 0; 400 0; 630 0; 1000 0; 1600 0; 2500 0; 4000 0; 6300 1.5; 10000 3; 16000 3", 0.6),
            ("GraphicEQ: 20 -0.5; 60 -3.2; 105 -4.8; 200 -7.5; 400 -7.1; 1200 -7.8; 2100 -4.6; 3300 -6.4; 5000 -11.0; 6000 -5.9; 8300 -12.2; 10000 -8.9; 20000 -9.3", 1.5), ("GraphicEQ: 1000 -6", 0.1)] {
            let t = known(c);
            let l: Vec<(f64, f64)> = c[10..].split(';').map(|x| { let mut w = x.split_whitespace(); (w.next().unwrap().parse().unwrap(), w.next().unwrap().parse().unwrap()) }).collect();
            for (f, g) in l.iter().filter(|x| x.0 <= 18000.0) { assert!((at(&t, *f) - g).abs() < max, "{f} Hz: {} for {g}\n{t}", at(&t, *f)) }
        }
        assert!(known("GraphicEQ: x y").contains("GraphicEQ"));
    }
    #[test]
    fn shelves_with_a_steepness() {
        for (t, f, far) in [("Filter 1: ON LS Fc 300 Hz Gain 5.0 dB", 300.0, 20.0), ("Filter 1: ON LSC 10.8 dB Fc 300 Hz Gain 5.0 dB", 300.0, 20.0), ("Filter: ON HS Fc 1000 Hz Gain -3.0 dB", 1000.0, 15000.0), ("Filter: ON HSC 6 dB Fc 1000 Hz Gain -6.0 dB", 1000.0, 20000.0)] {
            let g: f64 = t.split("Gain ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
            let n = known(t);
            assert!((at(&n, f) - g / 2.0).abs() < 0.05 && (at(&n, far) - g).abs() < 0.4, "{n} {} {}", at(&n, f), at(&n, far));
        }
        // a corner lies inside the shelf, there most of it is reached
        assert!(at(&known("Filter: ON LS 12dB Fc 100 Hz Gain 6 dB"), 100.0) > 3.8 && at(&known("Filter: ON HS 12dB Fc 5000 Hz Gain 6 dB"), 5000.0) > 3.8);
        let same = "Filter: ON LSC Fc 105 Hz Gain 4.1 dB Q 0.70\r\n# x\r\nPreamp: 1 dB\r\n";
        assert_eq!(known(same), same);
    }
    #[test]
    fn what_is_asked_for() {
        let l = asked("Device: Speakers X\nInclude: a.txt\n# Include: b.txt\nDevice: Microphone X\n#Include: c.txt\n# Device: other\nInclude: d.wav");
        assert_eq!(l, [("speakers x".into(), "a.txt".into(), true), ("speakers x".into(), "b.txt".into(), false), ("microphone x".into(), "c.txt".into(), false)]);
        let (t, l) = clean("Preamp: 1 dB\r\nConvolution: a.wav\r\n# note\r\n");
        assert_eq!((t.as_str(), l.len()), ("Preamp: 1 dB\r\n# note\r\n", 1));
        assert!(stock("Example") && stock("config_old") && !stock("mic_near") && same("a: 1\r\n\r\n#x\r\n", " a: 1\n"));
    }
}
