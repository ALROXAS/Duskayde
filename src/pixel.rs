//! PIXEL LOOK: the clock as boxes of square dots, each one a window of its own on the desktop: the time (with the weather if you want), the readings,
//! the games you play most, and a list of what is to do. Everything stands on a grid of whole dots, so nothing is ever blurred.
//! The weather comes from open-meteo.com, only while its switch is on and a city is set; nothing but the name and place of that city is sent.
use crate::{gfx::*, json::json, panel::{keep_on_screen, visible}, readings::{self, Now}, scale, store::{hex, App, Store, Theme}, updates::{quiet, safe}, widget::bytes};
mod soft;
pub mod gold;
pub mod paper;
pub mod three;
pub mod disc;
pub mod dial;
pub mod sample;
use std::{mem::zeroed, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime}, UI::{Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*}};

const DAY: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const PAD: i32 = 7;
const MOST: usize = 12; // tasks you see

// ---------------------------------------------------------------- letters, 7 dots high, two more under the line
const FONT: &[(char, &str)] = &[
    ('A', ".###./#...#/#...#/#####/#...#/#...#/#...#"), ('B', "####./#...#/#...#/####./#...#/#...#/####."), ('C', ".####/#..../#..../#..../#..../#..../.####"), ('D', "####./#...#/#...#/#...#/#...#/#...#/####."),
    ('E', "#####/#..../#..../####./#..../#..../#####"), ('F', "#####/#..../#..../####./#..../#..../#...."), ('G', ".####/#..../#..../#..##/#...#/#...#/.####"), ('H', "#...#/#...#/#...#/#####/#...#/#...#/#...#"),
    ('I', "###/.#./.#./.#./.#./.#./###"), ('J', "....#/....#/....#/....#/#...#/#...#/.###."), ('K', "#...#/#..#./#.#../##.../#.#../#..#./#...#"), ('L', "#..../#..../#..../#..../#..../#..../#####"),
    ('M', "#...#/##.##/#.#.#/#.#.#/#...#/#...#/#...#"), ('N', "#...#/##..#/##..#/#.#.#/#..##/#..##/#...#"), ('O', ".###./#...#/#...#/#...#/#...#/#...#/.###."), ('P', "####./#...#/#...#/####./#..../#..../#...."),
    ('Q', ".###./#...#/#...#/#...#/#.#.#/#..#./.##.#"), ('R', "####./#...#/#...#/####./#.#../#..#./#...#"), ('S', ".####/#..../#..../.###./....#/....#/####."), ('T', "#####/..#../..#../..#../..#../..#../..#.."),
    ('U', "#...#/#...#/#...#/#...#/#...#/#...#/.###."), ('V', "#...#/#...#/#...#/#...#/.#.#./.#.#./..#.."), ('W', "#...#/#...#/#...#/#.#.#/#.#.#/##.##/#...#"), ('X', "#...#/#...#/.#.#./..#../.#.#./#...#/#...#"),
    ('Y', "#...#/#...#/.#.#./..#../..#../..#../..#.."), ('Z', "#####/....#/...#./..#../.#.../#..../#####"),
    ('a', "..../..../.##./...#/.###/#..#/.###"), ('b', "#.../#.../###./#..#/#..#/#..#/###."), ('c', ".../.../.##/#../#../#../.##"), ('d', "...#/...#/.###/#..#/#..#/#..#/.###"), ('e', "..../..../.##./#..#/####/#.../.###"),
    ('f', ".##/#../###/#../#../#../#.."), ('g', "..../..../.###/#..#/#..#/#..#/.###/...#/.##."), ('h', "#.../#.../###./#..#/#..#/#..#/#..#"), ('i', "#/./#/#/#/#/#"), ('j', ".#/../.#/.#/.#/.#/.#/.#/#."),
    ('k', "#.../#.../#..#/#.#./##../#.#./#..#"), ('l', "#./#./#./#./#./#./.#"), ('m', "...../...../####./#.#.#/#.#.#/#.#.#/#.#.#"), ('n', "..../..../###./#..#/#..#/#..#/#..#"), ('o', "..../..../.##./#..#/#..#/#..#/.##."),
    ('p', "..../..../###./#..#/#..#/#..#/###./#.../#..."), ('q', "..../..../.###/#..#/#..#/#..#/.###/...#/...#"), ('r', ".../.../#.#/##./#../#../#.."), ('s', "..../..../.###/#.../.##./...#/###."), ('t', "#../#../###/#../#../#../.##"),
    ('u', "..../..../#..#/#..#/#..#/#..#/.###"), ('v', "...../...../#...#/#...#/.#.#./.#.#./..#.."), ('w', "...../...../#...#/#.#.#/#.#.#/#.#.#/.#.#."), ('x', ".../.../#.#/#.#/.#./#.#/#.#"), ('y', "..../..../#..#/#..#/#..#/#..#/.###/...#/.##."),
    ('z', "..../..../####/...#/.##./#.../####"),
    ('0', ".###./#...#/#...#/#...#/#...#/#...#/.###."), ('1', "..#../.##../..#../..#../..#../..#../.###."), ('2', ".###./#...#/....#/...#./..#../.#.../#####"), ('3', "####./....#/....#/.###./....#/....#/####."), ('4', "...#./..##./.#.#./#..#./#####/...#./...#."),
    ('5', "#####/#..../####./....#/....#/#...#/.###."), ('6', ".###./#..../#..../####./#...#/#...#/.###."), ('7', "#####/....#/...#./..#../..#../.#.../.#..."), ('8', ".###./#...#/#...#/.###./#...#/#...#/.###."), ('9', ".###./#...#/#...#/.####/....#/....#/.###."),
    ('.', "././././././#"), (',', "../../../../../.#/.#/#."), (':', "././#/././#/."), (';', "../../.#/../../.#/.#/#."), ('!', "#/#/#/#/#/./#"), ('?', "###./...#/...#/.##./.#../..../.#.."), ('\'', "#/#/././././."), ('\u{2019}', "#/#/././././."), ('"', "#.#/#.#/.../.../.../.../..."),
    ('-', ".../.../.../###/.../.../..."), ('\u{2013}', ".../.../.../###/.../.../..."), ('_', "..../..../..../..../..../..../####"), ('+', "...../...../..#../..#../#####/..#../..#.."), ('/', "...#/...#/..#./..#./.#../.#../#..."), ('\\', "#.../#.../.#../.#../..#./..#./...#"),
    ('(', ".#/#./#./#./#./#./.#"), (')', "#./.#/.#/.#/.#/.#/#."), ('[', "##/#./#./#./#./#./##"), (']', "##/.#/.#/.#/.#/.#/##"), ('&', ".##../#..#./#.#../.#.../#.#.#/#..#./.##.#"), ('%', "##..#/##..#/...#./..#../.#.../#..##/#..##"),
    ('#', ".#.#./.#.#./#####/.#.#./#####/.#.#./.#.#."), ('@', ".###./#...#/#.###/#.#.#/#.###/#..../.###."), ('*', ".../#.#/.#./#.#/.../.../..."), ('=', "..../..../####/..../####/..../...."), ('<', ".../..#/.#./#../.#./..#/..."), ('>', ".../#../.#./..#/.#./#../..."),
    ('\u{b0}', "##/##/../../../../.."), ('\u{2193}', "...../..#../..#../..#../#####/.###./..#.."), ('\u{2191}', "...../..#../.###./#####/..#../..#../..#.."), (' ', "../../../../../../.."),
];
fn letter(c: char) -> Option<&'static str> { FONT.iter().find(|f| f.0 == c).map(|f| f.1) }
fn broad(l: &str) -> i32 { l.split('/').map(|r| r.len()).max().unwrap_or(0) as i32 }
/// Every letter of it is one of ours; Arabic and others are written in a usual font
pub fn ours(s: &str) -> bool { s.chars().all(|c| letter(c).is_some()) }
/// How many dots wide
pub fn long(s: &str) -> i32 { if let Some(x) = crate::ar::get(s) { return x.chars().count() as i32 * 4; } (s.chars().filter_map(letter).map(|l| broad(l) + 1).sum::<i32>() - 1).max(0) }

