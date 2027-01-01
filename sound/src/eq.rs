//! Equalizer for any number of speakers at any rate. Reads the lines people already have (Preamp, Filter, Channel) and says which it could not take.
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Peak, Low, High, LowPass, HighPass, Notch, Pass, All }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Band { pub kind: Kind, pub f: f64, pub g: f64, pub q: f64 }
#[derive(Clone, PartialEq, Debug)]
pub enum Step { Gain(f64), Band(Band), For(Vec<String>) } // For: only these speakers from here on; none: all of them
const MOST: usize = 200;

fn num(s: &str) -> Option<f64> { s.trim_end_matches(|c: char| c.is_alphabetic()).replace(',', ".").parse().ok().filter(|x: &f64| x.is_finite()) }
fn filter(b: &str) -> Result<Option<Band>, ()> {
    let w: Vec<&str> = b.split_whitespace().collect();
    match w.first() { Some(o) if o.eq_ignore_ascii_case("on") => {} Some(o) if o.eq_ignore_ascii_case("off") => return Ok(None), _ => return Err(()) }
    let kind = w.get(1).ok_or(())?.to_uppercase();
    if kind == "NONE" { return Ok(None); }
    let after = |n: &str| w.iter().position(|x| x.eq_ignore_ascii_case(n)).and_then(|i| w.get(i + 1)).and_then(|x| num(x));
    let kind = match kind.as_str() { "PK" | "PEQ" | "MODAL" => Kind::Peak, "LSC" => Kind::Low, "HSC" => Kind::High, "LP" | "LPQ" => Kind::LowPass, "HP" | "HPQ" => Kind::HighPass, "NO" => Kind::Notch, "BP" => Kind::Pass, "AP" => Kind::All, _ => return Err(()) };
    // a shelf with its own steepness is another shape
    if matches!(kind, Kind::Low | Kind::High) && w.get(2).is_some_and(|x| !x.eq_ignore_ascii_case("fc")) { return Err(()); }
    let wide = w.iter().position(|x| x.eq_ignore_ascii_case("bw")).and_then(|i| w.get(i + 2)).and_then(|x| num(x)).filter(|x| *x > 0.0).map(|o| 1.0 / (2.0 * (std::f64::consts::LN_2 / 2.0 * o).sinh()));
    let q = match after("q").or(wide) { Some(q) => q, None if kind == Kind::Peak => return Err(()), None if kind == Kind::Notch => 30.0, None => std::f64::consts::FRAC_1_SQRT_2 };
    let b = Band { kind, f: after("fc").ok_or(())?, g: after("gain").unwrap_or(0.0), q };
    if b.f > 0.0 && b.f < 200_000.0 && b.g.abs() <= 60.0 && (0.01..=1000.0).contains(&b.q) { Ok(Some(b)) } else { Err(()) }
}
/// The steps in a text, and the lines that do something it cannot do
pub fn read(t: &str) -> (Vec<Step>, Vec<String>) {
    let (mut o, mut left) = (vec![], vec![]);
    for l in t.trim_start_matches('\u{feff}').lines().map(str::trim) {
        let Some((a, b)) = l.split_once(':').filter(|_| !l.starts_with('#')) else { continue };
        let a = a.trim().to_lowercase();
        let ok = match a.as_str() {
            "preamp" => match b.split_whitespace().next().and_then(num).filter(|g| g.abs() <= 60.0) { Some(g) => { o.push(Step::Gain(g)); true } None => false },
            "channel" => { let w: Vec<String> = b.split_whitespace().map(str::to_uppercase).collect(); o.push(Step::For(if w.iter().any(|w| w == "ALL") { vec![] } else { w })); true }
            "graphiceq" | "vstplugin" | "convolution" | "delay" | "copy" | "loudnesscorrection" | "eval" | "if" | "elseif" | "else" | "endif" => false,
            _ if a.split_whitespace().next() == Some("filter") => match filter(b) { Ok(x) => { o.extend(x.map(Step::Band)); true } Err(()) => false },
            _ => true,
        };
        if !ok { left.push(l.chars().take(120).collect()) }
        if o.len() >= MOST { break; }
    }
    (o, left)
}

