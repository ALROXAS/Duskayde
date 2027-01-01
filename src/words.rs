//! What to do with the lines read from a game: put the lines of one sentence together, know who speaks, leave out menus and noise,
//! and follow every text from picture to picture so its translation neither flickers nor is asked for twice.
use crate::read::{light, white, Line, Shot};
use std::time::Instant;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// So long a text may be missed before it counts as gone (ms)
pub static HOLD: AtomicU32 = AtomicU32::new(800); // ms the Arabic stays after its text
pub static CALM: AtomicU32 = AtomicU32::new(250); // ms a finished sentence must stand still
pub static QUICK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // it looks more often: a shorter wait is enough
pub fn gone() -> u128 { HOLD.load(Relaxed) as u128 }
const VOWELS: &str = "aeiouyAEIOUY";
/// The words of a text: letters, and ' inside
pub fn words(s: &str) -> Vec<&str> {
    let ok = |c: char| c.is_ascii_alphabetic() || c == '\'' || c == '’';
    s.split(|c| !ok(c)).map(|w| w.trim_start_matches(['\'', '’'])).filter(|w| !w.is_empty()).collect()
}
fn capital(w: &str) -> bool { w.starts_with(|c: char| c.is_ascii_uppercase()) }
/// The text ends as a sentence does
pub fn ends(s: &str) -> bool { s.trim_end().ends_with(['.', '!', '?', '…', '"', '”', '\'']) }
/// "1." "2)" "-" before a choice; gives what comes after it
pub fn after_mark(s: &str) -> Option<&str> {
    let t = s.trim_start();
    let d = t.trim_start_matches(|c: char| c.is_ascii_digit());
    if d.len() < t.len() && t.len() - d.len() <= 2 { if let Some(r) = d.trim_start().strip_prefix(['.', ')', ']', ':']) { return Some(r.trim_start()); } }
    t.strip_prefix(['-', '•', '>', '▶', '►', '◆', '◇', '»', '*']).map(str::trim_start)
}
/// The same text however it was read: small letters, no signs
pub fn plain(s: &str) -> String {
    let t: String = s.to_lowercase().replace('’', "'").chars().map(|c| if c.is_ascii_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// 0 - 1: how much of two texts is the same, in the same order
pub fn alike(a: &str, b: &str) -> f32 {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let all = a.len() + b.len();
    if all == 0 { return 1.0; }
    if a == b { return 1.0; }
    fn same(a: &[u8], b: &[u8]) -> usize {
        if a.is_empty() || b.is_empty() { return 0; }
        let (mut best, mut row) = ((0, 0, 0), vec![0usize; b.len() + 1]);
        for i in 0..a.len() {
            let mut last = 0;
            for j in 0..b.len() {
                let n = if a[i] == b[j] { last + 1 } else { 0 };
                last = row[j + 1];
                row[j + 1] = n;
                if n > best.2 { best = (i + 1 - n, j + 1 - n, n) }
            }
        }
        let (i, j, n) = best;
        if n == 0 { 0 } else { n + same(&a[..i], &b[..j]) + same(&a[i + n..], &b[j + n..]) }
    }
    same(a, b) as f32 * 2.0 / all as f32
}
/// How clean it was read, 0 - 1: "plea e" has a broken word
pub fn neat(s: &str) -> f32 {
    let l: Vec<String> = s.split_whitespace().map(|t| t.chars().filter(char::is_ascii_alphabetic).collect::<String>()).filter(|t| !t.is_empty()).collect();
    if l.is_empty() { return 0.0; }
    let bad = l.iter().filter(|t| (t.len() == 1 && !matches!(t.as_str(), "a" | "A" | "i" | "I")) || (t.len() > 1 && !t.contains(|c| VOWELS.contains(c)) && !["mr", "ms", "mrs", "dr", "st", "hmm", "shh", "tv", "pm", "am"].contains(&t.to_lowercase().as_str()))).count();
    1.0 - bad as f32 / l.len() as f32
}
fn good(t: &str) -> bool {
    if matches!(t, "|" | "-" | "—" | "..." | "…") { return true; }
    let c = t.trim_start_matches(['"', '\'', '(', '[', '“', '‘']).trim_end_matches(['.', ',', '!', '?', '…', ':', ';', '"', '\'', ')', '\\', ']', '”', '’']);
    if c.is_empty() { return false; }
    if c.starts_with(|c: char| c.is_ascii_digit()) && c.chars().all(|c| c.is_ascii_digit() || "%.,/+:x".contains(c)) { return true; } // 20%, 1.5x
    if !c.starts_with(|c: char| c.is_ascii_alphabetic()) || !c.chars().all(|c| c.is_ascii_alphabetic() || "'’-".contains(c)) { return false; }
    c.contains(|c| VOWELS.contains(c)) || matches!(c, "Mr" | "Ms" | "Mrs" | "Dr" | "St")
}
/// Without what ornaments and icons were taken for; None = nothing but noise
pub fn tidy(l: &Line) -> Option<Line> {
    let t: Vec<&str> = l.text.split_whitespace().collect();
    let s = t.iter().position(|x| good(x))?;
    let e = t.iter().rposition(|x| good(x))? + 1;
    let k = &t[s..e];
    if (k.iter().filter(|x| good(x)).count() as f32) < 0.7 * k.len() as f32 { return None; }
    if k.len() >= 4 && k.iter().all(|x| x.chars().filter(char::is_ascii_alphabetic).count() < 4) && neat(&l.text) < 0.8 { return None; }
    let (mut o, cut) = (l.clone(), s as f32 / t.len() as f32);
    if s > 0 || e < t.len() { o.text = k.join(" "); o.x += l.w * cut; o.w *= 1.0 - cut }
    Some(o)
}
/// A short button or answer: Give Gift, Leave
pub fn short(s: &str) -> bool { let n = words(s).len(); n > 0 && n <= 4 && !s.trim_end().ends_with(['.', '!', '?', '…', ',', ';', ':']) }
/// Real writing, no numbers and no scribble
pub fn text_like(s: &str) -> bool {
    let b = after_mark(s).unwrap_or(s);
    let c: Vec<char> = b.chars().filter(|c| !c.is_whitespace()).collect();
    if c.is_empty() || (c.iter().filter(|c| c.is_alphabetic()).count() as f32) < 0.7 * c.len() as f32 { return false; }
    let w = words(b);
    let real = w.iter().filter(|w| (w.len() >= 3 || matches!(w.to_lowercase().as_str(), "no" | "ok" | "go" | "oh" | "ah" | "hi" | "me" | "we")) && w.contains(|c| VOWELS.contains(c))).count();
    real > 0 && real >= (w.len() / 2).max(1)
}
/// Without places of your own: only sentences, no names, numbers and headings
pub fn talk_like(s: &str) -> bool {
    let b = after_mark(s).unwrap_or(s);
    if !text_like(s) { return false; }
    let w = words(b);
    if ends(b) { return true; }
    if w.len() < 2 || (w.len() <= 4 && b.to_uppercase() == b) { return false; }
    let caps = w.iter().filter(|w| capital(w)).count();
    let small = w.iter().any(|x| ["a", "an", "the", "of", "to", "in", "on", "at", "for", "and", "or", "but", "is", "are", "was", "i", "you", "we", "he", "she", "it", "they", "me", "my", "your", "this", "that", "with", "not"].contains(x));
    !(w.len() <= 5 && caps + 1 >= w.len() && after_mark(s).is_none() && !small)
}

/// The colour of the writing: its brightest dots
pub fn colour(s: &Shot, l: &Line) -> Option<[i32; 3]> {
    let (x0, y0) = ((l.x as i32 - s.x).max(0), (l.y as i32 - s.y).max(0));
    let (x1, y1) = ((l.r() as i32 - s.x).min(s.w), (l.b() as i32 - s.y).min(s.h));
    if x1 - x0 < 4 || y1 - y0 < 3 { return None; }
    let step = ((x1 - x0) / 200).max(1) as usize;
    let mut p: Vec<[i32; 3]> = (y0..y1).step_by(step).flat_map(|y| (x0..x1).step_by(step).map(move |x| (x, y))).map(|(x, y)| s.dot(x, y)).collect();
    p.sort_by_key(|p| -light(*p));
    p.truncate((p.len() * 15 / 100).max(1));
    let n = p.len() as i32;
    Some([0, 1, 2].map(|i| p.iter().map(|p| p[i]).sum::<i32>() / n))
}
fn other_colour(a: Option<[i32; 3]>, b: Option<[i32; 3]>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let c = |p: [i32; 3]| p.iter().max().unwrap() - p.iter().min().unwrap();
    (c(a) - c(b)).abs() > 60 || (0..3).map(|i| ((a[i] - b[i]) as f32).powi(2)).sum::<f32>().sqrt() > 110.0
}

pub type Box4 = [f32; 4]; // left, top, right, bottom
fn wide(r: Box4) -> f32 { r[2] - r[0] }
fn over(a: Box4, b: Box4) -> f32 {
    let i = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    i / (wide(a) * (a[3] - a[1])).min(wide(b) * (b[3] - b[1])).max(1.0)
}
/// One text on the screen: its lines, and who says it
#[derive(Clone, Debug, Default)]
pub struct Block { pub lines: Vec<Line>, pub who: Option<Line>, pub choice: bool }
impl Block {
    pub fn text(&self) -> String { self.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ") }
    pub fn high(&self) -> f32 { let mut h: Vec<f32> = self.lines.iter().map(|l| l.h).collect(); h.sort_by(f32::total_cmp); h[h.len() / 2] }
    pub fn area(&self) -> Box4 { self.lines.iter().fold([9e9, 9e9, -9e9, -9e9], |r, l| [r[0].min(l.x), r[1].min(l.y), r[2].max(l.r()), r[3].max(l.b())]) }
}
/// "Moira" or "Moira | Royal Instructor": a line that only says who speaks
fn name_like(s: &str) -> bool {
    let t = s.trim().trim_end_matches(':');
    let w: Vec<&str> = t.split_whitespace().collect();
    let bar = w.iter().any(|x| matches!(*x, "|" | "I" | "l" | "¦"));
    !w.is_empty() && w.len() <= if bar { 8 } else { 3 } && !["leave", "back", "skip", "auto", "log", "menu", "next", "ok", "cancel", "confirm", "close", "yes", "no"].contains(&t.to_lowercase().as_str())
        && w.iter().all(|x| matches!(*x, "|" | "I" | "l" | "¦" | "of" | "the") || (capital(x) && x.chars().all(|c| c.is_ascii_alphabetic() || "'’.-".contains(c)))) && !ends(t)
}
/// Does line b go on under line a, in a text with a lot of air between its lines? Some(true) = surely: the sentence is not finished and goes on in small letters
fn goes_on(a: &Line, b: &Line) -> Option<bool> {
    let h = a.h.max(b.h);
    let step = (b.y + b.h / 2.0) - (a.y + a.h / 2.0);
    if !(1.2 * h..2.9 * h).contains(&step) || (a.h - b.h).abs() > 0.3 * h || other_colour(a.col, b.col) { return None; }
    let mid = ((a.x + a.r()) / 2.0 - (b.x + b.r()) / 2.0).abs() < 0.7 * h;
    if !mid && (a.x - b.x).abs() > 0.5 * h { return None; }
    // a line goes on below because it is full: it is no short one over a long one
    if a.w < 0.6 * b.w || words(&a.text).len() < 4 || !text_like(&a.text) || !text_like(&b.text) || after_mark(&a.text).is_some() || after_mark(&b.text).is_some() || name_like(&a.text) { return None; }
    let small = b.text.trim_start_matches(['"', '\'', '“', '‘']).starts_with(|c: char| c.is_ascii_lowercase());
    if small && !ends(&a.text) { return Some(true); }
    (mid && words(&b.text).len() >= 4).then_some(false)
}
/// Texts with a lot of air between the lines, as in the messages of Elden Ring. Only where one line surely goes on in the next;
/// the other lines of it only at the very same distance. Everything else stays as it was.
fn paragraphs(out: &mut Vec<Block>) {
    #[cfg(test)] if AS_BEFORE.with(|x| x.get()) { return; }
    let place = |l: &Line| l.y + l.h / 2.0;
    // what stands right under a text: the nearest one that shares its width
    let under = |out: &[Block], i: usize| {
        let a = out[i].lines.last().unwrap();
        (0..out.len()).filter(|j| *j != i).filter(|j| { let b = &out[*j].lines[0]; place(b) > place(a) + 0.5 * a.h && b.x < a.r() && b.r() > a.x }).min_by(|x, y| out[*x].lines[0].y.total_cmp(&out[*y].lines[0].y))
    };
    let link = |out: &[Block], i: usize| under(out, i).and_then(|j| { let (a, b) = (out[i].lines.last().unwrap(), &out[j].lines[0]); goes_on(a, b).map(|s| (j, s, place(b) - place(a))) });
    while let Some((i, (j, _, step))) = (0..out.len()).find_map(|i| link(out, i).filter(|l| l.1).map(|l| (i, l))) {
        let more = std::mem::take(&mut out[j].lines);
        let first = out[i].lines[0].clone();
        out[i].lines.extend(more);
        out.remove(j);
        let mut me = out.iter().position(|b| b.lines[0] == first).unwrap();
        let same = |s: f32, h: f32| (s - step).abs() < 0.25 * h;
        while let Some((k, ..)) = link(out, me).filter(|l| same(l.2, first.h)) { // down
            let more = std::mem::take(&mut out[k].lines);
            out[me].lines.extend(more);
            out.remove(k);
            if k < me { me -= 1 }
        }
        while let Some(k) = (0..out.len()).find(|k| *k != me && link(out, *k).is_some_and(|l| l.0 == me && same(l.2, first.h))) { // up
            let more = std::mem::take(&mut out[me].lines);
            out[k].lines.extend(more);
            out.remove(me);
            me = if me < k { k - 1 } else { k };
        }
    }
}
#[cfg(test)] thread_local! { pub static AS_BEFORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) } }
/// Lines that belong together become one text. `each`: every line for itself (the place of the choices).
pub fn group(l: &[Line], each: bool) -> Vec<Block> {
    let mut l: Vec<Line> = l.to_vec();
    l.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    let mut out: Vec<Block> = vec![];
    for x in l {
        let to = if each { None } else {
            out.iter().rposition(|b| {
                let (last, bh) = (b.lines.last().unwrap(), b.high());
                let h = x.h.max(bh);
                let (gap, step) = (x.y - last.b(), (x.y + x.h / 2.0) - (last.y + last.h / 2.0));
                if (x.h - bh).abs() > 0.45 * h || gap < -0.3 * h || step > 2.0 * h || gap > 1.1 * h { return false; }
                let shared = x.r().min(last.r()) - x.x.max(last.x);
                let mid = ((x.x + x.r()) / 2.0 - (last.x + last.r()) / 2.0).abs() < 0.12 * x.w.max(last.w);
                if (shared <= 0.5 * x.w.min(last.w) && !mid) || !(mid || (x.x - last.x).abs() < x.h || (shared >= 0.6 * x.w.min(last.w) && gap <= 0.8 * h)) { return false; }
                if after_mark(&x.text).is_some() || after_mark(&b.lines[0].text).is_some() || (short(&last.text) && short(&x.text)) { return false; }
                if b.lines.len() == 1 && name_like(&last.text) && (other_colour(last.col, x.col) || gap >= x.h || last.text.contains('|') || last.text.ends_with(':')) { return false; }
                !(ends(&last.text) && capital(&x.text) && (short(&last.text) || short(&x.text)))
            })
        };
        match to { Some(i) => out[i].lines.push(x), None => out.push(Block { lines: vec![x], who: None, choice: each }) }
    }
    if each { return out; }
    paragraphs(&mut out);
    // who speaks: a name right over what is said, or before it on the same line
    let mut i = 0;
    while i < out.len() {
        let n = out[i].lines[0].clone();
        let to = if out[i].lines.len() > 1 || !name_like(&n.text) { None } else {
            (0..out.len()).filter(|j| *j != i && out[*j].who.is_none()).find(|j| {
                let (b, f) = (out[*j].area(), &out[*j].lines[0]);
                if words(&out[*j].text()).len() < 2 { return false; }
                let clear = other_colour(n.col, f.col) || n.text.contains('|') || n.text.ends_with(':');
                let over = b[1] - n.b() >= -0.3 * n.h && b[1] - n.b() <= 1.6 * n.h.max(f.h) && n.x < b[2] && n.r() > b[0] - 3.0 * n.h;
                let beside = ((f.y + f.h / 2.0) - (n.y + n.h / 2.0)).abs() < 0.5 * n.h.max(f.h) && f.x >= n.r() - 0.5 * n.h && f.x - n.r() <= 6.0 * n.h;
                (over && (clear || !short(&out[*j].text()))) || (beside && clear)
            })
        };
        if let Some(j) = to { out[j].who = Some(n); out.remove(i); } else { i += 1 }
    }
    out
}

// ---------------------------------------------------------------- from picture to picture
const SW: usize = 64;
const SH: usize = 12;
/// A tiny black and white picture of the place: is the same text still there?
fn sign(s: &Shot, r: Box4) -> Option<Vec<bool>> {
    let (x0, y0) = ((r[0] as i32 - s.x).max(0), (r[1] as i32 - s.y).max(0));
    let (x1, y1) = ((r[2] as i32 - s.x).min(s.w), (r[3] as i32 - s.y).min(s.h));
    if x1 - x0 < 8 || y1 - y0 < 4 { return None; }
    Some((0..SH * SW).map(|i| white(s.dot(x0 + (x1 - 1 - x0) * (i % SW) as i32 / (SW as i32 - 1), y0 + (y1 - 1 - y0) * (i / SW) as i32 / (SH as i32 - 1)))).collect())
}
fn still_there(a: &Option<Vec<bool>>, b: &Option<Vec<bool>>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let n = |l: &[bool]| l.iter().filter(|x| **x).count() as f32;
    let (x, y) = (n(a), n(b));
    x >= a.len() as f32 * 0.03 && a.iter().zip(b).filter(|(a, b)| **a && **b).count() as f32 / x >= 0.75 && y <= x * 2.2
}
/// The whole place at once: nothing changed = nothing to read
pub fn print(s: &Shot) -> Vec<bool> {
    let k = (s.w / 320).max(1) as usize;
    (0..s.h).step_by(k).flat_map(|y| (0..s.w).step_by(k).map(move |x| (x, y))).map(|(x, y)| white(s.dot(x, y))).collect()
}
pub fn same_print(a: &[bool], b: &[bool]) -> bool {
    let ink = a.iter().chain(b).filter(|x| **x).count() as f32;
    // nothing white at all: coloured writing would go unseen, so it is read
    a.len() == b.len() && ink > 0.0 && a.iter().zip(b).filter(|(a, b)| a != b).count() as f32 <= (ink * 0.03).max(8.0)
}

/// One place with text; its translation stays until a new one is there
pub struct Track { pub key: String, pub text: String, pub area: Box4, pub high: f32, pub mid: bool, pub choice: bool, pub who: Option<Line>, pub shown: Option<String>, pub of: String, // of: the text it was made from
    sig: Option<Vec<bool>>, pub times: u32, pub seen: Instant, pub changed: Instant, pub born: Instant, pub grew: bool, pub stale: Option<Stale>, pub lost: bool }
/// What stood here before, until the new one is translated: no blinking between two sentences
pub struct Stale { pub shown: String, pub en: String, pub area: Box4, pub high: f32, pub mid: bool, pub choice: bool, pub at: Instant }
impl Track {
    /// Has it been finished? Games type their sentences letter by letter.
    pub fn ready(&self, now: Instant) -> bool {
        let calm = now.duration_since(self.changed).as_millis();
        let old = now.duration_since(self.born).as_millis();
        let (all, quick) = (CALM.load(Relaxed) as u128, QUICK.load(Relaxed));
        let c = if quick && neat(&self.text) == 1.0 { all * 2 / 5 } else { all }; // seen twice, whole and clean: that is enough
        now == self.seen && self.times >= 2 && calm >= if neat(&self.text) < 0.85 && old < 1500 { 10_000 } else if ends(&self.text) || (self.choice && !self.grew) { c } else if quick { c.max(all / 2) * 12 / 5 } else { c * 18 / 5 }
    }
}
/// The sentences of a text that are finished while the next one is still being typed ("Ms." ends none)
pub fn first_part(t: &str) -> Option<&str> {
    let c: Vec<(usize, char)> = t.char_indices().collect();
    let i = (1..c.len().saturating_sub(2)).rev().find(|i| {
        let word = c[..*i].iter().rev().take_while(|x| x.1.is_alphabetic()).count();
        matches!(c[*i].1, '.' | '!' | '?') && c[i + 1].1 == ' ' && c[i + 2].1.is_uppercase() && (c[*i].1 != '.' || word >= 4)
    })?;
    let p = &t[..c[i + 1].0];
    (words(p).len() >= 3).then_some(p)
}
fn part_of(piece: &str, all: &str) -> bool {
    if piece.is_empty() || all.contains(piece) { return true; }
    let n = piece.len();
    if n < 6 || n > all.len() || !all.is_ascii() { return false; }
    (0..=all.len() - n).step_by((n / 4).max(1)).any(|i| alike(piece, &all[i..i + n]) >= 0.85)
}
/// What the texts of this picture are to those we know
pub fn follow(l: &mut Vec<Track>, blocks: Vec<Block>, shot: &Shot, now: Instant, screen_w: f32) {
    let mut taken = vec![false; l.len()];
    for b in blocks {
        let (text, area, high) = (b.text(), b.area(), b.high());
        let key = plain(&text);
        if key.len() < 2 { continue; }
        let new = key.replace(' ', "");
        let best = (0..taken.len()).filter(|i| !taken[*i]).map(|i| {
            let t = &l[i];
            let (o, s) = (over(t.area, area), alike(&t.key, &key));
            let near = t.area[2].min(area[2]) > t.area[0].max(area[0]) && ((t.area[1] + t.area[3]) / 2.0 - (area[1] + area[3]) / 2.0).abs() < t.high.max(high) * 1.2;
            (i, if o > 0.25 { 0.6 * o + 0.4 * s } else if near && s >= 0.6 { 0.5 + 0.5 * s } else if s >= 0.85 { s } else { 0.0 })
        }).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|x| x.1 >= 0.45);
        let sig = sign(shot, area);
        let mid = ((area[0] + area[2]) / 2.0 - screen_w / 2.0).abs() < screen_w * 0.06;
        let Some((i, _)) = best else {
            l.push(Track { key, text, area, high, mid, choice: b.choice, who: b.who, shown: None, of: String::new(), sig, times: 1, seen: now, changed: now, born: now, grew: false, stale: None, lost: false });
            taken.push(true);
            continue;
        };
        taken[i] = true;
        let t = &mut l[i];
        let old = t.key.replace(' ', "");
        let head = |a: &str, b: &str| { let n = a.len().min(b.len()); alike(&a[..n], &b[..n]) >= 0.85 };
        if alike(&old, &new) >= 0.9 && new.len() <= old.len() + 3 && !(new.len() > old.len() + 1 && new.starts_with(&old)) {
            t.times += 1; // the same, perhaps a letter was read differently: the cleaner one stays
            if (t.shown.is_none() || t.of != t.text) && new.len() >= old.len() && (neat(&text) > neat(&t.text) || (new.len() > old.len() || ends(&text) && !ends(&t.text)) && neat(&text) >= neat(&t.text) - 0.05) { (t.key, t.text) = (key, text) }
            let far = (0..2).any(|k| { let (d0, d1) = (area[k] - t.area[k], area[k + 2] - t.area[k + 2]); d0 * d1 > 0.0 && d0.abs().min(d1.abs()) > high * 0.6 });
            if far { t.area = area } else { let m = t.high * 0.4; for k in 0..2 { if area[k] < t.area[k] - m { t.area[k] = area[k] } if area[k + 2] > t.area[k + 2] + m { t.area[k + 2] = area[k + 2] } } }
        } else if t.shown.is_some() && new.len() <= old.len() + 1 && new.len() * 4 > old.len() * 3 && alike(&old, &new) >= 0.8 {
            t.times += 1; // some letters lost over a lively picture
        } else if new.len() < old.len() && (part_of(&new, &old) || b.lines.iter().all(|x| part_of(&plain(&x.text).replace(' ', ""), &old))) {
            t.times += 1; // a line of it was missed this time: the whole one stays
        } else {
            let grew = new.len() > old.len() && (new.contains(&old) || head(&old, &new));
            if !grew {
                if let Some(x) = t.shown.take().filter(|x| !x.is_empty()) { t.stale = Some(Stale { shown: x, en: std::mem::take(&mut t.of), area: t.area, high: t.high, mid: t.mid, choice: t.choice, at: now }) }
                (t.who, t.born) = (None, now)
            }
            (t.grew, t.times, t.changed, t.key, t.text, t.area, t.high, t.mid) = (grew, 1, now, key, text, area, high, mid);
        }
        if b.who.is_some() { t.who = b.who }
        (t.choice, t.seen, t.sig) = (b.choice, now, sig);
    }
    // not read this time: do its dots still stand there?
    for (t, k) in l.iter_mut().zip(&taken) { if !k && still_there(&t.sig, &sign(shot, t.area)) { t.seen = now } }
    l.retain(|t| now.duration_since(t.seen).as_millis() <= gone());
    l.sort_by(|a, b| (b.seen, b.key.len()).cmp(&(a.seen, a.key.len())));
    let mut i = 0;
    while i < l.len() { if (0..i).any(|j| over(l[j].area, l[i].area) >= 0.35) { l.remove(i); } else { i += 1 } } // never one over the other
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn ln(t: &str, x: f32, y: f32, w: f32, col: [i32; 3]) -> Line { Line { text: t.into(), x, y, w, h: 28.0, col: Some(col) } }
    const W: [i32; 3] = [250, 250, 250];
    const G: [i32; 3] = [90, 210, 255];
    #[test]
    fn sentences_together() {
        let l = [ln("Moira", 1236.0, 1142.0, 88.0, G), ln("We need to leave the city before sunrise. The guards already", 779.0, 1197.0, 1004.0, W), ln("know your face, and they will not ask any questions.", 852.0, 1247.0, 857.0, W),
            ln("Who told them about me?", 1901.0, 841.0, 392.0, W), ln("Leave", 1901.0, 911.0, 80.0, W)];
        let b = group(&l, false);
        assert_eq!(b.len(), 3, "{b:?}");
        let s = b.iter().find(|b| b.lines.len() == 2).unwrap();
        assert_eq!(s.who.as_ref().unwrap().text, "Moira");
        assert!(s.text().ends_with("any questions."));
        assert_eq!(group(&l[3..], true).len(), 2);
    }
    #[test]
    fn noise_and_menus() {
        for s in ["HP 1250 / 1500", "9", "—u", "ii"] { assert!(!text_like(s), "{s}") }
        for s in ["Iron Sword", "QUEST COMPLETE", "Flame Burst"] { assert!(text_like(s) && !talk_like(s), "{s}") }
        for s in ["Then let us go right now.", "1. Tell me more", "Give it to the old man"] { assert!(talk_like(s), "{s}") }
        assert!(neat("plea e help") < 0.85 && neat("I am a hunter") == 1.0);
        assert_eq!(tidy(&ln("©x Hello there %%", 0.0, 0.0, 100.0, W)).unwrap().text, "Hello there");
        assert_eq!(tidy(&ln("Rate is increased by 20%.", 0.0, 0.0, 100.0, W)).unwrap().text, "Rate is increased by 20%.");
        assert!(tidy(&ln("ula jl ul a jl", 0.0, 0.0, 100.0, W)).is_none());
        assert!(alike("we need to leave", "we need to leve") > 0.9 && alike("yes of course", "the old tower") < 0.5);
    }
    #[test]
    fn follows_text() {
        let shot = Shot { x: 0, y: 0, w: 1000, h: 400, d: vec![0; 1000 * 400 * 4] };
        let (mut l, t0) = (vec![], Instant::now());
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut see = |s: &str, ms: u64| { let b = if s.is_empty() { vec![] } else { group(&[ln(s, 300.0, 300.0, s.len() as f32 * 14.0, W)], false) }; follow(&mut l, b, &shot, at(ms), 1000.0); (l.len(), l.first().is_some_and(|t| t.ready(at(ms))), l.first().map(|t| t.text.clone()).unwrap_or_default()) };
        // typed letter by letter: nothing is ready until it is finished
        for (i, s) in ["We need", "We need to leave", "We need to leave the city"].iter().enumerate() { let r = see(s, i as u64 * 200); assert!(r.0 == 1 && !r.1, "{r:?}") }
        see("We need to leave the city now.", 600);
        assert!(see("We need to leave the city now.", 900).1);
        assert_eq!(see("We need to leve the city now.", 1100).2, "We need to leave the city now."); // a letter was read wrong
        assert_eq!(see("leave the city now.", 1300), (1, true, "We need to leave the city now.".into())); // only a part
        assert_eq!(see("Who told you that?", 1500).2, "Who told you that?");
        assert_eq!(see("", 2600).0, 0);
    }
    #[test]
    fn a_first_sentence() {
        assert_eq!(first_part("You came back. I was so wor"), Some("You came back."));
        assert_eq!(first_part("Where have you been? We nee"), Some("Where have you been?"));
        assert!(first_part("I listened to Ms. Moira and").is_none() && first_part("Well... I do not").is_none() && first_part("You came back.").is_none() && first_part("").is_none());
    }
}
