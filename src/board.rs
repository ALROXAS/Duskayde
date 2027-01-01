//! What can stand in the notch and where. BOARD: a page with up to three big places. HOME: four boxes. Closed: one place on each side.
//! Every look has the same pieces; which one stands where is your choice (settings, NOTCH, PLACES).
use super::*;

/// The big pieces, for BOARD
pub const BIG: [(&str, &str); 11] = [("cal", "CALENDAR"), ("timer", "TIMER"), ("bats", "BATTERIES"), ("song", "AUDIO"), ("use", "READINGS"), ("games", "GAMES"), ("files", "SHELF"), ("copy", "COPIED"), ("clock", "CLOCK"), ("played", "PLAY TIME"), ("none", "NOTHING")];
/// The boxes on HOME
pub const SMALL: [(&str, &str); 12] = [("mic", "MIC"), ("out", "OUTPUT"), ("last", "CONTINUE"), ("played", "PLAY TIME"), ("cal", "DATE"), ("timer", "TIMER"), ("bats", "BATTERY"), ("cpu", "PROCESSOR"), ("gpu", "GRAPHICS"), ("ram", "RAM"), ("net", "INTERNET"), ("none", "NOTHING")];
/// Left and right in the closed notch
pub const TINY: [(&str, &str); 7] = [("", "NOTHING"), ("cal", "DATE"), ("played", "PLAY TIME"), ("cpu", "PROCESSOR"), ("gpu", "GRAPHICS"), ("ram", "RAM"), ("net", "INTERNET")];
const FULL: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// What stands in a place: your choice, or what was there at first
pub fn usual<'a>(key: &str, now: &'a str) -> &'a str {
    if !now.is_empty() { return now; }
    match key { "notch_h1" => "mic", "notch_h2" => "out", "notch_h3" => "last", "notch_h4" => "played", "notch_b1" => "cal", "notch_b2" => "timer", "notch_b3" => "bats", _ => "" }
}
fn chosen<'a>(s: &'a Store, keys: &[&str]) -> Vec<&'a str> {
    let mut l: Vec<&str> = vec![];
    for k in keys { let x = usual(k, s.text(k)); if x != "none" && !x.is_empty() && !l.contains(&x) { l.push(x) } } // the same twice helps nobody
    l
}
pub(super) fn small(id: &str) -> u8 { SMALL.iter().position(|x| x.0 == id).unwrap_or(SMALL.len() - 1) as u8 }

fn days_in(y: i32, m: i32) -> i32 { match m { 2 => if y % 4 == 0 && y % 100 != 0 || y % 400 == 0 { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 } }
/// 0 = Sunday
fn weekday(y: i32, m: i32, d: i32) -> i32 { let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4]; let y = if m < 3 { y - 1 } else { y }; (y + y / 4 - y / 100 + y / 400 + t[(m - 1) as usize] + d).rem_euclid(7) }
/// The day a week begins with here, as Windows has it. 0 = Sunday
fn first_day() -> i32 {
    static D: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *D.get_or_init(|| unsafe {
        let n: i32 = crate::shell::reg_text(r"Control Panel\International", "iFirstDayOfWeek").trim().parse().unwrap_or(6); // Windows counts from Monday
        (n.clamp(0, 6) + 1) % 7
    })
}
/// Year and month, this many months from now
fn month(y: i32, m: i32, off: i32) -> (i32, i32) { let n = y * 12 + m - 1 + off; (n.div_euclid(12), n.rem_euclid(12) + 1) }
fn today() -> (i32, i32, i32) { let mut d: SYSTEMTIME = unsafe { zeroed() }; unsafe { GetLocalTime(&mut d) }; (d.wYear as i32, d.wMonth as i32, d.wDay as i32) }

