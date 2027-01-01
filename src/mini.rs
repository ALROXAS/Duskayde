//! The thin strip: readings and downloads in the free place of the taskbar, a box like the others.
use crate::{gfx::*, loads::{self, Load}, media::Song, readings::Now, store::{hex, Store}, widget::{bytes, glyph}};
use std::{path::PathBuf, sync::{atomic::{AtomicU32, Ordering::Relaxed}, Mutex}};

pub const TOP: f32 = 4.0;
pub const HIGH: f32 = 41.0; // as the boxes of the icons: 4 to 45 of 48
const EDGE: f32 = 5.0; // to the side of the screen
const AIR: f32 = 10.0; // to the next box
const PAD: f32 = 14.0;

/// In the letters of the pixel look
pub static PIXEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn pixel() -> bool { PIXEL.load(std::sync::atomic::Ordering::Relaxed) }
/// The look of each piece, as picked: its place in the lists below
static LOOKS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
/// The pieces: name in the settings of their order, switch, what the menu calls it, the choice of its look
pub const PIECES: [(&str, &str, &str, &str); 6] = [("use", "bar_mini_use", "Readings", "bar_gauge"), ("net", "bar_mini_net", "Internet", ""), ("down", "bar_mini_down", "Downloads", ""), ("song", "bar_song", "Audio", "bar_songl"), ("clock", "bar_clock", "Clock", "bar_clockl"), ("mic", "bar_mic", "Microphone", "bar_micl")];
pub const GAUGES: [(&str, &str); 4] = [("", "BARS"), ("rings", "RINGS"), ("plain", "NUMBERS"), ("graph", "GRAPHS")];
pub const SONGS: [(&str, &str); 3] = [("", "COVER"), ("disc", "RECORD"), ("plain", "WORDS")];
pub const CLOCKS: [(&str, &str); 3] = [("", "NUMBERS"), ("hands", "HANDS"), ("words", "WORDS")];
pub const MICS: [(&str, &str); 2] = [("", "PICTURE"), ("word", "WITH A WORD")];
/// What can be picked for this piece
pub fn looks(piece: &str) -> &'static [(&'static str, &'static str)] { match piece { "use" => &GAUGES, "song" => &SONGS, "clock" => &CLOCKS, "mic" => &MICS, _ => &[] } }
fn look(i: usize) -> u32 { LOOKS[i].load(Relaxed) }
const RINGS: u32 = 1;
const PLAIN: u32 = 2;
const GRAPH: u32 = 3;
/// The pieces in your order
pub fn order(s: &Store) -> Vec<&'static str> {
    let mut l: Vec<&'static str> = s.text("bar_order").split(',').filter_map(|x| PIECES.iter().map(|p| p.0).find(|p| *p == x)).collect();
    for p in PIECES { if !l.contains(&p.0) { l.push(p.0) } }
    l
}
/// One place to the left or to the right, over those that are not there
pub fn shift(s: &Store, piece: &str, right: bool, there: &[&str]) -> Option<String> {
    let mut l = order(s);
    let on = |p: &str| there.contains(&p);
    let i = l.iter().position(|p| *p == piece)?;
    let j = if right { (i + 1..l.len()).find(|j| on(l[*j])) } else { (0..i).rev().find(|j| on(l[*j])) }?;
    let x = l.remove(i);
    l.insert(j, x);
    Some(l.join(","))
}
/// How the readings were of late, one a second, for the graphs
const PAST: usize = 28;
static HIST: Mutex<([[f32; PAST]; 3], u64)> = Mutex::new(([[0.0; PAST]; 3], 0));
fn past(n: &Now) -> [[f32; PAST]; 3] {
    let mut h = HIST.lock().unwrap();
    let t = crate::shell::utc() as u64;
    if h.1 != t { let first = h.1 == 0; h.1 = t; for (i, v) in [n.cpu, n.gpu, n.ram].into_iter().enumerate() { h.0[i].rotate_left(1); h.0[i][PAST - 1] = v.unwrap_or(0.0); if first { h.0[i] = [v.unwrap_or(0.0); PAST] } } }
    h.0
}
#[derive(Clone, Debug, PartialEq)]
pub enum Part { Song(Song), Clock { h: u16, m: u16, day: String, full: bool }, Mic(bool),  Gauge { name: &'static str, used: Option<f32>, heat: Option<f32>, past: Option<[f32; PAST]> }, Net(f64, f64), Down { load: Load, more: usize } }
impl Part {
    /// Which piece it belongs to
    pub fn piece(&self) -> &'static str { match self { Part::Gauge { .. } => "use", Part::Net(..) => "net", Part::Down { .. } => "down", Part::Song(_) => "song", Part::Clock { .. } => "clock", Part::Mic(_) => "mic" } }
    fn wide(&self) -> f32 { match self {
        Part::Song(_) => if look(1) == PLAIN { 150.0 } else { 188.0 },
        Part::Clock { h, m, full, .. } => match look(2) { 1 => if pixel() { 160.0 } else { 112.0 }, 2 => if pixel() { 140.0 } else { 108.0 }, _ => if pixel() { 118.0 } else { 74.0 + if *full { 0.0 } else { 20.0 } + if *h + *m > 9999 { 1.0 } else { 0.0 } } },
        Part::Mic(_) => if look(3) == 1 { if pixel() { 86.0 } else { 74.0 } } else { 26.0 },
        Part::Gauge { heat, .. } if look(0) == RINGS && !pixel() => if heat.is_some() { 66.0 } else { 34.0 },
        Part::Gauge { heat, .. } if look(0) == PLAIN && !pixel() => if heat.is_some() { 62.0 } else { 38.0 },
        Part::Gauge { heat, .. } if look(0) == GRAPH && !pixel() => if heat.is_some() { 118.0 } else { 92.0 },
        Part::Gauge { heat: Some(_), .. } if pixel() => 126.0, Part::Gauge { .. } if pixel() => 88.0, Part::Net(..) if pixel() => 128.0, Part::Down { .. } if pixel() => 212.0, Part::Gauge { heat: Some(_), .. } => 92.0, Part::Gauge { .. } => 68.0, Part::Net(..) => 84.0, Part::Down { .. } => 172.0 } }
    /// What goes first when there is little room
    fn least(&self) -> u8 { match self { Part::Clock { .. } => 0, Part::Song(_) => 4, Part::Mic(_) => 5, Part::Net(..) => 0, Part::Gauge { name: "RAM", .. } => 1, Part::Gauge { .. } => 2, Part::Down { .. } => 3 } }
}

/// What you want to see, right now. "turn" = which download when there are more.
pub fn parts(s: &Store, n: &Now, l: &[Load], turn: usize) -> Vec<Part> {
    for (i, k) in ["bar_gauge", "bar_songl", "bar_clockl", "bar_micl"].into_iter().enumerate() { let l = looks(PIECES.iter().find(|p| p.3 == k).unwrap().0); LOOKS[i].store(l.iter().position(|x| x.0 == s.text(k)).unwrap_or(0) as u32, Relaxed) }
    let mut v = vec![];
    for p in order(s) {
        if !PIECES.iter().any(|x| x.0 == p && s.on(x.1)) { continue; }
        match p {
            "use" => {
                let h = (look(0) == GRAPH).then(|| past(n));
                v.push(Part::Gauge { name: "CPU", used: n.cpu, heat: n.cpu_temp, past: h.map(|h| h[0]) });
                v.push(Part::Gauge { name: "GPU", used: n.gpu, heat: n.gpu_temp, past: h.map(|h| h[1]) });
                v.push(Part::Gauge { name: "RAM", used: n.ram, heat: None, past: h.map(|h| h[2]) });
            }
            "net" => { let x = n.net.unwrap_or((0.0, 0.0)); v.push(Part::Net(x.0, x.1)) }
            "down" if !l.is_empty() => v.push(Part::Down { load: l[turn % l.len()].clone(), more: l.len() - 1 }),
            "song" => if let Some(m) = crate::media::now().filter(|m| !m.title.is_empty()) { v.push(Part::Song(m)) },
            "clock" => {
                let t = unsafe { let mut t = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t); t };
                const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
                const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
                v.push(Part::Clock { h: t.wHour, m: t.wMinute, day: format!("{} {} {}", DAYS[t.wDayOfWeek as usize % 7], t.wDay, MONTHS[(t.wMonth as usize + 11) % 12]), full: s.on("w_24h") })
            }
            "mic" => if let Some(off) = crate::ears::now().and_then(|e| e.mic) { v.push(Part::Mic(off)) },
            _ => {}
        }
    }
    v
}
pub fn wide(v: &[Part]) -> f32 { v.iter().map(|p| p.wide()).sum::<f32>() + PAD * (v.len() + 1) as f32 }

/// Where a strip this wide fits on a taskbar this wide: left when that is free (icons in the middle), else in the middle of the biggest gap (icons on the left).
/// right = beside the clock, when there is room.
pub fn spot(w: f32, boxes: &[(f32, f32)], need: f32, right: bool) -> Option<f32> {
    let first = boxes.first()?;
    if let (true, [.., a, b]) = (right, boxes) { if b.0 - a.1 - AIR * 2.0 >= need { return Some(b.0 - AIR - need); } }
    if first.0 - AIR - EDGE >= need { return Some(EDGE); }
    let (a, b) = boxes.windows(2).map(|p| (p[0].1 + AIR, p[1].0 - AIR)).max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))?;
    (b - a >= need).then(|| ((w - need) / 2.0).clamp(a, b - need))
}
/// The most that fits, and where
pub fn fit(w: f32, boxes: &[(f32, f32)], mut v: Vec<Part>, right: bool) -> Option<(f32, Vec<Part>)> {
    while !v.is_empty() {
        if let Some(x) = spot(w, boxes, wide(&v), right) { return Some((x, v)); }
        let i = (0..v.len()).min_by_key(|i| (v[*i].least(), v.len() - i))?;
        v.remove(i);
    }
    None
}
/// Changes only when the picture does
pub fn key(x: f32, v: &[Part]) -> String {
    let n = |v: &Option<f32>| v.map_or(-1, |v| v.round() as i32);
    v.iter().fold(format!("{x:.1}"), |k, p| k + &match p {
        Part::Gauge { name, used, heat, past } => format!("|{name}{}{} {} {:?}", look(0), n(used), n(heat), past.map(|p| (p.iter().sum::<f32>() as i32, p[0] as i32, p[PAST - 2] as i32))),
        Part::Song(m) => format!("|{} {} {} {} {} {:?} {}", look(1), m.title, m.by, m.plays, (m.at / m.long.max(1.0) * 150.0) as i32, m.art, m.turn),
        Part::Clock { h, m, day, full } => format!("|{} {h}:{m} {day} {full}", look(2)),
        Part::Mic(off) => format!("|{} {off}", look(3)),
        Part::Net(a, b) => format!("|{} {}", bytes(*a), bytes(*b)),
        Part::Down { load: l, more } => format!("|{} {:?} {:?} {:?} {} {more}", l.name, l.pic.as_ref().or(l.icon.as_ref()), l.part.map(|p| (p * 200.0) as i32), l.left.map(loads::left).unwrap_or_else(|| bytes(l.got)), l.done),
    })
}

