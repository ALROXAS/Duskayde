//! What the GAMES PANEL wears: the frame, the shapes, the title and the marks of a theme, not only its colours. DUSKAYDE keeps the panel as it always was.
use crate::{ember::{gem, GOLD}, gfx::*, ink::{self, round}, mix, pixel::{gold, paper, three, Dots, DOTS, DUSK, EMBER, INK, ORBIT, PANE, ROUND, SHARD}, stage::{glow, rgb, Dice, Path}, store::{hex, Store, Theme}, themes, tint, uproar::{self, poly, star, BLACK, PAPER, RED}};

/// Out of which theme the panel is now
pub fn suit(s: &Store) -> usize { if !s.on("skin") { return 0; } mix::chosen(s, "panel").unwrap_or_else(|| themes::suit(s)) }
/// The look of it; None = as always
pub fn look(s: &Store) -> Option<u8> { Some(mix::look(suit(s))).filter(|l| *l != ROUND) }
/// INK by day: the ground is paper, so words are dark
fn day(s: &Store) -> bool { look(s) == Some(INK) && s.text("in_mode") != "night" && !pictured(s) }
/// One of the moving backgrounds, or your own picture, inside the frame of the theme
pub fn pictured(s: &Store) -> bool { look(s).is_some() && s.text("skin_sc") == "1" }
/// The background that belongs to the theme is in it: none of ours is chosen
pub fn own(s: &Store) -> bool { look(s).is_some() && !pictured(s) }
/// Where it is seen
pub fn hole(look: u8, w: f32, h: f32) -> Rect { let (l, t, r, b) = match look { EMBER | PANE => (2.0, 2.0, 2.0, 2.0), INK => (3.0, 5.0, 3.0, 6.0), SHARD => (12.0, 14.0, 11.0, 16.0), ORBIT | DUSK => (1.0, 1.0, 1.0, 1.0), _ => (12.0, 12.0, 12.0, 12.0) }; Rect { l, t, r: w - r, b: h - b } }
/// What is drawn while this is there has the shapes of the theme
pub struct Worn(*const Gfx);
impl Drop for Worn { fn drop(&mut self) { unsafe { (*self.0).form.set(Form::NONE) } } }
pub fn wear(g: &Gfx, s: &Store) -> Worn { if let Some(l) = look(s) { g.form.set(Form { look: l, dark: day(s) }) } Worn(g) }
/// In the theme's own colours (or yours in their place), whatever is worn
unsafe fn bare(p: &Pen, s: &Store, f: impl FnOnce()) {
    let (form, was) = (p.g().form.replace(Form::NONE), p.g().tint.replace(if suit(s) > 1 { tint::of(suit(s), crate::tint::PANEL) } else { None }));
    ink::set_night(look(s) == Some(INK) && !day(s));
    f();
    ink::set_night(false);
    p.g().form.set(form);
    p.g().tint.set(was);
}
/// Light becomes dark on paper; a colour only as dark as it has to be
pub fn dark(c: Color) -> Color {
    let (l, k, h) = tint::lch(c.0, c.1, c.2);
    let v = if k < 0.045 { let v = tint::rgb((1.0 - l * 0.80).clamp(0.0, 1.0), k * 0.5, h); [v[0], v[1] * 0.97, v[2] * 0.92] } else { tint::rgb(l.min(0.56), k, h) };
    Color(v[0], v[1], v[2], c.3)
}
/// The outline of a card, a row or a button in this look. None = round corners
pub fn outline(look: u8, r: Rect, rad: f32) -> Option<Vec<[f32; 2]>> {
    let (w, h) = (r.r - r.l, r.b - r.t);
    if look == DOTS { return (rad > 0.0).then(|| vec![[r.l, r.t], [r.r, r.t], [r.r, r.b], [r.l, r.b]]); }
    if rad < 5.0 || w < 22.0 || h < 16.0 || (w - h).abs() < 1.0 && rad > w * 0.45 { return None; }
    // the same place always gets the same shape
    let n = ((r.l * 3.1 + r.t * 7.7 + w * 1.3).abs() as u32).wrapping_mul(2654435761) >> 8;
    let at = |i: u32| ((n >> (i * 4)) & 15) as f32 / 15.0;
    match look {
        DUSK => Some(crate::dusk::card(r, rad.min(h * 0.5), (rad * 0.38).max(3.0))),
        EMBER => gold::outline(r.l as f64, r.t as f64, w as f64, h as f64, 0.0, (rad as f64 * 0.65).min(9.0).min(h as f64 * 0.24)).l.pop(),
        INK => { let z = (h * 0.045).min(2.2); Some(vec![[r.l + z * at(0), r.t + z * at(1)], [r.l + w * 0.5, r.t + z * (at(2) - 0.4)], [r.r - z * at(3), r.t + z * at(4)], [r.r - z * at(5) * 0.5, r.t + h * 0.6], [r.r - z * at(1), r.b - z * at(2)], [r.l + w * 0.4, r.b - z * (at(3) - 0.4)], [r.l + z * at(4), r.b - z * at(5)], [r.l + z * at(2) * 0.5, r.t + h * 0.4]]) }
        PANE => { let z = (rad * 0.62).min(h * 0.26).min(9.0); Some(vec![[r.l + z, r.t], [r.r - z, r.t], [r.r, r.t + z], [r.r, r.b - z], [r.r - z, r.b], [r.l + z, r.b], [r.l, r.b - z], [r.l, r.t + z]]) }
        SHARD => { let z = (h * 0.11).clamp(2.0, 6.0); let q = z * 1.5; Some(if n & 1 > 0 { vec![[r.l + q, r.t + z * 0.7], [r.r, r.t], [r.r - q, r.b], [r.l, r.b - z * 0.5]] } else { vec![[r.l, r.t + z * 0.3], [r.r - q * 0.4, r.t], [r.r, r.b - z * 0.8], [r.l + q * 0.8, r.b]] }) }
        _ => None,
    }
}
fn face(look: u8) -> &'static str { match look { EMBER => "Georgia", INK => paper::FACE, PANE | SHARD | ORBIT | DUSK => three::face(look), _ => "" } }

