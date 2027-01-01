//! The same boxes in the look of INK: a sheet of paper, edges out of a brush, red seals.
use super::{gold::More, soft::{arabic, says, sign, Shown}, *};
use crate::{ember::air, ink::{black, one, red, rgb, RED}, stage::{Dice, Path}};

pub const WIDE: i32 = 350;
pub const FACE: &str = "Segoe Print";
const L: f32 = 12.0; // the sheet begins there
const M: f32 = 38.0;
const TOP: i32 = 58;
const ROW: i32 = 36;
const SIZE: f32 = 16.0;
fn grey() -> Color { rgb(123, 113, 102, 1.0) }

/// One stroke of a brush, ragged where it ends
#[allow(clippy::too_many_arguments)]
pub unsafe fn brush(p: &Pen, d: &mut Dice, x0: f64, x1: f64, y: f64, w: f64, c: Color, part: f64, sd: f64) {
    let (g, e) = (air(), x0 + (x1 - x0) * part);
    let at = |u: f64| w / 2.0 * (0.55 + 0.6 * (u * 3.0 + 0.5).min(1.57).sin()) * (1.0 - 0.35 * u);
    let mut f = Path::default();
    for i in 0..=46 { let u = i as f64 / 46.0; let (x, q) = (x0 + (e - x0) * u, y - at(u) - 2.0 * g.at(u * 9.0, sd)); if i == 0 { f.go(x, q); } else { f.to(x, q); } }
    for i in (0..=46).rev() { let u = i as f64 / 46.0; f.to(x0 + (e - x0) * u + if u > 0.9 { d.to(4.0, -4.0) } else { 0.0 }, y + at(u) + 2.0 * g.at(u * 9.0, sd + 5.0)); }
    one(p, &f, c);
    for i in 0..3 { let q = (y - w * 0.2 + i as f64 * w * 0.2) as f32; p.line(&[[(x0 + (e - x0) * (0.55 + i as f64 * 0.08)) as f32, q], [e as f32, q]], 1.0, rgb(246, 238, 218, 0.6)) }
}
/// A red stamp
pub unsafe fn seal(p: &Pen, x: f32, y: f32, z: f32) {
    let (s, c) = (-0.06f32).sin_cos();
    let at = |a: f32, b: f32| [x + (a * c - b * s) * z, y + (a * s + b * c) * z];
    let q = [(-0.5, -0.4), (-0.4, -0.5), (0.4, -0.5), (0.5, -0.4), (0.5, 0.4), (0.4, 0.5), (-0.4, 0.5), (-0.5, 0.4)].map(|(a, b)| at(a, b)).to_vec();
    p.polys(&[q], (0.0, 0.0), (0.0, 1.0), &[(0.0, RED), (1.0, RED)]);
    let w = crate::stage::rgb(246, 238, 218, 1.0);
    p.line(&[at(-0.28, -0.26), at(0.26, -0.26), at(0.26, 0.28)], z * 0.09, w);
    p.line(&[at(-0.05, -0.02), at(-0.28, -0.02), at(-0.28, 0.28), at(0.04, 0.28), at(0.04, 0.08)], z * 0.09, w);
}
unsafe fn sheet(p: &Pen, h: f32, n: u64, solid: f32) {
    let (x, y, w, b) = (L as f64, 12.0, WIDE as f64 - L as f64 * 2.0, h as f64 - 14.0);
    for i in 0..6 { let g = i as f32 * 1.7; p.fill(rect(L - g + 1.0, 15.0 - g, w as f32 + g * 2.0 - 2.0, b as f32 - 12.0 + g * 2.0), g + 1.0, crate::stage::rgb(60, 40, 20, 0.045 * solid as f64)) }
    p.fill(rect(L, 12.0, w as f32, b as f32 - 12.0), 0.0, rgb(250, 243, 226, solid as f64));
    let mut d = Dice(n * 97 + 3);
    let k = rgb(31, 28, 29, 1.0);
    brush(p, &mut d, x - 10.0, x + w + 8.0, y, 7.0, k, 1.0, n as f64);
    brush(p, &mut d, x - 4.0, x + w - 26.0, b, 4.0, k, 1.0, n as f64 + 3.0);
    let mut f = Path::default();
    f.go(x, y).bow(x - 3.0, (y + b) / 2.0, x + 1.0, b).go(x + w, y).bow(x + w + 3.0, (y + b) / 2.0, x + w - 1.0, b - 8.0);
    p.line(&f.l[0], 2.6, k);
    p.line(&f.l[1], 1.6, k);
}
/// Two lines at most
unsafe fn split(g: &Gfx, s: &str, w: f32) -> Vec<String> {
    if g.width(s, SIZE, false) <= w { return vec![crate::ar::raw(s)]; }
    let mut a = String::new();
    for x in s.split(' ') { let n = if a.is_empty() { x.to_string() } else { format!("{a} {x}") }; if g.width(&n, SIZE, false) > w { break; } a = n }
    if a.is_empty() { return vec![crate::ar::raw(s)]; }
    vec![crate::ar::raw(&a), crate::ar::raw(s[a.len()..].trim_start())]
}
const TEXT: f32 = 68.0; // where the words of a list begin
const ROOM: f32 = WIDE as f32 - TEXT - M - 24.0;
pub unsafe fn high(g: &Gfx, s: &Store, v: &Shown, m: &More) -> (i32, Vec<Vec<String>>) {
    g.face.set(FACE);
    let rows: Vec<Vec<String>> = if v.kind == Kind::Todo { v.tasks.iter().take(MOST).map(|t| split(g, &t.1, ROOM)).collect() } else { vec![] };
    g.face.set("");
    let h = match v.kind {
        Kind::Time => 176,
        Kind::Pc => 30 + 3 * 44 + if s.on("px_net") { 30 } else { 0 } + if s.on("px_more") { m.now.disks.len() as i32 * 34 } else { 0 } + 24,
        Kind::Sky => match v.air { Some(Got::Here(k)) if v.typing.is_none() => 214 + if s.on("px_sun") && k.sun.is_some() { 40 } else { 0 }, _ => 124 },
        Kind::Games => TOP + v.games.len().max(1) as i32 * ROW + 28,
        Kind::Todo => TOP + rows.iter().map(|r| ROW + (r.len() as i32 - 1) * 22).sum::<i32>() + (v.tasks.len() > MOST) as i32 * 26 + 58,
        Kind::Again => TOP + v.again.len().clamp(1, MOST) as i32 * 40 + 58,
        Kind::Fire => 100, Kind::Dial => 0, Kind::Disc => disc::room(INK).2,
    };
    (h, rows)
}
/// Draws it; back comes what can be clicked: from, to, which one
pub unsafe fn draw(p: &Pen, s: &Store, v: &Shown, more: &More, rows: &[Vec<String>], h: i32) -> Vec<(i32, i32, usize)> {
    let (w, r) = (WIDE as f32, WIDE as f32 - M);
    let mut hot = vec![];
    let n = v.kind as u64 + 1;
    sheet(p, h as f32, n, 1.0 - s.clear("w_scene"));
    let mut d = Dice(41 + n);
    let title = |t: &str| p.text(t, rect(M, 22.0, 200.0, 32.0), 18.0, false, red(), Al::L);
    let words = |t: &str, x: f32, y: f32, w: f32, c: Color| p.text(t, rect(x, y, w, 28.0), SIZE, false, c, if arabic(t) { Al::R } else { Al::L });
    let circle = |y: f32, c: Color| { let l: Vec<[f32; 2]> = (0..=24).map(|i| { let a = 0.5 + i as f32 / 24.0 * 5.9; [M + 8.0 + 8.0 * a.cos(), y + 8.0 * a.sin()] }).collect(); p.line(&l, 2.2, c) };
    let field = |y: f32, hint: &str| {
        let Some(x) = &v.typing else { p.fill(rect(M + 2.0, y + 13.0, 12.0, 2.0), 0.0, grey()); return p.text(hint, rect(TEXT, y, w - TEXT - M, 28.0), 14.0, false, grey(), Al::L) };
        p.fill(rect(M - 8.0, y + 27.0, w - M * 2.0 + 16.0, 2.0), 0.0, red());
        let c: Vec<char> = x.chars().collect();
        words(&c[c.len().saturating_sub(26)..].iter().collect::<String>(), M, y, w - M * 2.0, black())
    };
    match v.kind {
        Kind::Time => {
            let t = &v.time;
            let time = if s.on("w_24h") { format!("{:02}:{:02}", t.wHour, t.wMinute) } else { format!("{}:{:02}", (t.wHour + 11) % 12 + 1, t.wMinute) };
            p.text(&time, rect(M, 18.0, 260.0, 84.0), 58.0, false, black(), Al::L);
            let side = M + p.g().width(&time, 58.0, false) + 6.0;
            if s.on("w_seconds") { p.text(&format!("{:02}", t.wSecond), rect(side, 34.0, 40.0, 24.0), 14.0, false, red(), Al::L) }
            if !s.on("w_24h") { p.text(if t.wHour < 12 { "am" } else { "pm" }, rect(side, 60.0, 40.0, 24.0), 14.0, false, grey(), Al::L) }
            const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
            let date = format!("{} {} {}", DAYS[t.wDayOfWeek as usize % 7], t.wDay, MONTH[(t.wMonth as usize + 11) % 12]);
            p.text(if more.playing.is_empty() { &date } else { more.playing }, rect(M, 112.0, 210.0, 32.0), 17.0, false, grey(), Al::L);
            seal(p, r - 16.0, 128.0, 38.0);
        }
        Kind::Pc => {
            let n = more.now;
            let mut y = 48.0f32;
            for (i, (name, v, tp)) in [("GPU", n.gpu, n.gpu_temp), ("CPU", n.cpu, n.cpu_temp), ("RAM", n.ram, None)].into_iter().enumerate() {
                p.text(name, rect(M - 4.0, y - 15.0, 56.0, 30.0), 16.0, false, black(), Al::L);
                p.fill(rect(92.0, y - 7.0, 130.0, 14.0), 0.0, rgb(120, 104, 80, 0.2));
                let part = v.unwrap_or(0.0).clamp(0.0, 100.0) as f64 / 100.0;
                if part > 0.02 { brush(p, &mut d, 92.0, 222.0, y as f64, 16.0, if i == 0 && s.on("px_many") { red() } else { rgb(43, 39, 41, 1.0) }, part, i as f64) }
                p.text(&v.map_or("--".into(), |v| format!("{v:.0}%")), rect(228.0, y - 15.0, 46.0, 30.0), 14.0, false, black(), Al::R);
                if let Some(t) = tp.filter(|_| s.on("w_temps")) { p.text(&format!("{t:.0}\u{b0}"), rect(r - 40.0, y - 15.0, 40.0, 30.0), 14.0, false, grey(), Al::R) }
                y += 44.0;
            }
            if s.on("px_net") {
                let (a, b) = n.net.unwrap_or((0.0, 0.0));
                p.text(&format!("\u{2193} {}", bytes(a)), rect(M - 4.0, y - 20.0, 130.0, 28.0), 13.5, false, grey(), Al::L);
                p.text(&format!("\u{2191} {}", bytes(b)), rect(r - 130.0, y - 20.0, 130.0, 28.0), 13.5, false, grey(), Al::R);
                y += 30.0;
            }
            if s.on("px_more") { for q in &n.disks {
                p.text(&format!("{}:", q.name), rect(M - 4.0, y - 18.0, 40.0, 28.0), 15.0, false, black(), Al::L);
                p.fill(rect(92.0, y - 9.0, 110.0, 10.0), 0.0, rgb(120, 104, 80, 0.2));
                brush(p, &mut d, 92.0, 202.0, y as f64 - 4.0, 11.0, if q.used >= 90.0 { red() } else { rgb(43, 39, 41, 1.0) }, (q.used as f64 / 100.0).clamp(0.04, 1.0), 7.0);
                p.text(&format!("{} free", bytes(q.free as f64)), rect(r - 104.0, y - 18.0, 104.0, 28.0), 13.0, false, grey(), Al::R);
                y += 34.0;
            } }
        }
        Kind::Sky => {
            title("The sky");
            let Some(Got::Here(k)) = v.air.as_ref().filter(|_| v.typing.is_none()) else {
                hot.push((0, h, 0));
                field(62.0, match v.air { Some(Got::NoCity) if !s.text("px_city").is_empty() => "City not found, click again", Some(Got::NoCity) | None => "Click and type your city", Some(Got::NoNet) => "No internet now", _ => "Looking at the sky..." });
                return hot;
            };
            let ball = |x: f32, y: f32, z: f32| p.fill(rect(x - z * 0.12, y - z * 0.12, z * 1.24, z * 1.24), z * 0.62, crate::stage::rgb(64, 74, 92, 0.9)); // the signs are made for a dark ground
            ball(M, 60.0, 40.0);
            sign(p, k.code, k.day, M, 60.0, 40.0);
            p.text(&format!("{}\u{b0}", k.now), rect(M + 58.0, 52.0, 90.0, 56.0), 34.0, false, black(), Al::L);
            p.text(v.place.split(',').next().unwrap_or(""), rect(r - 130.0, 56.0, 130.0, 26.0), 15.0, false, red(), Al::R);
            p.text(says(k.code, k.day), rect(r - 130.0, 80.0, 130.0, 24.0), 13.0, false, grey(), Al::R);
            let cw = (r - M) / 4.0;
            for (i, (code, a, b)) in k.days.iter().skip(1).take(4).enumerate() {
                let x = M + i as f32 * cw;
                p.text(DAY[(v.time.wDayOfWeek as usize + i + 1) % 7], rect(x, 118.0, cw, 24.0), 13.0, false, grey(), Al::C);
                ball(x + cw / 2.0 - 11.0, 146.0, 22.0);
                sign(p, *code, true, x + cw / 2.0 - 11.0, 146.0, 22.0);
                p.text(&format!("{a}\u{b0} {b}\u{b0}"), rect(x - 4.0, 172.0, cw + 8.0, 24.0), 13.0, false, black(), Al::C);
            }
            if let Some((up, down)) = k.sun.filter(|_| s.on("px_sun")) {
                let min = v.time.wHour as i32 * 60 + v.time.wMinute as i32;
                let light = (up..down).contains(&min);
                let f = if light { (min - up) as f32 / (down - up) as f32 } else { (min - down).rem_euclid(1440) as f32 / (1440 - down + up) as f32 };
                let clock = |m: i32| if s.on("w_24h") { format!("{}:{:02}", m / 60, m % 60) } else { format!("{}:{:02}", (m / 60 + 11) % 12 + 1, m % 60) };
                p.fill(rect(M, 206.0, r - M, 1.6), 0.0, black().a(0.5));
                p.fill(rect(M + (r - M) * f - 6.0, 201.0, 12.0, 12.0), 6.0, if light { red() } else { black() });
                let (a, b) = if light { (up, down) } else { (down, up) };
                p.text(&clock(a), rect(M, 212.0, 90.0, 24.0), 13.0, false, grey(), Al::L);
                p.text(&clock(b), rect(r - 90.0, 212.0, 90.0, 24.0), 13.0, false, grey(), Al::R);
            }
        }
        Kind::Games => {
            title("Most played");
            if v.games.is_empty() { p.text("Play something first", rect(M, TOP as f32 + 2.0, w, 28.0), 14.0, false, grey(), Al::L) }
            for (i, (game, min)) in v.games.iter().enumerate() {
                let y = TOP + i as i32 * ROW;
                p.fill(rect(M, y as f32 + 17.0, 14.0, 1.6), 0.0, grey());
                p.text(&crate::ar::raw(&game.name), rect(M + 22.0, y as f32 + 4.0, r - M - 22.0 - 60.0, 28.0), SIZE, false, black(), Al::L);
                p.text(&hours(*min), rect(r - 58.0, y as f32 + 4.0, 58.0, 28.0), 14.0, false, grey(), Al::R);
                hot.push((y, y + ROW, i));
            }
        }
        Kind::Todo => {
            title("Today");
            let mut y = TOP;
            for (i, l) in rows.iter().enumerate() {
                let (done, yf) = (v.tasks[i].0, y as f32);
                circle(yf + 18.0, black());
                for (j, x) in l.iter().enumerate() {
                    let t = yf + 4.0 + j as f32 * 22.0;
                    words(x, TEXT, t, ROOM, if done { grey() } else { black() });
                    if done {
                        let n = p.g().width(x, SIZE, false).min(ROOM);
                        let a = if arabic(x) { TEXT + ROOM - n + 2.0 } else { TEXT };
                        brush(p, &mut d, a as f64 - 6.0, (a + n) as f64 + if arabic(x) { 0.0 } else { 10.0 }, t as f64 + 15.0, 4.5, rgb(28, 25, 26, 0.85), 1.0, i as f64);
                    }
                }
                if done { seal(p, r - 10.0, yf + 18.0, 25.0) }
                let to = y + ROW + (l.len() as i32 - 1) * 22;
                hot.push((y, to, i));
                y = to;
            }
            if v.tasks.len() > rows.len() { p.text(&format!("and {} more", v.tasks.len() - rows.len()), rect(TEXT, y as f32, 200.0, 24.0), 13.5, false, grey(), Al::L); y += 26 }
            field(y as f32 + 4.0, "Write a new one");
            hot.push((y, h, usize::MAX));
        }
        Kind::Again => {
            title("Every few days");
            let mut y = TOP;
            if v.again.is_empty() { p.text("Gym 3 = every 3 days", rect(M, y as f32 + 4.0, w, 28.0), 14.0, false, grey(), Al::L); y += 40 }
            for (i, a) in v.again.iter().take(MOST).enumerate() {
                let (left, yf) = (a.left(v.day), y as f32);
                let c = if left <= 0 { red() } else { grey() };
                circle(yf + 16.0, if left <= 0 { red() } else { black() });
                if left > 0 { p.fill(rect(M + 4.0, yf + 12.0, 8.0, 8.0), 4.0, black()) }
                words(&a.name, TEXT, yf + 1.0, r - TEXT - 86.0, black());
                p.text(&a.says(v.day), rect(r - 84.0, yf + 1.0, 84.0, 28.0), 13.5, false, c, Al::R);
                p.fill(rect(TEXT, yf + 32.0, r - TEXT, 2.0), 0.0, rgb(120, 104, 80, 0.2));
                p.fill(rect(TEXT, yf + 32.0, (r - TEXT) * (1.0 - left as f32 / a.every as f32).clamp(0.0, 1.0), 2.0), 0.0, c);
                hot.push((y, y + 40, i));
                y += 40;
            }
            field(y as f32 + 4.0, "New, and after how many days");
            hot.push((y, h, usize::MAX));
        }
        Kind::Fire | Kind::Disc | Kind::Dial => {}
    }
    hot
}