// ---------------------------------------------------------------- the sky, 13 x 10: y sun, m moon, w cloud, g its shadow, b rain, s snow, l lightning
const SUN: &str = "......y....../..y.......y../...../.....yyy...../....yyyyy..../yy..yyyyy..yy/....yyyyy..../.....yyy...../..y.......y../......y......";
const MOON: &str = "............./.....mmm...../....mm......./...mm......../...mm......../...mm......../...mm......../....mm...m.../.....mmmm..../.............";
const FEW: &str = "....y......../.y.....y...../...yyy......./..yyyyywww.../..yyyywwwww../y.yywwwwwwww./...wwwwwwwwww/...wwwwwwwwww/....gggggggg./.............";
const NIGHT: &str = "...mm......../..mm........./..mm...www.../..mm..wwwww../...mwwwwwwww./...wwwwwwwwww/...wwwwwwwwww/....gggggggg./............./.............";
const CLOUD: &str = "............./.....www...../....wwwww..../..wwwwwwwww../.wwwwwwwwwww./.wwwwwwwwwww./.wwwwwwwwwww./..ggggggggg../............./.............";
const FOG: &str = "............./..wwwwwwww.../............./wwwwwwwwwww../............./..ggggggggggg/............./.wwwwwwwww.../............./.............";
const RAIN: &str = ".....www...../....wwwww..../..wwwwwwwww../.wwwwwwwwwww./.ggggggggggg./............./..b...b...b../..b...b...b../....b...b..../....b...b....";
const SNOW: &str = ".....www...../....wwwww..../..wwwwwwwww../.wwwwwwwwwww./.ggggggggggg./............./...s...s...../.....s...s.../...s...s...../.............";
const STORM: &str = ".....www...../....wwwww..../..wwwwwwwww../.wwwwwwwwwww./.ggggggggggg./......ll...../.....ll....../....llll...../......l....../.....l.......";
fn tint(b: u8) -> Option<Color> { Some(match b { b'y' | b'l' => hex(0xFFD166), b'm' => hex(0xD9DCF2), b'w' => hex(0xE9EBF7), b'g' => hex(0x9AA3C2), b'b' => hex(0x5FB4FF), b's' => hex(0xFFFFFF), _ => return None }) }
/// The number the weather service gives for the sky (WMO)
fn sky(code: i32, day: bool) -> &'static str {
    match code { 0 | 1 => if day { SUN } else { MOON }, 2 => if day { FEW } else { NIGHT }, 45 | 48 => FOG, 51..=67 | 80..=82 => RAIN, 71..=77 | 85 | 86 => SNOW, 95..=99 => STORM, _ => CLOUD }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sky { now: i32, code: i32, day: bool, days: Vec<(i32, i32, i32)>, sun: Option<(i32, i32)> } // days: sky, warmest, coldest; the first is today. sun: comes up, goes down, in minutes of the day
#[derive(Clone, PartialEq, Debug)]
pub enum Got { Nothing, Looking, NoCity, NoNet, Here(Sky) }
struct Air { got: Got, at: Option<Instant>, place: Option<String> } // place: found for the city you typed, not kept yet
static AIR: Mutex<Air> = Mutex::new(Air { got: Got::Nothing, at: None, place: None });
static BUSY: AtomicBool = AtomicBool::new(false);

fn curl(url: &str) -> Option<String> { quiet("curl.exe", &["-s", "-f", "-m", "15", "--connect-timeout", "8", "--proto", "=https", "--max-filesize", "400000", "--", url]).filter(|x| x.0).map(|x| x.1) }
/// "24.69 46.72 Riyadh, Saudi Arabia"; None = there is no such city
fn place(t: &str) -> Option<String> {
    let j = json(t);
    let c = j.get("results").arr().first()?;
    let land = c.get("country").str();
    Some(format!("{:.2} {:.2} {}{}{land}", c.get("latitude").num(), c.get("longitude").num(), c.get("name").str(), if land.is_empty() { "" } else { ", " }).replace(['\r', '\n'], " "))
}
fn read(t: &str) -> Option<Sky> {
    let j = json(t);
    let (c, d) = (j.get("current"), j.get("daily"));
    let n = |k: &str, i: usize| d.get(k).arr().get(i).map(|x| x.num().round() as i32);
    let days: Vec<_> = (0..6).map_while(|i| Some((n("weather_code", i)?, n("temperature_2m_max", i)?, n("temperature_2m_min", i)?))).collect();
    let min = |k: &str| { let t = d.get(k).arr().first()?.str().split_once('T')?.1.to_string(); let (a, b) = t.split_once(':')?; Some(a.parse::<i32>().ok()? * 60 + b.get(..2)?.parse::<i32>().ok()?) };
    let sun = min("sunrise").zip(min("sunset")).filter(|x| x.0 < x.1);
    (days.len() >= 5).then(|| Sky { sun, now: c.get("temperature_2m").num().round() as i32, code: c.get("weather_code").num() as i32, day: c.get("is_day").num() > 0.0, days })
}
/// Looks every half hour, after two minutes if there was no internet
fn air(s: &Store) -> Got {
    let mut a = AIR.lock().unwrap();
    let (city, at) = (s.text("px_city").to_string(), s.text("px_where").to_string());
    if city.is_empty() { a.got = Got::NoCity; return Got::NoCity; }
    if a.got == Got::NoCity && a.at.is_some() && at.is_empty() { return Got::NoCity; } // it does not exist: type another one
    let wait = if matches!(a.got, Got::Here(_)) && a.at.is_some_and(|t| t.elapsed() < Duration::from_secs(1800)) { 1800 } else { 120 };
    if a.at.is_none_or(|t| t.elapsed() > Duration::from_secs(wait)) && !BUSY.swap(true, Relaxed) {
        a.at = Some(Instant::now());
        if !matches!(a.got, Got::Here(_)) { a.got = Got::Looking }
        std::thread::spawn(move || {
            let paper = crate::tune::test();
            let web = |name: &str, url: String| match &paper { Some(d) => std::fs::read_to_string(d.join(name)).ok(), None => curl(&url) };
            let (mut found, mut new) = (Some(at.clone()).filter(|x| !x.is_empty()), None);
            let mut got = Got::NoNet;
            if found.is_none() {
                match web("city-test.txt", format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json", safe(&city))) {
                    Some(t) => match place(&t) { Some(p) => { found = Some(p.clone()); new = Some(p) } None => got = Got::NoCity },
                    None => {}
                }
            }
            if let Some(p) = &found {
                let mut n = p.split(' ').filter_map(|x| x.parse::<f64>().ok());
                if let (Some(a), Some(b)) = (n.next(), n.next()) {
                    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={a}&longitude={b}&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset&timezone=auto&forecast_days=6");
                    if let Some(k) = web("weather-test.txt", url).and_then(|t| read(&t)) { got = Got::Here(k) }
                }
            }
            let mut a = AIR.lock().unwrap();
            if new.is_some() { a.place = new }
            if got != Got::NoNet || !matches!(a.got, Got::Here(_)) { a.got = got } // no internet for a moment: the last one stays
            BUSY.store(false, Relaxed);
        });
    }
    a.got.clone()
}

// ---------------------------------------------------------------- what is to do
pub fn tasks(s: &Store) -> Vec<(bool, String)> { s.read("todo.txt").lines().filter_map(|l| l.split_once('|')).map(|(a, b)| (a == "1", b.to_string())).collect() }
pub fn keep(s: &Store, l: &[(bool, String)]) { crate::stage::tasks(l.to_vec()); s.write("todo.txt", &l.iter().map(|x| format!("{}|{}", x.0 as u8, x.1)).collect::<Vec<_>>().join("\n")) }

// ---------------------------------------------------------------- what comes again and again
#[derive(Clone, PartialEq, Debug)]
pub struct Again { pub every: i64, last: i64, before: i64, pub name: String } // days since 1970; before = the last time but one, so a wrong click can be taken back
pub fn agains(s: &Store) -> Vec<Again> {
    s.read("again.txt").lines().filter_map(|l| { let mut p = l.splitn(4, '|'); Some(Again { every: p.next()?.parse::<i64>().ok()?.clamp(1, 999), last: p.next()?.parse().ok()?, before: p.next()?.parse().ok()?, name: p.next()?.into() }) }).collect()
}
pub fn keep_agains(s: &Store, l: &[Again]) { s.write("again.txt", &l.iter().map(|x| format!("{}|{}|{}|{}", x.every, x.last, x.before, x.name)).collect::<Vec<_>>().join("\n")) }
pub fn today() -> i64 {
    unsafe { let mut d: SYSTEMTIME = zeroed(); GetLocalTime(&mut d); crate::card::day(&format!("{:04}-{:02}-{:02}", d.wYear, d.wMonth, d.wDay)).unwrap_or(0) }
}
impl Again {
    /// "Gym 3" = every three days; without a number once a week. A new one is to do today
    fn new(t: &str, day: i64) -> Again {
        let (name, every) = match t.rsplit_once(' ').and_then(|(a, b)| Some((a.trim(), b.parse::<i64>().ok().filter(|n| (1..=999).contains(n))?))) { Some((a, n)) if !a.is_empty() => (a, n), _ => (t, 7) };
        Again { every, last: day - every, before: day - every, name: name.into() }
    }
    fn click(&mut self, day: i64) { if self.last == day { self.last = self.before } else { (self.before, self.last) = (self.last, day) } }
    /// Days until it is due; under 0 = late
    fn left(&self, day: i64) -> i64 { self.last + self.every - day }
    fn says(&self, day: i64) -> String {
        if self.last == day { return "done".into(); }
        match self.left(day) { 0 => "today".into(), 1 => "tomorrow".into(), n if n < 0 => format!("late {}d", -n), n => format!("in {n} days") }
    }
}

