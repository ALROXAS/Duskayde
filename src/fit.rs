//! The smart filter: hears what is wrong with a microphone, tries thousands of settings on the recording and keeps the best one.
//! In the next round it hears you with that filter on, sees where it ate words or let noise through, and mends that.
//! Nothing leaves this PC, and the recordings are never written to a file.
use crate::{dsp::*, rnn::{self, FRAME}};
use std::ops::Range;

/// One recording at 48000 Hz and which part of it is what
#[derive(Clone)]
pub struct Take { pub x: Vec<f32>, pub quiet: Range<usize>, pub talk: Range<usize>, pub shout: Range<usize>, pub keys: Range<usize> }
/// What is heard in it, before any filter. dB below the loudest that is possible
#[derive(Clone, PartialEq, Debug)]
pub struct Look { pub noise: f32, pub voice: f32, pub peak: f32, pub clip: f32, pub hum: Option<(u32, f32)>, pub keys: Option<f32>, pub tail: f32, pub low: f32, pub tone: [f32; TONES], pub shout: Option<f32> } // shout: which part of it is cut off at the top
#[derive(Clone, PartialEq, Debug)]
pub struct Found { pub good: bool, pub what: String, pub more: String }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Check { pub starts: u32, pub ends: u32, pub whole: u32, pub words: u32, pub cut: f32, pub noise: f32, pub keys: f32, pub voice: f32, pub peak: f32, pub shout: f32 }
#[derive(Clone, Debug)]
pub struct Tuned { pub set: Set, pub look: Look, pub found: Vec<Found>, pub before: Option<Check>, pub after: Check, pub tried: usize }

pub const TONES: usize = 21;
/// Middle of each third of an octave, and how loud people are there on average when they speak; a little clearer above 2500, as a good microphone does
pub const TONE: [(f32, f32); TONES] = [(125.0, 57.0), (160.0, 57.5), (200.0, 59.5), (250.0, 60.0), (315.0, 59.5), (400.0, 61.0), (500.0, 61.5), (630.0, 60.0), (800.0, 57.0), (1000.0, 54.5), (1250.0, 53.5), (1600.0, 52.5), (2000.0, 50.0), (2500.0, 50.0), (3150.0, 49.5), (4000.0, 48.5), (5000.0, 47.0), (6300.0, 46.0), (8000.0, 45.0), (10000.0, 43.0), (12500.0, 40.0)];

fn power(x: &[f32]) -> f32 { x.iter().map(|x| x * x).sum::<f32>() / x.len().max(1) as f32 }
fn pdb(p: f32) -> f32 { 10.0 * p.max(1e-12).log10() }
fn steps(x: &[f32]) -> Vec<f32> { x.chunks_exact(FRAME).map(|c| pdb(power(c))).collect() }
fn at(v: &[f32], q: f32) -> f32 { if v.is_empty() { return -120.0; } let mut v = v.to_vec(); v.sort_by(f32::total_cmp); v[((v.len() - 1) as f32 * q).round() as usize] }
fn mean_db(v: impl Iterator<Item = f32>) -> f32 { let (s, n) = v.fold((0.0, 0), |(s, n), x| (s + 10f32.powf(x / 10.0), n + 1)); pdb(s / n.max(1) as f32) }
fn part(r: &Range<usize>) -> Range<usize> { r.start / FRAME..r.end / FRAME }

/// The average spectrum of these steps, 50 Hz each
fn spectrum(x: &[f32], which: impl Iterator<Item = usize>) -> Vec<f32> {
    let (mut s, mut n) = (vec![0.0f32; 481], 0);
    for i in which {
        let Some(c) = x.get(i * FRAME..i * FRAME + 960) else { continue };
        let mut w: [f32; 960] = c.try_into().unwrap();
        rnn::window(&mut w);
        for (s, c) in s.iter_mut().zip(rnn::spectrum(&w)) { *s += c.0 * c.0 + c.1 * c.1 }
        n += 1;
    }
    for s in &mut s { *s /= n.max(1) as f32 }
    s
}
fn tones(s: &[f32]) -> [f32; TONES] {
    std::array::from_fn(|i| {
        let (a, b) = (TONE[i].0 / 1.1225 / 50.0, TONE[i].0 * 1.1225 / 50.0);
        // the part of each step of 50 Hz that lies inside
        pdb((a.round() as usize..=b.round() as usize).map(|k| s[k] * ((b.min(k as f32 + 0.5) - a.max(k as f32 - 0.5)).max(0.0))).sum::<f32>())
    })
}
/// How far from a good voice, 0 on average between 200 and 4000 Hz
fn off(t: &[f32; TONES]) -> [f32; TONES] { let m = (2..=15).map(|i| t[i] - TONE[i].1).sum::<f32>() / 14.0; std::array::from_fn(|i| t[i] - TONE[i].1 - m) }