#[derive(Clone, Copy)]
struct Two { b: [f64; 3], a: [f64; 2] }
impl Two {
    fn new(e: &Band, rate: f64) -> Option<Two> {
        if e.f >= rate * 0.499 { return None; } // nobody hears that high
        let w = 2.0 * PI * e.f / rate;
        let (a, s, c) = (10f64.powf(e.g / 40.0), w.sin() / (2.0 * e.q), w.cos());
        let r = 2.0 * a.sqrt() * s;
        let (p, m) = (a + 1.0, a - 1.0);
        let (b, q) = match e.kind {
            Kind::Peak => ([1.0 + s * a, -2.0 * c, 1.0 - s * a], [1.0 + s / a, -2.0 * c, 1.0 - s / a]),
            Kind::Low => ([a * (p - m * c + r), 2.0 * a * (m - p * c), a * (p - m * c - r)], [p + m * c + r, -2.0 * (m + p * c), p + m * c - r]),
            Kind::High => ([a * (p + m * c + r), -2.0 * a * (m + p * c), a * (p + m * c - r)], [p - m * c + r, 2.0 * (m - p * c), p - m * c - r]),
            Kind::LowPass => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + s, -2.0 * c, 1.0 - s]),
            Kind::HighPass => ([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + s, -2.0 * c, 1.0 - s]),
            Kind::Notch => ([1.0, -2.0 * c, 1.0], [1.0 + s, -2.0 * c, 1.0 - s]),
            Kind::Pass => ([s, 0.0, -s], [1.0 + s, -2.0 * c, 1.0 - s]),
            Kind::All => ([1.0 - s, -2.0 * c, 1.0 + s], [1.0 + s, -2.0 * c, 1.0 - s]),
        };
        Some(Two { b: b.map(|x| x / q[0]), a: [q[1] / q[0], q[2] / q[0]] })
    }
    fn at(&self, f: f64, rate: f64) -> f64 {
        let w = 2.0 * PI * f / rate;
        let p = |c: [f64; 3]| { let (r, i) = (c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos(), c[1] * w.sin() + c[2] * (2.0 * w).sin()); r * r + i * i };
        10.0 * (p(self.b).max(1e-24) / p([1.0, self.a[0], self.a[1]]).max(1e-24)).log10()
    }
}
/// Which place a speaker has, in the order Windows sends them
fn place(n: &str, ch: usize, mask: u32) -> Option<usize> {
    if let Ok(i) = n.parse::<usize>() { return (1..=ch).contains(&i).then(|| i - 1); }
    let bits: &[u32] = match n { "L" => &[1], "R" => &[2], "C" => &[4], "SUB" | "LFE" => &[8], "RL" => &[0x10, 0x200], "RR" => &[0x20, 0x400], "RC" => &[0x100], "SL" => &[0x200, 0x10], "SR" => &[0x400, 0x20], _ => return None };
    let mask = if mask.count_ones() as usize >= ch { mask } else { (1u32 << ch.min(18)) - 1 };
    if ch == 1 && n == "L" { return Some(0); }
    bits.iter().find(|b| mask & **b != 0).map(|b| (mask & (b - 1)).count_ones() as usize).filter(|i| *i < ch)
}
/// One line for every speaker: how loud, then its filters
struct Line { gain: f64, two: Vec<(Two, [f64; 2])> }
pub struct Eq { lines: Vec<Line> }
impl Eq {
    pub fn new(steps: &[Step], rate: usize, ch: usize, mask: u32) -> Eq {
        let mut lines: Vec<Line> = (0..ch).map(|_| Line { gain: 1.0, two: vec![] }).collect();
        let mut on = vec![true; ch];
        for s in steps { match s {
            Step::For(w) if w.is_empty() => on.fill(true),
            Step::For(w) => { on.fill(false); for i in w.iter().filter_map(|n| place(n, ch, mask)) { on[i] = true } }
            Step::Gain(g) => for (l, _) in lines.iter_mut().zip(&on).filter(|x| *x.1) { l.gain *= 10f64.powf(g / 20.0) },
            Step::Band(b) => if let Some(t) = Two::new(b, rate as f64) { for (l, _) in lines.iter_mut().zip(&on).filter(|x| *x.1) { l.two.push((t, [0.0; 2])) } },
        } }
        Eq { lines }
    }
    pub fn idle(&self) -> bool { self.lines.iter().all(|l| l.gain == 1.0 && l.two.is_empty()) }
    pub fn run(&mut self, x: &mut [f32]) {
        let ch = self.lines.len();
        for (c, l) in self.lines.iter_mut().enumerate() {
            if l.gain == 1.0 && l.two.is_empty() { continue; }
            for s in x[c..].iter_mut().step_by(ch) {
                let mut v = if s.is_finite() { *s as f64 * l.gain } else { 0.0 };
                for (t, z) in &mut l.two { let y = t.b[0] * v + z[0]; *z = [t.b[1] * v - t.a[0] * y + z[1], t.b[2] * v - t.a[1] * y]; v = y }
                *s = v as f32;
            }
        }
    }
    /// How much louder the first speaker gets at this height, in dB
    pub fn at(&self, f: f64, rate: f64) -> f64 { self.lines.first().map_or(0.0, |l| 20.0 * l.gain.log10() + l.two.iter().map(|t| t.0.at(f, rate)).sum::<f64>()) }
}