// ---------------------------------------------------------------- the games you play most
static GAMES: Mutex<(Vec<(App, f64)>, Option<Instant>)> = Mutex::new((vec![], None));
fn games(s: &Store) -> Vec<(App, f64)> {
    let mut g = GAMES.lock().unwrap();
    if g.1.is_none_or(|t| t.elapsed() > Duration::from_secs(300)) {
        g.1 = Some(Instant::now());
        let s = s.clone();
        std::thread::spawn(move || { let l = crate::hours::most(&s, 3, s.on("top_all")).into_iter().map(|x| (x.0, x.1)).collect(); GAMES.lock().unwrap().0 = l });
    }
    g.0.clone()
}
fn hours(min: f64) -> String { if min < 60.0 { format!("{min:.0}m") } else { format!("{:.0}h", (min / 60.0).floor()) } }

// ---------------------------------------------------------------- a box
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Time, Pc, Games, Todo, Again, Sky, Fire, Disc, Dial }
/// The three looks of the boxes
pub const DOTS: u8 = 0;
pub const ROUND: u8 = 1;
pub const EMBER: u8 = 2;
pub const INK: u8 = 3;
pub const PANE: u8 = 4;
pub const SHARD: u8 = 5;
pub const ORBIT: u8 = 6;
pub const DUSK: u8 = 7;
/// Its corners are cut by the window, nothing stands over them
pub fn round_frame(look: u8) -> bool { look == ORBIT || look == DUSK }
/// The switches of the looks after PIXEL and DUSKAYDE
const OWN: [&str; 6] = ["em", "in", "sg", "rt", "gx", "ag"];
/// Its switch, how wide in dots. Which of them a theme has: Pixel::shown
const ALL: [(Kind, &str, i32); 9] = [(Kind::Time, "px", 150), (Kind::Pc, "px_pc", 138), (Kind::Games, "px_games", 138), (Kind::Todo, "px_todo", 138), (Kind::Again, "px_again", 138), (Kind::Sky, "px_wx", 150), (Kind::Fire, "px_fire", 138), (Kind::Disc, "px_disc", 138), (Kind::Dial, "px_dial", 138)];
/// Where it stands is kept: each theme has its own places, also for what is mixed in
fn at_key(i: usize, look: u8) -> String { format!("{}{i}", ["px_at", "dk_at", "em_at", "in_at", "sg_at", "rt_at", "gx_at", "ag_at"][look as usize]) }
impl Kind { pub fn key(self, look: u8) -> &'static str { if self == Kind::Time && look >= EMBER { OWN[look as usize - 2] } else { ALL[self as usize].1 } } }

pub struct Bit { grip: disc::Zone, pub h: HWND, pub kind: Kind, _target: Com, _root: Visual, under: Visual, pic: Visual, over: Visual, fire: Option<gold::Fire>, disc: Option<disc::Disc>, dial: Option<dial::Dial>, still: Option<Com>, home: u8, soon: Instant, pub look: u8, u: f32, rel: f32, high: i32, shown: String, seen: bool, pub typing: Option<String>, up: bool, rows: Vec<(i32, i32, usize)>, spot: Option<(i32, i32)> } // spot: where it was before the screens changed, when you never moved it; rows: from, to, which task
pub struct Pixel { pub l: Vec<Bit>, pub base: u8, taken: Vec<RECT> } // taken: the clock and the panel

/// Draws on the grid
pub struct Dots<'a, 'b> { pub p: &'a Pen<'b>, pub d: f32 }
impl Dots<'_, '_> {
    unsafe fn fill(&self, x: i32, y: i32, w: i32, h: i32, c: Color) { if w > 0 && h > 0 { self.p.fill(rect(x as f32 * self.d, y as f32 * self.d, w as f32 * self.d, h as f32 * self.d), 0.0, c) } }
    /// z = dots for one dot of the letter
    unsafe fn shape(&self, l: &str, x: i32, y: i32, z: i32, c: impl Fn(u8) -> Option<Color>) {
        for (j, r) in l.split('/').enumerate() {
            let r = r.as_bytes();
            let mut i = 0;
            while i < r.len() {
                let n = r[i..].iter().take_while(|b| **b == r[i]).count(); // a whole run at once
                if let Some(c) = c(r[i]) { self.fill(x + i as i32 * z, y + j as i32 * z, n as i32 * z, z, c) }
                i += n;
            }
        }
    }
    pub unsafe fn text(&self, s: &str, x: i32, y: i32, z: i32, c: Color) {
        if crate::ar::get(s).is_some() { return self.smooth(s, x, 400, y, z, c, Al::L); }
        self.dots(s, x, y, z, c)
    }
    unsafe fn dots(&self, s: &str, mut x: i32, y: i32, z: i32, c: Color) {
        for l in s.chars().filter_map(letter) { self.shape(l, x, y, z, |b| (b == b'#').then_some(c)); x += (broad(l) + 1) * z }
    }
    /// Any writing: ours in dots, others as usual, in the room it has
    unsafe fn any(&self, s: &str, x: i32, y: i32, w: i32, c: Color) {
        if crate::ar::get(s).is_some() { return self.smooth(s, x, w, y, 1, c, Al::L); }
        let s = &*crate::ar::of(s);
        if ours(s) { return self.dots(&cut(s, w), x, y, 1, c); }
        let r = s.chars().any(|c| ('\u{590}'..'\u{900}').contains(&c));
        self.p.text(s, rect(x as f32 * self.d, (y - 3) as f32 * self.d, w as f32 * self.d, 13.0 * self.d), 8.6 * self.d, false, c, if r { Al::R } else { Al::L })
    }
    /// Arabic has no dots of its own: a usual font, as high as those
    unsafe fn smooth(&self, s: &str, x: i32, w: i32, y: i32, z: i32, c: Color, al: Al) {
        self.p.text(s, rect(x as f32 * self.d, (y - 3 * z) as f32 * self.d, w as f32 * self.d, (13 * z) as f32 * self.d), 8.8 * self.d * z as f32, true, c, al)
    }
    pub unsafe fn right(&self, s: &str, r: i32, y: i32, c: Color) { if crate::ar::get(s).is_some() { return self.smooth(s, r - 400, 400, y, 1, c, Al::R); } self.text(s, r - long(s), y, 1, c) }
    unsafe fn mid(&self, s: &str, m: i32, y: i32, c: Color) { if crate::ar::get(s).is_some() { return self.smooth(s, m - 60, 120, y, 1, c, Al::C); } self.text(s, m - long(s) / 2, y, 1, c) }
}
/// As much of it as there is room for
pub fn cut(s: &str, w: i32) -> String {
    if long(s) <= w { return s.into(); }
    let mut t: String = s.into();
    while !t.is_empty() && long(&t) + 5 > w { t.pop(); }
    format!("{}..", t.trim_end())
}
/// In up to two lines
fn lines(s: &str, w: i32) -> Vec<String> {
    if !ours(s) || long(s) <= w { return vec![s.into()]; }
    let mut a = String::new();
    for x in s.split(' ') { let n = if a.is_empty() { x.to_string() } else { format!("{a} {x}") }; if long(&n) > w { break; } a = n }
    if a.is_empty() { return vec![cut(s, w)]; }
    vec![a.clone(), cut(s[a.len()..].trim_start(), w)]
}

/// On its window; without one as a picture by itself
unsafe fn put(g: &Gfx, v: &Visual, alone: bool, w: f32, h: f32, k: f32, f: impl FnOnce(&Pen)) -> Option<Com> { if alone { g.still((w * k).ceil().max(1.0) as u32, (h * k).ceil().max(1.0) as u32, k, f) } else { g.paint(v, w, h, k, f); None } }

impl Bit {
    unsafe fn new(g: &Gfx, s: &Store, class: &[u16], i: usize, look: u8, home: u8) -> Bit {
        let kind = ALL[i].0;
        let c: Vec<f32> = s.text(&at_key(i, home)).split(' ').filter_map(|x| x.parse().ok()).collect();
        let (x, y, rel) = if c.len() == 3 { (c[0] as i32, c[1] as i32, c[2].clamp(0.4, 5.0)) } else { (40, 40, 1.0) };
        let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), wide(&format!("Duskayde {kind:?}")).as_ptr(), WS_POPUP | WS_THICKFRAME, x, y, 300, 100, null_mut(), null_mut(), GetModuleHandleW(null()), null());
        crate::own(h);
        let (root, under, pic, over) = (g.visual(), g.visual(), g.visual(), g.visual());
        for v in [&pic, &under, &over] { root.add(v) }
        Bit { grip: disc::Zone::Record, h, kind, _target: g.attach(h, &root), _root: root, under, pic, over, fire: None, disc: None, dial: None, still: None, home, spot: None, soon: Instant::now(), look, u: 0.0, rel, high: 60, shown: String::new(), seen: true, typing: None, up: false, rows: vec![] }
    }
    fn wide(&self) -> i32 { if self.kind == Kind::Dial { return dial::WIDE; } match self.look { DOTS => ALL[self.kind as usize].2, ROUND => soft::WIDE, INK => paper::WIDE, EMBER => gold::WIDE, _ => three::WIDE } }
    /// Pixels for one unit: whole ones for a dot
    unsafe fn unit(&self) -> f32 { if self.look != DOTS { (scale(self.h) * self.rel).clamp(0.4, 5.0) } else { (2.0 * scale(self.h) * self.rel).round().clamp(1.0, 12.0) } }
    fn px(&self, v: i32) -> i32 { (v as f32 * self.u).round() as i32 }
    fn gap(&self) -> i32 { self.px(if self.look != DOTS { 12 } else { 4 }) }
    /// Its window as big as what is in it
    unsafe fn fit(&mut self) {
        if self.h.is_null() { self.u = self.rel; return; } // only a picture: sample.rs
        self.u = self.unit();
        SetWindowPos(self.h, null_mut(), 0, 0, self.px(self.wide()), self.px(self.high), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        self.shown.clear();
    }
    pub unsafe fn step(&mut self, g: &Gfx, s: &Store, t: Theme) {
        if self.kind == Kind::Fire && !(s.on("notch") && s.on("notch_timer")) && crate::pocket::TIMER.lock().unwrap().check() { // nobody else looks after the time then
            if s.on("notch_focus") { crate::pocket::round_next(s.num("notch_fmin", 25.0) as f64, s.num("notch_bmin", 5.0) as f64) }
            if s.on("notch_beep") && std::env::var_os("DUSKAYDE_DATA").is_none() { crate::sound::play("glass", crate::sound::Ev::Open, (s.num("snd_vol", 60.0) / 100.0).max(0.5), s.dir.join("click.wav")) }
        }
        self.seen = visible(self.h) || self.up;
        if self.kind == Kind::Dial { self.round(g, s, t) } else if self.seen || self.shown.is_empty() { self.draw(g, s, t) }
        let mut d: SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        SetTimer(self.h, 1, 1005 - d.wMilliseconds as u32, None);
        if self.kind == Kind::Fire {
            if self.seen && s.on("em_move") { SetTimer(self.h, 2, 33, None); } else { KillTimer(self.h, 2); self.burn(g, s) }
        }
        if self.kind == Kind::Disc { self.spin(g, s, t) }
    }
    /// The big clock of a background
    unsafe fn round(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let high = dial::high(self.look);
        if self.u == 0.0 || self.high != high { self.high = high; self.fit(); keep_on_screen(self.h) }
        self.aim();
        if !self.seen && !self.shown.is_empty() && !self.dial.as_ref().is_some_and(|d| d.waits()) { KillTimer(self.h, 2); return; }
        self.shown = "dial".into();
        let more = self.dial.get_or_insert_with(dial::Dial::new).step(g, s, t.red, self.look, self.u, self.seen, &self.under, &self.over);
        if more { SetTimer(self.h, 2, 33, None); } else { KillTimer(self.h, 2); }
    }
    /// The record: the graphics card turns it, we only move the arm and its light
    pub unsafe fn spin(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let _t = crate::tint::on(g, crate::mix::suit_of(self.look), crate::tint::BOXES);
        if self.u <= 0.0 { return; }
        self.aim();
        let (m, k) = (crate::media::now(), disc::skin(s, &t, self.look));
        let d = self.disc.get_or_insert_with(|| disc::Disc::new(g, &self.under, &self.over, self.look));
        d.dress(g, &k, self.u, &m);
        let more = d.step(g, &k, &m, self.seen, s.on("px_disc_l"));
        if more || self.soon.elapsed() < Duration::from_millis(1500) { SetTimer(self.h, 2, 33, None); } else { KillTimer(self.h, 2); }
    }
    /// AFTERGLOW: its colours are those of what lies behind it
    unsafe fn aim(&self) {
        if self.look != DUSK { return; }
        let mut r: RECT = zeroed();
        let there = !self.h.is_null() && GetWindowRect(self.h, &mut r) != 0;
        crate::dusk::aim(there.then_some(r), crate::tint::BOXES, (self.wide() as f32, self.high.max(1) as f32))
    }
    /// A place in its window, in the measure of the record
    fn on_disc(&self, x: i32, y: i32) -> (f32, f32) {
        let u = if self.look == DOTS { self.u * 138.0 / 300.0 } else { self.u }.max(0.1);
        let (ox, oy, _) = disc::room(self.look);
        (x as f32 / u - ox, y as f32 / u - oy)
    }
    /// The mouse on it: 0 down, 1 moves, 2 up, 3 taken away
    pub unsafe fn disc_mouse(&mut self, what: u8, x: i32, y: i32) {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
        let (x, y) = self.on_disc(x, y);
        let Some(d) = &mut self.disc else { return };
        match what {
            0 => if let Some(z) = disc::zone(x, y) { self.grip = z; if d.press(z, x, y) { SetCapture(self.h); } },
            1 => d.drag(self.grip == disc::Zone::Arm, x, y),
            2 => if d.held.is_some() { d.drop(); ReleaseCapture(); },
            _ => d.held = None,
        }
        self.soon = Instant::now();
    }
    /// Something to click there?
    pub fn touch(&self, x: i32, y: i32) -> bool { if self.kind == Kind::Disc { let (x, y) = self.on_disc(x, y); disc::zone(x, y).is_some() } else { self.hit(y).is_some() } }
    /// The bonfire, thirty times a second while you see it
    pub unsafe fn burn(&mut self, g: &Gfx, s: &Store) {
        let _t = crate::tint::on(g, crate::mix::suit_of(self.look), crate::tint::BOXES);
        if self.u > 0.0 && self.fire.as_ref().is_none_or(|f| f.scale() != self.u) {
            if self.fire.take().is_some() { // another size: all of it anew
                for (old, new) in [(&mut self.under, g.visual()), (&mut self.over, g.visual())] { self._root.remove(old); self._root.add(&new); *old = new }
            }
            self.fire = gold::Fire::new(g, &self.under, &self.over, self.u);
        }
        if let Some(f) = &mut self.fire { f.step(s.on("em_move")); g.commit() }
    }
    unsafe fn draw(&mut self, g: &Gfx, s: &Store, t: Theme) {
        let _t = crate::tint::on(g, crate::mix::suit_of(self.look), crate::tint::BOXES);
        let mut d: SYSTEMTIME = zeroed();
        GetLocalTime(&mut d);
        let mut n = if self.kind == Kind::Pc && !self.h.is_null() { readings::now() } else { Now::default() };
        let mut air = if self.h.is_null() { None } else if self.kind == Kind::Sky || self.kind == Kind::Time && Pixel::sky_in_clock(s) { Some(air(s)) } else { None };
        let mut games = if self.kind == Kind::Games { games(s) } else { vec![] };
        let mut tasks = if self.kind == Kind::Todo && !self.h.is_null() { tasks(s) } else { vec![] };
        let num = |v: Option<f32>| v.map_or("--".to_string(), |v| format!("{v:.0}%"));
        let warm = |v: Option<f32>| v.filter(|_| s.on("w_temps")).map_or(String::new(), |v| format!("{v:.0}\u{b0}"));
        let more = s.on("px_more");
        let (net_on, sun_on, many) = (s.on("px_net"), s.on("px_sun"), s.on("px_many"));
        let (mut again, day) = if self.kind == Kind::Again { (agains(s), today()) } else { (vec![], 0) };
        self.stand_in(&mut n, &mut air, &mut games, &mut tasks, &mut again);
        let net = n.net.unwrap_or((0.0, 0.0));
        let fire = crate::pocket::timer();
        if self.kind == Kind::Fire { if fire.begun() { gold::OUT.store(false, Relaxed) } else if fire.rings() { gold::OUT.store(true, Relaxed) } }
        let song = if self.kind == Kind::Disc { crate::media::now() } else { None };
        let held = self.disc.as_ref().and_then(|d| d.held);
        let play = s.on("w_game") && !s.playing.is_empty();
        let key = match self.kind {
            Kind::Time => format!("{sun_on} {} {} {} {:?} {} {:?} {}", d.wHour, d.wMinute, d.wDay, s.on("w_seconds").then_some(d.wSecond), s.on("w_24h"), air, if play { &s.playing } else { "" }),
            Kind::Sky => format!("{sun_on} {} {} {} {} {air:?} {}", d.wHour, d.wMinute, d.wDay, s.on("w_24h"), s.text("px_where")),
            Kind::Pc => format!("{:?} {more}{net_on}{many} {} {} {:?}", [(n.cpu, n.cpu_temp), (n.gpu, n.gpu_temp), (n.ram, None)].map(|r| num(r.0) + &warm(r.1)), bytes(net.0), bytes(net.1), n.disks.iter().map(|d| (d.name, d.free >> 30)).collect::<Vec<_>>()),
            Kind::Games => format!("{:?}", games.iter().map(|g| (&g.0.name, hours(g.1))).collect::<Vec<_>>()), Kind::Todo => format!("{tasks:?}"), Kind::Again => format!("{again:?} {day}"),
            Kind::Dial => String::new(),
            Kind::Disc => format!("{} {:?}", disc::key(&song, held), { let k = disc::skin(s, &t, self.look); [k.line, k.main, k.text] }),
            Kind::Fire => format!("{} {} {} {} {:?} {}", crate::pocket::face(fire.left()), fire.runs(), fire.begun(), fire.rings(), crate::pocket::round(), s.num("notch_fmin", 25.0)),
        } + &if self.look == DUSK { self.aim(); crate::dusk::mark() } else { String::new() } + &format!("{:?}{:?}{many}{} {}", self.typing, s.clear("w_scene"), s.text("in_mode"), crate::tint::mark(crate::mix::suit_of(self.look), crate::tint::BOXES));
        if key == self.shown { return; }
        if self.look != DOTS {
            if crate::ar::on() { for a in &mut again { a.name = crate::ar::raw(&a.name) } }
            let v = soft::Shown { kind: self.kind, air: &air, games: &games, tasks: &tasks, again: &again, day, typing: self.typing.as_ref().map(|x| format!("{x}_")), time: d, place: whose(s) };
            let playing = if play && !s.playing.is_empty() { crate::ar::raw(&s.playing) } else { String::new() };
            let more = gold::More { now: &n, playing: &playing };
            let look = self.look;
            let (high, rows) = match look { EMBER => gold::high(g, s, &v, &more), INK => paper::high(g, s, &v, &more), ROUND => soft::high(g, s, &v), _ => three::high(g, s, &v, &more, look) };
            if high != self.high || self.u == 0.0 { self.high = high; self.fit(); if !self.h.is_null() { keep_on_screen(self.h) } }
            self.aim();
            self.shown = key;
            let (w, h) = (self.wide() as f32, self.high as f32);
            g.round_clip(&self._root, w * self.u, h * self.u, if look >= EMBER { 0.0 } else { 14.0 * self.u });
            g.face.set(match look { EMBER => "Georgia", INK => paper::FACE, ROUND => "", _ => three::face(look) });
            let mut hot = vec![];
            crate::ink::set_night(look == INK && s.text("in_mode") == "night");
            let still = put(g, &self.pic, self.h.is_null(), w, h, self.u, |p| { hot = match look { EMBER => gold::draw(p, s, &v, &more, &rows, high), INK => paper::draw(p, s, &v, &more, &rows, high), ROUND => soft::draw(p, s, t, &v, &rows, high), _ => three::draw(p, s, &v, &more, &rows, high, look) }; if self.kind == Kind::Disc { disc::face(p, &disc::skin(s, &t, look), &song, held, look) } });
            g.face.set("");
            crate::ink::set_night(false);
            (self.rows, self.still) = (hot, still);
            return g.commit();
        }
        let w = self.wide();
        // how high: only the list and the readings change it
        let shown = tasks.len().min(MOST);
        let rows: Vec<Vec<String>> = tasks.iter().take(MOST).map(|x| lines(&x.1, w - PAD * 2 - 11)).collect();
        let high = match self.kind {
            Kind::Time => if air.is_some() { if sun_on { 129 } else { 98 } } else { 57 },
            Kind::Pc => PAD * 2 + 3 * 17 - 4 + if net_on { 12 } else { 0 } + if more { n.disks.len() as i32 * 17 } else { 0 },
            Kind::Again => PAD * 2 + 7 + again.len().clamp(1, MOST) as i32 * 13 + 12,
            Kind::Disc => 127,
            Kind::Games | Kind::Sky | Kind::Fire | Kind::Dial => PAD * 2 + 7 + 3 * 12,
            Kind::Todo => PAD * 2 + 7 + rows.iter().map(|r| 12 + (r.len() as i32 - 1) * 10).sum::<i32>() + (tasks.len() > shown) as i32 * 12 + 12,
        };
        if high != self.high || self.u == 0.0 { self.high = high; self.fit(); if !self.h.is_null() { keep_on_screen(self.h) } }
        self.shown = key;
        self.rows.clear();
        let (h, r) = (self.high, w - PAD);
        let mut hot = vec![];
        let typing = self.typing.as_ref().map(|x| format!("{x}_"));
        let still = put(g, &self.pic, self.h.is_null(), w as f32 * self.u, h as f32 * self.u, 1.0, |p| {
            let q = Dots { p, d: self.u };
            q.fill(0, 0, w, h, t.bg.a(0.93 * (1.0 - s.clear("w_scene"))));
            for (x, y, w, h) in [(0, 0, w, 1), (0, h - 1, w, 1), (0, 1, 1, h - 2), (w - 1, 1, 1, h - 2)] { q.fill(x, y, w, h, t.red) }
            let bar = |y: i32, v: Option<f32>, c: Color| { q.fill(PAD, y, w - PAD * 2, 3, t.dim.a(0.28)); q.fill(PAD, y, ((w - PAD * 2) as f32 * v.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0).round() as i32, 3, c) };
            // what you type: its end stays in sight
            let enter = |x: i32, y: i32, w: i32, text: &str| { let mut c: Vec<char> = text.chars().collect(); if ours(text) { while long(&c.iter().collect::<String>()) > w { c.remove(0); } } q.any(&c.iter().collect::<String>(), x, y, w, t.text) };
            match self.kind {
                Kind::Time => {
                    let full = s.on("w_24h");
                    let time = if full { format!("{:02}:{:02}", d.wHour, d.wMinute) } else { format!("{}:{:02}", (d.wHour + 11) % 12 + 1, d.wMinute) };
                    q.text(&time, PAD, PAD, 4, t.text);
                    let x = PAD + long(&time) * 4 + 6;
                    if s.on("w_seconds") { q.text(&format!("{:02}", d.wSecond), x, PAD, 1, t.steel) }
                    if !full { q.text(if d.wHour < 12 { "AM" } else { "PM" }, x, PAD + 21, 1, t.dim) }
                    let now = if let Some(Got::Here(k)) = &air { format!("{}\u{b0}", k.now) } else { String::new() };
                    let date = format!("{} {} {}", DAY[d.wDayOfWeek as usize % 7], d.wDay, MONTH[(d.wMonth as usize + 11) % 12]);
                    q.any(if play { &s.playing } else { &date }, PAD, 42, w - PAD * 2 - long(&now) - 6, t.steel);
                    let here = if let Some(Got::Here(k)) = &air { Some(k) } else { None };
                    if let Some(k) = here.filter(|_| long(&time) * 4 <= 100) { // the sky of this moment beside the time
                        q.shape(sky(k.code, k.day), r - 13, PAD + 1, 1, tint);
                        q.right(&now, r, PAD + 15, t.text);
                    } else { q.right(&now, r, 42, t.steel) }
                    let Some(air) = &air else { return };
                    let low = if sun_on { 31 } else { 0 };
                    if let (true, Some((up, down))) = (sun_on, here.and_then(|k| k.sun)) { // the way of the sun, at night that of the moon
                        let (min, long_day) = (d.wHour as i32 * 60 + d.wMinute as i32, (up..down).contains(&(d.wHour as i32 * 60 + d.wMinute as i32)));
                        let f = if long_day { (min - up) as f32 / (down - up) as f32 } else { ((min - down).rem_euclid(1440)) as f32 / (1440 - down + up) as f32 };
                        let m = w / 2;
                        let spot = |f: f32| { let a = f * std::f32::consts::PI; (m - (a.cos() * 60.0) as i32, 76 - (a.sin() * 19.0) as i32) };
                        q.fill(PAD, 77, w - PAD * 2, 1, t.dim.a(0.35));
                        for i in 0..=36 { let g = i as f32 / 36.0; let (x, y) = spot(g); q.fill(x, y, 1, 1, if g <= f { t.red } else { t.dim }) }
                        let (x, y) = spot(f);
                        q.fill(x - 3, y - 3, 7, 7, Color(t.bg.0, t.bg.1, t.bg.2, 1.0));
                        q.shape(if long_day { ".###./#####/#####/#####/.###." } else { ".##../##.../##.../###.#/.###." }, x - 2, y - 2, 1, |b| (b == b'#').then_some(if long_day { hex(0xFFD166) } else { hex(0xD9DCF2) }));
                        let clock = |m: i32| if full { format!("{}:{:02}", m / 60, m % 60) } else { format!("{}:{:02}", (m / 60 + 11) % 12 + 1, m % 60) };
                        let (a, b) = if long_day { (format!("Rise {}", clock(up)), format!("Set {}", clock(down))) } else { (format!("Set {}", clock(down)), format!("Rise {}", clock(up))) };
                        q.text(&a, PAD, 81, 1, t.dim);
                        q.right(&b, r, 81, t.dim);
                    }
                    if low == 0 || here.is_none() { for x in (PAD..r).step_by(4) { q.fill(x, 54, 2, 1, t.dim.a(0.6)) } }
                    if let Some(x) = &typing { q.text("City, then Enter", PAD, 61, 1, t.dim); enter(PAD, 75, w - PAD * 2, x); return; }
                    match air {
                        Got::Here(k) => for i in 0..4usize { // today and the next three days
                            let Some((code, max, min)) = k.days.get(i) else { continue };
                            let m = PAD + (w - PAD * 2) * (2 * i as i32 + 1) / 8;
                            q.mid(if i == 0 { "Today" } else { DAY[(d.wDayOfWeek as usize + i) % 7] }, m, 59 + low, t.dim);
                            q.shape(sky(*code, true), m - 6, 70 + low, 1, tint);
                            let both = format!("{max}/{min}");
                            q.mid(&if long(&both) > 33 { format!("{max}\u{b0}") } else { both }, m, 83 + low, t.text);
                        },
                        x => {
                            let (a, b) = match x { Got::NoCity if s.text("px_city").is_empty() => ("Weather", "Click: set your city"), Got::NoCity => ("City not found", "Click: try again"), Got::NoNet => ("No weather now", "It tries again"), _ => ("Weather", "Looking...") };
                            q.text(a, PAD, 61, 1, t.dim);
                            q.text(b, PAD, 75, 1, t.text);
                            hot.push((54, h, 0));
                        }
                    }
                }
                Kind::Sky | Kind::Fire | Kind::Dial => {}
                Kind::Disc => disc::face_dots(&q, &disc::skin(s, &t, DOTS), &song, held),
                Kind::Pc => {
                    let mut y = PAD;
                    for (name, v, tp, c) in [("CPU", n.cpu, n.cpu_temp, 0x5EEABE), ("GPU", n.gpu, n.gpu_temp, 0x6EAAFF), ("RAM", n.ram, None, 0xFFB060)] {
                        q.text(name, PAD, y, 1, t.text);
                        q.right(&warm(tp), r - 36, y, t.dim);
                        q.right(&num(v), r, y, t.text);
                        bar(y + 10, v, if many { hex(c) } else { t.red });
                        y += 17;
                    }
                    if net_on {
                        q.text(&format!("\u{2193} {}", bytes(net.0)), PAD, y, 1, t.steel);
                        q.right(&format!("\u{2191} {}", bytes(net.1)), r, y, t.steel);
                        y += 12;
                    }
                    if !more { return; }
                    for d in &n.disks {
                        q.text(&format!("{}:", d.name), PAD, y, 1, t.text);
                        q.right(&format!("{} free", bytes(d.free as f64)), r, y, t.dim);
                        bar(y + 10, Some(d.used), if d.used >= 90.0 { t.red } else { t.steel });
                        y += 17;
                    }
                }
                Kind::Games => {
                    q.text("Games", PAD, PAD, 1, t.steel);
                    q.right("Top", r, PAD, t.steel);
                    if games.is_empty() { q.text("Play something", PAD, PAD + 12, 1, t.dim) }
                    for (i, (game, min)) in games.iter().enumerate() {
                        let name = &game.name;
                        let (y, h) = (PAD + 12 + i as i32 * 12, hours(*min));
                        if many { q.fill(PAD - 1, y - 1, 7, 9, hex([0xFFC45A, 0xBEC4D8, 0xCE8260][i % 3])) }
                        q.text(&(i + 1).to_string(), PAD, y, 1, if many { Color(t.bg.0, t.bg.1, t.bg.2, 1.0) } else { t.red });
                        hot.push((y - 2, y + 10, i));
                        q.any(&crate::ar::raw(name), PAD + 10, y, w - PAD * 2 - 10 - long(&h) - 5, t.text);
                        q.right(&h, r, y, t.dim);
                    }
                }
                Kind::Again => {
                    let due = again.iter().filter(|a| a.left(day) <= 0).count();
                    q.text("Repeat", PAD, PAD, 1, t.steel);
                    q.right(&due.to_string(), r, PAD, t.steel);
                    let mut y = PAD + 12;
                    if again.is_empty() { q.text("Like: Gym 3 = 3 days", PAD, y, 1, t.dim); y += 13 }
                    for (i, a) in again.iter().take(MOST).enumerate() {
                        let (left, said) = (a.left(day), a.says(day));
                        let c = if left < 0 { t.red } else if left == 0 { hex(0xFFD166) } else { t.steel };
                        q.any(&crate::ar::raw(&a.name), PAD, y, w - PAD * 2 - long(&said) - 5, t.text);
                        q.right(&said, r, y, if left > 0 { t.dim } else { c });
                        q.fill(PAD, y + 9, w - PAD * 2, 1, t.dim.a(0.28));
                        q.fill(PAD, y + 9, ((w - PAD * 2) as f32 * (1.0 - left as f32 / a.every as f32).clamp(0.0, 1.0)) as i32, 1, c);
                        hot.push((y - 2, y + 11, i));
                        y += 13;
                    }
                    match &typing { Some(x) => { q.text("+", PAD, y, 1, t.red); enter(PAD + 11, y, w - PAD * 2 - 11, x) } None => { q.text("+", PAD, y, 1, t.dim); q.text("New", PAD + 11, y, 1, t.dim) } }
                    hot.push((y - 2, h, usize::MAX));
                }
                Kind::Todo => {
                    q.text("To do", PAD, PAD, 1, t.steel);
                    q.right(&format!("{}/{}", tasks.iter().filter(|x| x.0).count(), tasks.len()), r, PAD, t.steel);
                    let mut y = PAD + 12;
                    for (i, l) in rows.iter().enumerate() {
                        let done = tasks[i].0;
                        q.fill(PAD, y, 7, 7, if done { t.red } else { t.dim });
                        if !done { q.fill(PAD + 1, y + 1, 5, 5, Color(t.bg.0, t.bg.1, t.bg.2, 1.0)) }
                        for (j, x) in l.iter().enumerate() { q.any(&crate::ar::raw(x), PAD + 11, y + j as i32 * 10, w - PAD * 2 - 11, if done { t.dim } else { t.text }); if done && ours(x) { q.fill(PAD + 10, y + j as i32 * 10 + 3, long(x) + 2, 1, t.dim) } }
                        let to = y + 12 + (l.len() as i32 - 1) * 10;
                        hot.push((y - 2, to - 2, i));
                        y = to;
                    }
                    if tasks.len() > shown { q.text(&format!("and {} more", tasks.len() - shown), PAD + 11, y, 1, t.dim); y += 12 }
                    match &typing { Some(x) => { q.text("+", PAD, y, 1, t.red); enter(PAD + 11, y, w - PAD * 2 - 11, x) } None => { q.text("+", PAD, y, 1, t.dim); q.text("New", PAD + 11, y, 1, t.dim) } }
                    hot.push((y - 2, h, usize::MAX));
                }
            }
        });
        (self.rows, self.still) = (hot, still);
        g.commit();
    }
    /// What is under the mouse, in pixels of the window
    pub fn hit(&self, y: i32) -> Option<usize> { let y = (y as f32 / self.u.max(0.1)) as i32; self.rows.iter().find(|r| (r.0..r.1).contains(&y)).map(|r| r.2) }
    pub unsafe fn write(&mut self, up: bool) {
        if up { self.up = true; SetWindowLongPtrW(self.h, GWLP_HWNDPARENT, 0); SetWindowPos(self.h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        SetForegroundWindow(self.h);
        SetFocus(self.h);
        self.typing = Some(String::new()); // after that: while it comes to the front Windows takes the keyboard away once
    }
    pub unsafe fn click(&mut self, s: &mut Store, y: i32) {
        match (self.kind, self.hit(y)) {
            (Kind::Fire, _) => { gold::click(s); self.shown.clear() }
            (Kind::Todo | Kind::Again, Some(usize::MAX)) | (Kind::Time | Kind::Sky, Some(_)) => if self.typing.is_none() { self.write(false) },
            (Kind::Todo, Some(i)) => { let mut l = tasks(s); if let Some(x) = l.get_mut(i) { x.0 = !x.0; keep(s, &l) } }
            (Kind::Again, Some(i)) => { let mut l = agains(s); if let Some(x) = l.get_mut(i) { x.click(today()); keep_agains(s, &l) } }
            _ => {}
        }
    }
    /// The game under the mouse
    pub fn game(&self, y: i32) -> Option<App> { if self.kind != Kind::Games { return None; } let i = self.hit(y)?; GAMES.lock().unwrap().0.get(i).map(|g| g.0.clone()) }
    pub unsafe fn key(&mut self, s: &mut Store, c: char) {
        let Some(t) = &mut self.typing else { return };
        match c { '\r' => self.done(s, true), '\u{1b}' => self.done(s, false), '\u{8}' => { t.pop(); } c if !c.is_control() && c != '|' && t.chars().count() < 80 => t.push(c), _ => {} }
    }
    /// Enter, or another window: it is kept. Esc: it is not
    pub unsafe fn done(&mut self, s: &mut Store, yes: bool) {
        let Some(t) = self.typing.take() else { return };
        let t = t.trim().to_string();
        if yes && !t.is_empty() {
            match self.kind { Kind::Todo => { let mut l = tasks(s); l.push((false, t)); keep(s, &l) } Kind::Again => { let mut l = agains(s); l.push(Again::new(&t, today())); keep_agains(s, &l) } _ => city(s, &t) }
        }
        if self.up { self.up = false; SetWindowPos(self.h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); crate::own(self.h); SetWindowPos(self.h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }
    pub fn over(&self) -> bool { self.up }
    /// An edge is pulled: it grows by whole dots
    pub unsafe fn pull(&mut self, edge: u32, r: &mut RECT) {
        let side = !matches!(edge, 3 | 6);
        let u = if side { (r.right - r.left) as f32 / self.wide() as f32 } else { (r.bottom - r.top) as f32 / self.high as f32 };
        (self.u, self.rel) = if self.look != DOTS { let u = u.clamp(0.5, 5.0); (u, u / scale(self.h)) } else { let u = u.round().clamp(1.0, 12.0); (u, u / (2.0 * scale(self.h))) };
        let (w, h) = (self.px(self.wide()), self.px(self.high));
        if matches!(edge, 1 | 4 | 7) { r.left = r.right - w } else { r.right = r.left + w }
        if matches!(edge, 3 | 4 | 5) { r.top = r.bottom - h } else { r.bottom = r.top + h }
        self.shown.clear();
    }
}
/// Another city; empty = none
pub fn city(s: &mut Store, name: &str) {
    s.put("px_where", String::new());
    s.put("px_city", name.into());
    let mut a = AIR.lock().unwrap();
    (a.got, a.at, a.place) = (Got::Nothing, None, None);
}
/// The city as the weather service knows it
pub fn whose(s: &Store) -> String { s.text("px_where").splitn(3, ' ').nth(2).unwrap_or("").into() }

/// How high each one has to be so that none covers the other
fn below(l: &[RECT], gap: i32) -> Vec<i32> {
    let mut o: Vec<usize> = (0..l.len()).collect();
    o.sort_by_key(|i| l[*i].top);
    let mut y: Vec<i32> = l.iter().map(|r| r.top).collect();
    for n in 1..o.len() { for m in 0..n {
        let (a, b) = (o[m], o[n]);
        let (ea, hb) = (y[a] + l[a].bottom - l[a].top, l[b].bottom - l[b].top);
        if l[a].left < l[b].right && l[b].left < l[a].right && y[b] < ea && y[b] + hb > y[a] { y[b] = ea + gap }
    } }
    y
}

impl Pixel {
    pub fn on(s: &Store) -> bool { ALL.iter().any(|a| Self::shown(s, a.0).is_some()) }
    /// The look of the theme that is on
    pub fn base(s: &Store) -> u8 { OWN.iter().position(|k| s.on(k)).map(|i| i as u8 + 2).or(s.on("px").then_some(DOTS)).unwrap_or(ROUND) }
    /// The clock: out of which look; ROUND = the usual one (widget.rs)
    fn clock(s: &Store, base: u8) -> u8 { crate::mix::chosen(s, "time").map_or(base, crate::mix::look) }
    /// Is this box there, and in which look: that of the theme, or the one you mixed in
    pub fn shown(s: &Store, kind: Kind) -> Option<u8> {
        let base = Self::base(s);
        let clock = Self::clock(s, base);
        if kind == Kind::Time { return (clock != ROUND && s.on("widget")).then_some(clock); }
        if !s.on(ALL[kind as usize].1) { return None; }
        let mine = crate::mix::chosen(s, crate::mix::PIECES[crate::mix::piece(kind)].id).map(crate::mix::look);
        let there = base != ROUND || s.on("dk");
        match kind {
            Kind::Pc => match mine { Some(l) if l != ROUND => Some(l), _ if !s.on("widget") => (base != ROUND).then_some(base), _ if clock == ROUND => None, _ => Some(if base == ROUND || mine.is_some() { clock } else { base }) }, // the usual clock has them already
            Kind::Sky => mine.or(if clock == DOTS && s.on("widget") || !there { None } else if base == DOTS { (clock != DOTS).then_some(clock) } else { Some(base) }), // the clock of PIXEL has it already
            Kind::Fire => mine.or((base == EMBER).then_some(EMBER)),
            Kind::Dial => mine.or(Some(if base >= EMBER { base } else { PANE })),
            _ => mine.or(there.then_some(base)),
        }
    }
    pub fn sky_in_clock(s: &Store) -> bool { s.on("px_wx") && Self::shown(s, Kind::Time) == Some(DOTS) && Self::shown(s, Kind::Sky).is_none() }
    pub fn clock_has_readings(s: &Store) -> bool { s.on("widget") && Self::shown(s, Kind::Time).is_none() && Self::shown(s, Kind::Pc).is_none() }
    pub fn of(&mut self, h: HWND) -> Option<&mut Bit> { self.l.iter_mut().find(|b| b.h == h) }
    pub unsafe fn new(base: u8) -> Pixel { Pixel { l: vec![], base, taken: vec![] } }
    /// Every box there or not, as the settings say
    pub unsafe fn fit(&mut self, g: &Gfx, s: &mut Store, t: Theme, class: &[u16], taken: &[RECT]) {
        self.taken = taken.to_vec();
        let (home, soft) = (self.base, self.base != DOTS);
        for (i, (kind, _, w)) in ALL.into_iter().enumerate() {
            let look = Self::shown(s, kind);
            if let Some(n) = self.l.iter().position(|b| b.kind == kind && Some(b.look) != look) { let b = self.l.remove(n); DestroyWindow(b.h); } // gone, or out of another theme now
            let have = self.l.iter().position(|b| b.kind == kind);
            let at = &at_key(i, home);
            match (look, have) {
                (Some(look), None) => {
                    if kind == Kind::Pc { readings::start() }
                    let mut b = Bit::new(g, s, class, i, look, home);
                    if !s.text(at).is_empty() { b.fit() }
                    b.step(g, s, t);
                    if s.text(at).is_empty() && soft { // the first time: a free place at the right side
                        let mut r: Vec<RECT> = taken.to_vec();
                        r.extend(self.l.iter().map(|o| { let mut r: RECT = zeroed(); GetWindowRect(o.h, &mut r); r }));
                        let (x, y) = soft::free(b.px(b.wide()), b.px(b.high), b.px(20), (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)), &r);
                        SetWindowPos(b.h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    } else if s.text(at).is_empty() { // the first time: the time in the left corner, the others under each other in the right one
                        let (k, wide) = (b.u as i32, GetSystemMetrics(SM_CXSCREEN));
                        let mut y = 8 * k;
                        if i > 0 { for o in self.l.iter().filter(|o| o.kind != Kind::Time) { let mut r: RECT = zeroed(); GetWindowRect(o.h, &mut r); if r.right > wide - 40 * k && r.right <= wide { y = y.max(r.bottom + 4 * k) } } }
                        SetWindowPos(b.h, null_mut(), if i == 0 { 8 * k } else { wide - (w + 8) * k }, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                    keep_on_screen(b.h);
                    SetWindowPos(b.h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
                    self.l.push(b);
                    self.l.sort_by_key(|b| b.kind as usize);
                }
                _ => {}
            }
        }
        for b in &mut self.l { b.shown.clear(); b.step(g, s, t) }
        self.apart();
        self.want();
    }
    /// One grew (another line in it): what lies under it goes down, never one over the other
    pub unsafe fn apart(&self) {
        if !windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture().is_null() || self.l.iter().any(|b| b.up) { return; } // you are moving or writing
        let r: Vec<RECT> = self.l.iter().map(|b| { let mut r: RECT = zeroed(); GetWindowRect(b.h, &mut r); r }).collect();
        let over = |a: &RECT, b: &RECT| a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
        let (mut pushed, mut free) = (false, vec![]); // free: pushed, and not lying over the panel by your own wish
        for (b, (r, y)) in self.l.iter().zip(r.iter().zip(below(&r, self.l.first().map_or(8, |b| b.gap())))) {
            if y != r.top {
                SetWindowPos(b.h, null_mut(), r.left, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                keep_on_screen(b.h);
                pushed = true;
                if !self.taken.iter().any(|o| over(o, r)) { free.push(b.h) }
            }
        }
        if !pushed || self.base == DOTS { return; }
        // no room under it: a free place somewhere else, now that all the others stand where they stay
        let of = |h: HWND| { let mut r: RECT = zeroed(); GetWindowRect(h, &mut r); r };
        for b in self.l.iter().rev() {
            let (me, mut l) = (of(b.h), self.l.iter().filter(|o| o.h != b.h).map(|o| of(o.h)).collect::<Vec<_>>());
            if !l.iter().any(|o| over(o, &me)) && !(free.contains(&b.h) && self.taken.iter().any(|o| over(o, &me))) { continue; }
            l.extend(&self.taken);
            let (x, y) = soft::free(me.right - me.left, me.bottom - me.top, b.px(20), (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)), &l);
            SetWindowPos(b.h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    fn want(&self) { crate::media::also(2, self.l.iter().any(|b| b.kind == Kind::Disc && b.seen)); readings::BOX.store(self.l.iter().any(|b| b.kind == Kind::Pc && b.seen), Relaxed) }
    /// Once a second, one box
    pub unsafe fn second(&mut self, h: HWND, g: &Gfx, s: &mut Store, t: Theme) {
        if let Some(p) = AIR.lock().unwrap().place.take() { s.put("px_where", p) }
        if let Some(b) = self.of(h) { b.step(g, s, t) }
        self.apart();
        self.want();
    }
    /// Moved or sized: where it is now. Close to the edge of another box it goes in line with it
    /// The screens changed: back to its place when that screen is there, else as near as it goes. Only what you move yourself is written down
    pub unsafe fn home(&mut self, s: &Store) {
        let l: Vec<HWND> = self.l.iter().map(|b| b.h).collect();
        for h in l { self.home_of(h, s) } // all of them, before they make room for each other
    }
    unsafe fn home_of(&mut self, h: HWND, s: &Store) {
        let Some(b) = self.of(h) else { return };
        b.fit();
        let c: Vec<i32> = s.text(&at_key(b.kind as usize, b.home)).split(' ').take(2).filter_map(|x| x.parse().ok()).collect();
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        let (x, y) = if c.len() == 2 { (c[0], c[1]) } else { *b.spot.get_or_insert((r.left, r.top)) };
        SetWindowPos(h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        keep_on_screen(h);
    }
    pub unsafe fn moved(&mut self, h: HWND, s: &mut Store) {
        let boxes: Vec<RECT> = self.l.iter().filter(|b| b.h != h && IsWindowVisible(b.h) != 0).map(|b| { let mut r: RECT = zeroed(); GetWindowRect(b.h, &mut r); r }).collect();
        let Some(b) = self.of(h) else { return };
        b.fit();
        let mut r: RECT = zeroed();
        GetWindowRect(h, &mut r);
        let (x, y) = line_up(&r, &boxes, b.gap());
        SetWindowPos(h, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        keep_on_screen(h);
        GetWindowRect(h, &mut r);
        s.put(&at_key(b.kind as usize, b.home), format!("{} {} {}", r.left, r.top, b.rel));
    }
    pub unsafe fn show(&self, on: bool) { for b in &self.l { if on { ShowWindow(b.h, SW_SHOWNA); } else { crate::guest::hide(b.h) } } }
    pub unsafe fn close(self) { crate::media::also(2, false); for b in &self.l { DestroyWindow(b.h); } readings::BOX.store(false, Relaxed) }
}
/// Where it goes: left or right edges alike, tops alike, or a small gap under or over another one
fn line_up(r: &RECT, l: &[RECT], gap: i32) -> (i32, i32) {
    let (w, h, near) = (r.right - r.left, r.bottom - r.top, gap * 2);
    let best = |now: i32, v: Vec<i32>| v.into_iter().filter(|x| (x - now).abs() <= near).min_by_key(|x| (x - now).abs()).unwrap_or(now);
    let close = |a: &&RECT| a.left < r.right + near * 4 && a.right > r.left - near * 4 && a.top < r.bottom + near * 4 && a.bottom > r.top - near * 4;
    let l: Vec<&RECT> = l.iter().filter(close).collect();
    (best(r.left, l.iter().flat_map(|a| [a.left, a.right - w, a.right + gap, a.left - gap - w]).collect()), best(r.top, l.iter().flat_map(|a| [a.top, a.bottom - h, a.bottom + gap, a.top - gap - h]).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_box_covers_another() {
        let r = |x: i32, y: i32, h: i32| RECT { left: x, top: y, right: x + 276, bottom: y + h };
        assert_eq!(below(&[r(33, 20, 258), r(2268, 16, 146), r(2268, 146, 114), r(2268, 268, 66), r(2268, 342, 92)], 8), [20, 16, 170, 292, 366]);
        assert_eq!(below(&[r(0, 0, 50), r(0, 50, 50), r(300, 10, 50)], 8), [0, 50, 10]); // side by side, or just touching: as you put them
    }
    #[test]
    fn letters_and_skies_are_whole() {
        for (c, l) in FONT {
            let r: Vec<&str> = l.split('/').collect();
            assert!((7..=9).contains(&r.len()) && r.iter().all(|x| x.len() == r[0].len() && x.bytes().all(|b| b == b'#' || b == b'.')), "{c}");
        }
        for c in (32u8..127).map(|c| c as char).filter(|c| !"$^`{|}~".contains(*c)) { assert!(letter(c).is_some(), "{c}") }
        for s in [SUN, MOON, FEW, NIGHT, CLOUD, FOG, RAIN, SNOW, STORM] { assert_eq!(s.split('/').count(), 10); assert!(broad(s) == 13) }
        assert!(long("22:22") * 4 + 6 + long("PM") <= 150 - PAD * 2);
        assert!(long("28/18") <= 33 && ours("Elden Ring: 412h") && !ours("مهمة"));
    }
    #[test]
    fn writing_fits() {
        assert_eq!(cut("Hello", 200), "Hello");
        assert!(long(&cut("A very long name of a game that never ends", 80)) <= 80);
        let l = lines("Finish the daily quest before the reset tonight", 113);
        assert!(l.len() == 2 && l.iter().all(|x| long(x) <= 113), "{l:?}");
        assert_eq!(lines("Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 50).len(), 1);
        assert_eq!((hours(59.0), hours(61.0), hours(24760.0)), ("59m".into(), "1h".into(), "412h".into()));
    }
    #[test]
    fn weather_is_read() {
        let t = r#"{"current":{"temperature_2m":18.4,"weather_code":2,"is_day":1},"daily":{"weather_code":[0,1,61,71,95,3],"temperature_2m_max":[19.5,20,18,17,16,15],"temperature_2m_min":[10.6,11,10,9,-1.2,8],"sunrise":["2026-12-27T06:32"],"sunset":["2026-12-27T17:09"]}}"#;
        let k = read(t).unwrap();
        assert_eq!((k.now, k.day, k.days[0], k.days[4]), (18, true, (0, 20, 11), (95, 16, -1)));
        assert_eq!(k.sun, Some((392, 1029)));
        assert!(read("{}").is_none() && read("").is_none());
        assert_eq!(place(r#"{"results":[{"name":"London","latitude":51.50853,"longitude":-0.12574,"country":"United Kingdom"}]}"#).unwrap(), "51.51 -0.13 London, United Kingdom");
        assert!(place(r#"{"generationtime_ms":0.5}"#).is_none());
        assert_eq!((sky(0, false), sky(63, true), sky(3, true)), (MOON, RAIN, CLOUD));
    }
    #[test]
    fn it_comes_again() {
        let mut a = Again::new("Gym 3", 100);
        assert_eq!((a.every, a.name.as_str(), a.says(100)), (3, "Gym", "today".into()));
        a.click(100);
        assert_eq!((a.says(100), a.says(101), a.says(102), a.says(105)), ("done".into(), "in 2 days".into(), "tomorrow".into(), "late 2d".into()));
        a.click(100); // a wrong click taken back
        assert_eq!(a.says(100), "today");
        assert_eq!((Again::new("Backup", 5).every, Again::new("7", 5).name), (7, "7".into()));
    }
    #[test]
    fn boxes_line_up() {
        let r = |l, t, w, h| RECT { left: l, top: t, right: l + w, bottom: t + h };
        assert_eq!(line_up(&r(105, 212, 50, 40), &[r(100, 100, 50, 100)], 8), (100, 208));
        assert_eq!(line_up(&r(900, 700, 50, 40), &[r(100, 100, 50, 100)], 8), (900, 700));
    }
    /// By hand: the real service, for a city that is nobody's secret
    #[test]
    #[ignore]
    fn asks_the_sky() {
        let p = place(&curl("https://geocoding-api.open-meteo.com/v1/search?name=London&count=1&language=en&format=json").unwrap()).unwrap();
        let k = read(&curl("https://api.open-meteo.com/v1/forecast?latitude=51.51&longitude=-0.13&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=6").unwrap()).unwrap();
        println!("SKY {p} {k:?}");
    }
}