/// Everything about one take that does not change with the settings
struct Heard { x: Vec<f32>, lv: Vec<f32>, word: Vec<f32>, still: Vec<bool>, keys: Range<usize>, shout: Vec<usize> }
/// Where somebody talks, also softly: 0 = no, up to 1 = clearly. While you talk, all that is louder than the room for more than
/// a knock belongs to a word when a voice is heard in it or right beside it
fn words(lv: &[f32], vad: &[f32], noise: f32, talk: &Range<usize>) -> Vec<f32> {
    let end = talk.end.min(lv.len()).min(vad.len());
    let mut w = vec![0.0f32; lv.len()];
    let mut i = talk.start;
    while i < end {
        if lv[i] < noise + 8.0 { i += 1; continue; }
        let a = i;
        while i < end && lv[i] >= noise + 8.0 { i += 1 }
        let near = a.saturating_sub(12)..(i + 12).min(end);
        if i - a >= 5 && (a..i).any(|k| vad[k] > 0.4) || i - a >= 5 && near.into_iter().any(|k| vad[k] > 0.8) { for k in a..i { w[k] = ((lv[k] - noise - 5.0) / 12.0).clamp(0.0, 1.0) } }
    }
    w
}
/// The stretches that are words: start and end in steps
fn stretches(w: &[f32]) -> Vec<Range<usize>> {
    let (mut o, mut i): (Vec<Range<usize>>, usize) = (vec![], 0);
    while i < w.len() {
        if w[i] <= 0.0 { i += 1; continue; }
        let a = i;
        let mut b = i + 1;
        while b < w.len() && (b..(b + 6).min(w.len())).any(|k| w[k] > 0.0) { b += 1 }
        while b > a + 1 && w[b - 1] <= 0.0 { b -= 1 }
        if b - a >= 8 && w[a..b].iter().any(|w| *w > 0.6) { o.push(a..b) }
        i = b + 1;
    }
    o
}

#[cfg(test)]
pub fn look(t: &Take) -> Result<Look, &'static str> { Ok(study(t)?.0) }
fn study(t: &Take) -> Result<(Look, Heard), &'static str> {
    let mut x = t.x.clone();
    eq(&cuts(60.0), &mut x); // what nobody hears does not count
    let lv = steps(&x);
    let (quiet, talk, keys) = (part(&t.quiet), part(&t.talk), part(&t.keys));
    if lv[talk.clone()].iter().all(|l| *l < -85.0) { return Err("Nothing was heard. Is the microphone muted?"); }
    let mut noise = at(&lv[quiet.clone()], 0.5);
    let rough = at(&lv[talk.clone()], 0.8);
    let k = amp((-27.0 - rough).clamp(-6.0, 30.0));
    let c = clean(&x.iter().map(|x| x * k).collect::<Vec<_>>(), false, 0.0);
    // somebody spoke in the quiet part: the quietest moments of the talk tell more
    if quiet.clone().filter(|i| c.vad[*i] > 0.7).count() > quiet.len() / 6 { noise = noise.min(at(&lv[talk.clone()], 0.06)) }
    let word = words(&lv, &c.vad, noise, &talk);
    let sure: Vec<usize> = talk.clone().filter(|i| word[*i] > 0.0 && c.vad[*i] > 0.6).collect();
    if sure.len() < 150 { return Err(if rough < noise + 6.0 { "Your voice is not louder than the room. Come nearer and talk again" } else { "Too little talk was heard. Talk until the time is over" }); }
    let voice = mean_db(sure.iter().map(|i| lv[*i]));
    let peak = db(t.x[t.talk.clone()].iter().fold(0.0f32, |m, x| m.max(x.abs())));
    // flat tops: several samples in a row at the very same highest level
    let top = amp(peak) * 0.985;
    let mut flat = vec![false; lv.len()];
    let high_up = |r: &Range<usize>, top: f32, flat: &mut Vec<bool>| { let mut run = 0; for i in r.clone() { if t.x[i].abs() >= top { run += 1; if run >= 3 { if let Some(f) = flat.get_mut(i / FRAME) { *f = true } } } else { run = 0 } } };
    if peak > -12.0 { high_up(&t.talk, top, &mut flat) }
    let clip = sure.iter().filter(|i| flat[**i]).count() as f32 / sure.len() as f32;
    // the shout: all that is clearly louder than the talk. Whoever does not want to shout stays quiet
    let mut shout: Vec<usize> = part(&t.shout).filter(|i| lv.get(*i).is_some_and(|l| *l > voice + 3.0)).collect();
    if shout.len() < 30 { shout.clear() }
    let cracks = (!shout.is_empty()).then(|| {
        let p = t.x[t.shout.clone()].iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let mut flat = vec![false; lv.len()];
        if p > 0.25 { high_up(&t.shout, p * 0.985, &mut flat) }
        shout.iter().filter(|i| flat[**i]).count() as f32 / shout.len() as f32
    });
    // the hum of the mains: 50 or 60 Hz and its multiples stand out of what is beside them
    let q = &t.x[t.quiet.clone()];
    let line = |f: f32| { let (mut a, mut b) = (0.0f64, 0.0f64); let n = q.len(); for (i, x) in q.iter().enumerate() { let p = 2.0 * std::f64::consts::PI * f as f64 * i as f64 / 48000.0; let w = (std::f64::consts::PI * (i as f64 + 0.5) / n as f64).sin().powi(2) * *x as f64; a += w * p.cos(); b += w * p.sin() } pdb(((a * a + b * b) * 8.0 / (n as f64 * n as f64)) as f32) };
    let hum = [50u32, 60].into_iter().map(|m| {
        let l: Vec<f32> = [2.0, 3.0, 4.0, 5.0, 6.0].iter().map(|k| { let f = m as f32 * k; let b = (line(f - 7.0) + line(f + 7.0) + line(f - 11.0) + line(f + 11.0)) / 4.0; let l = line(f); if l > b + 12.0 { l } else { -120.0 } }).collect();
        (m, l.iter().filter(|l| **l > -110.0).count(), mean_db(l.iter().copied()) + 7.0)
    }).filter(|h| h.1 >= 2 && h.2 > noise - 12.0 && h.2 > voice - 45.0).max_by_key(|h| h.1).map(|h| (h.0, h.2));
    // keys: short knocks that stand out of the room
    let kl: Vec<f32> = lv[keys.clone()].to_vec();
    let knocks = kl.iter().filter(|l| **l > noise + 8.0).count();
    let keys_db = (knocks > 5 && kl.len() > 50).then(|| at(&kl, 0.97) - voice);
    // the room: how long it takes until a sound has become 20 dB quieter. The fastest ones show the room, the others the mouth
    let mut falls = vec![];
    for i in talk.clone() {
        if i + 45 >= lv.len() || lv[i] < noise + 27.0 || lv[i] < voice - 8.0 || lv[i + 1] >= lv[i] { continue; }
        if let Some(d) = (1..40).find(|d| lv[i + d] < lv[i] - 20.0) { if (1..d).all(|k| lv[i + k] <= lv[i] + 0.5) { falls.push(d as f32 * 10.0) } }
    }
    let tail = if falls.len() < 6 { 0.0 } else { at(&falls, 0.2) };
    let high: Vec<f32> = sure.iter().map(|i| c.high[*i]).filter(|h| (60.0..400.0).contains(h)).collect();
    let low = if high.len() < 40 { 100.0 } else { at(&high, 0.1) };
    let (s, n) = (spectrum(&x, sure.iter().copied()), spectrum(&x, quiet.clone()));
    let tone = off(&tones(&s.iter().zip(&n).map(|(s, n)| (s - n).max(s * 0.01)).collect::<Vec<_>>()));
    // a soft voice below the noise is no noise: where the net hears one, nothing is said about it
    let still = (0..lv.len()).map(|i| quiet.contains(&i) || talk.contains(&i) && c.vad.get(i).is_some_and(|v| *v < 0.4) && (i.saturating_sub(12)..(i + 13).min(word.len())).all(|k| word[k] == 0.0)).collect();
    Ok((Look { noise, voice, peak, clip, hum, keys: keys_db, tail, low, tone, shout: cracks }, Heard { x: t.x.clone(), lv, word, still, keys, shout }))
}