/// Pictures of what comes in: file, picture, how wide for its height
pub type Pics = Vec<(PathBuf, Option<(Com, f32)>)>;
/// Reads the ones that are new, forgets the ones nobody shows
pub unsafe fn pictures(g: &Gfx, pics: &mut Pics, l: &[Load], art: Option<&PathBuf>) {
    let want: Vec<&PathBuf> = l.iter().filter_map(|l| l.pic.as_ref().or(l.icon.as_ref())).chain(art).collect();
    pics.retain(|p| want.contains(&&p.0));
    for f in want { if !pics.iter().any(|p| p.0 == *f) { pics.push((f.clone(), pixels(f, 80, 80).and_then(|q| Some((g.bitmap(&q)?, q.w as f32 / q.h as f32))))) } }
}
/// Where the pieces lie: which one, from, to
pub fn places(x: f32, v: &[Part]) -> Vec<(&'static str, f32, f32)> {
    let mut x = x + PAD;
    v.iter().map(|p| { let w = p.wide(); let r = (p.piece(), x - PAD / 2.0, x + w + PAD / 2.0); x += w + PAD; r }).collect()
}
/// The song lies on a small record: its middle, and whether it turns. It is a picture of its own (bar.rs)
pub fn record(x: f32, v: &[Part]) -> Option<(f32, &Song)> {
    if look(1) != 1 { return None; }
    let i = v.iter().position(|p| matches!(p, Part::Song(_)))?;
    let Part::Song(m) = &v[i] else { return None };
    Some((places(x, v)[i].1 + PAD / 2.0 + 16.0, m))
}
pub const DISC: f32 = 32.0;
/// That record, DISC wide
pub unsafe fn disc(p: &Pen, art: Option<&(Com, f32)>, c: [Color; 2]) {
    let m = DISC / 2.0;
    p.fill(rect(0.5, 0.5, DISC - 1.0, DISC - 1.0), m, Color(0.03, 0.03, 0.05, 1.0));
    for r in [9.5f32, 11.5, 13.5] { p.stroke(rect(m - r, m - r, r * 2.0, r * 2.0), r, Color(1.0, 1.0, 1.0, 0.10), 0.7) }
    p.stroke(rect(1.0, 1.0, DISC - 2.0, DISC - 2.0), m - 1.0, c[1], 1.2);
    let l: Vec<[f32; 2]> = (0..40).map(|i| { let a = i as f32 / 40.0 * std::f32::consts::TAU; [m + 8.0 * a.cos(), m + 8.0 * a.sin()] }).collect();
    match art {
        Some((b, a)) => { let (w, h) = if *a > 1.0 { (16.0 * a, 16.0) } else { (16.0, 16.0 / a) }; p.inside(&[l], || p.image(b, rect(m - w / 2.0, m - h / 2.0, w, h), 1.0)) }
        None => p.polys(&[l], (m - 8.0, 0.0), (m + 8.0, 0.0), &[(0.0, c[0]), (1.0, c[1])]),
    }
    p.fill(rect(m - 1.6, m - 1.6, 3.2, 3.2), 1.6, Color(0.03, 0.03, 0.05, 1.0));
    p.line(&[[m + 11.6 * 0.8, m - 11.6 * 0.6], [m + 11.6 * 0.95, m - 11.6 * 0.3]], 1.4, c[0]);
}
/// "ten past nine"
pub fn spoken(h: u16, m: u16) -> [String; 2] {
    const N: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
    let five = (m + 2) / 5; // to the nearest five minutes
    let h = N[((h + (five > 6) as u16) % 12) as usize].to_string();
    let a = match five { 0 | 12 => return [h, "o'clock".into()], 1 | 11 => "five", 2 | 10 => "ten", 3 | 9 => "quarter", 4 | 8 => "twenty", 5 | 7 => "twenty-five", _ => "half" };
    [a.to_string(), format!("{} {h}", if five > 6 { "to" } else { "past" })]
}
/// The content, from the left edge of its box
pub unsafe fn draw(p: &Pen, x: f32, v: &[Part], pics: &Pics, c: [Color; 2], text: Color, dim: Color) {
    let mut x = x + PAD;
    let px = pixel();
    // the same words out of dots, two of the screen each; what the letters do not know stays as usual
    let say = |s: &str, r: Rect, size: f32, bold: bool, c: Color, al: Al| {
        if !px || !crate::pixel::ours(s) { return p.text(s, r, size, bold, c, al); }
        let q = crate::pixel::Dots { p, d: 2.0 };
        let (l, w, y) = ((r.l / 2.0).round(), ((r.r - r.l) / 2.0) as i32, (((r.t + r.b) / 2.0 - 7.0) / 2.0).round() as i32);
        let t = crate::pixel::cut(s, w);
        if matches!(al, Al::C) { q.text(&t, l as i32 + (w - crate::pixel::long(&t)) / 2, y, 1, c) } else if matches!(al, Al::R) { q.right(&t, l as i32 + w, y, c) } else { q.text(&t, l as i32, y, 1, c) }
    };
    let bar = |x: f32, w: f32, part: f32| {
        if px { p.fill(rect(x, 35.0, w, 4.0), 0.0, Color(1.0, 1.0, 1.0, 0.14)); return p.fill(rect(x, 35.0, (w * part.clamp(0.0, 1.0) / 2.0).round() * 2.0, 4.0), 0.0, c[1]); }
        p.fill(rect(x, 36.0, w, 3.0), 1.5, Color(1.0, 1.0, 1.0, 0.14));
        if part > 0.0 { p.gradient(rect(x, 36.0, (w * part.min(1.0)).max(3.0), 3.0), 1.5, (x, 0.0), (x + w, 0.0), &[(0.0, c[0]), (1.0, c[1])]) }
    };
    for (i, q) in v.iter().enumerate() {
        let w = q.wide();
        if i > 0 { p.fill(rect(x - PAD / 2.0 - 0.5, 14.0, 1.0, 21.0), 0.0, Color(1.0, 1.0, 1.0, 0.10)) }
        match q {
            Part::Song(m) => {
                let part = if m.long > 0.0 { (m.at / m.long) as f32 } else { 0.0 };
                let has = look(1) != PLAIN;
                if look(1) == 0 {
                    let r = rect(x, 6.5, 27.0, 27.0);
                    match m.art.as_ref().and_then(|f| pics.iter().find(|p| p.0 == *f)).and_then(|p| p.1.as_ref()) {
                        Some((b, a)) => { let (iw, ih) = if *a > 1.0 { (27.0 * a, 27.0) } else { (27.0, 27.0 / a) }; p.clip(r, || p.image(b, rect(r.l - (iw - 27.0) / 2.0, r.t - (ih - 27.0) / 2.0, iw, ih), if m.plays { 1.0 } else { 0.45 })) }
                        None => p.icon('\u{E767}', r, 17.0, c[0]),
                    }
                    if !m.plays { p.icon('\u{E768}', r, 13.0, text) }
                }
                let o = if has { if look(1) == 1 { 40.0 } else { 34.0 } } else { 0.0 };
                let al = |s: &str| if s.chars().any(|c| ('\u{590}'..'\u{900}').contains(&c)) { Al::R } else { Al::L };
                if px { say(if m.plays { &m.title } else { "Paused" }, rect(x + o, 10.0, w - o, 18.0), 12.0, true, text, al(&m.title)) } else {
                say(&crate::ar::raw(&m.title), rect(x + o, 6.5, w - o, 16.0), 12.0, true, text, al(&m.title));
                say(if m.plays || m.by.is_empty() && look(1) == 0 { &m.by } else { "Paused" }, rect(x + o, 20.0, w - o, 15.0), 11.0, false, dim, if m.plays { al(&m.by) } else { Al::L });
                }
                if m.long > 0.0 { if look(1) == 1 { bar(x + o, w - o, part) } else { bar(x, w, part) } }
            }
            Part::Clock { h, m, day, full } => {
                let time = if *full { format!("{h:02}:{m:02}") } else { format!("{}:{m:02}", (h + 11) % 12 + 1) };
                match look(2) {
                    1 => {
                        let (cx, cy, r) = (x + 16.0, 24.5, 15.0);
                        p.stroke(rect(cx - r, cy - r, r * 2.0, r * 2.0), if px { 0.0 } else { r }, c[0], 1.6);
                        for i in 0..12 { let a = i as f32 / 12.0 * std::f32::consts::TAU; let q = if i % 3 == 0 { 3.6 } else { 2.0 }; p.line(&[[cx + (r - 1.5) * a.sin(), cy - (r - 1.5) * a.cos()], [cx + (r - 1.5 - q) * a.sin(), cy - (r - 1.5 - q) * a.cos()]], 1.0, dim) }
                        let hand = |f: f32, l: f32, w: f32, c: Color| { let a = f * std::f32::consts::TAU; p.line(&[[cx - 2.0 * a.sin(), cy + 2.0 * a.cos()], [cx + l * a.sin(), cy - l * a.cos()]], w, c) };
                        hand((*h % 12) as f32 / 12.0 + *m as f32 / 720.0, 7.5, 2.4, text);
                        hand(*m as f32 / 60.0, 11.5, 1.7, c[1]);
                        say(&time, rect(x + 40.0, 8.0, w - 40.0, 17.0), 13.0, true, text, Al::L);
                        say(day, rect(x + 40.0, 23.0, w - 40.0, 16.0), 11.0, false, dim, Al::L);
                    }
                    2 => { let l = spoken(*h, *m); say(&l[0], rect(x, 7.0, w, 18.0), 13.5, true, text, Al::C); say(&l[1], rect(x, 23.0, w, 16.0), 12.0, false, c[1], Al::C) }
                    _ => {
                        say(&time, rect(x, if px { 8.0 } else { 7.0 }, w - if *full { 0.0 } else { 20.0 }, 19.0), 16.0, true, text, Al::L);
                        if !*full { say(if *h < 12 { "AM" } else { "PM" }, rect(x + w - 24.0, 9.0, 24.0, 16.0), 10.5, false, c[1], Al::R) }
                        say(day, rect(x, if px { 25.0 } else { 24.0 }, w, 15.0), 11.0, false, dim, Al::L);
                    }
                }
            }
            Part::Mic(off) => {
                let (r, bad) = (rect(x, 11.5, 26.0, 26.0), hex(0xFF5A5A));
                if *off { p.fill(r, if px { 0.0 } else { 13.0 }, bad.a(0.2)) }
                p.icon('\u{E720}', r, 15.0, if *off { bad } else { text });
                if *off { p.line(&[[x + 6.0, 17.5], [x + 20.0, 31.5]], 1.8, bad) }
                if look(3) == 1 { say(if *off { "MUTED" } else { "LIVE" }, rect(x + 30.0, 16.0, w - 30.0, 17.0), 12.0, true, if *off { bad } else { c[1] }, Al::L) }
            }
            Part::Gauge { name, used, heat, .. } if !px && look(0) == RINGS => {
                let (cx, cy, r) = (x + 17.0, 24.5, 14.5);
                p.ring(cx, cy, r, 3.0, 1.0, Color(1.0, 1.0, 1.0, 0.14));
                if let Some(u) = used { p.ring(cx, cy, r, 3.0, (u / 100.0).clamp(0.02, 1.0), c[1]) }
                p.text(&used.map_or("-".into(), |v| format!("{v:.0}")), rect(cx - 15.0, 11.0, 30.0, 16.0), 11.5, true, text, Al::C);
                p.text(name, rect(cx - 15.0, 23.0, 30.0, 11.0), 7.5, false, dim, Al::C);
                if let Some(h) = heat { p.text(&format!("{h:.0}\u{b0}"), rect(x + 36.0, 15.5, 32.0, 18.0), 13.0, true, c[0], Al::L) }
            }
            Part::Gauge { name, used, heat, .. } if !px && look(0) == PLAIN => {
                p.text(name, rect(x, 7.0, w, 14.0), 10.5, false, dim, Al::L);
                if let Some(h) = heat { p.text(&format!("{h:.0}\u{b0}"), rect(x, 7.0, w, 14.0), 10.5, false, c[0], Al::R) }
                p.text(&used.map_or("--".into(), |v| format!("{v:.0}%")), rect(x, 19.0, w, 23.0), 18.0, true, text, Al::L);
            }
            Part::Gauge { name, used, heat, past: Some(h) } if !px => {
                let (o, gw, t, b) = (34.0, 58.0, 10.0, 39.0);
                p.text(name, rect(x, 8.0, 34.0, 14.0), 10.5, false, dim, Al::L);
                p.text(&used.map_or("--".into(), |v| format!("{v:.0}%")), rect(x, 21.0, 36.0, 18.0), 12.5, true, text, Al::L);
                let l: Vec<[f32; 2]> = h.iter().enumerate().map(|(i, v)| [x + o + gw * i as f32 / (PAST - 1) as f32, b - (b - t) * (v / 100.0).clamp(0.02, 1.0)]).collect();
                let mut f = l.clone();
                f.extend([[x + o + gw, b], [x + o, b]]);
                p.polys(&[f], (0.0, t), (0.0, b), &[(0.0, c[1].a(0.5)), (1.0, c[1].a(0.04))]);
                p.line(&l, 1.5, c[1]);
                if let Some(h) = heat { p.text(&format!("{h:.0}\u{b0}"), rect(x + 94.0, 15.5, 26.0, 18.0), 12.0, true, c[0], Al::L) }
            }
            Part::Gauge { name, used, heat, .. } => {
                say(name, rect(x, 14.0, if px { 38.0 } else { 30.0 }, 17.0), 11.5, false, dim, Al::L);
                say(&used.map_or("--".into(), |v| format!("{v:.0}%")), rect(x + if px { 42.0 } else { 26.0 }, 13.0, if px { 46.0 } else { 42.0 }, 18.0), 13.0, true, text, if heat.is_some() { Al::L } else { Al::R });
                if let Some(h) = heat { say(&format!("{h:.0}\u{b0}"), rect(x + w - 34.0, 13.0, 34.0, 18.0), 13.0, true, c[0], Al::R) }
                bar(x, w, used.unwrap_or(0.0) / 100.0);
            }
            Part::Net(a, b) => for (y, s, v) in [(9.0, "\u{2193}", a), (24.0, "\u{2191}", b)] {
                say(s, rect(x, y, 12.0, 16.0), 11.5, true, c[0], Al::L);
                say(&format!("{}/s", bytes(*v)), rect(x + 12.0, y, w - 12.0, 16.0), 11.5, false, text, Al::R);
            },
            Part::Down { load: l, more } => {
                let r = rect(x, 6.5, 27.0, 27.0);
                match l.pic.as_ref().or(l.icon.as_ref()).and_then(|f| pics.iter().find(|p| p.0 == *f)).and_then(|p| p.1.as_ref()) {
                    Some((b, a)) => { // filled, nothing squeezed; of an upright cover more of the top
                        let (iw, ih) = if *a > 1.0 { (27.0 * a, 27.0) } else { (27.0, 27.0 / a) };
                        p.clip(r, || p.image(b, rect(r.l - (iw - 27.0) / 2.0, r.t - (ih - 27.0) * 0.3, iw, ih), 1.0));
                        if l.pic.is_some() { p.stroke(r, 2.0, Color(1.0, 1.0, 1.0, 0.18), 1.0) }
                    }
                    None => p.icon(glyph(&l.name), r, 17.0, c[0]),
                }
                let left = if l.done { "DONE".to_string() } else {
                    let t = l.left.map_or_else(|| bytes(l.got), loads::left);
                    let t = l.part.map_or(t.clone(), |p| format!("{:.0}%  {t}", (p * 100.0).floor()));
                    if *more > 0 { format!("{t}  +{more}") } else { t }
                };
                say(&l.name, rect(x + 34.0, 6.5, w - 34.0, 15.0), 11.0, false, dim, Al::L);
                say(&left, rect(x + 34.0, 19.5, w - 34.0, 16.0), 12.0, true, text, Al::L);
                bar(x, w, if l.done { 1.0 } else { l.part.unwrap_or(0.0) });
            }
        }
        x += w + PAD;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g(name: &'static str) -> Part { Part::Gauge { name, used: Some(5.0), heat: None, past: None } }
    #[test]
    fn strip_finds_its_place() {
        // icons in the middle: left. Icons on the left: between them and the clock, in the middle of the screen
        assert_eq!(spot(2560.0, &[(900.0, 1600.0), (2200.0, 2555.0)], 500.0, false), Some(5.0));
        assert_eq!(spot(2560.0, &[(5.0, 700.0), (2200.0, 2555.0)], 500.0, false), Some(1030.0));
        // many icons on the left: moves aside, over nothing
        assert_eq!(spot(2560.0, &[(5.0, 1300.0), (2200.0, 2555.0)], 500.0, false), Some(1310.0));
        assert_eq!(spot(1920.0, &[(5.0, 1300.0), (1500.0, 1915.0)], 500.0, false), None);
        assert_eq!(spot(1920.0, &[], 100.0, false), None);
        assert_eq!(spot(2560.0, &[(900.0, 1600.0), (2200.0, 2555.0)], 500.0, true), Some(1690.0)); // beside the clock
        assert_eq!(spot(2560.0, &[(900.0, 1600.0), (2200.0, 2555.0)], 700.0, true), Some(5.0)); // no room there
    }
    #[test]
    fn pieces_change_places() {
        let s = Store::empty();
        let there = ["use", "net", "song", "mic"]; // no download now, no clock
        assert_eq!(shift(&s, "song", false, &there).unwrap(), "use,song,net,down,clock,mic");
        assert_eq!(shift(&s, "song", true, &there).unwrap(), "use,net,down,clock,mic,song");
        assert_eq!((shift(&s, "use", false, &there), shift(&s, "mic", true, &there)), (None, None));
    }
    #[test]
    fn the_time_in_words() {
        assert_eq!(spoken(21, 10), ["ten", "past nine"].map(String::from));
        assert_eq!(spoken(0, 1), ["twelve", "o'clock"].map(String::from));
        assert_eq!(spoken(11, 45), ["quarter", "to twelve"].map(String::from));
        assert_eq!(spoken(23, 59), ["twelve", "o'clock"].map(String::from));
        assert_eq!(spoken(9, 30), ["half", "past nine"].map(String::from));
    }
    #[test]
    fn strip_drops_the_least_first() {
        let v = vec![g("CPU"), g("GPU"), g("RAM"), Part::Net(0.0, 0.0)];
        let all = wide(&v);
        let room = |r: f32| fit(3000.0, &[(r + AIR + EDGE, 2990.0)], v.clone(), false).map(|x| x.1.len());
        assert_eq!(room(all), Some(4));
        assert_eq!(fit(3000.0, &[(all + 10.0, 2990.0)], v.clone(), false).unwrap().1, vec![g("CPU"), g("GPU"), g("RAM")]);
        assert_eq!(room(200.0), Some(2));
        assert_eq!(room(20.0), None);
    }
}
