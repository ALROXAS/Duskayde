//! MIX: every part of the desktop out of the theme you like, whichever theme is on. What you chose is kept for each theme by itself, so a theme always comes back as you left it.
use crate::{pixel::{Kind, Pixel, DOTS, EMBER, INK, DUSK, ORBIT, PANE, ROUND, SHARD}, store::Store, themes};

/// A part: its short name in the settings, what it is called, its switch ("" = it has none here), the themes that have one
pub struct Piece { pub id: &'static str, pub name: &'static str, pub key: &'static str, pub from: &'static [usize] }
const ALL: &[usize] = &[0, 1, 2, 3, 4, 5, 6, 7];
pub const PIECES: [Piece; 12] = [
    Piece { id: "time", name: "CLOCK", key: "widget", from: ALL }, Piece { id: "pc", name: "READINGS", key: "px_pc", from: ALL },
    Piece { id: "todo", name: "TO DO", key: "px_todo", from: ALL }, Piece { id: "again", name: "REPEAT", key: "px_again", from: ALL },
    Piece { id: "games", name: "TOP GAMES", key: "px_games", from: ALL }, Piece { id: "sky", name: "WEATHER", key: "px_wx", from: &[0, 2, 3, 4, 5, 6, 7] },
    Piece { id: "disc", name: "TURNTABLE", key: "px_disc", from: ALL }, Piece { id: "dial", name: "BIG CIRCLE", key: "px_dial", from: &[2, 3, 4, 5, 6, 7] },
    Piece { id: "fire", name: "BONFIRE", key: "px_fire", from: &[2] },
    Piece { id: "bar", name: "TASKBAR", key: "", from: ALL }, Piece { id: "wall", name: "BACKGROUND", key: "", from: ALL },
    Piece { id: "panel", name: "GAMES PANEL", key: "", from: ALL },
];
pub fn piece(k: Kind) -> usize { match k { Kind::Time => 0, Kind::Pc => 1, Kind::Todo => 2, Kind::Again => 3, Kind::Games => 4, Kind::Sky => 5, Kind::Disc => 6, Kind::Dial => 7, Kind::Fire => 8 } }
/// The look of the boxes of a theme, and the theme of a look: only the first two stand the other way round
pub fn look(suit: usize) -> u8 { match suit { 0 => ROUND, 1 => DOTS, 2 => EMBER, 3 => INK, 4 => PANE, 5 => SHARD, 6 => ORBIT, _ => DUSK } }
pub fn suit_of(look: u8) -> usize { match look { ROUND => 0, DOTS => 1, n => n as usize } }