/// In words what is heard. Good things too: then you know where nothing has to be done
pub fn findings(l: &Look) -> Vec<Found> {
    let mut o = vec![];
    let mut say = |good: bool, what: &str, more: String| o.push(Found { good, what: what.into(), more });
    if l.clip > 0.02 { say(false, "TOO LOUD, IT CRACKLES", format!("{:.0} % of your words are cut off at the top. No filter brings that back: turn the microphone down in Windows", l.clip * 100.0)) }
    if let Some(c) = l.shout.filter(|c| *c > 0.05 && l.clip <= 0.02) { say(false, "YOUR SHOUT CRACKLES", format!("{:.0} % of it is cut off in the microphone itself. Turn it down a little in Windows", c * 100.0)) }
    let d = l.voice - l.noise;
    match d { d if d < 15.0 => say(false, "LOUD ROOM", format!("Your voice is only {d:.0} dB above it. Coming nearer helps more than any filter")), d if d < 30.0 => say(false, "FAN OR ROOM NOISE", format!("{d:.0} dB below your voice. The filter takes it away")), d => say(true, "QUIET ROOM", format!("{d:.0} dB below your voice")) }
    if let Some((m, _)) = l.hum { say(false, "HUM FROM THE POWER", format!("{m} Hz, from a charger or a cable. Another USB port often ends it")) }
    match l.keys { Some(k) if k > -30.0 => say(false, "KEYBOARD", format!("{} your voice", if k > -1.0 { "As loud as".to_string() } else { format!("{:.0} dB below", -k) })), Some(_) => say(true, "KEYBOARD", "It is hardly heard".into()), None => {} }
    if l.tail > 150.0 { say(false, "ECHO OF THE ROOM", "A filter only makes it a little less. Come nearer, or put something soft around it".into()) }
    let m = |r: Range<usize>| { let n = r.len() as f32; l.tone[r].iter().sum::<f32>() / n };
    let (bass, box_, clear, s) = (m(0..4), m(5..8), m(14..18), m(17..20));
    if bass > 6.0 { say(false, "TOO MUCH BASS", format!("{bass:.0} dB more than a clear voice")) } else if bass < -9.0 { say(false, "THIN", "Bass is missing".into()) }
    if box_ > 4.5 { say(false, "LIKE FROM A BOX", format!("{box_:.0} dB too much around 500 Hz")) }
    if clear < -6.0 { say(false, "MUFFLED", format!("{:.0} dB are missing where words get clear", -clear)) } else if s.max(clear) > 7.0 { say(false, "SHARP", format!("{:.0} dB too much where S and SH are", s.max(clear))) }
    if l.voice < -45.0 { say(false, "VERY QUIET", "Turn the microphone up in Windows if you can".into()) }
    if o.iter().all(|f| f.good) { o.push(Found { good: true, what: "GOOD SOUND".into(), more: "Only small things are left to do".into() }) }
    o
}

