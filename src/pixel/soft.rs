//! The same boxes in the look of DUSKAYDE: round, soft, in the letters of the clock beside them. What they do is the same, only the drawing is here.
use super::*;

pub const WIDE: i32 = 300;
const M: f32 = 18.0; // room at the sides
const TOP: i32 = 46; // where the rows begin
const WHITE: Color = Color(1.0, 1.0, 1.0, 1.0);
const LINE: f32 = 13.5;

/// All a box shows
pub struct Shown<'a> { pub kind: Kind, pub air: &'a Option<Got>, pub games: &'a [(App, f64)], pub tasks: &'a [(bool, String)], pub again: &'a [Again], pub day: i64, pub typing: Option<String>, pub time: SYSTEMTIME, pub place: String }

pub fn arabic(s: &str) -> bool { s.chars().any(|c| ('\u{590}'..'\u{900}').contains(&c)) }
/// In up to two lines; what is too long for them ends in dots
unsafe fn split(g: &Gfx, s: &str, w: f32) -> Vec<String> {
    if g.width(s, LINE, false) <= w { return vec![crate::ar::raw(s)]; }
    let mut a = String::new();
    for x in s.split(' ') { let n = if a.is_empty() { x.to_string() } else { format!("{a} {x}") }; if g.width(&n, LINE, false) > w { break; } a = n }
    if a.is_empty() { return vec![crate::ar::raw(s)]; }
    vec![crate::ar::raw(&a), crate::ar::raw(s[a.len()..].trim_start())]
}
pub fn says(code: i32, day: bool) -> &'static str {
    match code { 0 | 1 => if day { "Sunny" } else { "Clear" }, 2 => "Some clouds", 45 | 48 => "Fog", 51..=67 | 80..=82 => "Rain", 71..=77 | 85 | 86 => "Snow", 95..=99 => "Storm", _ => "Cloudy" }
}
/// The sky as a small picture, z wide and high
pub unsafe fn sign(p: &Pen, code: i32, day: bool, x: f32, y: f32, z: f32) {
    let k = z / 24.0;
    let r = |a: f32, b: f32, w: f32, h: f32| rect(x + a * k, y + b * k, w * k, h * k);
    let (yellow, moon, white, blue) = (hex(0xFFC83D), hex(0xD9DCF2), hex(0xEEF0FA), hex(0x5FB4FF));
    let sun = |cx: f32, cy: f32, s: f32| {
        p.glow(r(cx - s * 2.4, cy - s * 2.4, s * 4.8, s * 4.8), &[(0.0, yellow.a(0.45)), (1.0, yellow.a(0.0))]);
        for i in 0..8 { let (b, a) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos(); p.line(&[[x + (cx + a * s * 1.4) * k, y + (cy + b * s * 1.4) * k], [x + (cx + a * s * 1.9) * k, y + (cy + b * s * 1.9) * k]], 1.7 * k, yellow) }
        p.fill(r(cx - s, cy - s, s * 2.0, s * 2.0), s * k, yellow);
    };
    // a circle, and what a second one beside it leaves of it
    let half = |cx: f32, cy: f32, s: f32| {
        let mut l: Vec<[f32; 2]> = (0..=32).map(|i| { let a = (40.0 + 280.0 * i as f32 / 32.0f32).to_radians(); [x + (cx + s * a.cos()) * k, y + (cy + s * a.sin()) * k] }).collect();
        let (e, m) = (s * 40f32.to_radians().sin(), s * 40f32.to_radians().cos());
        let far = m + 0.45 * s; // the middle of the second one
        let (q, v) = ((e * e + 0.45 * s * 0.45 * s).sqrt(), e.atan2(0.45 * s));
        l.extend((0..=24).map(|i| { let a = std::f32::consts::PI + v - 2.0 * v * i as f32 / 24.0; [x + (cx + far + q * a.cos()) * k, y + (cy - q * a.sin()) * k] }).rev());
        p.polys(&[l], (x, y), (x, y + z), &[(0.0, moon), (1.0, moon)]);
    };
    let cloud = |dy: f32, c: Color| {
        p.fill(r(3.0, 9.5 + dy, 18.0, 8.0), 4.0 * k, c);
        p.fill(r(5.0, 6.5 + dy, 8.5, 8.5), 4.25 * k, c);
        p.fill(r(9.5, 4.0 + dy, 10.0, 10.0), 5.0 * k, c);
    };
    let drops = |c: Color| for (a, b) in [(6.5, 18.5), (11.5, 19.5), (16.5, 18.5)] { p.line(&[[x + (a + 1.0) * k, y + b * k], [x + (a - 0.6) * k, y + (b + 3.6) * k]], 1.8 * k, c) };
    match code {
        0 | 1 => if day { sun(12.0, 12.0, 5.0) } else { half(12.5, 12.0, 8.0) },
        2 => { if day { sun(8.0, 8.0, 4.0) } else { half(8.0, 8.0, 5.5) } cloud(3.0, white) }
        45 | 48 => for (i, (a, w)) in [(4.0, 14.0), (2.0, 19.0), (5.0, 16.0), (3.0, 12.0)].into_iter().enumerate() { p.fill(r(a, 5.0 + i as f32 * 4.0, w, 2.0), k, white.a(0.9 - i as f32 * 0.12)) },
        51..=67 | 80..=82 => { cloud(-1.0, white); drops(blue) }
        71..=77 | 85 | 86 => { cloud(-1.0, white); for (a, b) in [(6.0, 18.5), (11.0, 20.5), (16.0, 18.5)] { p.fill(r(a, b, 2.6, 2.6), 1.3 * k, WHITE) } }
        95..=99 => { cloud(-1.0, hex(0xC9CEE2)); let l = [[13.5, 13.5], [8.8, 19.0], [11.8, 19.0], [10.0, 23.6], [15.4, 17.4], [12.3, 17.4], [14.6, 13.5]].map(|q: [f32; 2]| [x + q[0] * k, y + q[1] * k]).to_vec(); p.polys(&[l], (x, y), (x, y + z), &[(0.0, yellow), (1.0, yellow)]) }
        _ => cloud(1.0, white),
    }
}
/// How high, and the lines of the tasks
pub unsafe fn high(g: &Gfx, s: &Store, v: &Shown) -> (i32, Vec<Vec<String>>) {
    let rows: Vec<Vec<String>> = if v.kind == Kind::Todo { v.tasks.iter().take(MOST).map(|t| split(g, &t.1, WIDE as f32 - M * 2.0 - 26.0)).collect() } else { vec![] };
    let h = match v.kind {
        Kind::Sky => match v.air { Some(Got::Here(k)) if v.typing.is_none() => 184 + if s.on("px_sun") && k.sun.is_some() { 38 } else { 0 }, _ => 84 },
        Kind::Games => TOP + v.games.len().max(1) as i32 * 34 + 8,
        Kind::Todo => TOP + rows.iter().map(|r| 28 + (r.len() as i32 - 1) * 18).sum::<i32>() + (v.tasks.len() > MOST) as i32 * 24 + 34,
        Kind::Again => TOP + v.again.len().clamp(1, MOST) as i32 * 34 + 34,
        Kind::Disc => disc::HIGH,
        _ => 60,
    };
    (h, rows)
}
/// Draws it. Back comes what can be clicked: from, to, which one
pub unsafe fn draw(p: &Pen, s: &Store, t: Theme, v: &Shown, rows: &[Vec<String>], h: i32) -> Vec<(i32, i32, usize)> {
    let (w, hf) = (WIDE as f32, h as f32);
    let (r, full) = (w - M, w - M * 2.0);
    let solid = 1.0 - s.clear("w_scene");
    let mut hot = vec![];
    p.fill(rect(0.0, 0.0, w, hf), 0.0, t.bg.a(0.93 * solid));
    p.gradient(rect(0.0, 0.0, w, hf), 0.0, (0.0, 0.0), (w, hf), &[(0.0, t.red.a(0.15 * solid)), (0.55, t.red.a(0.02 * solid)), (1.0, t.steel.a(0.13 * solid))]);
    p.gradient(rect(0.0, 0.0, w, 3.0), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, t.steel), (1.0, t.red)]);
    p.stroke(rect(0.0, 0.0, w, hf), 14.0, WHITE.a(0.09), 1.0);
    let head = |icon: char, name: &str, right: &str| {
        p.icon(icon, rect(M - 3.0, 14.0, 20.0, 20.0), 14.0, t.red);
        p.text(name, rect(M + 24.0, 13.0, 160.0, 22.0), 13.0, true, t.text, Al::L);
        p.text(right, rect(r - 90.0, 13.0, 90.0, 22.0), 13.0, true, t.steel, Al::R);
    };
    let bar = |y: f32, v: f32, a: Color, b: Color| {
        p.fill(rect(M, y, full, 4.0), 2.0, WHITE.a(0.10));
        if v > 0.0 { p.gradient(rect(M, y, (full * v.min(1.0)).max(4.0), 4.0), 2.0, (M, 0.0), (r, 0.0), &[(0.0, a), (1.0, b)]) }
    };
    let words = |s: &str, x: f32, y: f32, w: f32, c: Color| p.text(s, rect(x, y, w, 20.0), LINE, false, c, if arabic(s) { Al::R } else { Al::L });
    // what you type; its end stays in sight
    let field = |y: f32, hint: &str| {
        let Some(x) = &v.typing else {
            p.fill(rect(M, y + 1.0, 18.0, 18.0), 6.0, WHITE.a(0.08));
            p.text("+", rect(M, y - 0.5, 18.0, 19.0), 14.0, true, t.dim, Al::C);
            return p.text(hint, rect(M + 26.0, y, full - 26.0, 20.0), LINE, false, t.dim, Al::L);
        };
        p.fill(rect(M - 6.0, y - 4.0, full + 12.0, 28.0), 8.0, WHITE.a(0.07));
        p.stroke(rect(M - 6.0, y - 4.0, full + 12.0, 28.0), 8.0, t.red.a(0.8), 1.0);
        let c: Vec<char> = x.chars().collect();
        words(&c[c.len().saturating_sub(34)..].iter().collect::<String>(), M + 4.0, y, full - 8.0, t.text)
    };
    match v.kind {
        Kind::Sky => {
            let Some(Got::Here(k)) = v.air.as_ref().filter(|_| v.typing.is_none()) else {
                head('\u{E753}', "WEATHER", "");
                hot.push((0, h, 0));
                field(48.0, match v.air { Some(Got::NoCity) if !s.text("px_city").is_empty() => "City not found, click and try again", Some(Got::NoCity) | None => "Click and type your city", Some(Got::NoNet) => "No internet now, it tries again", _ => "Looking at the sky..." });
                return hot;
            };
            sign(p, k.code, k.day, M - 2.0, 18.0, 52.0);
            p.text(&format!("{}\u{b0}", k.now), rect(M + 62.0, 13.0, 110.0, 48.0), 38.0, true, t.text, Al::L);
            p.text(says(k.code, k.day), rect(M + 63.0, 59.0, 110.0, 18.0), 13.0, false, t.steel, Al::L);
            p.text(v.place.split(',').next().unwrap_or(""), rect(r - 104.0, 20.0, 104.0, 20.0), 13.0, true, t.text, Al::R);
            if let Some((_, a, b)) = k.days.first() { p.text(&format!("{a}\u{b0} / {b}\u{b0}"), rect(r - 104.0, 40.0, 104.0, 18.0), 12.5, false, t.dim, Al::R) }
            p.fill(rect(M, 88.0, full, 1.0), 0.0, WHITE.a(0.09));
            let cw = full / 4.0;
            for (i, (code, a, b)) in k.days.iter().skip(1).take(4).enumerate() { // the next four days: today stands above
                let x = M + i as f32 * cw;
                p.text(DAY[(v.time.wDayOfWeek as usize + i + 1) % 7], rect(x, 97.0, cw, 18.0), 12.5, false, t.dim, Al::C);
                sign(p, *code, true, x + cw / 2.0 - 13.0, 117.0, 26.0);
                p.text(&format!("{a}\u{b0}"), rect(x, 146.0, cw / 2.0, 18.0), 12.5, true, t.text, Al::R);
                p.text(&format!("{b}\u{b0}"), rect(x + cw / 2.0 + 5.0, 146.0, cw / 2.0, 18.0), 12.5, false, t.dim, Al::L);
            }
            if let Some((up, down)) = k.sun.filter(|_| s.on("px_sun")) {
                let min = v.time.wHour as i32 * 60 + v.time.wMinute as i32;
                let light = (up..down).contains(&min);
                let f = if light { (min - up) as f32 / (down - up) as f32 } else { (min - down).rem_euclid(1440) as f32 / (1440 - down + up) as f32 };
                let clock = |m: i32| if s.on("w_24h") { format!("{}:{:02}", m / 60, m % 60) } else { format!("{}:{:02} {}", (m / 60 + 11) % 12 + 1, m % 60, if m < 720 { "AM" } else { "PM" }) };
                bar(180.0, f, t.steel, t.red);
                let c = if light { hex(0xFFC83D) } else { hex(0xD9DCF2) };
                let x = M + full * f;
                p.glow(rect(x - 14.0, 168.0, 28.0, 28.0), &[(0.0, c.a(0.5)), (1.0, c.a(0.0))]);
                p.fill(rect(x - 6.0, 176.0, 12.0, 12.0), 6.0, c);
                let (a, b) = if light { (("Sunrise", up), ("Sunset", down)) } else { (("Sunset", down), ("Sunrise", up)) };
                p.text(&format!("{} {}", a.0, clock(a.1)), rect(M, 194.0, 130.0, 18.0), 12.0, false, t.dim, Al::L);
                p.text(&format!("{} {}", b.0, clock(b.1)), rect(r - 130.0, 194.0, 130.0, 18.0), 12.0, false, t.dim, Al::R);
            }
        }
        Kind::Games => {
            head('\u{E7FC}', "TOP GAMES", "");
            if v.games.is_empty() { p.text("Play something first", rect(M, TOP as f32, full, 20.0), LINE, false, t.dim, Al::L) }
            let most = v.games.first().map_or(1.0, |g| g.1.max(1.0));
            for (i, (game, min)) in v.games.iter().enumerate() {
                let y = TOP + i as i32 * 34;
                let yf = y as f32;
                let c = if s.on("px_many") { hex([0xFFC45A, 0xBEC4D8, 0xCE8260][i % 3]) } else if i % 2 == 0 { t.red } else { t.steel };
                p.fill(rect(M, yf, 20.0, 20.0), 10.0, c);
                p.text(&(i + 1).to_string(), rect(M, yf - 0.5, 20.0, 20.0), 12.0, true, Color(t.bg.0, t.bg.1, t.bg.2, 1.0), Al::C);
                p.text(&crate::ar::raw(&game.name), rect(M + 29.0, yf, full - 29.0 - 52.0, 20.0), LINE, true, t.text, Al::L);
                p.text(&hours(*min), rect(r - 50.0, yf, 50.0, 20.0), 13.0, false, t.steel, Al::R);
                bar(yf + 24.0, (*min / most) as f32, t.steel, t.red);
                hot.push((y - 4, y + 30, i));
            }
        }
        Kind::Todo => {
            head('\u{E73A}', "TO DO", &format!("{} / {}", v.tasks.iter().filter(|x| x.0).count(), v.tasks.len()));
            let mut y = TOP;
            for (i, l) in rows.iter().enumerate() {
                let (done, yf) = (v.tasks[i].0, y as f32);
                let b = rect(M, yf + 1.0, 18.0, 18.0);
                if done { p.fill(b, 6.0, t.red); p.icon('\u{E73E}', b, 11.0, WHITE) } else { p.fill(b, 6.0, WHITE.a(0.05)); p.stroke(b, 6.0, t.steel.a(0.8), 1.4) }
                for (j, x) in l.iter().enumerate() { words(x, M + 26.0, yf + j as f32 * 18.0, full - 26.0, if done { t.dim } else { t.text }) }
                let to = y + 28 + (l.len() as i32 - 1) * 18;
                hot.push((y - 4, to - 4, i));
                y = to;
            }
            if v.tasks.len() > rows.len() { p.text(&format!("and {} more", v.tasks.len() - rows.len()), rect(M + 26.0, y as f32, full, 20.0), 12.5, false, t.dim, Al::L); y += 24 }
            field(y as f32, "New task");
            hot.push((y - 4, h, usize::MAX));
        }
        Kind::Again => {
            head('\u{E8EE}', "REPEAT", &match v.again.iter().filter(|a| a.left(v.day) <= 0).count() { 0 if v.again.is_empty() => String::new(), 0 => "all done".to_string(), n => format!("{n} to do") });
            let mut y = TOP;
            if v.again.is_empty() { p.text("Gym 3 = every 3 days", rect(M, y as f32, full, 20.0), LINE, false, t.dim, Al::L); y += 34 }
            for (i, a) in v.again.iter().take(MOST).enumerate() {
                let (left, yf) = (a.left(v.day), y as f32);
                let c = if left < 0 { t.red } else if left == 0 { hex(0xFFC83D) } else { t.steel };
                words(&a.name, M, yf, full - 84.0, t.text);
                p.text(&a.says(v.day), rect(r - 82.0, yf, 82.0, 20.0), 12.5, left <= 0, if left > 0 { t.dim } else { c }, Al::R);
                bar(yf + 23.0, 1.0 - left as f32 / a.every as f32, c, c);
                hot.push((y - 4, y + 30, i));
                y += 34;
            }
            field(y as f32, "New, and after how many days");
            hot.push((y - 4, h, usize::MAX));
        }
        _ => {}
    }
    hot
}
/// The first time: the highest free place under each other at the right side of the screen, then the next column; never over what lies there already
pub fn free(w: i32, h: i32, gap: i32, screen: (i32, i32), taken: &[RECT]) -> (i32, i32) {
    let mut x = screen.0 - gap - w;
    while x >= gap {
        let mut y = gap;
        while let Some(o) = taken.iter().find(|o| o.left < x + w + gap / 2 && o.right > x - gap / 2 && o.top < y + h + gap / 2 && o.bottom > y - gap / 2) { y = o.bottom + gap }
        if y + h + gap * 4 <= screen.1 { return (x, y); } // over the taskbar
        x -= w + gap;
    }
    (screen.0 - gap - w, gap)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_free_place() {
        let r = |l, t, w, h| RECT { left: l, top: t, right: l + w, bottom: t + h };
        assert_eq!(free(300, 200, 20, (2560, 1440), &[]), (2240, 20));
        assert_eq!(free(300, 200, 20, (2560, 1440), &[r(2200, 20, 340, 370)]), (2240, 410)); // under the clock
        let mut all = vec![r(2200, 20, 340, 370), r(60, 60, 820, 1200)];
        for _ in 0..8 { let (x, y) = free(300, 300, 20, (2560, 1440), &all); let n = r(x, y, 300, 300); assert!(x >= 0 && y + 300 < 1400 && all.iter().all(|o| o.left >= n.right || o.right <= n.left || o.top >= n.bottom || o.bottom <= n.top), "{x} {y}"); all.push(n) }
    }
}
