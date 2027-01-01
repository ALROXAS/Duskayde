//! The same boxes in three more looks: STAINED (blue panes with a star), UPROAR (black shards, letters out of newspapers), GALAXY (dark glass).
use super::{gold::More, soft::{arabic, says, sign, Shown}, *};
use crate::{ink::round, panel::WHITE, uproar::{cut as letters, poly, star, BLACK, PAPER, RED}, stage::{glow, rgb, Path}};

pub const WIDE: i32 = 340;
const M: f32 = 34.0;
const ROW: i32 = 37;
const SIZE: f32 = 17.0;
const MIDDLE: f32 = WIDE as f32 / 2.0;
pub fn face(look: u8) -> &'static str { match look { PANE => "Palatino Linotype", SHARD => "Impact", _ => "Segoe UI Variable Display" } }
struct Skin { text: Color, dim: Color, main: Color, edge: Color, three: [Color; 3] }
fn skin(look: u8) -> Skin {
    match look {
        DUSK => { let c = crate::dusk::pal(); Skin { text: WHITE, dim: WHITE.a(0.64), main: c.a, edge: WHITE.a(0.5), three: [c.a, crate::notch::mix(c.b, WHITE, 0.25), crate::notch::mix(c.a, WHITE, 0.45)] } }
        PANE => Skin { text: hex(0xF3F6FF), dim: hex(0xA9B8F0), main: hex(0xFFE9A8), edge: hex(0x5D74CF), three: [hex(0x5FE08A), hex(0x5FB0FF), hex(0xFFC857)] },
        SHARD => Skin { text: PAPER, dim: hex(0xB9B4AB), main: RED, edge: PAPER, three: [RED, PAPER, PAPER] },
        _ => Skin { text: hex(0xF4F5FF), dim: hex(0x9FA9CF), main: hex(0xFFD9B8), edge: hex(0x8F9CCC), three: [hex(0xFFB98A), hex(0xA9B8FF), hex(0x7FD0FF)] },
    }
}
fn top(look: u8) -> i32 { match look { ORBIT | DUSK => 58, SHARD => 80, _ => 68 } }
/// A pane with a small gable in its middle, i from the edge
fn gable(x: f64, y: f64, w: f64, h: f64, i: f64) -> Path {
    let (r, m) = (13.0 - i, x + w / 2.0);
    let (l, t, q, b) = (x + i, y + i, x + w - i, y + h - i);
    let (up, top) = ((w / 6.0).min(56.0), (h * 0.2).min(14.0));
    let mut f = Path::default();
    f.go(l + r, t).to(m - up, t).bow(m - up * 0.3, t, m, t - top).bow(m + up * 0.3, t, m + up, t).to(q - r, t).bow(q, t, q, t + r).to(q, b - r).bow(q, b, q - r, b).to(l + r, b).bow(l, b, l, b - r).to(l, t + r).bow(l, t, l + r, t);
    f
}
pub unsafe fn pane(p: &Pen, x: f64, y: f64, w: f64, h: f64, solid: f32) {
    let (a, b) = (gable(x, y, w, h, 1.5), gable(x, y, w, h, 5.0));
    p.polys(&a.l, (0.0, y as f32 - 12.0), (0.0, (y + h) as f32), &[(0.0, rgb(38, 58, 150, 0.92 * solid as f64)), (1.0, rgb(10, 14, 54, 0.95 * solid as f64))]);
    p.line(&a.l[0], 2.6, hex(0xDFE6FF));
    p.line(&b.l[0], 1.0, hex(0x5D74CF));
    star(p, x + w / 2.0, y + 2.0, (h * 0.2).min(8.0), 6, 0.3, 0.0, hex(0xFFE9A8));
    if h > 60.0 { for (a, b, c) in [(15.0, 15.0, 0xF07088), (w - 15.0, 15.0, 0xFFC857), (15.0, h - 15.0, 0x5FD39A), (w - 15.0, h - 15.0, 0x5FB0F0)] { round(p, x + a, y + b, 3.4, hex(c)) } }
}
pub unsafe fn glass(p: &Pen, r: Rect, rad: f32, solid: f32) {
    p.gradient(r, rad, (0.0, r.t), (0.0, r.b), &[(0.0, rgb(30, 34, 70, 0.72 * solid as f64)), (1.0, rgb(6, 8, 22, 0.86 * solid as f64))]);
    p.edge(r, rad, (r.l, 0.0), (r.r, 0.0), &[(0.0, rgb(255, 214, 180, 0.75)), (0.5, rgb(150, 165, 230, 0.22)), (1.0, rgb(120, 180, 255, 0.55))], 1.3);
}
/// A black shard with a white edge; no two of them are alike
unsafe fn shard(p: &Pen, w: f64, h: f64, n: usize, solid: f32) {
    let l: [f64; 10] = match n % 3 {
        0 => [4.0, 26.0, w - 34.0, 4.0, w - 12.0, h - 32.0, w * 0.5, h - 12.0, 28.0, h - 24.0],
        1 => [12.0, 8.0, w - 28.0, 5.0, w - 12.0, h - 28.0, w * 0.3, h - 12.0, 4.0, h - 34.0],
        _ => [4.0, 26.0, w - 24.0, 4.0, w - 12.0, h - 26.0, w * 0.6, h - 12.0, 18.0, h - 30.0],
    };
    let under: Vec<f64> = l.iter().map(|v| v + 7.0).collect();
    poly(p, &under, BLACK.a(solid), None);
    poly(p, &l, BLACK.a(solid.max(0.25)), Some((PAPER, 4.0)));
}
/// Two lines at most
unsafe fn split(g: &Gfx, s: &str, w: f32) -> Vec<String> {
    if g.width(s, SIZE, false) <= w { return vec![crate::ar::raw(s)]; }
    let mut a = String::new();
    for x in s.split(' ') { let n = if a.is_empty() { x.to_string() } else { format!("{a} {x}") }; if g.width(&n, SIZE, false) > w { break; } a = n }
    if a.is_empty() { return vec![crate::ar::raw(s)]; }
    vec![crate::ar::raw(&a), crate::ar::raw(s[a.len()..].trim_start())]
}
fn tall(look: u8, s: &str) -> String { if look == SHARD { s.to_uppercase() } else { s.into() } }
const TEXT: f32 = M + 32.0;
const ROOM: f32 = WIDE as f32 - TEXT - M - 14.0;
/// Where the readings begin and how far apart they are
fn first(look: u8) -> (i32, i32) { match look { PANE => (262, 0), SHARD => (102, 40), _ => (74, 36) } }
pub unsafe fn high(g: &Gfx, s: &Store, v: &Shown, m: &More, look: u8) -> (i32, Vec<Vec<String>>) {
    g.face.set(face(look));
    let rows: Vec<Vec<String>> = if v.kind == Kind::Todo { v.tasks.iter().take(MOST).map(|t| split(g, &tall(look, &t.1), ROOM)).collect() } else { vec![] };
    g.face.set("");
    let end = if look == SHARD { 30 } else { 16 };
    let h = match v.kind {
        Kind::Time => match look { PANE => 162, SHARD => 196, DUSK => 168, _ => 158 },
        Kind::Pc => { let (a, b) = first(look); a + 3 * b + if look == PANE { if s.on("w_temps") { 66 } else { 46 } } else { 0 } + if s.on("px_net") { 28 } else { 0 } + if s.on("px_more") { m.now.disks.len() as i32 * 34 } else { 0 } + end - 8 }
        Kind::Sky => match v.air { Some(Got::Here(k)) if v.typing.is_none() => 136 + top(look) + if s.on("px_sun") && k.sun.is_some() { 42 } else { 0 } + end, _ => 48 + top(look) + end },
        Kind::Games => top(look) + v.games.len().max(1) as i32 * ROW + end,
        Kind::Todo => top(look) + rows.iter().map(|r| ROW + (r.len() as i32 - 1) * 21).sum::<i32>() + (v.tasks.len() > MOST) as i32 * 26 + 34 + end,
        Kind::Again => top(look) + v.again.len().clamp(1, MOST) as i32 * 40 + 34 + end,
        Kind::Fire => 100, Kind::Dial => 0, Kind::Disc => disc::room(look).2,
    };
    (h, rows)
}
/// Draws it; back comes what can be clicked: from, to, which one
#[allow(clippy::too_many_arguments)]
pub unsafe fn draw(p: &Pen, s: &Store, v: &Shown, more: &More, rows: &[Vec<String>], h: i32, look: u8) -> Vec<(i32, i32, usize)> {
    let (w, r, hf) = (WIDE as f32, WIDE as f32 - M, h as f32);
    let k = skin(look);
    let solid = 1.0 - s.clear("w_scene");
    let mut hot = vec![];
    match look {
        PANE => { let y = if v.kind == Kind::Pc { 254.0 } else { 18.0 }; pane(p, 2.0, y, w as f64 - 4.0, hf as f64 - y - 2.0, solid) }
        SHARD => shard(p, w as f64, hf as f64, v.kind as usize, solid),
        DUSK => crate::dusk::glass(p, rect(0.0, 0.0, w, hf), 30.0, 11.0, 1.4, solid),
        _ => if v.kind != Kind::Time { glass(p, rect(1.0, 1.0, w - 2.0, hf - 2.0), 14.0, solid) },
    }
    let title = |a: &str, b: &str, c: &str| match look {
        PANE => p.text(a, rect(0.0, 32.0, w, 28.0), 18.0, true, k.main, Al::C),
        SHARD => { letters(p, b, M as f64 - 2.0, 61.0, 32.0, 21 + v.kind as u64 * 6, Al::L); }
        DUSK => p.text(match v.kind { Kind::Games => "TOP GAMES", Kind::Todo => "TO DO", Kind::Again => "REPEAT", Kind::Sky => "SKY", _ => "SYSTEM" }, rect(M - 6.0, 18.0, 250.0, 24.0), 13.0, true, k.dim, Al::L),
        _ => p.text(&c.to_uppercase(), rect(M - 6.0, 18.0, 250.0, 24.0), 13.0, true, k.main, Al::L),
    };
    let words = |t: &str, x: f32, y: f32, w: f32, c: Color| p.text(&tall(look, t), rect(x, y, w, 28.0), SIZE, false, c, if arabic(t) { Al::R } else { Al::L });
    let small = |t: &str, x: f32, y: f32, w: f32, c: Color, al: Al| p.text(&tall(look, t), rect(x, y, w, 26.0), 14.0, false, c, al);
    // what you type; its end stays in sight
    let field = |y: f32, hint: &str| {
        let Some(x) = &v.typing else { p.fill(rect(M + 2.0, y + 12.0, 12.0, 2.0), 1.0, k.main); return small(hint, TEXT, y, r - TEXT, k.dim, Al::L) };
        p.fill(rect(M - 4.0, y + 27.0, r - M + 8.0, 2.0), 0.0, k.main);
        let c: Vec<char> = x.chars().collect();
        words(&c[c.len().saturating_sub(26)..].iter().collect::<String>(), M, y, r - M, k.text)
    };
    let bar = |i: usize, y: f32, x: f32, w: f32, part: f32, c: Color| match look {
        SHARD => { let (x, y, w, v) = (x as f64, y as f64, w as f64, part as f64); poly(p, &[x + 6.0, y - 10.0, x + w + 6.0, y - 13.0, x + w, y + 9.0, x, y + 10.0], hex(0x3A3A3D), None); if v > 0.02 { poly(p, &[x + 6.0, y - 10.0, x + 6.0 + w * v, y - 10.0 - 3.0 * v, x + w * v, y + 10.0 - v, x, y + 10.0], if v > 0.8 { hex(0xFFD21F) } else if i == 0 { RED } else { PAPER }, None) } }
        DUSK => { let e = (w * part).max(5.6); p.fill(rect(x, y - 2.8, w, 5.6), 2.8, WHITE.a(0.16)); p.gradient(rect(x, y - 2.8, e, 5.6), 2.8, (x, 0.0), (x + e, 0.0), &[(0.0, crate::dusk::pal().b), (1.0, c)]) }
        PANE => { p.fill(rect(x, y - 4.0, w, 8.0), 4.0, WHITE.a(0.14)); p.fill(rect(x, y - 4.0, (w * part).max(8.0), 8.0), 4.0, c) }
        _ => { let e = x + w * part; p.fill(rect(x, y - 1.0, w, 2.0), 1.0, rgb(170, 185, 240, 0.18)); p.gradient(rect(x, y - 1.5, w * part, 3.0), 1.5, (x, 0.0), (e.max(x + 1.0), 0.0), &[(0.0, WHITE.a(0.05)), (1.0, c)]); glow(p, e as f64, y as f64, 16.0, rgb(255, 236, 214, 1.0), 0.9); round(p, e as f64, y as f64, 3.0, WHITE) }
    };
    match v.kind {
        Kind::Time => {
            let t = &v.time;
            let full = s.on("w_24h");
            let time = if full { format!("{:02}:{:02}", t.wHour, t.wMinute) } else { format!("{}:{:02}", (t.wHour + 11) % 12 + 1, t.wMinute) };
            const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
            let date = format!("{}, {} {}", DAYS[t.wDayOfWeek as usize % 7], t.wDay, MONTH[(t.wMonth as usize + 11) % 12]);
            let under = if more.playing.is_empty() { &date } else { more.playing };
            let half = if t.wHour < 12 { "am" } else { "pm" };
            let extra = |x: f32, y: f32, c: Color| {
                if s.on("w_seconds") { small(&format!("{:02}", t.wSecond), x, y, 40.0, c, Al::L) }
                if !full { small(half, x, y + 24.0, 40.0, k.dim, Al::L) }
            };
            match look {
                PANE => {
                    p.text(&time, rect(0.0, 34.0, w, 72.0), 56.0, false, k.text, Al::C);
                    extra(MIDDLE + p.g().width(&time, 56.0, false) / 2.0 + 6.0, 42.0, k.main);
                    p.text(under, rect(M, 112.0, r - M, 28.0), 17.0, false, k.dim, Al::C);
                }
                SHARD => {
                    let n = letters(p, &time, 30.0, 108.0, 74.0, 3 + t.wMinute as u64 % 3, Al::L);
                    extra(36.0 + n as f32, 52.0, RED);
                    p.turned(32.0, 150.0, -0.035, || { poly(p, &[-6.0, -22.0, 256.0, -22.0, 266.0, 8.0, 2.0, 10.0], RED, None); p.text(&under.to_uppercase(), rect(8.0, -21.0, 244.0, 29.0), 20.0, false, PAPER, Al::L) });
                }
                DUSK => { // with something beside it the numbers are smaller
                    let side = s.on("w_seconds") || !full;
                    let (size, x) = if side { (86.0, MIDDLE - 18.0) } else { (104.0, MIDDLE) };
                    crate::dusk::digits(p, &time, x, 106.0, size, Al::C);
                    if side { extra(x + p.g().width_in("Bahnschrift", &time, size, true) / 2.0 + 9.0, if s.on("w_seconds") && !full { 50.0 } else if full { 76.0 } else { 52.0 }, k.main) }
                    p.text(under, rect(18.0, 122.0, w - 36.0, 28.0), 18.0, false, k.dim, Al::C);
                }
                _ => {
                    let thin = "Segoe UI Variable Display|200";
                    p.edged(thin, &time, rect(8.0, 2.0, w, 104.0), 88.0, false, k.text, Al::L, 0.0, k.text);
                    extra(14.0 + p.g().width_in(thin, &time, 88.0, false), 22.0, k.main);
                    p.text(under, rect(14.0, 106.0, w - 20.0, 30.0), 19.0, false, k.main, Al::L);
                }
            }
        }
        Kind::Pc => {
            let n = more.now;
            let l = [("GPU", n.gpu, n.gpu_temp), ("CPU", n.cpu, n.cpu_temp), ("RAM", n.ram, None)];
            let num = |v: Option<f32>| v.map_or("--".to_string(), |v| format!("{v:.0}"));
            let part = |v: Option<f32>| v.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
            let c = |i: usize| if s.on("px_many") { k.three[i] } else { k.main };
            let (mut y, step) = first(look);
            if look != PANE { title("", "POWER", "System") }
            match look {
                PANE => {
                    let (x, cy) = (MIDDLE, 122.0);
                    for (i, rad) in [106.0f32, 80.0, 57.0].into_iter().enumerate() {
                        let arc = |f: f32| (0..=60).map(|j| { let a = (0.625 + 0.75 * f * j as f32 / 60.0) * std::f32::consts::TAU; [x + rad * a.sin(), cy - rad * a.cos()] }).collect::<Vec<_>>();
                        p.bent(&arc(1.0), 19.0, hex(0xDFE6FF));
                        p.bent(&arc(1.0), 16.0, hex(0x0E1448));
                        if part(l[i].1) > 0.005 { p.bent(&arc(part(l[i].1)), 13.0, c(i)) }
                    }
                    p.glow(rect(x - 44.0, cy - 44.0, 88.0, 88.0), &[(0.0, hex(0x4F6CE8)), (0.6, hex(0x24349C)), (0.97, hex(0x101858)), (1.0, hex(0x101858).a(0.0))]);
                    p.text(&num(n.gpu), rect(x - 44.0, cy - 26.0, 88.0, 50.0), 32.0, true, k.text, Al::C);
                    for (i, (name, v, t)) in l.into_iter().enumerate() {
                        let m = MIDDLE + (i as f32 - 1.0) * 96.0;
                        p.text(&format!("{name} {}%", num(v)), rect(m - 50.0, y as f32 + 12.0, 100.0, 26.0), 15.5, true, c(i), Al::C);
                        if let Some(t) = t.filter(|_| s.on("w_temps")) { p.text(&format!("{t:.0}\u{b0}"), rect(m - 50.0, y as f32 + 33.0, 100.0, 22.0), 14.0, false, k.dim, Al::C) }
                    }
                    y += if s.on("w_temps") { 78 } else { 58 };
                }
                _ => for (i, (name, v, t)) in l.into_iter().enumerate() {
                    let yf = y as f32;
                    let dx = if look == SHARD { i as f32 * 5.0 } else { 0.0 };
                    p.text(name, rect(M - 6.0 + dx, yf - 15.0, 56.0, 30.0), if look == SHARD { 22.0 } else { 15.0 }, false, if look == SHARD { k.text } else { k.dim }, Al::L);
                    bar(i, yf, 84.0 + dx, if look == SHARD { 132.0 } else { 140.0 }, part(v), c(i));
                    p.text(&num(v), rect(r - 82.0, yf - 16.0, 42.0, 32.0), if look == SHARD { 24.0 } else { 18.0 }, false, k.text, Al::R);
                    if let Some(t) = t.filter(|_| s.on("w_temps")) { small(&format!("{t:.0}\u{b0}"), r - 40.0, yf - 13.0, 40.0, k.dim, Al::R) }
                    y += step;
                },
            }
            if s.on("px_net") {
                let (a, b) = n.net.unwrap_or((0.0, 0.0));
                small(&format!("\u{2193} {}", bytes(a)), M - 6.0, y as f32 - 16.0, 130.0, k.dim, Al::L);
                small(&format!("\u{2191} {}", bytes(b)), r - 130.0, y as f32 - 16.0, 130.0, k.dim, Al::R);
                y += 28;
            }
            if s.on("px_more") { for q in &n.disks {
                let yf = y as f32 - 2.0;
                small(&format!("{}:", q.name), M - 6.0, yf - 13.0, 40.0, k.text, Al::L);
                bar(1, yf, 62.0, 118.0, (q.used / 100.0).clamp(0.02, 1.0), if q.used >= 90.0 { hex(0xFF6B6B) } else { k.three[1] });
                small(&format!("{} free", bytes(q.free as f64)), r - 108.0, yf - 13.0, 108.0, k.dim, Al::R);
                y += 34;
            } }
        }
        Kind::Sky => {
            title("The sky", "SKY", "Sky");
            let Some(Got::Here(q)) = v.air.as_ref().filter(|_| v.typing.is_none()) else {
                hot.push((0, h, 0));
                field(72.0, match v.air { Some(Got::NoCity) if !s.text("px_city").is_empty() => "City not found, click again", Some(Got::NoCity) | None => "Click and type your city", Some(Got::NoNet) => "No internet now", _ => "Looking at the sky..." });
                return hot;
            };
            let o = top(look) as f32 - 60.0;
            sign(p, q.code, q.day, M, 62.0 + o, 42.0);
            p.text(&format!("{}\u{b0}", q.now), rect(M + 54.0, 56.0 + o, 90.0, 54.0), 36.0, false, k.text, Al::L);
            small(v.place.split(',').next().unwrap_or(""), r - 130.0, 60.0 + o, 130.0, k.main, Al::R);
            small(says(q.code, q.day), r - 130.0, 84.0 + o, 130.0, k.dim, Al::R);
            let cw = (r - M) / 4.0;
            for (i, (code, a, b)) in q.days.iter().skip(1).take(4).enumerate() {
                let x = M + i as f32 * cw;
                small(DAY[(v.time.wDayOfWeek as usize + i + 1) % 7], x, 118.0 + o, cw, k.dim, Al::C);
                sign(p, *code, true, x + cw / 2.0 - 12.0, 143.0 + o, 24.0);
                small(&format!("{a}\u{b0} {b}\u{b0}"), x - 4.0, 168.0 + o, cw + 8.0, k.text, Al::C);
            }
            if let Some((up, down)) = q.sun.filter(|_| s.on("px_sun")) {
                let min = v.time.wHour as i32 * 60 + v.time.wMinute as i32;
                let light = (up..down).contains(&min);
                let f = if light { (min - up) as f32 / (down - up) as f32 } else { (min - down).rem_euclid(1440) as f32 / (1440 - down + up) as f32 };
                let clock = |m: i32| if s.on("w_24h") { format!("{}:{:02}", m / 60, m % 60) } else { format!("{}:{:02}", (m / 60 + 11) % 12 + 1, m % 60) };
                p.fill(rect(M, 205.0 + o, r - M, 1.6), 0.0, k.dim.a(0.4));
                let x = M + (r - M) * f;
                if look != SHARD { glow(p, x as f64, 206.0 + o as f64, 18.0, rgb(255, 214, 150, 1.0), 0.8) }
                round(p, x as f64, 206.0 + o as f64, 6.0, if light { hex(0xFFD166) } else { hex(0xD9DCF2) });
                let (a, b) = if light { (up, down) } else { (down, up) };
                small(&clock(a), M, 212.0 + o, 90.0, k.dim, Al::L);
                small(&clock(b), r - 90.0, 212.0 + o, 90.0, k.dim, Al::R);
            }
        }
        Kind::Games => {
            title("Memories", "BEST", "Distance travelled");
            if v.games.is_empty() { small("Play something first", M, top(look) as f32 + 2.0, r - M, k.dim, Al::L) }
            for (i, (game, min)) in v.games.iter().enumerate() {
                let y = top(look) + i as i32 * ROW;
                let yf = y as f32;
                let m = yf as f64 + 18.0;
                let big = |t: &str, z: f32, x: f32, w: f32, c: Color, al: Al| p.text(&tall(look, t), rect(x, yf + 2.0, w, 32.0), z, false, c, al);
                match look {
                    PANE => star(p, M as f64 + 4.0, m, 9.0, 5, 0.45, 0.0, [hex(0xFFC857), hex(0xE8ECFF), hex(0xE89A62)][i % 3]),
                    SHARD => big(&format!("#{}", i + 1), 23.0, M - 6.0, 40.0, RED, Al::L),
                    DUSK => crate::afterglow::sun(p, M as f64 + 2.0, m, [9.0, 8.0, 7.0][i % 3], k.main, crate::dusk::pal().b),
                    _ => { p.ring(M + 2.0, m as f32, [9.0, 7.0, 5.0][i % 3], 1.6, 1.0, k.three[i % 3]); round(p, M as f64 + 2.0, m, 2.0, WHITE) }
                }
                let t = hours(*min);
                let t = if look == ORBIT { t.replace('h', " light years").replace('m', " light minutes") } else { t };
                let side = p.g().width(&tall(look, &t), 14.0, false) + 8.0;
                big(&crate::ar::raw(&game.name), if look == SHARD { 20.0 } else { SIZE }, TEXT - 6.0, r - TEXT + 2.0 - side, k.text, Al::L);
                small(&t, r - side, yf + 5.0, side, k.dim, Al::R);
                hot.push((y, y + ROW, i));
            }
        }
        Kind::Todo => {
            title("Light the glass", "TO DO", "Tonight");
            let mut y = top(look);
            for (i, l) in rows.iter().enumerate() {
                let (done, yf) = (v.tasks[i].0, y as f32);
                let to = y + ROW + (l.len() as i32 - 1) * 21;
                let m = yf as f64 + 18.0;
                let x = M as f64 + 4.0;
                match look {
                    PANE => {
                        let c = [hex(0xFFC857), hex(0x5FB0F0), hex(0xB48CF0), hex(0x5FD39A)][i % 4];
                        round(p, x, m, 9.5, hex(0xDFE6FF));
                        round(p, x, m, 8.0, if done { c } else { hex(0x18205C) });
                        if !done { round(p, x, m, 8.0, c.a(0.28)) }
                        if done { star(p, r as f64 - 2.0, m, 8.0, 6, 0.3, 0.0, k.main) }
                    }
                    SHARD => {
                        let (a, b, e) = (yf as f64 + 2.0, to as f64 - 3.0, r as f64 + 2.0);
                        let d = [-1.5, 1.0, -1.0, 1.5][i % 4];
                        poly(p, &[x - 14.0, a + d, e, a - d, e - 6.0, b + d, x - 9.0, b - d], if done { hex(0x4A4A4E) } else { PAPER }, None);
                        poly(p, &[x - 5.0, m - 8.0, x + 12.0, m - 10.0, x + 11.0, m + 8.0, x - 6.0, m + 7.0], if done { RED } else { PAPER }, Some((if done { RED } else { BLACK }, 3.0)));
                    }
                    DUSK => { let b = rect(x as f32 - 11.0, m as f32 - 11.0, 22.0, 22.0); if done { p.fill(b, 8.0, k.main.a(0.48)) } else { p.stroke(rect(b.l + 1.0, b.t + 1.0, 20.0, 20.0), 7.0, k.edge, 2.0) } }
                    _ => {
                        if done { glow(p, x, m, 20.0, rgb(255, 205, 160, 1.0), 0.8); round(p, x, m, 3.6, WHITE) }
                        p.ring(x as f32, m as f32, 8.0, 1.5, 1.0, if done { k.main } else { k.edge });
                    }
                }
                let c = if look == SHARD { if done { hex(0xA5A5AA) } else { BLACK } } else if done { if look == DUSK { WHITE.a(0.48) } else { k.dim } } else { k.text };
                for (j, q) in l.iter().enumerate() {
                    let t = yf + 4.0 + j as f32 * 21.0;
                    words(q, TEXT, t, ROOM, c);
                    if done && look == SHARD { let n = p.g().width(q, SIZE, false).min(ROOM); let a = if arabic(q) { TEXT + ROOM - n } else { TEXT }; p.line(&[[a - 5.0, t + 17.0], [a + n + 6.0, t + 11.0]], 5.0, RED) }
                }
                hot.push((y, to, i));
                y = to;
            }
            if v.tasks.len() > rows.len() { small(&format!("and {} more", v.tasks.len() - rows.len()), TEXT, y as f32, 200.0, k.dim, Al::L); y += 26 }
            field(y as f32 + 4.0, "A new one");
            hot.push((y, h, usize::MAX));
        }
        Kind::Again => {
            title("Again and again", "REPEAT", "Orbits");
            let mut y = top(look);
            if v.again.is_empty() { small("Gym 3 = every 3 days", M, y as f32 + 4.0, r - M, k.dim, Al::L); y += 40 }
            for (i, a) in v.again.iter().take(MOST).enumerate() {
                let (left, yf) = (a.left(v.day), y as f32);
                let c = if left < 0 { hex(0xFF6B6B) } else if left == 0 { k.main } else { k.dim };
                let (x, m) = (M as f64 + 4.0, yf as f64 + 16.0);
                match look { SHARD => poly(p, &[x - 6.0, m - 8.0, x + 11.0, m - 10.0, x + 10.0, m + 8.0, x - 7.0, m + 7.0], if left > 0 { PAPER } else { RED }, Some((PAPER, 2.5))), _ => { p.ring(x as f32, m as f32, 8.0, 1.6, 1.0, c); if left > 0 { round(p, x, m, 4.0, k.three[1]) } } }
                words(&a.name, TEXT, yf + 1.0, r - TEXT - 86.0, k.text);
                small(&a.says(v.day), r - 84.0, yf + 2.0, 84.0, c, Al::R);
                p.fill(rect(TEXT, yf + 32.0, r - TEXT, 2.0), 1.0, WHITE.a(0.14));
                p.fill(rect(TEXT, yf + 32.0, (r - TEXT) * (1.0 - left as f32 / a.every as f32).clamp(0.0, 1.0), 2.0), 1.0, c);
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