// ---------------------------------------------------------------- the search
/// One way through the noise remover, seen in steps of 10 ms
struct Way { c: Clean, lv: Vec<f32>, top: Vec<f32>, voice: f32, dull: f32 }
fn way(h: &Heard, s: &Set) -> Way {
    let y = first(s, &h.x);
    let c = if s.clean { clean(&y, s.loud, s.soft) } else { Clean { vad: vec![1.0; y.len() / FRAME], high: vec![], x: y } };
    let lv = steps(&c.x);
    let top = c.x.chunks_exact(FRAME).map(|c| db(c.iter().fold(0.0f32, |m, x| m.max(x.abs())))).collect();
    let voice = mean_db((0..lv.len()).filter(|i| h.word[*i] > 0.5).map(|i| lv[i]));
    // what the noise remover itself took from the words
    let (mut a, mut b) = (0.0, 0.0);
    for i in 0..lv.len() { if h.word[i] > 0.0 { a += h.word[i]; b += h.word[i] * (h.lv[i] + s.pre - lv[i]).clamp(0.0, 30.0) } }
    Way { c, lv, top, voice, dull: b / a.max(1.0) }
}
fn doors(top: &[f32], line: f32) -> Vec<bool> {
    let (mut left, mut is) = (0, false);
    top.iter().map(|t| { if *t > line || is && *t > line - 6.0 { is = true; left = 12 } else if left > 0 { left -= 1 } else { is = false } is }).collect()
}
struct Cost { sum: f32, cut: f32, noise: f32, keys: f32 }
/// Little is good: words that are gone weigh most, then what is still heard between them
fn cost(h: &Heard, w: &Way, open: &[bool], door: &[bool], down: f32) -> Cost {
    let (mut all, mut gone, mut left, mut n, mut keys) = (0.0f32, 0.0f32, 0.0f32, 0, vec![]);
    for i in 0..w.lv.len().min(h.word.len()) {
        let q = if !open[i] { -100.0 } else if door[i] { 0.0 } else { down };
        let k = h.word[i];
        if k > 0.0 { all += k; if q < 0.0 { gone += k * (-q / 25.0).min(1.0) } }
        if h.still[i] { left += 10f32.powf((w.lv[i] + q - w.voice) / 10.0); n += 1 }
        if h.keys.contains(&i) { keys.push(w.lv[i] + q - w.voice) }
    }
    let loud = if h.shout.is_empty() { 0.0 } else { h.shout.iter().filter(|i| !open.get(**i).copied().unwrap_or(true) || !door.get(**i).copied().unwrap_or(true)).count() as f32 / h.shout.len() as f32 };
    let (cut, noise, keys) = (gone / all.max(1.0), pdb(left / n.max(1) as f32), if keys.len() > 50 { at(&keys, 0.97) } else { -100.0 });
    Cost { sum: cut * 100.0 + (noise + 60.0).max(0.0) * 0.12 + (keys + 45.0).max(0.0) * 0.10 + w.dull * 0.5 + loud * 40.0, cut, noise, keys }
}

const VADS: [f32; 8] = [0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.88, 0.94];
const HOLDS: [f32; 7] = [8.0, 14.0, 20.0, 28.0, 38.0, 50.0, 65.0];
const BACKS: [f32; 4] = [1.0, 2.0, 3.0, 5.0];
const LINES: [f32; 7] = [-90.0, -60.0, -56.0, -52.0, -48.0, -44.0, -40.0]; // the first: no gate
const DOWNS: [f32; 3] = [-14.0, -20.0, -26.0];

/// Where the tone lies and what bends it towards a clear voice
fn bend(t: &[f32; TONES], strong: f32) -> Vec<Band> {
    let b = [(Kind::Low, 170.0, 0.7, -6.0, 2.0), (Kind::Peak, 300.0, 1.0, -5.0, 3.0), (Kind::Peak, 600.0, 1.0, -5.0, 2.0), (Kind::Peak, 1500.0, 1.0, -4.0, 3.0), (Kind::Peak, 3300.0, 0.9, -5.0, 5.0), (Kind::High, 6500.0, 0.7, -5.0, 6.0)];
    let c = b.map(|(k, f, q, ..)| { let c = Biquad::new(&band(k, f, 4.0, q)); TONE.map(|t| c.at(t.0) / 4.0) });
    // least squares, small steps are cheaper than big ones
    let mut m = [[0.0f32; 7]; 6];
    for i in 0..6 { for j in 0..6 { m[i][j] = (0..TONES).map(|k| c[i][k] * c[j][k]).sum::<f32>() + if i == j { 0.6 } else { 0.0 } } m[i][6] = (0..TONES).map(|k| -t[k] * c[i][k]).sum() }
    for i in 0..6 { for j in 0..6 { if j != i { let q = m[j][i] / m[i][i]; let r = m[i]; for (a, b) in m[j].iter_mut().zip(r) { *a -= q * b } } } }
    (0..6).filter_map(|i| { let g = (m[i][6] / m[i][i] * strong).clamp(b[i].3, b[i].4); (g.abs() >= 0.7).then(|| band(b[i].0, b[i].1, (g * 2.0).round() / 2.0, b[i].2)) }).collect()
}

