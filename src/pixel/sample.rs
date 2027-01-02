//! What a box looks like in each theme, as a small picture for MIX: drawn by the same hands as the box itself, with a few words of its own in it.
use super::*;

/// What stands in it when you have nothing there yourself
fn words(kind: Kind, n: &mut Now, air: &mut Option<Got>, games: &mut Vec<(App, f64)>, tasks: &mut Vec<(bool, String)>, again: &mut Vec<Again>) {
    match kind {
        Kind::Pc => (n.cpu, n.gpu, n.ram, n.cpu_temp, n.gpu_temp) = (Some(38.0), Some(64.0), Some(52.0), Some(55.0), Some(61.0)),
        Kind::Sky => *air = Some(Got::Here(Sky { now: 24, code: 1, day: true, days: vec![(1, 27, 18), (0, 29, 19), (3, 25, 17), (61, 22, 16)], sun: Some((360, 1080)) })),
        Kind::Games => if games.is_empty() { *games = [("First game", 7440.0), ("Second game", 4300.0), ("Third game", 1900.0)].map(|(a, m)| (App { view: "Games", file: String::new(), name: a.into() }, m)).to_vec() },
        Kind::Todo => *tasks = [(true, "Buy milk"), (false, "Call a friend"), (false, "Clean the desk")].map(|(a, b)| (a, b.to_string())).to_vec(),
        Kind::Again => { let d = today(); *again = vec![Again { every: 3, last: d - 1, before: 0, name: "Gym".into() }, Again { every: 7, last: d - 7, before: 0, name: "Water the plants".into() }] }
        _ => {}
    }
}
impl Bit {
    pub(super) fn stand_in(&self, n: &mut Now, air: &mut Option<Got>, games: &mut Vec<(App, f64)>, tasks: &mut Vec<(bool, String)>, again: &mut Vec<Again>) { if self.h.is_null() { words(self.kind, n, air, games, tasks, again) } }
}
/// The picture and its size. u: how big (PIXEL has whole dots: 1 at least)
pub unsafe fn of(g: &Gfx, s: &Store, t: Theme, kind: Kind, look: u8, u: f32) -> Option<(Com, f32, f32)> {
    let _t = crate::tint::on(g, crate::mix::suit_of(look), crate::tint::BOXES);
    if kind == Kind::Dial { return dial::still(g, s, look, u); }
    let mut s = s.clone(); // never written: only for this picture
    for (k, v) in [("px_more", "0"), ("px_net", "0"), ("px_sun", "0"), ("w_clear", "0"), ("w_game", "0"), ("px_where", "0 0 Your city")] { s.set.insert(k.into(), v.into()); }
    let u = if look == DOTS { u.ceil().max(1.0) } else { u };
    let mut b = Bit { grip: disc::Zone::Record, h: null_mut(), kind, _target: Com(null_mut()), _root: g.visual(), under: g.visual(), pic: g.visual(), over: g.visual(), fire: None, disc: None, dial: None, home: look, spot: None, soon: Instant::now(), look, u: 0.0, rel: u, high: 0, shown: String::new(), seen: true, typing: None, up: false, rows: vec![], still: None };
    b.draw(g, &s, t);
    let (w, h) = ((b.wide() as f32 * u).ceil(), (b.high as f32 * u).ceil());
    let base = b.still.take()?;
    let pic = match kind {
        Kind::Disc => {
            let k = disc::skin(&s, &t, look);
            g.still(w as u32, h as u32, 1.0, |p| { p.image(&base, rect(0.0, 0.0, w, h), 1.0); p.within((0.0, 0.0), u, || disc::whole(p, &k, look)) })?
        }
        Kind::Fire => g.still(w as u32, h as u32, 1.0, |p| { p.image(&base, rect(0.0, 0.0, w, h), 1.0); p.within((0.0, 0.0), u, || gold::whole(p)) })?,
        _ => base,
    };
    Some((pic, w, h))
}