impl Notch {
    // ---------------------------------------------------------------- HOME: four boxes
    /// The boxes on HOME, or none when the readings have their place. A download needs the fourth
    pub(super) fn quick(&self, s: &Store, load: bool) -> Vec<Hot> {
        if s.on("notch_use") { return vec![]; }
        let e = self.ears.as_ref();
        let mut v: Vec<Hot> = chosen(s, &["notch_h1", "notch_h2", "notch_h3", "notch_h4"]).into_iter().filter_map(|x| match x {
            "mic" => (s.on("notch_mic") && e.is_some_and(|e| e.mic.is_some())).then_some(Hot::Mic),
            "out" => (s.on("notch_out") && e.is_some_and(|e| !e.outs.is_empty())).then_some(Hot::Out),
            "last" => (s.on("notch_last") && !self.games.is_empty()).then_some(Hot::Last),
            "played" => (!load && s.on("notch_played") && s.on("playtime")).then_some(Hot::Small(small(x))),
            "bats" => crate::power::lowest(&self.bats).map(|_| Hot::Small(small(x))),
            _ => Some(Hot::Small(small(x))),
        }).collect();
        if load { v.truncate(3) }
        v
    }
    /// Where the row of boxes begins
    pub(super) fn low(&self, song: bool) -> f32 { match (self.kind, song) { (0, _) => 122.0, (1, true) => 206.0, (1, _) => 134.0, (_, true) => 222.0, _ => 146.0 } }
    /// Where the boxes of that row lie: the output needs the most room, a download comes last
    pub(super) fn row(&self, s: &Store, load: bool, song: bool) -> Vec<Rect> {
        let mut l: Vec<f32> = self.quick(s, load).iter().map(|h| match h { Hot::Mic => 1.0, Hot::Out => 1.45, Hot::Last => 1.15, _ => 0.95 }).collect();
        if load { l.push(0.95) }
        let (all, mut x) = (l.iter().sum::<f32>().max(1.0), 18.0);
        l.iter().map(|q| { let w = q / all * (OW - 28.0); let r = rect(x, self.low(song), w - 8.0, 54.0); x += w; r }).collect()
    }
    /// What a small box says: its name, its number, how full
    pub(super) fn says(&self, i: u8) -> (String, String, Option<f32>) {
        let n = readings::now();
        let num = |v: Option<f32>, e: &str| v.map_or("--".to_string(), |v| format!("{v:.0}{e}"));
        let (y, m, d) = today();
        match SMALL[i as usize].0 {
            "cal" => (DAYS[weekday(y, m, d) as usize].into(), format!("{d} {}", MONTHS[(m - 1) as usize]), None),
            "timer" => { let t = pocket::timer(); (match pocket::round().0 { 1 => "FOCUS", 2 => "BREAK", _ => "TIMER" }.into(), face(t.left()), Some((t.left() / t.total * 100.0) as f32)) }
            "bats" => crate::power::lowest(&self.bats).map_or(("BATTERY".into(), "--".into(), None), |d| (d.name.clone(), isle::pct(d), None)),
            "cpu" => ("PROCESSOR".into(), num(n.cpu, "%"), n.cpu),
            "gpu" => ("GRAPHICS".into(), num(n.gpu, "%"), n.gpu),
            "ram" => ("RAM".into(), num(n.ram, "%"), n.ram),
            _ => ("INTERNET".into(), format!("{}/s", bytes(n.net.unwrap_or((0.0, 0.0)).0)), None),
        }
    }
    pub(super) unsafe fn draw_small(&self, p: &Pen, i: u8, r: &Rect, q: f32, t: Theme) {
        p.fill(*r, 11.0, mix(WHITE.a(0.055), t.red.a(0.18), q));
        if q > 0.0 { p.stroke(*r, 11.0, t.red.a(0.85 * q), 1.0) }
        if SMALL[i as usize].0 == "played" {
            for (i, (a, m)) in [("TODAY", self.played.0), ("7 DAYS", self.played.1)].into_iter().enumerate() {
                let y = r.t + 7.0 + i as f32 * 21.0;
                p.text(a, rect(r.l + 10.0, y + 1.0, 50.0, 18.0), 10.0, true, t.text.a(0.62), Al::L);
                p.text(&hours(m), rect(r.l + 50.0, y, r.r - r.l - 60.0, 20.0), 13.0, true, WHITE, Al::R);
            }
            return;
        }
        let (name, v, part) = self.says(i);
        let sign = match SMALL[i as usize].0 { "cal" => '\u{E787}', "timer" => '\u{E916}', "cpu" => '\u{E950}', "gpu" => '\u{E7F4}', "ram" => '\u{E964}', "net" => '\u{E774}', _ => '\u{E83F}' };
        let at = rect(r.l + 8.0, r.t + 11.0, 30.0, 32.0);
        match crate::power::lowest(&self.bats).filter(|_| SMALL[i as usize].0 == "bats") { Some(d) => isle::ring(p, at.l + 15.0, at.t + 16.0, 11.0, d, None), None => p.icon(sign, at, 17.0, t.red) }
        let w = r.r - r.l - 50.0;
        p.text(&name, rect(r.l + 44.0, r.t + 8.0, w, 15.0), 10.0, true, t.text.a(0.62), Al::L);
        p.text(&v, rect(r.l + 44.0, r.t + 23.0, w, 20.0), 13.5, true, WHITE, Al::L);
        if let Some(q) = part { let w = w - 6.0; p.fill(rect(r.l + 44.0, r.b - 8.0, w, 2.5), 1.2, WHITE.a(0.14)); p.gradient(rect(r.l + 44.0, r.b - 8.0, (w * q / 100.0).clamp(2.5, w), 2.5), 1.2, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel), (1.0, t.red)]) }
    }

    // ---------------------------------------------------------------- closed: one place on each side
    /// Sign and words of both sides, and the room they need
    pub(super) unsafe fn sides(&self, g: &Gfx, s: &Store) -> [(Option<(char, String)>, f32); 2] {
        ["notch_cl", "notch_cr"].map(|k| {
            let x = match s.text(k) {
                "cal" => { let (y, m, d) = today(); Some(('\u{E787}', format!("{} {d}", DAYS[weekday(y, m, d) as usize]))) }
                "played" => Some(('\u{E7FC}', hours(self.played.0))),
                "cpu" => Some(('\u{E950}', self.says(small("cpu")).1)),
                "gpu" => Some(('\u{E7F4}', self.says(small("gpu")).1)),
                "ram" => Some(('\u{E964}', self.says(small("ram")).1)),
                "net" => Some(('\u{E774}', self.says(small("net")).1)),
                _ => None,
            };
            // a digit is as wide as another, so it stands still
            let w = x.as_ref().map_or(0.0, |x| 24.0 + (g.width(&x.1.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>(), 13.0, true) / 8.0).ceil() * 8.0 + 14.0);
            (x, w)
        })
    }
    /// The two ends of the closed notch; in a call the left one has the faces
    pub(super) unsafe fn both(&self, g: &Gfx, s: &Store, rings: bool) -> [(Option<(char, String)>, f32); 2] {
        if rings { return Default::default(); }
        let mut l = self.sides(g, s);
        if talk::live(s) { l[0] = (Some((FACES, String::new())), self.call_room()) }
        l
    }
    pub(super) unsafe fn draw_sides(&self, p: &Pen, s: &Store, l: &[(Option<(char, String)>, f32); 2], w: f32, high: f32, t: Theme) {
        for (i, (x, room)) in l.iter().enumerate() {
            let Some((c, v)) = x else { continue };
            if *c == FACES { self.call_shut(p, s, high, t); continue; }
            let (y, l) = (high / 2.0, if i == 0 { 16.0 } else { w - room - 2.0 });
            p.icon(*c, rect(l, y - 9.0, 18.0, 18.0), 13.0, t.red);
            p.text(v, rect(l + 23.0, y - 10.0, room - 26.0, 20.0), 13.0, true, WHITE, Al::L);
            p.fill(rect(if i == 0 { room + 4.0 } else { l - 9.0 }, y - 7.0, 1.0, 14.0), 0.0, WHITE.a(0.18));
        }
    }

    // ---------------------------------------------------------------- BOARD
    /// Its places from left to right. One that has nothing in it leaves its room to the others
    pub(super) fn places(&self, s: &Store) -> Vec<(String, Rect)> {
        let l: Vec<&str> = chosen(s, &["notch_b1", "notch_b2", "notch_b3"]).into_iter().filter(|x| match *x { "files" => s.on("notch_shelf"), "copy" => s.on("notch_copy"), "song" => media::on(s), "bats" => s.on("notch_power"), _ => true }).collect();
        let w = (OW - 28.0 + 8.0) / l.len().max(1) as f32;
        l.iter().enumerate().map(|(i, x)| (x.to_string(), rect(14.0 + i as f32 * w, 43.0, w - 8.0, 164.0))).collect()
    }
    pub(super) fn has(&self, s: &Store, id: &str) -> bool { self.page == 10 && self.places(s).iter().any(|x| x.0 == id) }
    pub(super) fn board_spots(&self, s: &Store, m: &Option<Song>) -> Vec<(Hot, Rect)> {
        let mut v = vec![];
        for (id, r) in self.places(s) {
            let (w, c) = (r.r - r.l, (r.l + r.r) / 2.0);
            let lines = |n: usize, f: &dyn Fn(usize) -> Hot| (0..n.min(4)).map(|i| (f(i), rect(r.l + 6.0, r.t + 6.0 + i as f32 * 38.5, w - 12.0, 36.0))).collect::<Vec<_>>();
            match id.as_str() {
                "cal" => { let q = w.min(230.0) / 2.0; v.extend([(Hot::Cal, r), (Hot::CalNow, rect(c - q + 34.0, r.t + 4.0, q * 2.0 - 68.0, 22.0)), (Hot::CalBack, rect(c - q + 6.0, r.t + 4.0, 26.0, 22.0)), (Hot::CalOn, rect(c + q - 32.0, r.t + 4.0, 26.0, 22.0))]) }
                "timer" => {
                    let q = (w - 20.0 - 6.0) / 2.0;
                    let two = if s.on("notch_focus") { [Hot::Focus, Hot::Break] } else { [Hot::Less, Hot::More] };
                    v.extend([(Hot::Start, rect(r.l + 10.0, r.t + 82.0, w - 20.0 - 42.0, 32.0)), (Hot::Reset, rect(r.r - 46.0, r.t + 82.0, 36.0, 32.0)), (two[0], rect(r.l + 10.0, r.t + 121.0, q, 32.0)), (two[1], rect(r.l + 16.0 + q, r.t + 121.0, q, 32.0))]);
                }
                "song" if m.is_some() => {
                    if s.on("notch_player") { v.push((Hot::Cover, rect(r.l + 10.0, r.t + 10.0, 54.0, 54.0))) }
                    for (i, h) in [Hot::Back, Hot::Toggle, Hot::Next].into_iter().enumerate() { v.push((h, rect(c - 63.0 + i as f32 * 44.0, r.t + 78.0, 38.0, 38.0))) }
                    v.extend([(Hot::SongMute, rect(r.l + 8.0, r.t + 128.0, 26.0, 24.0)), (Hot::SongLoud, rect(r.l + 40.0, r.t + 131.0, w - 54.0, 18.0))]);
                }
                "games" => v.extend(lines(self.games.len(), &Hot::Game)),
                "files" => v.extend(lines(self.files.len(), &Hot::File)),
                "copy" => v.extend(lines(self.clips.len(), &Hot::Clip)),
                _ => {}
            }
        }
        v
    }
    /// Everything on it that changes by itself, to know when to draw again
    pub(super) fn board_key(&self, s: &Store) -> String {
        let tm = pocket::timer();
        self.places(s).iter().map(|(id, _)| match id.as_str() {
            "cal" => format!("{}{:?}", self.months, today()), "timer" => format!("{}{}{}{:?}", face(tm.left()), tm.runs(), tm.total, pocket::round()), "song" => format!("{:?}{:?}{:?}", self.song, self.art.as_ref().map(|a| a.1), self.vol),
            "use" => ["cpu", "gpu", "ram", "net"].map(|x| self.says(small(x)).1).join(" "), "files" => format!("{:?}{}", self.files, self.pics.len()), "copy" => format!("{:?}", self.clips.iter().take(4).map(|c| pocket::short(c)).collect::<Vec<_>>()),
            "played" => format!("{:?}", self.played), x => x.to_string(),
        }).collect::<Vec<_>>().join("|")
    }
    /// What lies under the things you press
    pub(super) unsafe fn board(&self, p: &Pen, g: &Gfx, s: &Store, t: Theme, m: &Option<Song>, time: &str, date: &str) {
        let l = self.places(s);
        if l.is_empty() { return p.text("Choose what stands here: settings, NOTCH, PLACES", rect(20.0, 110.0, OW - 40.0, 20.0), 13.0, false, t.dim, Al::C); }
        for (id, r) in l {
            let (w, c) = (r.r - r.l, (r.l + r.r) / 2.0);
            p.fill(r, 13.0, WHITE.a(0.05));
            let none = |sign: char, x: &str| { p.icon(sign, rect(c - 30.0, r.t + 46.0, 60.0, 34.0), 24.0, t.red); p.text(x, rect(r.l + 8.0, r.t + 88.0, w - 16.0, 20.0), 12.0, false, t.text.a(0.7), Al::C) };
            let bar = |x: f32, y: f32, w: f32, q: f32| { p.fill(rect(x, y, w, 3.0), 1.5, WHITE.a(0.14)); p.gradient(rect(x, y, (w * q).clamp(3.0, w), 3.0), 1.5, (x, 0.0), (x + w, 0.0), &[(0.0, t.steel), (1.0, t.red)]) };
            match id.as_str() {
                "cal" => {
                    let (y0, m0, d0) = today();
                    let (y, m) = month(y0, m0, self.months);
                    let (first, n) = (first_day(), days_in(y, m));
                    let q = (w.min(230.0) - 16.0) / 7.0;
                    let x0 = c - q * 3.5;
                    p.text(&format!("{} {y}", FULL[(m - 1) as usize]), rect(x0 + 24.0, r.t + 5.0, q * 7.0 - 48.0, 20.0), 13.0, true, WHITE, Al::C);
                    for i in 0..7 { let d = (first + i) % 7; p.text(&DAYS[d as usize][..2], rect(x0 + i as f32 * q, r.t + 28.0, q, 15.0), 9.5, true, t.text.a(0.5), Al::C) }
                    let lead = (weekday(y, m, 1) - first).rem_euclid(7);
                    let high = if lead + n > 35 { 19.2 } else { 22.6 };
                    for d in 1..=n {
                        let i = lead + d - 1;
                        let (x, y) = (x0 + (i % 7) as f32 * q, r.t + 45.0 + (i / 7) as f32 * high);
                        let now = self.months == 0 && d == d0;
                        if now { p.fill(rect(x + q / 2.0 - 9.5, y + high / 2.0 - 9.5, 19.0, 19.0), 9.5, t.red.a(0.9)) }
                        // on a light colour the number is dark
                        let dark = now && t.red.0 * 0.3 + t.red.1 * 0.59 + t.red.2 * 0.11 > 0.62;
                        p.text(&d.to_string(), rect(x, y + high / 2.0 - 9.0, q, 18.0), 11.5, now, if dark { Color(0.05, 0.05, 0.06, 1.0) } else if now { WHITE } else { t.text.a(0.86) }, Al::C);
                    }
                }
                "timer" => {
                    let (tm, o) = (pocket::timer(), pocket::round());
                    let x = c - 38.0;
                    p.ring(x - 12.0, r.t + 42.0, 24.0, 4.5, 1.0, WHITE.a(0.15));
                    p.ring(x - 12.0, r.t + 42.0, 24.0, 4.5, (1.0 - tm.left() / tm.total) as f32, t.red);
                    p.icon(if o.0 == 2 { '\u{EC32}' } else { '\u{E916}' }, rect(x - 28.0, r.t + 26.0, 32.0, 32.0), 15.0, t.red);
                    p.text(&face(tm.left()), rect(x + 22.0, r.t + 17.0, 104.0, 32.0), if tm.left() >= 3600.0 { 19.0 } else { 24.0 }, true, WHITE, Al::L);
                    p.text(&match o.0 { 1 => format!("Focus {} of 4", o.1), 2 => "Break".into(), _ => "Timer".to_string() }, rect(x + 22.0, r.t + 48.0, 104.0, 18.0), 11.5, false, t.text.a(0.65), Al::L);
                }
                "bats" => {
                    if self.bats.is_empty() { none('\u{E83F}', "No battery answers yet"); continue; }
                    let n = self.bats.len().min(5);
                    let high = (152.0 / n as f32).min(38.0);
                    for (i, d) in self.bats.iter().take(n).enumerate() {
                        let (y, a) = (r.t + 6.0 + (i as f32 + 0.5) * high, if d.rests { 0.6 } else { 1.0 });
                        p.icon(d.kind.glyph(), rect(r.l + 8.0, y - 12.0, 24.0, 24.0), 14.5, WHITE.a(a));
                        p.text(&d.name, rect(r.l + 36.0, y - 10.0, w - 106.0, 20.0), 12.5, true, WHITE.a(a), Al::L);
                        if d.part.is_some() { isle::ring(p, r.r - 56.0, y, 9.0, d, None) }
                        p.text(&isle::pct(d), rect(r.r - 46.0, y - 10.0, 38.0, 20.0), 12.0, true, WHITE.a(a), Al::R);
                    }
                }
                "song" => match m {
                    None => none('\u{E767}', "Nothing plays right now"),
                    Some(m) => {
                        self.draw_art(p, rect(r.l + 10.0, r.t + 10.0, 54.0, 54.0), 10.0, t);
                        p.text(&crate::ar::raw(&m.title), rect(r.l + 73.0, r.t + 16.0, w - 81.0, 20.0), 13.5, true, WHITE, Al::L);
                        p.text(&crate::ar::raw(&m.by), rect(r.l + 73.0, r.t + 37.0, w - 81.0, 18.0), 11.5, false, t.text.a(0.7), Al::L);
                        if m.long > 0.0 { bar(r.l + 10.0, r.t + 71.0, w - 20.0, (m.at / m.long) as f32) }
                    }
                },
                "use" => for (i, k) in ["cpu", "gpu", "ram", "net"].into_iter().enumerate() {
                    let ((name, v, part), y) = (self.says(small(k)), r.t + 8.0 + i as f32 * 38.0);
                    p.text(&name, rect(r.l + 12.0, y + 4.0, w / 2.0, 18.0), 10.5, true, t.text.a(0.62), Al::L);
                    p.text(&v, rect(c - 20.0, y + 2.0, w / 2.0 + 8.0, 20.0), 13.5, true, WHITE, Al::R);
                    if let Some(q) = part { bar(r.l + 12.0, y + 26.0, w - 24.0, q / 100.0) }
                },
                "games" if self.games.is_empty() => none('\u{E7FC}', "Your last games"),
                "files" if self.files.is_empty() => { if self.dragged { p.stroke(r, 13.0, t.red, 1.5) } none('\u{E8B7}', "Drop files here") }
                "copy" if self.clips.is_empty() => none('\u{E8C8}', "Copied texts wait here"),
                "clock" => {
                    let mut z = 46.0;
                    while z > 20.0 && g.width(time, z, true) > w - 16.0 { z -= 2.0 }
                    p.text(time, rect(r.l, r.t + 42.0, w, 58.0), z, true, WHITE, Al::C);
                    p.text(date, rect(r.l, r.t + 100.0, w, 20.0), 13.0, true, t.red, Al::C);
                }
                "played" => for (i, (a, x)) in [("TODAY", self.played.0), ("7 DAYS", self.played.1)].into_iter().enumerate() {
                    let y = r.t + 18.0 + i as f32 * 68.0;
                    p.text(a, rect(r.l, y, w, 18.0), 10.5, true, t.text.a(0.62), Al::C);
                    p.text(&hours(x), rect(r.l, y + 18.0, w, 36.0), 24.0, true, if i == 0 { t.red } else { WHITE }, Al::C);
                },
                _ => {}
            }
        }
    }
    /// One thing you can press on it. False = it looks as on its own page
    pub(super) unsafe fn board_hot(&self, p: &Pen, t: Theme, h: Hot, r: &Rect, q: f32) -> bool {
        let line = |sign: Option<char>, pic: Option<&Com>, x: &str| {
            p.fill(*r, 9.0, mix(WHITE.a(0.05), t.red.a(0.20), q));
            if q > 0.0 { p.stroke(*r, 9.0, t.red.a(0.85 * q), 1.0) }
            let at = rect(r.l + 6.0, r.t + 6.0, 24.0, 24.0);
            match (pic, sign) { (Some(b), _) => p.image(b, at, 1.0), (_, Some(c)) => p.icon(c, at, 15.0, t.red), _ => {} }
            let l = if pic.is_some() || sign.is_some() { 36.0 } else { 10.0 };
            p.text(x, rect(r.l + l, r.t + 8.0, r.r - r.l - l - 6.0, 20.0), 12.0, true, WHITE, Al::L);
        };
        match h {
            Hot::Cal => {}
            Hot::CalNow => if q > 0.0 && self.months != 0 { p.fill(*r, 8.0, WHITE.a(0.08 * q)) },
            Hot::CalBack | Hot::CalOn => { if q > 0.0 { p.fill(*r, 8.0, WHITE.a(0.10 * q)) } p.icon(if h == Hot::CalBack { '\u{E76B}' } else { '\u{E76C}' }, *r, 9.5, mix(t.text.a(0.6), WHITE, q)) }
            Hot::Game(i) => line(Some('\u{E7FC}'), self.games[i].1.as_ref(), &self.games[i].0.name),
            Hot::File(i) => { let f = &self.files[i]; line(Some(if f.is_dir() { '\u{E8B7}' } else { glyph(&f.to_string_lossy()) }), self.pics.get(f), &f.file_name().map_or_else(|| f.to_string_lossy(), |n| n.to_string_lossy())) }
            Hot::Clip(i) => line(None, None, &pocket::short(&self.clips[i])),
            Hot::Focus | Hot::Break => {
                let on = matches!((pocket::round().0, h), (1, Hot::Focus) | (2, Hot::Break));
                p.fill(*r, 10.0, mix(WHITE.a(0.06), t.red.a(0.24), if on { 1.0 } else { q }));
                if on { p.stroke(*r, 10.0, t.red.a(0.85), 1.0) }
                p.text(if h == Hot::Focus { "FOCUS" } else { "BREAK" }, rect(r.l, r.t + 6.0, r.r - r.l, 20.0), 12.0, true, WHITE, Al::C)
            }
            Hot::Start => { let m = pocket::timer(); p.fill(*r, 10.0, t.red.a(if t.red == WHITE { 0.18 + 0.12 * q } else { 0.6 + 0.25 * q })); p.text(if m.runs() { "PAUSE" } else if m.begun() { "GO ON" } else { "START" }, rect(r.l, r.t + 6.0, r.r - r.l, 20.0), 12.5, true, WHITE, Al::C) }
            Hot::SongLoud | Hot::SongMute => {
                let v = self.knob();
                if h == Hot::SongMute { if q > 0.0 { p.fill(*r, 8.0, WHITE.a(0.08 * q)) } p.icon(if v.1 { '\u{E74F}' } else { '\u{E767}' }, *r, 14.0, if v.1 { t.red } else { t.text }) } else {
                    let w = r.r - r.l;
                    p.fill(rect(r.l, r.t + 7.0, w, 4.0), 2.0, WHITE.a(0.16));
                    p.gradient(rect(r.l, r.t + 7.0, (w * v.0).max(4.0), 4.0), 2.0, (r.l, 0.0), (r.r, 0.0), &[(0.0, t.steel.a(if v.1 { 0.3 } else { 1.0 })), (1.0, t.red.a(if v.1 { 0.3 } else { 1.0 }))]);
                    p.fill(rect(r.l + w * v.0 - 5.0, r.t + 4.0, 10.0, 10.0), 5.0, WHITE)
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar() {
        assert_eq!((weekday(2026, 12, 25), weekday(2024, 2, 29), weekday(2000, 1, 1)), (5, 4, 6));
        assert_eq!((days_in(2026, 2), days_in(2028, 2), days_in(1900, 2), days_in(2026, 12)), (28, 29, 28, 31));
        assert_eq!((month(2026, 12, 1), month(2026, 1, -1), month(2026, 12, -24), month(2026, 12, 0)), ((2027, 1), (2025, 12), (2024, 12), (2026, 12)));
        assert!((0..7).contains(&first_day()));
    }
    #[test]
    fn places_have_pieces() {
        for k in ["notch_h1", "notch_h2", "notch_h3", "notch_h4"] { assert!(SMALL.iter().any(|x| x.0 == usual(k, ""))) }
        for k in ["notch_b1", "notch_b2", "notch_b3"] { assert!(BIG.iter().any(|x| x.0 == usual(k, ""))) }
        assert_eq!((usual("notch_b1", "song"), usual("notch_cl", "")), ("song", ""));
    }
}