/// What cleans, from `from`; how it sounds and how loud it is stays as in `s`
pub fn cleaned(s: &Set, from: &Set) -> Set { Set { vad: from.vad, hold: from.hold, back: from.back, gate: from.gate, line: from.line, down: from.down, ..s.clone() } }
/// Finds the best filter for all these takes together. keep = only what eats words or lets noise through may change, your sound stays. The first is the newest; `now` is the filter you have; `noise` and `level`: can that be done on this PC
pub fn tune(takes: &[Take], now: Option<&Set>, keep: bool, (noise, level_): (bool, bool), step: &(dyn Fn(f32) + Sync), stop: &(dyn Fn() -> bool + Sync)) -> Result<Tuned, &'static str> {
    let keep = keep && now.is_some();
    let mut all = vec![];
    for t in takes { match study(t) { Ok(s) => all.push(s), Err(e) if all.is_empty() => return Err(e), _ => {} } }
    step(0.1);
    let l = all[0].0.clone();
    // the cut lies below your own voice, not at the same place for everybody
    let low = all.iter().map(|a| a.0.low).fold(400.0, f32::min);
    let cut = ((low * if l.hum.is_some() || l.noise > l.voice - 25.0 { 0.85 } else { 0.72 }) / 5.0).round() * 5.0;
    let base = Set { pre: 0.0, cut: cut.clamp(65.0, 125.0), clean: noise, vad: 0.6, hold: 30.0, back: 2.0, gate: false, line: -50.0, down: -20.0, eq: vec![], even: level_, over: -20.0, ratio: 2.0, up: 6.0, limit: level_, loud: true, soft: 0.0, ess: now.map_or(0.0, |n| n.ess), att: now.map_or(MORE.1, |n| n.att), rel: now.map_or(MORE.2, |n| n.rel) };
    let voice = mean_db(all.iter().map(|a| a.0.voice));
    let mut pres: Vec<f32> = [-33.0, -30.0, -27.0, -24.0, -21.0].iter().map(|g: &f32| (g - voice).clamp(-9.0, 26.0).round()).collect();
    pres.dedup();
    if let Some(n) = now { pres.push(n.pre) }
    let mut sets: Vec<Set> = pres.iter().enumerate().map(|(i, p)| Set { pre: *p, ..match now { Some(n) if i + 1 == pres.len() => Set { cut: n.cut, clean: n.clean && noise, ..base.clone() }, _ => base.clone() } }).collect();
    if let Some(n) = now.filter(|_| keep) { sets = vec![n.clone()] }
    let done = std::sync::atomic::AtomicUsize::new(0);
    let (next, all_, sets_) = (std::sync::atomic::AtomicUsize::new(0), &all, &sets);
    // three at a time: quick, and the PC stays free for other things
    let mut ways: Vec<(usize, Vec<Way>, (f32, Set, usize), Option<f32>)> = std::thread::scope(|sc| {
        let w: Vec<_> = (0..3).map(|_| sc.spawn(|| { let mut o = vec![]; loop {
            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(s) = sets_.get(i) else { return o };
            let w: Vec<Way> = all_.iter().map(|a| way(&a.1, s)).collect();
            let (mut best, mut n): ((f32, Set), usize) = ((f32::MAX, s.clone()), 0);
            let doors: Vec<Vec<Vec<bool>>> = LINES.iter().map(|l| w.iter().map(|w| doors(&w.top, *l)).collect()).collect();
            let total = |s: &Set, d: &[Vec<bool>]| { let c = all_.iter().zip(&w).zip(d).enumerate().map(|(k, ((a, w), d))| cost(&a.1, w, &open(&w.c.vad, s.vad, s.hold as usize, s.back as usize), d, s.down).sum * if k == 0 { 1.5 } else { 1.0 }).sum::<f32>() / (all_.len() as f32 + 0.5);
                // what was not in this recording: softer words than these. So a little on the safe side
                c + (s.hold - 28.0).max(0.0) * 0.01 + (24.0 - s.hold).max(0.0) * 0.06 + (s.vad - 0.6).max(0.0) * 3.0 + (0.5 - s.vad).max(0.0) + (s.back - 2.0).abs() * 0.06 + (-17.0 - s.down).max(0.0) * if s.gate { 0.01 } else { 0.0 } + (s.pre + voice + 26.0).abs() * 0.04 };
            for v in VADS { if stop() { return o } for hold in HOLDS { for back in BACKS { for (li, line) in LINES.iter().enumerate() { for down in DOWNS {
                if li == 0 && down != DOWNS[0] || li > 0 && !level_ || !s.clean && (v != VADS[0] || hold != HOLDS[0] || back != BACKS[0]) { continue; }
                let s = Set { vad: v, hold, back, gate: li > 0, line: if li > 0 { *line } else { -50.0 }, down, ..s.clone() };
                let c = total(&s, &doors[li]);
                n += 1;
                if c < best.0 { best = (c, s) }
            } } } } }
            // what you have now, exactly as it is
            let old = now.filter(|_| i + 1 == sets_.len()).map(|s| { let d: Vec<_> = w.iter().map(|w| doors_or(w, s)).collect(); total(s, &d) });
            step(0.1 + 0.7 * (done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1) as f32 / sets_.len() as f32);
            o.push((i, w, (best.0, best.1, n), old));
        } })).collect();
        w.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    if stop() { return Err(""); } // nobody wants it any more
    ways.sort_by(|a, b| a.2 .0.total_cmp(&b.2 .0));
    let mut tried: usize = ways.iter().map(|w| w.2 .2).sum();
    let before = now.map(|s| check(&all[0].1, s));
    // a filter that is as good as the new one stays: no changing for the sake of it
    if let (Some(s), Some(b), Some(old)) = (now, &before, ways.iter().find_map(|w| w.3)) {
        if old < ways[0].2 .0 + 0.35 && (keep || b.shout < 3.0 && (-24.0..=-16.5).contains(&b.voice) && b.peak < -1.5) { step(1.0); return Ok(Tuned { set: s.clone(), found: findings(&l), look: l, after: b.clone(), before, tried }); }
    }
    let (w, mut s) = (&ways[0].1, ways[0].2 .1.clone());
    if let Some(n) = now.filter(|_| keep) {
        let mut s = cleaned(n, &s);
        let mut after = check(&all[0].1, &s);
        // only when something was really wrong, and never at the cost of words
        if let Some(b) = &before {
            let lost = |c: &Check| c.starts + c.ends + c.whole;
            let need = lost(b) > 0 || b.shout >= 3.0 || b.noise > -50.0 || b.keys > -40.0;
            if !need || lost(&after) > lost(b) || after.shout > b.shout + 1.0 { (s, after) = (n.clone(), b.clone()) }
        }
        step(1.0);
        return Ok(Tuned { set: s, found: findings(&l), look: l, before, after, tried });
    }
    // in a quiet room a little of the own sound stays under the words: that keeps its strength. What you chose yourself stays
    s.soft = match now { Some(n) => n.soft, None if l.keys.is_some_and(|k| k > -15.0) => 0.0, None => match l.voice - l.noise { d if d >= 40.0 => -20.0, d if d >= 32.0 => -26.0, _ => 0.0 } };
    // the tone, as it is after the noise remover: what that one took from the highs comes back
    let heard: Vec<[f32; TONES]> = all.iter().zip(w).map(|(a, w)| {
        let o = open(&w.c.vad, s.vad, s.hold as usize, 0);
        off(&tones(&spectrum(&w.c.x, (0..w.lv.len()).filter(|i| a.1.word[*i] > 0.3 && o[*i]))))
    }).collect();
    let t: [f32; TONES] = std::array::from_fn(|i| heard.iter().map(|h| h[i]).sum::<f32>() / heard.len() as f32);
    s.eq = bend(&t, 0.6);
    // evenness and loudness: on the sound itself
    let flat = Set { even: false, limit: false, up: 0.0, ..s.clone() };
    let y: Vec<Vec<f32>> = w.iter().map(|w| rest(&flat, &w.c)).collect();
    let level = |y: &[Vec<f32>]| { let v: Vec<f32> = all.iter().zip(y).flat_map(|(a, y)| steps(y).into_iter().zip(a.1.word.clone()).filter(|(l, w)| *w > 0.5 && *l > -70.0).map(|(l, _)| l)).collect(); (mean_db(v.iter().copied()), at(&v, 0.9) - at(&v, 0.3)) };
    let v = level(&y).0;
    if !level_ { // nothing holds a shout back: only as loud as the loudest moment allows
        let top = db(y.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs())));
        s.up = (((-20.0 - v).min(-3.0 - top)) * 2.0).round() / 2.0;
    }
    let mut best = (f32::MAX, s.clone());
    if level_ { for over in [-2.0, 0.0, 2.0, 4.0, 7.0] { for ratio in [1.6, 2.0, 2.5, 3.0, 4.0] {
        let z: Vec<Vec<f32>> = y.iter().map(|y| { let mut z = y.clone(); leveler(&mut z, (v - over).clamp(-50.0, -6.0), ratio); z }).collect();
        let (l, wide) = level(&z);
        let up = ((-20.0 - l) * 2.0).round() / 2.0;
        let peak = db(z.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()))) + up;
        // pressed flat is as bad as uneven; what the last one has to hold back should be little
        let c = (wide - 7.0).abs() * 0.5 + (peak + 1.0).max(0.0) * 0.5 + (v - l - 5.0).max(0.0) * 0.6 + (ratio - 2.0).abs() * 0.3;
        tried += 1;
        if c < best.0 { best = (c, Set { over: (v - over).clamp(-50.0, -6.0).round(), ratio, up: up.clamp(-6.0, 20.0), ..s.clone() }) }
    } } }
    s = best.1;
    step(0.95);
    let after = check(&all[0].1, &s);
    step(1.0);
    let mut found = findings(&l);
    if l.shout.is_some_and(|c| c <= 0.05) && after.shout < 3.0 { found.push(Found { good: true, what: "YOUR SHOUT STAYS WHOLE".into(), more: "Nothing of it is taken for noise".into() }) }
    Ok(Tuned { set: s, found, look: l, before, after, tried })
}
fn doors_or(w: &Way, s: &Set) -> Vec<bool> { if s.gate { doors(&w.top, s.line) } else { vec![true; w.top.len()] } }