#[cfg(test)]
mod t {
    use super::*;
    fn tone(e: &mut Eq, f: f64, rate: usize, ch: usize) -> Vec<f64> {
        let mut x: Vec<f32> = (0..rate).flat_map(|i| std::iter::repeat((2.0 * PI * f * i as f64 / rate as f64).sin() as f32 * 0.1).take(ch)).collect();
        for p in x.chunks_mut(ch * 480) { e.run(p) }
        (0..ch).map(|c| { let y: Vec<f64> = x[c..].iter().step_by(ch).skip(rate / 2).map(|x| *x as f64).collect(); 20.0 * ((y.iter().map(|x| x * x).sum::<f64>() / y.len() as f64).sqrt() * 2f64.sqrt() / 0.1).log10() }).collect()
    }
    #[test]
    fn the_sound_is_what_the_curve_says() {
        let (s, left) = read("Preamp: -3 dB\nFilter 1: ON LSC Fc 105 Hz Gain 4.1 dB Q 0.70\nFilter 2: ON PK Fc 5072 Hz Gain -4,3 dB Q 5.80\nFilter: ON HSC Fc 10000 Hz Gain -2.3 dB Q 0.70\nFilter 5: OFF PK Fc 1000 Hz Gain 20 dB Q 1\nFilter 6: ON None\n# Filter: ON PK Fc 1000 Hz Gain 9 dB Q 1");
        assert!(left.is_empty() && s.len() == 4, "{left:?} {s:?}");
        for rate in [44100, 48000, 96000, 192_000] { for f in [30.0, 105.0, 1000.0, 5072.0, 10000.0, 18000.0] {
            let mut e = Eq::new(&s, rate, 2, 3);
            let want = e.at(f, rate as f64);
            for y in tone(&mut e, f, rate, 2) { assert!((y - want).abs() < 0.02, "{rate} {f} {y} {want}") }
        } }
        let e = Eq::new(&s, 96000, 2, 3);
        assert!((e.at(20.0, 96000.0) - 1.0).abs() < 0.15 && (e.at(1000.0, 96000.0) + 3.0).abs() < 0.3, "{}", e.at(20.0, 96000.0));
    }
    #[test]
    fn every_kind() {
        let at = |t: &str, f: f64| { let (s, l) = read(t); assert!(l.is_empty(), "{l:?}"); Eq::new(&s, 48000, 1, 4).at(f, 48000.0) };
        assert!((at("Filter: ON HPQ Fc 80 Hz Q 0.541\nFilter: ON HPQ Fc 80 Hz Q 1.307", 80.0) + 3.0).abs() < 0.1);
        assert!((at("Filter: ON LP Fc 2000 Hz", 2000.0) + 3.0).abs() < 0.1);
        assert!(at("Filter: ON NO Fc 800 Hz", 800.0) < -80.0);
        assert!(at("Filter: ON AP Fc 900 Hz Q 0.707", 300.0).abs() < 1e-6 && at("Filter: ON BP Fc 900 Hz Q 1", 900.0).abs() < 1e-6);
        assert!((at("Filter: ON PK Fc 1000 Hz Gain 6 dB BW Oct 1", 1000.0) - 6.0).abs() < 1e-6);
    }
    #[test]
    fn only_these_speakers() {
        let (s, _) = read("Channel: L\nPreamp: -6 dB\nChannel: C SUB\nPreamp: -12 dB\nChannel: all\nPreamp: 1 dB");
        let y = tone(&mut Eq::new(&s, 48000, 8, 0x63f), 500.0, 48000, 8);
        for (y, w) in y.iter().zip([-5.0, 1.0, -11.0, -11.0, 1.0, 1.0, 1.0, 1.0]) { assert!((y - w).abs() < 0.01, "{y} {w}") }
        assert_eq!((place("SL", 8, 0x63f), place("RL", 8, 0x63f), place("2", 2, 3), place("C", 2, 3)), (Some(6), Some(4), Some(1), None));
    }
    #[test]
    fn says_what_it_cannot() {
        let (s, l) = read("GraphicEQ: 20 1; 30 2\nVSTPlugin: Library x.dll\nFilter: ON LS 12dB Fc 100 Hz Gain 3 dB\nFilter: ON PK Fc 0 Hz Gain 3 dB Q 1\nFilter: ON PK Fc 100 Hz Gain 900 dB Q 1\nFilter: ON PK Fc 100 Hz Gain nan dB Q 1\nPreamp: x\nDevice: all\nPreamp: 2 dB");
        assert_eq!((s.len(), l.len()), (2, 6), "{l:?} {s:?}");
        assert!(read(&"Preamp: 1 dB\n".repeat(5000)).0.len() == MOST);
    }
    #[test]
    fn nonsense_does_no_harm() {
        let mut e = Eq::new(&read("Filter: ON PK Fc 100 Hz Gain 10 dB Q 1").0, 48000, 2, 3);
        let mut x = [f32::NAN, 1.0, f32::INFINITY, -1.0, 0.0, 0.0];
        e.run(&mut x);
        assert!(x.iter().all(|x| x.is_finite()));
    }
    /// EQ_FILES=one;two cargo test -- --ignored --nocapture real_files
    #[test]
    #[ignore]
    fn real_files() {
        for f in std::env::var("EQ_FILES").unwrap().split(';') {
            let t = std::fs::read_to_string(f).unwrap();
            let want = t.lines().filter(|l| { let l = l.trim().to_lowercase(); l.starts_with("preamp") || l.starts_with("filter") && l.contains(" on ") }).count();
            let (s, left) = read(&t);
            let e = Eq::new(&s, 96000, 8, 0x63f);
            println!("{} of {want} taken, left {left:?}; dB at 30/105/1k/5k/8.3k/15k: {}", s.len(), [30.0, 105.0, 1000.0, 5072.0, 8296.0, 15000.0].map(|f| format!("{:.1}", e.at(f, 96000.0))).join(" "));
            println!("  loudest {:.1} dB", (20..20000).map(|f| e.at(f as f64, 96000.0)).fold(-99.0, f64::max));
        }
    }
}