/// The whole of it, behind everything: w wide, h high, rail = the width of the pages at the right
pub unsafe fn frame(p: &Pen, s: &Store, look: u8, t: Theme, w: f32, h: f32, rail: f32, over: bool) {
    let solid = 1.0 - s.clear("scene");
    let (wd, hd, z) = (w as f64, h as f64, solid as f64);
    let x = w - rail;
    if over { // over a picture: only the edges, and the pages stay readable
        let q = hole(look, w, h);
        p.gradient(Rect { l: x - 30.0, ..q }, 0.0, (x - 30.0, 0.0), (x + 34.0, 0.0), &[(0.0, t.bg.a(0.0)), (1.0, t.bg.a(0.66 * solid))]);
        p.gradient(Rect { b: q.t + 52.0, ..q }, 0.0, (0.0, q.t), (0.0, q.t + 52.0), &[(0.0, t.bg.a(0.60 * solid)), (1.0, t.bg.a(0.0))]);
    }
    bare(p, s, || match look {
        EMBER => {
            let (a, b) = (gold::outline(0.0, 0.0, wd, hd, 1.0, 18.0), gold::outline(0.0, 0.0, wd, hd, 6.5, 16.0));
            if over { for (x, y) in [(0.0, 0.0), (w - 19.0, 0.0), (0.0, h - 19.0), (w - 19.0, h - 19.0)] { p.fill(rect(x, y, 19.0, 19.0), 0.0, rgb(20, 13, 15, 1.0)) } }
            else {
            p.polys(&a.l, (0.0, 0.0), (0.0, h), &[(0.0, rgb(26, 17, 19, 0.98 * z)), (0.6, rgb(14, 9, 11, 0.98 * z)), (1.0, rgb(24, 12, 9, 0.98 * z))]);
            p.inside(&a.l, || {
                glow(p, wd * 0.42, hd + 40.0, wd * 0.62, rgb(255, 118, 40, 1.0), 0.20 * z); // a fire somewhere below
                let mut d = Dice(77);
                for _ in 0..46 { let (q, y) = (d.one(), d.one()); let r = d.to(1.5, 0.5); round(p, q * wd, hd - y * y * hd * 0.75, r, rgb(255, 160, 80, (0.55 - y * 0.5) * z)) }
                p.gradient(rect(x + 3.0, 0.0, rail, h), 0.0, (x, 0.0), (w, 0.0), &[(0.0, rgb(0, 0, 0, 0.0)), (1.0, rgb(0, 0, 0, 0.42 * z))]);
            });
            }
            p.line(&a.l[0], 1.8, GOLD);
            p.line(&b.l[0], 1.0, GOLD.a(0.38));
            for (x, y) in [(10.0, 10.0), (wd - 10.0, 10.0), (10.0, hd - 10.0), (wd - 10.0, hd - 10.0)] { gem(p, x, y, 4.2, Some(GOLD), None) }
            p.gradient(rect(x + 3.0, 48.0, 1.0, h - 74.0), 0.0, (0.0, 48.0), (0.0, h - 26.0), &[(0.0, GOLD.a(0.0)), (0.2, GOLD.a(0.6)), (0.8, GOLD.a(0.6)), (1.0, GOLD.a(0.0))]);
        }
        INK => {
            if !over {
            let sheet = p.g().bitmap(&ink::paper_pix((w * 0.6) as u32, (h * 0.6) as u32, 120.0, 120.0 + wd * 1.1));
            if let Some(b) = &sheet { p.image(b, rect(3.0, 4.0, w - 6.0, h - 8.0), solid) }
            p.clip(rect(3.0, 4.0, w - 6.0, h - 8.0), || {
                // far hills in thin ink, and a red sun behind them
                let g = crate::ember::air();
                round(p, wd * 0.74, hd - 104.0, 44.0, ink::red().a(0.30 * solid));
                for (n, (up, a)) in [(84.0, 0.10), (50.0, 0.16)].into_iter().enumerate() {
                    let mut f = Path::default();
                    f.go(0.0, hd);
                    let mut q = 0.0;
                    while q <= wd + 4.0 { f.to(q, hd - up - 70.0 * (g.fbm(q * 0.008 + 5.0 * n as f64, 3.0 + n as f64, 5) - 0.45)); q += 4.0 }
                    f.to(wd + 4.0, hd);
                    p.polys(&f.l, (0.0, h - up as f32 - 30.0), (0.0, h), &[(0.0, ink::black().a(a * solid)), (1.0, ink::black().a(0.0))]);
                }
            });
            }
            let mut d = Dice(31);
            let k = ink::black();
            paper::brush(p, &mut d, -6.0, wd + 6.0, 4.0, 8.0, k, 1.0, 2.0);
            paper::brush(p, &mut d, wd + 4.0, -4.0, hd - 4.0, 6.0, k, 1.0, 5.0);
            for (a, b) in [(2.4, 2.8), (w - 2.4, 2.2)] { p.line(&[[a, 4.0], [a, h - 5.0]], b, k) }
            p.line(&(0..=30).map(|i| { let y = 52.0 + (h - 84.0) * i as f32 / 30.0; [x + 3.0 + 1.6 * crate::ember::air().at(i as f64 * 0.4, 2.0) as f32, y] }).collect::<Vec<_>>(), 1.6, k.a(0.45));
        }
        PANE => {
            let cut = |i: f32, c: f32| vec![[i + c, i], [w - i - c, i], [w - i, i + c], [w - i, h - i - c], [w - i - c, h - i], [i + c, h - i], [i, h - i - c], [i, i + c], [i + c, i]];
            let (a, b) = (cut(1.5, 20.0), cut(7.0, 18.0));
            if over { for (x, y, a, b) in [(0.0, 0.0, 23.0, 23.0), (w, 0.0, -23.0, 23.0), (0.0, h, 23.0, -23.0), (w, h, -23.0, -23.0)] { p.polys(&[vec![[x, y], [x + a, y], [x, y + b]]], (0.0, 0.0), (0.0, 1.0), &[(0.0, rgb(8, 10, 38, 1.0)), (1.0, rgb(8, 10, 38, 1.0))]) } }
            else { p.polys(&[a.clone()], (0.0, 0.0), (0.0, h), &[(0.0, rgb(28, 40, 112, 0.97 * z)), (0.45, rgb(15, 21, 68, 0.98 * z)), (1.0, rgb(8, 10, 38, 0.98 * z))]); }
            p.inside(&[a.clone()], || {
                if !over { // panes behind the frame, each a little different: leaded glass, very quiet
                let mut d = Dice(19);
                let n = (w / 92.0) as i32 + 1;
                for j in 0..(h / 92.0) as i32 + 1 { for i in 0..n {
                    let (l, y) = (i as f32 * 92.0, j as f32 * 92.0);
                    let c = [rgb(120, 170, 255, 1.0), rgb(150, 120, 255, 1.0), rgb(90, 210, 230, 1.0)][d.to(3.0, 0.0) as usize % 3].a(d.to(0.075, 0.01) as f32 * solid);
                    p.polys(&[vec![[l + 46.0, y], [l + 92.0, y + 46.0], [l + 46.0, y + 92.0], [l, y + 46.0]]], (0.0, 0.0), (0.0, 1.0), &[(0.0, c), (1.0, c)]);
                } }
                p.gradient(rect(x + 3.0, 0.0, rail, h), 0.0, (x, 0.0), (w, 0.0), &[(0.0, rgb(6, 8, 34, 0.0)), (1.0, rgb(6, 8, 34, 0.55 * z))]);
                }
                // a coloured corner each
                for (cx, cy, c) in [(0.0, 0.0, 0xF07088), (w, 0.0, 0xFFC857), (0.0, h, 0x5FD39A), (w, h, 0x5FB0F0)] {
                    let (sx, sy) = (if cx > 0.0 { -1.0 } else { 1.0 }, if cy > 0.0 { -1.0 } else { 1.0 });
                    let q = |a: f32, b: f32| [cx + sx * a, cy + sy * b];
                    p.polys(&[vec![q(1.5, 21.5), q(21.5, 1.5), q(42.0, 1.5), q(1.5, 42.0)]], (0.0, 0.0), (0.0, 1.0), &[(0.0, hex(c).a(0.85)), (1.0, hex(c).a(0.85))]);
                    p.line(&[q(42.0, 1.5), q(1.5, 42.0)], 1.6, hex(0xDFE6FF));
                }
            });
            p.line(&a, 2.8, hex(0xDFE6FF));
            p.line(&b, 1.0, hex(0x5D74CF));
            star(p, wd / 2.0, 7.0, 8.0, 6, 0.32, 0.0, hex(0xFFE9A8));
            p.fill(rect(x + 3.0, 48.0, 1.4, h - 74.0), 0.0, hex(0x7F95EC).a(0.55));
        }
        SHARD => {
            let l = [4.0, 13.0, wd * 0.52, 5.0, wd * 0.53, 9.0, wd - 5.0, 3.0, wd - 9.0, hd - 14.0, wd * 0.40, hd - 8.0, wd * 0.39, hd - 12.0, 10.0, hd - 5.0];
            let under: Vec<f64> = l.iter().enumerate().map(|(i, v)| v + if i % 2 > 0 { 4.0 } else { 4.0 }).collect();
            if !over { poly(p, &under, RED.a(solid.max(0.4)), None);
            poly(p, &l, BLACK.a(solid.max(0.12)), None); }
            let me = uproar::shape(&l);
            p.inside(&me.l, || {
                if !over { for (a, b) in [(0.30, 0.10), (0.56, 0.035), (0.70, 0.17)] { poly(p, &[wd * (a + 0.22), 0.0, wd * (a + b + 0.22), 0.0, wd * (a + b - 0.20), hd, wd * (a - 0.20), hd], hex(0x17171A).a(solid), None) } }
                // dots that grow into the lower left corner, a slash of red behind the title, the pages on a darker strip
                if !over && !pictured(s) { for j in 0..26i32 { for i in 0..((wd * 0.62) / 13.0) as i32 {
                    let (a, b) = (i as f64 * 13.0 + (j & 1) as f64 * 6.5, hd - j as f64 * 11.5);
                    let r = (1.0 - a / (wd * 0.60) - j as f64 / 25.0) * 6.6;
                    if r > 0.6 { round(p, a, b, r, RED.a(0.34 * solid)) }
                } } }
                poly(p, &[x as f64 + 8.0, 0.0, wd, 0.0, wd, hd, x as f64 - 6.0, hd], hex(0x1D1D21).a(if over { 0.80 } else { solid }), None);
                p.line(&[[x + 8.0, 0.0], [x - 6.0, h]], 2.6, PAPER);
            });
            p.line(&me.l[0], 3.6, PAPER);
        }
        ORBIT => {
            if over { p.edge(rect(1.0, 1.0, w - 2.0, h - 2.0), 14.0, (0.0, 0.0), (w, h), &[(0.0, rgb(255, 214, 180, 0.9)), (0.5, rgb(150, 165, 230, 0.35)), (1.0, rgb(120, 180, 255, 0.9))], 1.6) }
            else {
            three::glass(p, rect(1.0, 1.0, w - 2.0, h - 2.0), 14.0, solid);
            p.fill(rect(2.0, 2.0, w - 4.0, h - 4.0), 13.0, rgb(8, 9, 26, 0.62 * z));
            p.clip(rect(3.0, 3.0, w - 6.0, h - 6.0), || {
                glow(p, wd * 0.18, hd * 0.10, wd * 0.46, rgb(150, 90, 230, 1.0), 0.20 * z);
                glow(p, wd * 0.80, hd * 0.92, wd * 0.52, rgb(70, 120, 250, 1.0), 0.20 * z);
                glow(p, wd * 0.50, hd * 0.60, wd * 0.40, rgb(255, 150, 130, 1.0), 0.06 * z);
                let mut d = Dice(4242);
                for _ in 0..150 { let (a, b, q) = (d.one() * wd, d.one() * hd, d.one()); let r = 0.4 + q * q * q * 1.3; round(p, a, b, r, [rgb(255, 255, 255, 1.0), rgb(190, 205, 255, 1.0), rgb(255, 220, 196, 1.0)][(q * 97.0) as usize % 3].a((0.18 + 0.6 * q * q) as f32 * solid)) }
                // the way of a planet, right across
                p.turned(w * 0.46, h * 0.78, -0.22, || for (k, a) in [(1.0, 0.26), (0.72, 0.16)] { p.line(&(0..=90).map(|i| { let (s, c) = (i as f32 * 4.0).to_radians().sin_cos(); [w * 0.62 * k * c, h * 0.30 * k * s] }).collect::<Vec<_>>(), 1.0, hex(0x9FA9E8).a(a * solid)) });
            });
            }
            p.gradient(rect(x + 3.0, 48.0, 1.0, h - 74.0), 0.0, (0.0, 48.0), (0.0, h - 26.0), &[(0.0, rgb(180, 195, 255, 0.0)), (0.5, rgb(180, 195, 255, 0.45)), (1.0, rgb(180, 195, 255, 0.0))]);
        }
        DUSK => {
            let c = crate::dusk::pal();
            if over { crate::dusk::horizon(p, rect(0.0, 0.0, w, h), 1.6, 0.30, c) }
            else {
                crate::dusk::glass(p, rect(0.0, 0.0, w, h), 22.0, 10.0, 1.6, solid);
                // much is written here: a little darker than a box, most where the pages are
                p.inside(&[crate::dusk::card(rect(0.0, 0.0, w, h), 22.0, 10.0)], || {
                    p.fill(rect(0.0, 0.0, w, h), 0.0, Color(c.t.0 * 0.45, c.t.1 * 0.45, c.t.2 * 0.45, 0.42 * solid));
                    p.gradient(rect(x + 3.0, 0.0, rail, h), 0.0, (x, 0.0), (w, 0.0), &[(0.0, rgb(0, 0, 0, 0.0)), (1.0, rgb(0, 0, 0, 0.24 * z))]);
                    crate::dusk::horizon(p, rect(0.0, 0.0, w, h), 2.2, 0.34 * solid, c);
                });
            }
            let white = |a: f64| rgb(255, 255, 255, a);
            p.gradient(rect(x + 3.0, 48.0, 1.0, h - 74.0), 0.0, (0.0, 48.0), (0.0, h - 26.0), &[(0.0, white(0.0)), (0.5, white(0.16)), (1.0, white(0.0))]);
        }
        _ => { // whole dots of three
            let c = Color(t.bg.0, t.bg.1, t.bg.2, 1.0);
            let b = |i: f32, q: f32, c: Color| { p.fill(rect(i + q, i, w - (i + q) * 2.0, h - i * 2.0), 0.0, c); p.fill(rect(i, i + q, w - i * 2.0, h - (i + q) * 2.0), 0.0, c) };
            if !over {
            b(0.0, 6.0, t.red.a(solid.max(0.5)));
            b(3.0, 6.0, c.a(solid));
            b(9.0, 0.0, t.steel.a(0.22));
            b(12.0, 0.0, c.a(solid));
            for j in 0..9 { for i in 0..((w - 24.0) / 6.0) as i32 { // it dissolves from below, in the way of old screens
                const M: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
                if M[j as usize % 4][i as usize % 4] as f32 / 16.0 < 0.62 - j as f32 * 0.075 { p.fill(rect(12.0 + i as f32 * 6.0, h - 18.0 - j as f32 * 6.0, 6.0, 6.0), 0.0, t.steel.a(0.13 * solid)) }
            } }
            }
            let mut y = 50.0;
            while y < h - 26.0 { p.fill(rect(x + 2.0, y, 3.0, 3.0), 0.0, t.steel.a(0.5)); y += 9.0 }
        }
    });
}
/// The panel as a small picture, for MIX (samples.rs)
pub unsafe fn sample(p: &Pen, s: &Store, t: Theme, w: f32, h: f32) {
    let look = look(s);
    let solid = Color(t.bg.0, t.bg.1, t.bg.2, 1.0);
    if look == Some(DUSK) { crate::dusk::aim(None, tint::PANEL, (w, h)) }
    match look {
        Some(l) => frame(p, s, l, t, w, h, 92.0, false),
        None => { p.fill(rect(0.0, 0.0, w, h), 16.0, solid); p.gradient(rect(0.0, 0.0, w, h), 16.0, (0.0, 0.0), (w, h), &[(0.0, t.steel.a(0.20)), (0.5, t.bg.a(0.0)), (1.0, t.red.a(0.28))]); p.gradient(rect(12.0, 0.0, w - 24.0, 3.0), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, t.steel), (1.0, t.red)]); p.stroke(rect(0.0, 0.0, w, h), 16.0, Color(1.0, 1.0, 1.0, 0.16), 2.0) }
    }
    let _w = wear(p.g(), s);
    title(p, s, look, "GAMES", 22.0, &t);
    let r = rect(18.0, 48.0, w - 134.0, 128.0);
    p.gradient(r, 12.0, (r.l, r.t), (r.r, r.b), &[(0.0, t.steel.a(0.55)), (1.0, t.red.a(0.75))]);
    if let Some(l) = look { banner(p, s, l, &t, r, false) }
    p.fill(rect(38.0, 140.0, 92.0, 24.0), 12.0, t.red);
    for (i, c) in [0xFF6A3D, 0x6C7BFF, 0x4FC3F7, 0x7BE495].into_iter().enumerate() {
        let b = rect(38.0 + i as f32 * 118.0, 208.0, 74.0, 74.0);
        if let Some(l) = look { plate(p, s, l, &t, b) }
        let was = p.g().form.replace(Form::NONE);
        p.fill(b, 12.0, hex(c));
        p.g().form.set(was);
        p.fill(rect(b.l + 6.0, 296.0, 62.0, 8.0), 4.0, t.text.a(0.7));
    }
    for i in 0..4 {
        let y = 54.0 + i as f32 * 72.0;
        if i == 0 { match look { Some(l) => p.shift(w - 82.0, || p.within((0.0, y), 1.0, || mark(p, s, l, t, 76.0, 58.0))), None => p.fill(rect(w - 82.0, y, 76.0, 58.0), 12.0, t.red.a(0.25)) } }
        let c = if i == 0 { on_mark(look, &t) } else { t.dim };
        p.fill(rect(w - 57.0, y + 12.0, 24.0, 20.0), 6.0, c);
        p.fill(rect(w - 66.0, y + 40.0, 42.0, 6.0), 3.0, c);
    }
}
/// The mark behind the page you are on
pub unsafe fn mark(p: &Pen, s: &Store, look: u8, t: Theme, w: f32, h: f32) {
    let (wd, hd) = (w as f64, h as f64);
    bare(p, s, || match look {
        EMBER => {
            p.gradient(rect(0.0, 0.0, w, h), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, GOLD.a(0.0)), (0.5, GOLD.a(0.24)), (1.0, GOLD.a(0.0))]);
            for y in [0.5, h - 1.5] { p.gradient(rect(0.0, y, w, 1.0), 0.0, (0.0, 0.0), (w, 0.0), &[(0.0, GOLD.a(0.0)), (0.5, GOLD), (1.0, GOLD.a(0.0))]) }
            gem(p, wd / 2.0, hd - 1.5, 3.0, Some(GOLD), None);
        }
        INK => { paper::brush(p, &mut Dice(9), 5.0, wd - 3.0, hd - 4.0, 5.0, ink::red(), 1.0, 7.0); p.fill(rect(4.0, 2.0, w - 8.0, h - 8.0), 0.0, ink::red().a(0.09)) }
        PANE => { let z = 9.0; let l = vec![[z, 1.0], [w - z, 1.0], [w - 1.0, z], [w - 1.0, h - z], [w - z, h - 1.0], [z, h - 1.0], [1.0, h - z], [1.0, z], [z, 1.0]]; p.polys(&[l.clone()], (0.0, 0.0), (0.0, h), &[(0.0, rgb(130, 160, 255, 0.42)), (1.0, rgb(80, 100, 220, 0.18))]); p.line(&l, 1.6, hex(0xDFE6FF)) }
        SHARD => { poly(p, &[7.0, 8.0, wd, 4.0, wd - 8.0, hd - 1.0, 4.0, hd - 5.0], PAPER, None); poly(p, &[3.0, 5.0, wd - 3.0, 0.0, wd - 10.0, hd - 5.0, 0.0, hd - 8.0], RED, None) }
        DUSK => { let c = crate::dusk::pal(); let f = [crate::dusk::card(rect(0.0, 0.0, w, h), 14.0, 5.0)]; p.inside(&f, || { p.fill(rect(0.0, 0.0, w, h), 0.0, rgb(255, 255, 255, 0.11)); p.fill(rect(0.0, h - 2.0, w, 2.0), 0.0, c.a) }) }
        ORBIT => { p.fill(rect(0.0, 0.0, w, h), 14.0, rgb(160, 175, 255, 0.10)); p.edge(rect(0.5, 0.5, w - 1.0, h - 1.0), 14.0, (0.0, 0.0), (w, h), &[(0.0, rgb(255, 214, 180, 0.8)), (0.5, rgb(150, 165, 230, 0.15)), (1.0, rgb(120, 180, 255, 0.7))], 1.2); glow(p, wd - 9.0, 9.0, 9.0, rgb(255, 236, 214, 1.0), 1.0); round(p, wd - 9.0, 9.0, 2.2, rgb(255, 250, 240, 1.0)) }
        _ => { p.fill(rect(0.0, 0.0, w, h), 0.0, t.red.a(0.20)); for (a, b, c, d) in [(0.0, 0.0, 12.0, 3.0), (0.0, 0.0, 3.0, 12.0), (w - 12.0, 0.0, 12.0, 3.0), (w - 3.0, 0.0, 3.0, 12.0), (0.0, h - 3.0, 12.0, 3.0), (0.0, h - 12.0, 3.0, 12.0), (w - 12.0, h - 3.0, 12.0, 3.0), (w - 3.0, h - 12.0, 3.0, 12.0)] { p.fill(rect(a, b, c, d), 0.0, t.red) } }
    });
}
/// What the sign of the page you are on is drawn in: on red it is white
pub fn on_mark(look: Option<u8>, t: &Theme) -> Color { match look { Some(SHARD) => PAPER, Some(PANE) => hex(0xFFE9A8), _ => t.red } }
/// The name of the page
pub unsafe fn title(p: &Pen, s: &Store, look: Option<u8>, text: &str, x: f32, t: &Theme) {
    match look {
        None => p.text(text, rect(x, 8.0, 240.0, 32.0), 17.0, true, t.text, Al::L),
        Some(SHARD) => bare(p, s, || { uproar::cut(p, text, x as f64, 34.0, 25.0, 21 + text.len() as u64, Al::L); }),
        Some(DOTS) => Dots { p, d: 2.0 }.text(text, (x / 2.0) as i32, 8, 1, t.text),
        Some(l) => {
            let g = p.g();
            let (size, c) = match l { EMBER => (20.0, hex(0xE6C68C)), INK => (18.0, t.text), PANE => (20.0, hex(0xFFE9A8)), _ => (18.0, t.text) };
            let was = g.face.replace(face(l));
            let x = if l == PANE { x + 9.0 } else { x };
            p.text(text, rect(x, 8.0, 260.0, 32.0), size, l != ORBIT, c, Al::L);
            let w = g.width(text, size, l != ORBIT);
            g.face.set(was);
            if l == INK { bare(p, s, || paper::seal(p, x + w + 20.0, 25.0, 19.0)) }
        }
    }
}
/// Names of pages and of the game in the banner
pub unsafe fn named(p: &Pen, look: Option<u8>, f: impl FnOnce(f32)) {
    let l = look.unwrap_or(ROUND);
    let was = p.g().face.replace(face(l));
    f(match l { SHARD => 1.10, EMBER | PANE => 1.04, _ => 1.0 });
    p.g().face.set(was);
}
/// What stands behind an icon
pub unsafe fn plate(p: &Pen, s: &Store, look: u8, t: &Theme, b: Rect) {
    let z = b.r - b.l;
    let (l, y, q) = (b.l as f64, b.t as f64, z as f64);
    let o = |i: f32| Rect { l: b.l - i, t: b.t - i, r: b.r + i, b: b.b + i };
    bare(p, s, || match look {
        EMBER => { let f = gold::outline(l - 4.0, y - 4.0, q + 8.0, q + 8.0, 0.0, q * 0.10); p.polys(&f.l, (0.0, 0.0), (0.0, 1.0), &[(0.0, rgb(0, 0, 0, 0.35)), (1.0, rgb(0, 0, 0, 0.35))]); p.line(&f.l[0], 1.1, GOLD.a(0.62)) }
        INK => { let mut d = Dice(b.l as u64 * 7 + 5); paper::brush(p, &mut d, l + q * 0.02, l + q * 1.0, y + q + 4.0, (q * 0.075).max(3.0), ink::black().a(0.8), 1.0, 3.0) }
        PANE => { let i = 3.5; let r = o(i); let k = q as f32 * 0.17; let f = vec![[r.l + k, r.t], [r.r - k, r.t], [r.r, r.t + k], [r.r, r.b - k], [r.r - k, r.b], [r.l + k, r.b], [r.l, r.b - k], [r.l, r.t + k], [r.l + k, r.t]]; p.polys(&[f.clone()], (r.l, r.t), (r.r, r.b), &[(0.0, rgb(150, 180, 255, 0.34)), (1.0, rgb(60, 80, 190, 0.20))]); p.line(&f, 1.3, hex(0xBCC9FF).a(0.75)) }
        SHARD => { let k = q * 0.07; poly(p, &[l + k * 0.4, y + k, l + q + k * 1.9, y + k * 0.2, l + q + k * 1.2, y + q + k * 1.5, l + k * 1.3, y + q + k * 1.1], RED, None); poly(p, &[l - k * 0.7, y - k * 0.2, l + q + k * 0.4, y - k * 0.8, l + q + k * 0.5, y + q + k * 0.3, l - k * 0.4, y + q + k * 0.8], PAPER, None); p.fill(rect(b.l + 1.0, b.t + 1.0, z - 2.0, z - 2.0), 0.0, BLACK) }
        DUSK => { let c = crate::dusk::pal(); glow(p, l + q / 2.0, y + q * 1.02, q * 0.66, c.a, 0.30); crate::dusk::line(p, b.l, b.r, b.b + 3.5, 1.6, 0.9, c) }
        ORBIT => { glow(p, l + q / 2.0, y + q * 0.55, q * 0.78, rgb(130, 140, 255, 1.0), 0.26); p.edge(o(3.0), z * 0.25, (b.l, b.t), (b.r, b.b), &[(0.0, rgb(255, 224, 196, 0.6)), (0.5, rgb(150, 165, 230, 0.08)), (1.0, rgb(130, 185, 255, 0.55))], 1.1) }
        _ => { p.fill(o(3.0), 0.0, t.steel.a(0.55)); p.fill(o(1.0), 0.0, Color(t.bg.0, t.bg.1, t.bg.2, 1.0)) }
    });
}
/// The shape of the big picture of a game, i further in
pub fn cut(look: u8, r: Rect, i: f32) -> Vec<[f32; 2]> {
    let (w, h) = (r.r - r.l, r.b - r.t);
    match look {
        EMBER => gold::outline(r.l as f64, r.t as f64, w as f64, h as f64, i as f64 + 1.0, 14.0).l.pop().unwrap_or_default(),
        DUSK => crate::dusk::card(Rect { l: r.l + i, t: r.t + i, r: r.r - i, b: r.b - i }, 18.0, 7.0),
        PANE => { let (a, k) = (i + 1.0, 15.0); vec![[r.l + a + k, r.t + a], [r.r - a - k, r.t + a], [r.r - a, r.t + a + k], [r.r - a, r.b - a - k], [r.r - a - k, r.b - a], [r.l + a + k, r.b - a], [r.l + a, r.b - a - k], [r.l + a, r.t + a + k]] }
        SHARD => vec![[r.l + 3.0 + i, r.t + 11.0 + i], [r.r - 13.0 - i, r.t + 2.0 + i], [r.r - 2.0 - i, r.b - 9.0 - i], [r.l + 12.0 + i, r.b - 2.0 - i]],
        INK => outline(INK, Rect { l: r.l + 1.0 + i, t: r.t + 1.0 + i, r: r.r - 1.0 - i, b: r.b - 1.0 - i }, 12.0).unwrap_or_default(),
        _ => { let a = i + 1.0; let k = 6.0; vec![[r.l + a + k, r.t + a], [r.r - a - k, r.t + a], [r.r - a - k, r.t + a + k], [r.r - a, r.t + a + k], [r.r - a, r.b - a - k], [r.r - a - k, r.b - a - k], [r.r - a - k, r.b - a], [r.l + a + k, r.b - a], [r.l + a + k, r.b - a - k], [r.l + a, r.b - a - k], [r.l + a, r.t + a + k], [r.l + a + k, r.t + a + k]] }
    }
}
/// The big picture of the game gets the outline of the theme: what lies outside of it is covered
pub unsafe fn banner(p: &Pen, s: &Store, look: u8, t: &Theme, r: Rect, hot: bool) {
    let cut = |i: f32| cut(look, r, i);
    let shut = |i: f32| { let mut l = cut(i); if let Some(q) = l.first().copied() { l.push(q) } l };
    bare(p, s, || {
        let back = match look { EMBER => rgb(20, 13, 15, 1.0), INK => { let c = ink::paper_at(0.3, 0.2); rgb(c[0] as i32, c[1] as i32, c[2] as i32, 1.0) } PANE => rgb(24, 34, 98, 1.0), SHARD => BLACK, _ => Color(t.bg.0, t.bg.1, t.bg.2, 1.0) };
        if !crate::pixel::round_frame(look) && !pictured(s) { let e = 1.0; p.polys(&[vec![[r.l - e, r.t - e], [r.r + e, r.t - e], [r.r + e, r.b + e], [r.l - e, r.b + e]], cut(0.0)], (0.0, 0.0), (0.0, 1.0), &[(0.0, back), (1.0, back)]) }
        match look {
            EMBER => { p.line(&shut(0.0), if hot { 2.6 } else { 1.6 }, GOLD); p.line(&shut(4.5), 1.0, GOLD.a(0.45)) }
            PANE => { p.line(&shut(0.0), if hot { 3.2 } else { 2.2 }, hex(0xDFE6FF)); p.line(&shut(4.0), 1.0, hex(0x7F95EC)) }
            SHARD => p.line(&shut(0.0), if hot { 5.0 } else { 3.4 }, if hot { RED } else { PAPER }),
            INK => { let mut d = Dice(51); p.line(&shut(0.0), if hot { 2.6 } else { 1.4 }, ink::black().a(0.8)); paper::brush(p, &mut d, r.l as f64 - 3.0, r.r as f64 + 3.0, r.b as f64 - 1.0, 5.0, if hot { ink::red() } else { ink::black() }, 1.0, 9.0) }
            DUSK => { let c = crate::dusk::pal(); p.edge(r, 12.0, (0.0, r.t), (0.0, r.b), &[(0.0, rgb(255, 255, 255, 0.10)), (0.6, c.b.a(if hot { 0.7 } else { 0.14 })), (1.0, c.a.a(if hot { 1.0 } else { 0.6 }))], 1.4); crate::dusk::line(p, r.l + 10.0, r.r - 10.0, r.b - 2.0, 2.0, 1.0, c) }
            ORBIT => p.edge(r, 12.0, (r.l, r.t), (r.r, r.b), &[(0.0, rgb(255, 214, 180, 0.9)), (0.5, rgb(150, 165, 230, if hot { 0.8 } else { 0.25 })), (1.0, rgb(120, 180, 255, 0.8))], 1.4),
            _ => p.line(&shut(0.0), 3.0, if hot { t.red } else { t.steel }),
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_stay_in_their_place() {
        for look in [DOTS, EMBER, INK, PANE, SHARD, ORBIT, DUSK] { for (w, h) in [(300.0, 40.0), (92.0, 26.0), (640.0, 128.0), (24.0, 200.0)] { for x in 0..9 {
            let r = rect(x as f32 * 13.0, x as f32 * 31.0, w, h);
            if let Some(l) = outline(look, r, 12.0) { assert!(l.len() >= 4 && l.iter().all(|p| p[0] >= r.l - 1.0 && p[0] <= r.r + 1.0 && p[1] >= r.t - 1.0 && p[1] <= r.b + 1.0), "{look} {l:?}") }
        } } }
        assert!(outline(SHARD, rect(0.0, 0.0, 14.0, 14.0), 7.0).is_none(), "a dot stays round");
        assert!(outline(255, rect(0.0, 0.0, 100.0, 30.0), 9.0).is_none());
    }
    #[test]
    fn dark_on_paper() {
        let l = |c: Color| tint::lch(c.0, c.1, c.2).0;
        assert!(l(dark(hex(0xFFFFFF))) < 0.3 && l(dark(hex(0x0A0A0A))) > 0.8 && l(dark(hex(0xFFC857))) < 0.6);
        assert_eq!(dark(hex(0xFFFFFF).a(0.1)).3, 0.1);
    }
}