/// This filter over this take, exactly: which words lost something, what is still heard
fn check(h: &Heard, s: &Set) -> Check {
    let w = way(h, s);
    let (o, d) = (if s.clean { open(&w.c.vad, s.vad, s.hold as usize, s.back as usize) } else { vec![true; w.lv.len()] }, doors_or(&w, s));
    let c = cost(h, &w, &o, &d, if s.gate { s.down } else { 0.0 });
    let mut r = Check { cut: c.cut * 100.0, noise: c.noise, keys: c.keys, ..Check::default() };
    let gone = |i: usize| h.word[i] > 0.15 && (!o[i] || !d[i] || h.lv[i] + s.pre - w.lv[i] > 18.0);
    for t in stretches(&h.word) {
        r.words += 1;
        let bad = t.clone().filter(|i| gone(*i)).count();
        if bad * 2 > t.len() { r.whole += 1; continue; }
        let third = (t.len() / 3).max(3);
        if (t.start..t.start + third).filter(|i| gone(*i)).count() >= 3 { r.starts += 1 }
        if (t.end - third..t.end).filter(|i| gone(*i)).count() >= 4 { r.ends += 1 }
    }
    r.shout = if h.shout.is_empty() { 0.0 } else { h.shout.iter().filter(|i| w.lv.get(**i).is_some_and(|l| !o[**i] || !d[**i] || h.lv[**i] + s.pre - l > 12.0)).count() as f32 * 100.0 / h.shout.len() as f32 };
    let y = if s.clean { rest(s, &w.c) } else { run(s, &h.x) };
    let l = steps(&y);
    r.voice = mean_db((0..l.len()).filter(|i| h.word[*i] > 0.5).map(|i| l[i]));
    r.peak = db(y.iter().fold(0.0f32, |m, x| m.max(x.abs())));
    r
}
/// Is that what comes out of the microphone really what this filter should make of it? How alike (1 = the same) and how much louder
pub fn same(plan: &[f32], real: &[f32]) -> Option<(f32, f32)> {
    let (a, b) = (steps(plan), steps(real));
    let f = |x: f32| x.max(-60.0);
    (-30i32..=60).filter_map(|lag| {
        let p: Vec<(f32, f32)> = (0..a.len()).filter_map(|i| Some((f(a[i]), f(*b.get(usize::try_from(i as i32 + lag).ok()?)?)))).collect();
        if p.len() < 300 { return None; }
        let n = p.len() as f32;
        let (x, y) = (p.iter().map(|p| p.0).sum::<f32>() / n, p.iter().map(|p| p.1).sum::<f32>() / n);
        let (c, s, t) = p.iter().fold((0.0, 0.01, 0.01), |(c, s, t), p| (c + (p.0 - x) * (p.1 - y), s + (p.0 - x).powi(2), t + (p.1 - y).powi(2)));
        let loud = |g: &dyn Fn(&(f32, f32)) -> f32| mean_db(p.iter().filter(|p| p.0 > -40.0).map(g));
        Some((c / (s * t).sqrt(), loud(&|p| p.1) - loud(&|p| p.0)))
    }).max_by(|a, b| a.0.total_cmp(&b.0))
}
/// In words what the last round changed and why
pub fn story(t: &Tuned, old: &Set) -> Vec<Found> {
    let (Some(b), a, n) = (&t.before, &t.after, &t.set) else { return vec![] };
    let mut o = vec![];
    let mut say = |good: bool, what: String, more: String| o.push(Found { good, what, more });
    let many = |n: u32, a: &str| if n == 1 { format!("1 {a}") } else { format!("{n} {a}S") };
    if n == old {
        say(true, "IT FITS".into(), if b.starts + b.ends + b.whole == 0 { "No word was eaten. Nothing to change".into() } else { format!("Only {} soft sounds were lost. A softer filter would let noise in", b.starts + b.ends + b.whole) });
        return o;
    }
    let how = |good: String, was: u32, is: u32| if is < was { format!("{good}. Now {is}") } else { "There is no better way without noise coming back".to_string() };
    if b.ends > 0 { say(false, format!("I ATE {}", many(b.ends, "WORD ENDING")), how(if n.hold > old.hold { format!("It now stays open {:.0} ms longer", (n.hold - old.hold) * 10.0) } else { "The filter is softer now".into() }, b.ends, a.ends)) }
    if b.starts > 0 { say(false, format!("I ATE {}", many(b.starts, "WORD BEGINNING")), how(if n.back > old.back { "It opens earlier now".into() } else { "It notices your voice sooner now".into() }, b.starts, a.starts)) }
    if b.whole > 0 { say(false, format!("{} WAS TOO SOFT FOR ME", many(b.whole, "WORD")), how("The filter listens for soft words now".into(), b.whole, a.whole)) }
    if b.shout >= 3.0 { say(false, "YOUR SHOUT WAS EATEN".into(), if a.shout < b.shout { format!("{:.0} % of it. Now {:.0} %", b.shout, a.shout) } else { "There is no better way without noise coming back".into() }) }
    if b.noise > a.noise + 3.0 && b.noise > -60.0 { say(false, "NOISE CAME THROUGH".into(), format!("{:.0} dB less now", b.noise - a.noise)) }
    if b.keys > a.keys + 3.0 && b.keys > -45.0 { say(false, "THE KEYBOARD CAME THROUGH".into(), format!("{:.0} dB less now", (b.keys - a.keys).min(60.0))) }
    if (b.voice - a.voice).abs() > 1.5 { say(false, if b.voice < a.voice { "YOU WERE TOO QUIET" } else { "YOU WERE TOO LOUD" }.into(), format!("Changed by {:.0} dB", (a.voice - b.voice).abs())) }
    if o.is_empty() { o.push(Found { good: true, what: "SMALL STEPS".into(), more: if cleaned(old, n) == *n { "It lets your voice through a little better. Your sound is the same" } else { "Tone and evenness fit this recording better now" }.into() }) }
    o
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// A take from a file of the test: raw f32 at 48000, quiet 3 s, talk until 4 s before the end, then keys
    fn read(f: &std::path::Path) -> Take {
        let x: Vec<f32> = std::fs::read(f).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let n = x.len();
        let shout = std::fs::read(f.with_extension("shout")).map_or(0, |b| String::from_utf8_lossy(&b).trim().parse().unwrap()); // so many samples of shout before the keys
        Take { quiet: 0..144_000, talk: 144_000..n - 192_000 - shout, shout: n - 192_000 - shout..n - 192_000, keys: n - 192_000..n, x }
    }
    /// TAKES = folder with *.take, and name~2.take for a second round
    #[test]
    #[ignore]
    fn on_takes() {
        let mut l: Vec<_> = std::fs::read_dir(std::env::var("TAKES").unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "take") && !p.to_string_lossy().contains('~')).collect();
        l.sort();
        let bits: Vec<_> = l.chunks(l.len().div_ceil(4)).map(|c| c.to_vec()).collect();
        for t in bits.into_iter().map(|c| std::thread::spawn(move || c.iter().map(|f| one(f)).collect::<String>())).collect::<Vec<_>>() { println!("{}", t.join().unwrap()) }
    }
    fn one(f: &std::path::Path) -> String {
        use std::fmt::Write;
        let (t, at, mut o) = (read(f), std::time::Instant::now(), String::new());
        let name = f.file_stem().unwrap().to_string_lossy().into_owned();
        writeln!(o, "\n### {name}").unwrap();
        let told = |o: &mut String, l: &[Found]| for f in l { writeln!(o, "  {} {}: {}", if f.good { "+" } else { "-" }, f.what, f.more).unwrap() };
        let a = match tune(&[t.clone()], None, false, (true, true), &|_| {}, &|| false) { Ok(a) => a, Err(e) => { writeln!(o, "ERR {e}").unwrap(); return o; } };
        let k = &a.look;
        writeln!(o, "{:?} for {} settings: noise {:.0} voice {:.0} peak {:.0} clip {:.3} hum {:?} keys {:?} tail {:.0} low {:.0}\ntone {:?}", at.elapsed(), a.tried, k.noise, k.voice, k.peak, k.clip, k.hum, k.keys, k.tail, k.low, k.tone.map(|x| x.round())).unwrap();
        told(&mut o, &a.found);
        writeln!(o, "{:?}\n{:?}", a.set, a.after).unwrap();
        let kit = crate::mic::Kit { noise: Some(r"C:\Program Files\VSTPlugins\rnnoise_stereo.dll".into()), rea: Some(r"C:\Program Files\VSTPlugins\ReaPlugs".into()), ..Default::default() };
        std::fs::write(f.with_extension("eng.txt"), crate::mic::preset(&crate::mic::Want { kind: 0, far: 0, noise: 1, own: false, heard: None, fix: [0; 4], mine: Some(a.set.clone()), engine: false }, &kit)).unwrap();
        std::fs::write(f.with_extension("pcm"), t.x.iter().flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        std::fs::write(f.with_extension("eng"), run(&a.set, &t.x).iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
        let two = f.with_file_name(format!("{name}~2.take"));
        if two.exists() {
            for (what, old) in [("", a.set.clone()), (" after a filter that is far too strict", Set { vad: 0.94, hold: 2.0, back: 0.0, gate: true, line: -34.0, down: -26.0, ..a.set.clone() }), (" after one that lets all through", Set { clean: false, gate: false, ..a.set.clone() }), (" after one that eats shouts", Set { loud: false, ..a.set.clone() })] {
                match tune(&[read(&two), t.clone()], Some(&old), std::env::var("KEEP").is_ok(), (true, true), &|_| {}, &|| false) {
                    Ok(b) => { writeln!(o, " round 2{what}: {:?}\n  now {:?}\n  {:?}", b.before.as_ref().unwrap(), b.after, Set { eq: vec![], ..b.set.clone() }).unwrap(); told(&mut o, &story(&b, &old)) }
                    Err(e) => writeln!(o, " round 2 ERR {e}").unwrap(),
                }
            }
        }
        o
    }
    /// TAKES and EQ_FILES: each of these filters, mended on every take. The voice must stay as it was
    #[test]
    #[ignore]
    fn your_sound_stays() {
        let files: Vec<(String, Set)> = std::env::var("EQ_FILES").unwrap().split(';').map(|f| (f.rsplit('/').next().unwrap().into(), crate::micset::as_set(&std::fs::read_to_string(f).unwrap()).unwrap())).collect();
        let l: Vec<_> = std::fs::read_dir(std::env::var("TAKES").unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "take") && !p.to_string_lossy().contains('~')).collect();
        let mut bad = 0;
        std::thread::scope(|sc| {
            let jobs: Vec<_> = l.chunks(l.len().div_ceil(4)).map(|c| { let files = &files; sc.spawn(move || { let mut o = vec![]; for f in c { let t = read(f); for (n, s) in files {
                let Ok(r) = tune(&[t.clone()], Some(s), true, (true, true), &|_| {}, &|| false) else { continue };
                let h = study(&t).unwrap().1;
                let tone = |s: &Set| { let y = run(s, &t.x); off(&tones(&spectrum(&y, (0..h.word.len()).filter(|i| h.word[*i] > 0.6)))) };
                let far = tone(s).iter().zip(tone(&r.set)).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                let b = r.before.clone().unwrap();
                o.push((format!("{:14} {n:20} loud {:+.2} tone {far:.2} lost {}>{} noise {:.0}>{:.0} shout {:.0}>{:.0} vad {}>{} hold {}>{} gate {}{}>{}{}", f.file_stem().unwrap().to_string_lossy(), r.after.voice - b.voice, b.starts + b.ends + b.whole, r.after.starts + r.after.ends + r.after.whole, b.noise, r.after.noise, b.shout, r.after.shout, s.vad, r.set.vad, s.hold, r.set.hold, s.gate, s.line, r.set.gate, r.set.line), cleaned(s, &r.set) == r.set && (r.after.voice - b.voice).abs() < 1.5));
            } } o }) }).collect();
            for (s, ok) in jobs.into_iter().flat_map(|j| j.join().unwrap()) { println!("{} {s}", if ok { "ok " } else { bad += 1; "BAD" }) }
        });
        assert_eq!(bad, 0);
    }
    #[test]
    fn bends_the_right_way() {
        let mut t = [0.0; TONES];
        for t in &mut t[14..] { *t = -10.0 }
        let e = bend(&t, 0.6);
        assert!(e.iter().any(|e| e.kind == Kind::High && e.g > 2.0) && e.iter().all(|e| e.f > 1000.0 || e.g.abs() < 2.0), "{e:?}");
        assert!(bend(&[0.0; TONES], 0.6).is_empty());
    }
    #[test]
    fn silence_is_no_voice() { assert!(look(&Take { x: vec![0.0; 960_000], quiet: 0..144_000, talk: 144_000..768_000, shout: 0..0, keys: 768_000..960_000 }).is_err()) }
}
