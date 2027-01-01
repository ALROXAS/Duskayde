//! The same boxes in the look of EMBER: dark, a gold edge with hollow corners, Georgia. And the bonfire: the timer of the notch as a fire that burns down.
use super::{soft::{arabic, says, sign, Shown}, *};
use crate::{ember::{flames, gem, FPS, GOLD}, pocket, stage::{glow, rgb, Dice, Path}};
use std::sync::atomic::AtomicBool;

pub const WIDE: i32 = 330;
const M: f32 = 28.0;
const TOP: i32 = 54; // where the rows begin
const ROW: i32 = 36;
const CREAM: Color = Color(0.918, 0.875, 0.784, 1.0);
const DIM: Color = Color(0.627, 0.549, 0.424, 1.0);
const DONE: Color = Color(0.490, 0.427, 0.333, 1.0);
const FACE: &str = "Georgia";
const SIZE: f32 = 17.0;

/// An outline whose corners go inwards, i from the edge
pub fn outline(x: f64, y: f64, w: f64, h: f64, i: f64, k: f64) -> Path {
    let mut f = Path::default();
    f.go(i + k, i).to(w - i - k, i).bow(w - i - k, i + k, w - i, i + k).to(w - i, h - i - k).bow(w - i - k, h - i - k, w - i - k, h - i).to(i + k, h - i).bow(i + k, h - i - k, i, h - i - k).to(i, i + k).bow(i + k, i + k, i + k, i);
    for p in &mut f.l[0] { *p = [p[0] + x as f32, p[1] + y as f32] }
    f
}
/// The empty box
unsafe fn frame(p: &Pen, w: f32, h: f32, title: &str, solid: f32) {
    let (a, b) = (outline(0.0, 0.0, w as f64, h as f64, 1.0, 18.0), outline(0.0, 0.0, w as f64, h as f64, 8.0, 16.0));
    p.polys(&a.l, (0.0, 0.0), (0.0, h), &[(0.0, rgb(24, 16, 18, 0.95 * solid as f64)), (1.0, rgb(10, 7, 9, 0.95 * solid as f64))]);
    p.line(&a.l[0], 1.6, GOLD);
    p.line(&b.l[0], 1.0, GOLD.a(0.4));
    for (x, y) in [(11.0, 11.0), (w - 11.0, 11.0), (11.0, h - 11.0), (w - 11.0, h - 11.0)] { gem(p, x as f64, y as f64, 4.0, Some(GOLD), None) }
    if title.is_empty() { return; }
    p.text(title, rect(0.0, 19.0, w, 24.0), 19.0, false, rgb(217, 178, 113, 1.0), Al::C);
    let m = w / 2.0;
    p.gradient(rect(m + 70.0, 31.0, m - 96.0, 1.0), 0.0, (m + 70.0, 0.0), (w - 26.0, 0.0), &[(0.0, GOLD), (1.0, GOLD.a(0.0))]);
    p.gradient(rect(26.0, 31.0, m - 96.0, 1.0), 0.0, (26.0, 0.0), (m - 70.0, 0.0), &[(0.0, GOLD.a(0.0)), (1.0, GOLD)]);
}
/// Two lines at most
unsafe fn split(g: &Gfx, s: &str, w: f32) -> Vec<String> {
    if g.width(s, SIZE, false) <= w { return vec![crate::ar::raw(s)]; }
    let mut a = String::new();
    for x in s.split(' ') { let n = if a.is_empty() { x.to_string() } else { format!("{a} {x}") }; if g.width(&n, SIZE, false) > w { break; } a = n }
    if a.is_empty() { return vec![crate::ar::raw(s)]; }
    vec![crate::ar::raw(&a), crate::ar::raw(s[a.len()..].trim_start())]
}
/// What the box of the time and of the readings needs beside that
pub struct More<'a> { pub now: &'a Now, pub playing: &'a str }
pub unsafe fn high(g: &Gfx, s: &Store, v: &Shown, m: &More) -> (i32, Vec<Vec<String>>) {
    g.face.set(FACE);
    let rows: Vec<Vec<String>> = if v.kind == Kind::Todo { v.tasks.iter().take(MOST).map(|t| split(g, &t.1, WIDE as f32 - 54.0 - M)).collect() } else { vec![] };
    g.face.set("");
    let h = match v.kind {
        Kind::Time => 150,
        Kind::Pc => TOP + 3 * 38 + if s.on("px_net") { 30 } else { 0 } + if s.on("px_more") { m.now.disks.len() as i32 * 32 } else { 0 } + 14,
        Kind::Sky => match v.air { Some(Got::Here(k)) if v.typing.is_none() => 196 + if s.on("px_sun") && k.sun.is_some() { 40 } else { 0 }, _ => 104 },
        Kind::Games => TOP + v.games.len().max(1) as i32 * ROW + 16,
        Kind::Todo => TOP + rows.iter().map(|r| ROW + (r.len() as i32 - 1) * 20).sum::<i32>() + (v.tasks.len() > MOST) as i32 * 26 + 44,
        Kind::Again => TOP + v.again.len().clamp(1, MOST) as i32 * 38 + 44,
        Kind::Fire => 236, Kind::Dial => 0, Kind::Disc => disc::room(EMBER).2,
    };
    (h, rows)
}
/// Draws it; back comes what can be clicked: from, to, which one
pub unsafe fn draw(p: &Pen, s: &Store, v: &Shown, more: &More, rows: &[Vec<String>], h: i32) -> Vec<(i32, i32, usize)> {
    let (w, hf) = (WIDE as f32, h as f32);
    let (r, full) = (w - M, w - M * 2.0);
    let solid = 1.0 - s.clear("w_scene");
    let mut hot = vec![];
    let title = match v.kind { Kind::Time => "", Kind::Pc => "Vitals", Kind::Games => "Trophies", Kind::Todo => "Quests", Kind::Again => "Rituals", Kind::Sky => "The sky", Kind::Fire => "Bonfire", Kind::Disc | Kind::Dial => "" };
    frame(p, w, hf, title, solid);
    let words = |t: &str, x: f32, y: f32, w: f32, c: Color| p.text(t, rect(x, y, w, 24.0), SIZE, false, c, if arabic(t) { Al::R } else { Al::L });
    // what you type; its end stays in sight
    let field = |y: f32, hint: &str| {
        let Some(x) = &v.typing else {
            gem(p, 32.0, y as f64 + 12.0, 7.0, None, Some(DIM));
            return p.text(hint, rect(54.0, y, full, 24.0), 15.0, false, DIM, Al::L);
        };
        p.fill(rect(22.0, y - 3.0, w - 44.0, 30.0), 3.0, rgb(255, 230, 190, 0.07));
        p.stroke(rect(22.0, y - 3.0, w - 44.0, 30.0), 3.0, GOLD, 1.0);
        let c: Vec<char> = x.chars().collect();
        words(&c[c.len().saturating_sub(28)..].iter().collect::<String>(), 32.0, y, w - 64.0, CREAM)
    };
    // a bar that ends in a point
    let point = |x: f32, y: f32, long: f32, v: f32, c: Color, high: f32| {
        let l = [[x, y - high], [x + long - 10.0, y - high], [x + long, y], [x + long - 10.0, y + high], [x, y + high], [x, y - high]];
        let black = rgb(6, 4, 5, 1.0);
        p.polys(&[l.to_vec()], (0.0, 0.0), (0.0, 1.0), &[(0.0, black), (1.0, black)]);
        let n = (long - 12.0) * v.clamp(0.0, 1.0);
        if n > 0.5 { let b = rect(x + 2.0, y - high + 2.0, n, high * 2.0 - 4.0); p.fill(b, 0.0, c); p.gradient(b, 0.0, (0.0, y - high), (0.0, y + high), &[(0.0, rgb(255, 255, 255, 0.38)), (0.35, c.a(0.2)), (1.0, rgb(0, 0, 0, 0.45))]) }
        p.line(&l, 1.2, rgb(138, 109, 62, 1.0));
    };
    match v.kind {
        Kind::Time => {
            let d = &v.time;
            let time = if s.on("w_24h") { format!("{:02}:{:02}", d.wHour, d.wMinute) } else { format!("{}:{:02}", (d.wHour + 11) % 12 + 1, d.wMinute) };
            p.text(&time, rect(0.0, 24.0, w, 74.0), 62.0, false, CREAM, Al::C);
            let side = w / 2.0 + p.g().width(&time, 62.0, false) / 2.0 + 8.0;
            if s.on("w_seconds") { p.text(&format!("{:02}", d.wSecond), rect(side, 36.0, 40.0, 20.0), 15.0, false, GOLD, Al::L) }
            if !s.on("w_24h") { p.text(if d.wHour < 12 { "am" } else { "pm" }, rect(side, 64.0, 40.0, 20.0), 15.0, false, DIM, Al::L) }
            const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
            const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
            let date = format!("{}, {} {}", DAYS[d.wDayOfWeek as usize % 7], d.wDay, MONTHS[(d.wMonth as usize + 11) % 12]);
            p.text(if more.playing.is_empty() { &date } else { more.playing }, rect(30.0, 100.0, w - 60.0, 26.0), 18.0, false, GOLD, Al::C);
        }
        Kind::Pc => {
            let n = more.now;
            let mut y = TOP as f32 + 16.0;
            for (name, v, tp, c) in [("GPU", n.gpu, n.gpu_temp, 0xB03434), ("CPU", n.cpu, n.cpu_temp, 0xC39A56), ("RAM", n.ram, None, 0x5F8A63)] {
                p.text(name, rect(M - 2.0, y - 12.0, 56.0, 24.0), 15.5, false, CREAM, Al::L);
                let heat = tp.filter(|_| s.on("w_temps"));
                point(80.0, y, if s.on("w_temps") { 172.0 } else { 222.0 }, v.unwrap_or(0.0) / 100.0, if s.on("px_many") { hex(c) } else { GOLD }, 9.0);
                p.text(&v.map_or("--".into(), |v| format!("{v:.0}")), rect(80.0, y - 11.0, if s.on("w_temps") { 162.0 } else { 212.0 }, 22.0), 14.0, false, crate::panel::WHITE, Al::C);
                if let Some(t) = heat { p.text(&format!("{t:.0}\u{b0}"), rect(r - 50.0, y - 12.0, 50.0, 24.0), 15.5, false, DIM, Al::R) }
                y += 38.0;
            }
            if s.on("px_net") {
                let (a, b) = n.net.unwrap_or((0.0, 0.0));
                p.text(&format!("\u{2193} {}", bytes(a)), rect(M, y - 16.0, 130.0, 24.0), 14.5, false, DIM, Al::L);
                p.text(&format!("\u{2191} {}", bytes(b)), rect(r - 130.0, y - 16.0, 130.0, 24.0), 14.5, false, DIM, Al::R);
                y += 30.0;
            }
            if s.on("px_more") { for d in &n.disks {
                p.text(&format!("{}:", d.name), rect(M - 2.0, y - 16.0, 40.0, 24.0), 15.0, false, CREAM, Al::L);
                point(80.0, y - 4.0, 120.0, d.used / 100.0, if d.used >= 90.0 { hex(0xB03434) } else { DIM }, 7.0);
                p.text(&format!("{} free", bytes(d.free as f64)), rect(r - 96.0, y - 16.0, 96.0, 24.0), 13.5, false, DIM, Al::R);
                y += 32.0;
            } }
        }
        Kind::Sky => {
            let Some(Got::Here(k)) = v.air.as_ref().filter(|_| v.typing.is_none()) else {
                hot.push((0, h, 0));
                field(60.0, match v.air { Some(Got::NoCity) if !s.text("px_city").is_empty() => "City not found, click again", Some(Got::NoCity) | None => "Click and type your city", Some(Got::NoNet) => "No internet now", _ => "Looking at the sky..." });
                return hot;
            };
            sign(p, k.code, k.day, M, 52.0, 46.0);
            p.text(&format!("{}\u{b0}", k.now), rect(M + 58.0, 48.0, 90.0, 48.0), 38.0, false, CREAM, Al::L);
            p.text(v.place.split(',').next().unwrap_or(""), rect(r - 130.0, 52.0, 130.0, 22.0), 16.0, false, GOLD, Al::R);
            p.text(says(k.code, k.day), rect(r - 130.0, 74.0, 130.0, 20.0), 14.0, false, DIM, Al::R);
            p.gradient(rect(26.0, 108.0, w - 52.0, 1.0), 0.0, (26.0, 0.0), (w - 26.0, 0.0), &[(0.0, GOLD.a(0.0)), (0.5, GOLD.a(0.7)), (1.0, GOLD.a(0.0))]);
            let cw = full / 4.0;
            for (i, (code, a, b)) in k.days.iter().skip(1).take(4).enumerate() {
                let x = M + i as f32 * cw;
                p.text(DAY[(v.time.wDayOfWeek as usize + i + 1) % 7], rect(x, 114.0, cw, 20.0), 14.0, false, DIM, Al::C);
                sign(p, *code, true, x + cw / 2.0 - 13.0, 134.0, 26.0);
                p.text(&format!("{a}\u{b0} {b}\u{b0}"), rect(x - 4.0, 162.0, cw + 8.0, 20.0), 14.0, false, CREAM, Al::C);
            }
            if let Some((up, down)) = k.sun.filter(|_| s.on("px_sun")) {
                let min = v.time.wHour as i32 * 60 + v.time.wMinute as i32;
                let light = (up..down).contains(&min);
                let f = if light { (min - up) as f32 / (down - up) as f32 } else { (min - down).rem_euclid(1440) as f32 / (1440 - down + up) as f32 };
                let clock = |m: i32| if s.on("w_24h") { format!("{}:{:02}", m / 60, m % 60) } else { format!("{}:{:02}", (m / 60 + 11) % 12 + 1, m % 60) };
                p.fill(rect(M, 192.0, full, 1.4), 0.0, GOLD.a(0.45));
                let x = (M + full * f) as f64;
                glow(p, x, 193.0, 17.0, rgb(255, 170, 90, 1.0), 0.6);
                gem(p, x, 193.0, 6.0, Some(if light { rgb(255, 196, 110, 1.0) } else { rgb(217, 220, 242, 1.0) }), None);
                let (a, b) = if light { (up, down) } else { (down, up) };
                p.text(&clock(a), rect(M, 202.0, 90.0, 18.0), 13.5, false, DIM, Al::L);
                p.text(&clock(b), rect(r - 90.0, 202.0, 90.0, 18.0), 13.5, false, DIM, Al::R);
            }
        }
        Kind::Games => {
            if v.games.is_empty() { p.text("Play something first", rect(0.0, TOP as f32 + 2.0, w, 24.0), 15.0, false, DIM, Al::C) }
            for (i, (game, min)) in v.games.iter().enumerate() {
                let y = TOP + i as i32 * ROW;
                let m = y as f64 + 18.0;
                let c = if s.on("px_many") { hex([0xE8C06A, 0xBEC4D8, 0xCE8260][i % 3]) } else { GOLD };
                gem(p, 31.0, m, 12.0, Some(rgb(27, 18, 19, 1.0)), Some(c));
                p.text(["I", "II", "III"][i % 3], rect(19.0, y as f32 + 6.0, 24.0, 24.0), 11.0, false, c, Al::C);
                p.text(&crate::ar::raw(&game.name), rect(54.0, y as f32 + 6.0, r - 54.0 - 58.0, 24.0), SIZE, false, CREAM, Al::L);
                p.text(&hours(*min), rect(r - 56.0, y as f32 + 6.0, 56.0, 24.0), 15.5, false, DIM, Al::R);
                hot.push((y, y + ROW, i));
            }
        }
        Kind::Todo => {
            let mut y = TOP;
            for (i, l) in rows.iter().enumerate() {
                let (done, yf) = (v.tasks[i].0, y as f32);
                gem(p, 32.0, yf as f64 + 18.0, 8.0, done.then_some(GOLD), Some(GOLD));
                for (j, x) in l.iter().enumerate() {
                    let t = yf + 6.0 + j as f32 * 20.0;
                    let room = w - 54.0 - M;
                    words(x, 54.0, t, room, if done { DONE } else { CREAM });
                    if done { let n = p.g().width(x, SIZE, false).min(room); p.fill(rect(if arabic(x) { w - M - n } else { 54.0 }, t + 12.0, n, 1.0), 0.0, rgb(138, 109, 62, 1.0)) }
                }
                let to = y + ROW + (l.len() as i32 - 1) * 20;
                hot.push((y, to, i));
                y = to;
            }
            if v.tasks.len() > rows.len() { p.text(&format!("and {} more", v.tasks.len() - rows.len()), rect(54.0, y as f32, full, 22.0), 14.0, false, DIM, Al::L); y += 26 }
            field(y as f32 + 5.0, "New quest");
            hot.push((y, h, usize::MAX));
        }
        Kind::Again => {
            let mut y = TOP;
            if v.again.is_empty() { p.text("Gym 3 = every 3 days", rect(0.0, y as f32 + 4.0, w, 24.0), 15.0, false, DIM, Al::C); y += 38 }
            for (i, a) in v.again.iter().take(MOST).enumerate() {
                let (left, yf) = (a.left(v.day), y as f32);
                let c = if left < 0 { hex(0xD0483C) } else if left == 0 { rgb(255, 196, 110, 1.0) } else { DIM };
                gem(p, 32.0, yf as f64 + 14.0, 7.0, (left > 0).then_some(GOLD), Some(c));
                words(&a.name, 54.0, yf + 2.0, r - 54.0 - 84.0, CREAM);
                p.text(&a.says(v.day), rect(r - 82.0, yf + 2.0, 82.0, 24.0), 14.0, false, c, Al::R);
                p.fill(rect(54.0, yf + 29.0, r - 54.0, 2.0), 0.0, GOLD.a(0.16));
                p.fill(rect(54.0, yf + 29.0, (r - 54.0) * (1.0 - left as f32 / a.every as f32).clamp(0.0, 1.0), 2.0), 0.0, c);
                hot.push((y, y + 38, i));
                y += 38;
            }
            field(y as f32 + 5.0, "New, and after how many days");
            hot.push((y, h, usize::MAX));
        }
        Kind::Fire => {
            let t = pocket::timer();
            let out = t.rings() || !t.runs() && !t.begun() && OUT.load(Relaxed);
            let left = if t.begun() { t.left() } else { s.num("notch_fmin", 25.0) as f64 * 60.0 };
            p.text(&pocket::face(left), rect(0.0, 46.0, w, 40.0), 30.0, false, CREAM, Al::C);
            let say = if out { "The fire is out" } else if t.runs() { match pocket::round() { (2, _) => "Rest. Click to pause", (1, n) if s.on("notch_focus") => ["Round 1 of 4", "Round 2 of 4", "Round 3 of 4", "Round 4 of 4"][(n as usize - 1).min(3)], _ => "Click to pause" } } else if t.begun() { "Paused. Click to go on" } else { "Click to start" };
            p.text(say, rect(0.0, 200.0, w, 20.0), 14.0, false, DIM, Al::C);
            hot.push((0, h, 0));
        }
        Kind::Disc | Kind::Dial => {}
    }
    hot
}
/// Burnt down, and you did not light it again yet
pub static OUT: AtomicBool = AtomicBool::new(false);
/// A click on it: it starts, waits or goes on. It is the timer of the notch, so both always say the same
pub fn click(s: &Store) {
    OUT.store(false, Relaxed);
    let t = pocket::timer();
    if t.rings() && !t.runs() { pocket::TIMER.lock().unwrap().hush(); return; }
    if t.begun() { pocket::TIMER.lock().unwrap().toggle() } else { pocket::round_go(1, s.num("notch_fmin", 25.0) as f64) }
}
unsafe fn oval(p: &Pen, x: f64, y: f64, rx: f64, ry: f64, an: f64, c: Color) {
    let (s, k) = an.sin_cos();
    let l: Vec<[f32; 2]> = (0..14).map(|i| { let (q, w) = (i as f64 / 14.0 * std::f64::consts::TAU).sin_cos(); [(x + w * rx * k - q * ry * s) as f32, (y + w * rx * s + q * ry * k) as f32] }).collect();
    p.polys(&[l], (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
}
/// Ash and burnt wood: b = the ground
unsafe fn mound(p: &Pen, cx: f64, b: f64) {
    let mut d = Dice(404);
    let turned = |x: f64, y: f64, a: f64, c: f64, s: f64| [(cx + x + a * c - y * s) as f32, (b + a * s + y * c) as f32];
    for _ in 0..620 {
        let a = d.to(1.0, -1.0);
        let h = (1.0 - a.abs()).powf(0.8) * 34.0;
        let y = -d.to(h, 0.0) + d.to(5.0, 0.0);
        let v = d.to(70.0, 26.0) * (1.0 - 0.35 * a.abs());
        let r = d.to(6.0, 1.6);
        let c = rgb((v * 1.15) as i32, (v * 0.95) as i32, (v * 0.86) as i32, d.to(0.9, 0.4));
        oval(p, cx + a * 104.0, b + y, r * 1.5, r * 0.8, d.to(1.0, -1.0), c);
    }
    for _ in 0..15 { // the wood
        let a = d.to(0.8, -0.8);
        let y = -d.to((1.0 - a.abs()).powf(0.8) * 28.0, 0.0);
        let l = d.to(30.0, 14.0);
        let (s, c) = d.to(0.9, -0.9).sin_cos();
        let at = |u: f64, v: f64| { let q = turned(a * 96.0, 0.0, u, c, s); [q[0] - (v * s) as f32, q[1] + (y + v * c) as f32] };
        let bar = |u: f64, v0: f64, v1: f64, c: Color| p.polys(&[vec![at(-u, v0), at(u, v0), at(u, v1), at(-u, v1)]], (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
        bar(l / 2.0, -3.0, 3.0, rgb(23, 16, 15, 1.0));
        bar(l / 2.0 - 2.0, -3.0, -1.6, rgb(150, 128, 112, 0.28));
    }
}
/// All of the bonfire at one moment, for a small picture (sample.rs)
pub unsafe fn whole(p: &Pen) {
    let cx = WIDE as f64 / 2.0;
    p.glow(rect(cx as f32 - 136.0, 91.0, 272.0, 170.0), &[(0.0, rgb(214, 84, 26, 0.42)), (0.35, rgb(214, 84, 26, 0.15)), (1.0, rgb(214, 84, 26, 0.0))]);
    mound(p, cx, 186.0);
    let l = flames();
    for (i, (x, up, w, part, _, a)) in TONGUES.into_iter().enumerate() {
        let h = 74.0 * part;
        if let Some(b) = l.get(i * 7 % l.len().max(1)).and_then(|f| p.g().bitmap(f)) { p.image(&b, rect((cx + x) as f32, (186.0 - up - h * 0.95) as f32, w as f32, h as f32), a) }
    }
}
/// What moves in the bonfire: pictures the graphics card shifts, only while you see it
pub struct Fire { light: Visual, _ash: Visual, coals: [Visual; 3], tongues: [Visual; 3], sparks: Vec<Visual>, frames: Vec<Com>, bits: Vec<Com>, u: f32, since: Instant, k: f64 }
const TONGUES: [(f64, f64, f64, f64, f64, f32); 3] = [(-41.0, 17.0, 82.0, 1.0, 4.0, 0.8), (-52.0, 13.0, 56.0, 0.55, 1.2, 0.6), (2.0, 13.0, 50.0, 0.50, 2.1, 0.6)]; // from the middle, over the ground, wide, how high, when, how solid
impl Fire {
    /// None: the flames are still being made
    pub unsafe fn new(g: &Gfx, under: &Visual, over: &Visual, u: f32) -> Option<Fire> {
        static MADE: AtomicBool = AtomicBool::new(false);
        static ASKED: AtomicBool = AtomicBool::new(false);
        if !MADE.load(Relaxed) { if !ASKED.swap(true, Relaxed) { std::thread::spawn(|| { flames(); MADE.store(true, Relaxed) }); } return None; }
        let v = |o: &Visual, fade: bool| { let mut v = g.visual(); if fade { g.fade(&mut v) } o.add(&v); v };
        let light = v(under, true);
        g.paint(&light, 272.0, 170.0, u, |p| p.glow(rect(0.0, 0.0, 272.0, 170.0), &[(0.0, rgb(214, 84, 26, 0.42)), (0.35, rgb(214, 84, 26, 0.15)), (1.0, rgb(214, 84, 26, 0.0))]));
        let ash = v(under, false);
        g.paint(&ash, WIDE as f32, 200.0, u, |p| mound(p, WIDE as f64 / 2.0, 186.0));
        let coals = [0, 1, 2].map(|n| {
            let c = v(over, true);
            let mut d = Dice(7100);
            g.paint(&c, 200.0, 50.0, u, |p| for i in 0..26 {
                let a = d.to(0.62, -0.62);
                let (y, r, an) = (-d.to((1.0 - a.abs()).powf(0.8) * 30.0, 0.0), d.to(3.4, 1.3), d.to(std::f64::consts::TAU, 0.0));
                if i % 3 != n { continue; }
                let (x, y) = (100.0 + a * 96.0, 40.0 + y);
                if r > 2.5 { glow(p, x, y, 12.0, rgb(255, 96, 30, 1.0), 0.4) }
                oval(p, x, y, r * 1.5, r * 0.8, an, rgb(255, 128, 26, 0.85));
            });
            c
        });
        // the same flames, darker and redder
        let frames = flames().iter().filter_map(|p| {
            let mut d = p.d.clone();
            for (i, c) in d.chunks_mut(4).enumerate() {
                let y = (i / p.w as usize) as f64 / p.h as f64;
                let (t, a) = if y < 0.6 { (y / 0.6, ([176.0, 44.0, 10.0, 0.62], [226.0, 84.0, 20.0, 0.42])) } else { ((y - 0.6) / 0.4, ([226.0, 84.0, 20.0, 0.42], [255.0, 150.0, 60.0, 0.18])) };
                let q: [f64; 4] = std::array::from_fn(|k| a.0[k] + (a.1[k] - a.0[k]) * t);
                let s = c[3] as f64 / 255.0;
                for k in 0..3 { c[2 - k] = (c[2 - k] as f64 * (1.0 - q[3]) + q[k] * s * q[3]).round() as u8 }
            }
            g.bitmap(&Pix { w: p.w, h: p.h, d })
        }).map(|b| g.sheet(116.0, 132.0, 1.0, |p| p.image(&b, rect(0.0, 0.0, 116.0, 132.0), 1.0))).collect();
        let bits = (0..4).map(|i| g.sheet(6.0, 6.0, u, |p| p.fill(rect(1.6, 1.6, 2.8, 2.8), 1.4, rgb(255, 145 - i * 16, 52 - i * 7, 0.25 + 0.22 * i as f64)))).collect();
        let sparks = (0..12).map(|_| v(over, false)).collect();
        let f = Fire { light, _ash: ash, coals, tongues: [0; 3].map(|_| v(over, true)), sparks, frames, bits, u, since: Instant::now(), k: -1.0 };
        f.light.at((WIDE as f32 / 2.0 - 136.0) * u, (176.0 - 85.0) * u);
        for c in &f.coals { c.at((WIDE as f32 / 2.0 - 100.0) * u, (186.0 - 40.0) * u) }
        Some(f)
    }
    pub fn scale(&self) -> f32 { self.u }
    pub unsafe fn step(&mut self, moves: bool) {
        let t = if moves { self.since.elapsed().as_secs_f64() + 40.0 } else { 40.0 };
        let m = pocket::timer();
        // how much of it is left
        let left = if OUT.load(Relaxed) && !m.begun() { 0.0 } else if m.begun() { m.left() / m.total.max(1.0) } else { 1.0 };
        let want = if left <= 0.0 { 0.0 } else { 0.12 + 0.88 * left };
        self.k = if self.k < 0.0 || !moves { want } else { self.k + (want - self.k).clamp(-0.02, 0.02) };
        let k = self.k;
        let u = self.u as f64;
        let cx = WIDE as f64 / 2.0;
        self.light.opacity(((0.10 + 0.90 * k) * (0.82 + 0.18 * (t * 1.3).sin() * (t * 0.47 + 1.0).sin())) as f32);
        for (i, c) in self.coals.iter().enumerate() { c.opacity(((0.25 + 0.75 * (0.5 + 0.5 * (t * 0.9 + i as f64 * 2.1).sin()).powi(2)) * (0.35 + 0.65 * k)) as f32) }
        let high = 74.0 * (0.25 + 0.75 * k);
        for (v, (x, up, w, part, at, a)) in self.tongues.iter().zip(TONGUES) {
            if k < 0.01 { v.at(-9000.0, 0.0); continue; }
            if let Some(f) = self.frames.get(((t + at) * FPS * 0.55) as usize % self.frames.len().max(1)) { v.show(f) }
            let h = high * part;
            v.scale((w * u / 116.0) as f32, (h * u / 132.0) as f32);
            v.at(((cx + x) * u) as f32, ((186.0 - up - h * 0.95) * u) as f32);
            v.opacity(a * (k * 2.2).min(1.0) as f32);
        }
        let g = crate::ember::air();
        for (i, v) in self.sparks.iter().enumerate() {
            let q0 = t * (0.11 + 0.05 * (i % 4) as f64) + i as f64 * 0.381;
            let (q, n) = (q0.fract(), q0.floor() * 13.0 + i as f64 * 5.0);
            let strong = (std::f64::consts::PI * (q * 1.15).min(1.0)).sin() * k;
            if strong < 0.05 || !moves { v.at(-9000.0, 0.0); continue; }
            v.show(&self.bits[(strong * 3.99) as usize]);
            let x = cx + (g.at(n, 2.5) - 0.5) * 96.0 + (q * 5.0 + i as f64).sin() * (5.0 + 13.0 * q);
            v.at(((x - 3.0) * u) as f32, ((186.0 - 20.0 - q * (64.0 + 26.0 * g.at(n, 7.0)) - 3.0) * u) as f32);
        }
    }
}
