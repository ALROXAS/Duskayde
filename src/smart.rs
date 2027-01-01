//! Finds on its own what is said: which lines of the whole screen are subtitles, which are answers to them, and which only menus and signs.
use crate::{read::Line, words::*};

/// Where the subtitles of this game stood last: top and bottom, how high the letters are
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home { pub t: f32, pub b: f32, pub high: f32 }

/// How much a text looks like something said; 4 and more is
fn points(b: &Block, w: f32, h: f32, home: Option<Home>, others: usize) -> i32 {
    let (t, a, hi) = (b.text(), b.area(), b.high());
    if !text_like(&t) || !(0.011..0.05).contains(&(hi / h)) { return -9; }
    let (x, y, n) = ((a[0] + a[2]) / 2.0 / w, (a[1] + a[3]) / 2.0 / h, words(&t).len());
    let mut p = 0;
    if (x - 0.5).abs() < 0.05 { p += 2 }
    if b.who.is_some() { p += 2 }
    if ends(&t) { p += 1 }
    if n >= 5 { p += 1 }
    if n >= 6 && ends(&t) && y > 0.72 && others < 10 { p += 1 } // a whole sentence down there, wherever it begins
    if y > 0.62 { p += 1 } else if y < 0.45 { p -= 2 }
    if a[2] < w * 0.4 || a[0] > w * 0.62 { p -= 2 } // a list at the side
    if home.is_some_and(|o| a[1] < o.b + hi * 1.5 && a[3] > o.t - hi * 1.5 && (o.high - hi).abs() < o.high * 0.3) { p += 2 }
    if n < 2 && b.who.is_none() && !ends(&t) { p -= 2 }
    p - match others { 0..=9 => 0, 10..=16 => 2, _ => 4 } // so much writing at once is a menu
}
/// The answers over what is said: lines one below the other, at the right or in the middle
fn answers(l: &[Line], sub: &Block, w: f32) -> Vec<Block> {
    let (a, hi) = (sub.area(), sub.high());
    let top = sub.who.as_ref().map_or(a[1], |n| n.y.min(a[1]));
    let h = w * 9.0 / 16.0;
    let mut l: Vec<&Line> = l.iter().filter(|x| x.x > w * 0.3 && x.x < w * 0.88 && x.y > h * 0.15 && x.b() < top + hi * 0.5 && (0.6..1.6).contains(&(x.h / hi)) && text_like(&x.text)
        && (x.x > w * 0.5 || ((x.x + x.r()) / 2.0 / w - 0.5).abs() < 0.05)).collect();
    l.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut cols: Vec<Vec<&Line>> = vec![];
    for x in l {
        let to = cols.iter_mut().find(|c| { let o = c.last().unwrap(); x.y - o.b() < hi * 4.5 && x.y > o.y + hi * 0.7 && ((o.x - x.x).abs() < hi || ((o.x + o.r()) - (x.x + x.r())).abs() < hi * 1.2) });
        match to { Some(c) => c.push(x), None => cols.push(vec![x]) }
    }
    let Some(c) = cols.into_iter().filter(|c| c.len() > 1 || (words(&c[0].text).len() > 1 && c[0].x > w * 0.5)).max_by_key(|c| c.len()) else { return vec![] };
    // names of buttons are single words; and a long column is a menu
    if c.len() > 6 || c.iter().all(|x| words(&x.text).len() < 2 && !ends(&x.text)) { return vec![]; }
    let mut out: Vec<Block> = vec![];
    for x in c { // a long answer goes on in the next line
        match out.last_mut().filter(|b| { let o = b.lines.last().unwrap(); x.y - o.y < hi * 1.75 && !ends(&o.text) && words(&o.text).len() > 3 }) {
            Some(b) => b.lines.push(x.clone()),
            None => out.push(Block { lines: vec![x.clone()], who: None, choice: true }),
        }
    }
    out
}
/// Over a lively picture one line is read in pieces, each a little higher or lower: put them together again, left to right
pub fn join(l: &[Line]) -> Vec<Line> {
    // read twice, white and coloured: of two over each other the better one stays
    let good = |x: &Line| neat(&x.text) * x.text.len() as f32;
    let mut l = l.to_vec();
    l.sort_by(|a, b| good(b).total_cmp(&good(a)));
    let mut one: Vec<Line> = vec![];
    for x in l {
        let twice = one.iter().any(|o| { let (w, h) = (o.r().min(x.r()) - o.x.max(x.x), o.b().min(x.b()) - o.y.max(x.y)); w > x.w * 0.4 && h > x.h.min(o.h) * 0.4 });
        if !twice { one.push(x) }
    }
    let mut l = one;
    l.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut out: Vec<Line> = vec![];
    for x in l {
        let to = out.iter_mut().filter(|o| {
            let h = o.h.max(x.h);
            ((o.y + o.h / 2.0) - (x.y + x.h / 2.0)).abs() < h * 0.45 && (0.55..1.8).contains(&(x.h / o.h)) && x.x - o.r() < h * 1.1 && x.x > o.r() - h * 0.5
        }).max_by(|a, b| a.r().total_cmp(&b.r()));
        match to {
            Some(o) => { let (t, b, r) = (o.y.min(x.y), o.b().max(x.b()), x.r()); o.text = format!("{} {}", o.text, x.text); (o.y, o.h, o.w) = (t, b - t, r - o.x); if o.col.is_none() { o.col = x.col } }
            None => out.push(x),
        }
    }
    out.sort_by(|a, b| a.y.total_cmp(&b.y));
    out
}
/// What of all lines on the screen is to be translated. `last`: what was said a moment ago, while only its answers are left
pub fn pick(l: &[Line], w: f32, h: f32, home: Option<Home>) -> (Vec<Block>, Option<Home>) {
    let l = &join(l)[..];
    let all = l.iter().filter(|x| text_like(&x.text)).count();
    let mut b: Vec<(i32, Block)> = group(l, false).into_iter().map(|b| (0, b)).collect();
    // the answers do not count as "so much writing": find the best first, without them
    let best = b.iter().map(|x| points(&x.1, w, h, home, 0)).enumerate().max_by_key(|x| x.1).filter(|x| x.1 >= 4).map(|x| x.0);
    let Some(best) = best else { return (vec![], None) };
    let picks = answers(l, &b[best].1, w);
    let mine: usize = picks.iter().map(|p| p.lines.len()).sum();
    for x in &mut b { x.0 = points(&x.1, w, h, home, all.saturating_sub(mine + x.1.lines.len() + x.1.who.is_some() as usize)) }
    if b[best].0 < 4 { return (vec![], None); }
    let area = b[best].1.area();
    let new = Home { t: area[1], b: area[3], high: b[best].1.high() };
    let used = |x: &Block| x.lines.iter().any(|l| picks.iter().any(|p| p.lines.contains(l)));
    let mut said: Vec<(i32, Block)> = b.into_iter().filter(|x| x.0 >= 4 && !used(&x.1)).collect();
    said.sort_by_key(|x| -x.0);
    said.truncate(2);
    (said.into_iter().map(|x| x.1).chain(picks).collect(), Some(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ln(t: &str, x: f32, y: f32, w: f32, h: f32) -> Line { Line { text: t.into(), x, y, w, h, col: Some([250, 250, 250]) } }
    fn mid(t: &str, y: f32) -> Line { let w = t.len() as f32 * 15.0; ln(t, 1280.0 - w / 2.0, y, w, 28.0) }
    fn said(l: &[Line], home: Option<Home>) -> Vec<(String, bool)> { pick(l, 2560.0, 1440.0, home).0.into_iter().map(|b| (b.text(), b.choice)).collect() }
    fn hud() -> Vec<Line> { vec![ln("Doctor's Orders", 128.0, 330.0, 200.0, 26.0), ln("Go to The Corner Clinic", 128.0, 380.0, 320.0, 28.0), ln("Grab", 2404.0, 1090.0, 48.0, 22.0), ln("Inspect", 2376.0, 1146.0, 76.0, 22.0), ln("Summon", 2370.0, 1190.0, 80.0, 20.0), ln("Mount", 2394.0, 1214.0, 56.0, 20.0), ln("Jump", 2396.0, 1258.0, 56.0, 22.0)] }
    /// PICS = a folder: what is new in every picture, against the way it was before
    #[test]
    fn against_before() {
        let Ok(d) = std::env::var("PICS") else { return };
        std::thread::spawn(move || unsafe {
            crate::gfx::co_start();
            let rd = crate::read::Reader::new().unwrap();
            let (mut n, mut texts, mut other) = (0, 0, 0);
            for f in std::fs::read_to_string(d).unwrap().lines() {
                let Some(p) = crate::gfx::pixels(std::path::Path::new(f), 4000, 4000) else { continue };
                let s = crate::read::Shot { x: 0, y: 0, w: p.w as i32, h: p.h as i32, d: p.d };
                let mut l: Vec<Line> = rd.screen(&s, true, 1440).iter().filter_map(tidy).collect();
                for x in &mut l { x.col = colour(&s, x) }
                let show = |b: Vec<Block>| b.into_iter().map(|b| (b.who.as_ref().map(|w| w.text.clone()), b.text(), b.choice)).collect::<Vec<_>>();
                let both = |before: bool| { AS_BEFORE.with(|x| x.set(before)); (show(pick(&l, s.w as f32, s.h as f32, None).0), show(group(&l, false))) };
                let (a, b) = (both(true), both(false));
                n += 1; texts += a.1.len();
                if a != b { other += 1; println!("PIC {f}\n  shown before {:?}\n  shown now    {:?}", a.0, b.0); for x in b.1.iter().filter(|x| !a.1.contains(x)) { println!("  joined {x:?}") } }
            }
            println!("PIC all {n} pictures, {texts} texts, {other} other than before");
        }).join().unwrap();
    }
    #[test]
    fn lines_with_a_lot_of_air() {
        let (a, b, c) = ("Much has changed about your relics since last you were here, Nightfarer.", "Seek out the Ancient Dragonblade-Man, atop the cliffside. He will", "have the information you seek.");
        let l = |t: &str, y, w: f32| ln(t, 1280.0 - w / 2.0, y, w, 22.0);
        let mut v = vec![l(a, 749.0, 890.0), l(b, 800.0, 812.0), l(c, 851.0, 376.0), l("OK", 927.0, 43.0)];
        assert_eq!(said(&v, None), [(format!("{a} {b} {c}"), false)]);
        v.insert(0, l("The door over there is locked now.", 640.0, 500.0)); // further away: something else
        assert!(said(&v, None).iter().any(|x| x.0 == format!("{a} {b} {c}")), "{:?}", said(&v, None));
        // no line surely goes on: as before, every line for itself
        let n = |l: &[Line]| group(l, false).len();
        assert_eq!(n(&[l("I will help you with that right now.", 700.0, 500.0), l("Leave me alone, I have no time.", 751.0, 480.0)]), 2);
        assert_eq!(n(&[l("Graphics and Colour Settings of the game", 700.0, 500.0), l("Changes how far you can see", 751.0, 480.0)]), 2);
        // another colour, another size, another place, too far, a short one over a long one
        let base = l(b, 800.0, 812.0);
        for f in [|x: &mut Line| x.col = Some([90, 210, 255]), |x: &mut Line| x.h = 50.0, |x: &mut Line| x.x += 300.0, |x: &mut Line| x.y += 40.0, |x: &mut Line| (x.x, x.w) = (400.0, 1760.0)] { let mut x = l(c, 851.0, 376.0); f(&mut x); assert_eq!(n(&[base.clone(), x]), 2) }
    }
    #[test]
    fn a_line_in_pieces() {
        let s = said(&[ln("Please wait here and I'll be", 1010.0, 1192.0, 400.0, 30.0), ln("right back.", 1422.0, 1188.0, 150.0, 30.0)], None);
        assert_eq!(s, [("Please wait here and I'll be right back.".to_string(), false)]);
    }
    #[test]
    fn a_line_read_twice() {
        let s = said(&[ln("wait liGe and l'll beright back.", 1090.0, 1186.0, 480.0, 34.0), ln("Please wait here and I'll be right back.", 1002.0, 1196.0, 556.0, 26.0)], None);
        assert_eq!(s, [("Please wait here and I'll be right back.".to_string(), false)]);
    }
    #[test]
    fn a_sentence_at_the_left_without_a_name() {
        let mut l = hud();
        l.push(ln("Hey, look at that strange thing over there!", 420.0, 1185.0, 640.0, 28.0));
        assert_eq!(said(&l, None).len(), 1);
    }
    #[test]
    fn walking_around_says_nothing() { assert!(said(&hud(), None).is_empty()); assert!(said(&hud(), Some(Home { t: 1190.0, b: 1280.0, high: 28.0 })).is_empty()) }
    #[test]
    fn a_talk_with_answers() {
        let mut l = vec![mid("Moira", 1142.0), mid("We need to leave the city before sunrise. The guards already", 1197.0), mid("know your face, and they will not ask any questions.", 1247.0)];
        l[0].col = Some([90, 210, 255]);
        assert_eq!(said(&l, None), [("We need to leave the city before sunrise. The guards already know your face, and they will not ask any questions.".to_string(), false)]);
        for (i, t) in ["Then let us go right now.", "Who told them about me?", "Leave"].iter().enumerate() { l.push(ln(t, 1901.0, 771.0 + 70.0 * i as f32, t.len() as f32 * 15.0, 26.0)) }
        let s = said(&l, None);
        assert_eq!((s.len(), s.iter().filter(|x| x.1).count()), (4, 3), "{s:?}");
        l.truncate(4); // one answer only
        assert_eq!(said(&l, None).iter().filter(|x| x.1).count(), 1);
    }
    #[test]
    fn short_ones_and_talk_at_the_left() {
        assert!(said(&[mid("What?", 1200.0)], None).len() == 1 && said(&[mid("Loading", 1200.0)], None).is_empty() && said(&[mid("Iron Sword", 1200.0)], None).is_empty());
        let mut n = ln("Paimon", 420.0, 1130.0, 110.0, 28.0);
        n.col = Some([90, 210, 255]);
        assert_eq!(said(&[n, ln("Hey, look at that strange thing over there!", 420.0, 1185.0, 700.0, 28.0)], None).len(), 1);
    }
    #[test]
    fn menus_stay_english() {
        let mut l = vec![];
        for (i, t) in ["Display Mode", "Graphics & Colour Settings", "Crowd Density", "Frame Rate", "Vertical Sync", "Scene Quality", "Texture Quality", "Shadow Quality"].iter().enumerate() { let y = 272.0 + i as f32 * 130.0; l.push(ln(t, 98.0, y, 220.0, 30.0)); l.push(ln("Very High", 2101.0, y, 144.0, 30.0)) }
        assert!(said(&l, None).is_empty());
        l.push(mid("Changes the quality of all textures in the game.", 1330.0));
        assert!(said(&l, None).is_empty());
    }
}