fn key(s: &Store) -> String { format!("mix{}", themes::suit(s)) }
/// The theme you chose for it, if it is not the one that is on
pub fn chosen(s: &Store, id: &str) -> Option<usize> {
    if !s.on("mix") { return None; }
    let p = PIECES.iter().find(|p| p.id == id)?;
    s.text(&key(s)).split(' ').find_map(|x| { let (a, b) = x.split_once(':')?; (a == id).then(|| b.parse().ok())? }).filter(|n| p.from.contains(n))
}
/// None = as the theme has it
pub fn choose(s: &mut Store, id: &str, to: Option<usize>) {
    let k = key(s);
    let mut l: Vec<String> = s.text(&k).split(' ').filter(|x| !x.is_empty() && x.split(':').next() != Some(id)).map(|x| x.into()).collect();
    if let Some(n) = to { l.push(format!("{id}:{n}")) }
    s.put(&k, l.join(" "));
}
pub fn any(s: &Store) -> bool { !s.text(&key(s)).is_empty() }
/// Is this background or taskbar of a theme there (sg_wall, in_bar ...), out of the theme that is on or mixed in
pub fn has(s: &Store, k: &str) -> bool {
    match chosen(s, if k.ends_with("_bar") { "bar" } else { "wall" }) { Some(i) => themes::part(i, k), None => s.on(k) }
}
/// Which theme the background comes from; 0 = your own wallpaper
pub fn wall(s: &Store) -> usize { (1..themes::COUNT).find(|i| has(s, themes::wall(*i))).unwrap_or(0) }
pub fn bar(s: &Store) -> usize { (1..themes::COUNT).find(|i| has(s, themes::bar(*i))).unwrap_or(0) }
/// Which theme a part comes from now; None = it is not there
pub fn now(s: &Store, i: usize) -> Option<usize> {
    match PIECES[i].id {
        "wall" => Some(wall(s)), "bar" => Some(bar(s)), "panel" => Some(crate::skin::suit(s)), "time" => s.on("widget").then(|| Pixel::shown(s, Kind::Time).map_or(0, suit_of)),
        "pc" => if Pixel::clock_has_readings(s) { Some(0) } else { Pixel::shown(s, Kind::Pc).map(suit_of) },
        _ => { let k = [Kind::Todo, Kind::Again, Kind::Games, Kind::Sky, Kind::Disc, Kind::Dial, Kind::Fire].into_iter().find(|k| piece(*k) == i)?; if k == Kind::Sky && Pixel::sky_in_clock(s) { return Some(1); } Pixel::shown(s, k).map(suit_of) }
    }
}
/// What a button says
pub fn says(i: usize, suit: usize) -> &'static str { if suit == 0 && PIECES[i].id == "wall" { "YOUR WALLPAPER" } else { themes::name(suit) } }
/// What can be chosen for it now: the readings of DUSKAYDE are a part of its clock, they go with it
pub fn offers(s: &Store, i: usize) -> Vec<usize> {
    let clock = Pixel::shown(s, Kind::Time).is_none() && s.on("widget");
    PIECES[i].from.iter().copied().filter(|n| PIECES[i].id != "pc" || *n > 0 || clock).collect()
}
/// A click on a theme beside a part. What the part needs is switched on with it
pub fn take(s: &mut Store, i: usize, suit: usize) {
    if !s.on("mix") { s.flip("mix") }
    let p = &PIECES[i];
    choose(s, p.id, None);
    let need = match p.id { "pc" if suit == 0 => "widget", "bar" => "bar", "panel" => "skin", _ => "" };
    for k in [p.key, need] { if !k.is_empty() && !s.on(k) { s.flip(k) } }
    if now(s, i) != Some(suit) { choose(s, p.id, Some(suit)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store(l: &[(&str, &str)]) -> Store {
        let mut s = Store::empty();
        s.dir = std::env::temp_dir().join(format!("dk-mix-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::create_dir_all(&s.dir);
        for (k, v) in l { s.set.insert((*k).into(), (*v).into()); }
        s
    }
    #[test]
    fn a_part_out_of_every_theme_in_every_theme() {
        for base in 0..themes::COUNT { for (i, p) in PIECES.iter().enumerate() { for to in p.from {
            let mut s = store(&[("widget", "1"), ("dk", "0")]);
            if base > 0 { for k in [themes::boxes(base), themes::wall(base), themes::bar(base)] { s.set.insert(k.into(), "1".into()); } }
            assert_eq!(themes::suit(&s), base);
            if !offers(&s, i).contains(to) { assert_eq!((p.id, *to), ("pc", 0)); continue; }
            take(&mut s, i, *to);
            assert_eq!(now(&s, i), Some(*to), "{} of {to} in {base}", p.id);
            assert_eq!(themes::suit(&s), base, "the theme stays"); // nothing of the theme itself was changed
            s.flip("mix");
            if p.key.is_empty() { assert_eq!(now(&s, i), Some(base), "{} is as before in {base}", p.id) }
            let _ = std::fs::remove_dir_all(&s.dir);
        } } }
    }
    #[test]
    fn the_clock_off_and_the_rest_stays() {
        for base in 0..themes::COUNT {
            let mut s = store(&[("widget", "1"), ("px_dial", "1"), ("dk", "1")]);
            if base > 0 { s.set.insert(themes::boxes(base).into(), "1".into()); }
            let was: Vec<_> = (0..9).map(|i| now(&s, i)).collect();
            s.flip("widget");
            assert_eq!(now(&s, 0), None);
            for i in 1..9 { if !(base == 0 && i == 1 || base == 1 && i == 5) { assert_eq!(now(&s, i), was[i], "{} in {base}", PIECES[i].id) } } // these two are drawn inside of that clock
            take(&mut s, 0, 3);
            assert!(s.on("widget") && now(&s, 0) == Some(3) && now(&s, 7) == was[7]);
            s.flip("px_dial");
            assert_eq!((now(&s, 0), now(&s, 7)), (Some(3), None)); // and the other way round
            let _ = std::fs::remove_dir_all(&s.dir);
        }
    }
    #[test]
    fn each_theme_keeps_its_own() {
        let mut s = store(&[("widget", "1")]);
        take(&mut s, 2, 3);
        s.set.insert("sg".into(), "1".into());
        assert_eq!(now(&s, 2), Some(4));
        s.set.insert("sg".into(), "0".into());
        assert_eq!(now(&s, 2), Some(3));
        s.set.insert("mix0".into(), "todo:99 x nothing: :3".into()); // nonsense
        assert_eq!(chosen(&s, "todo"), None);
        let _ = std::fs::remove_dir_all(&s.dir);
    }
}
