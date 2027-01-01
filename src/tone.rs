//! A picture made ready for the full themes: where its figure is and how light every dot of it is, in a round window. Plain arithmetic, nothing leaves the PC.
//! A plain background around one figure goes away; a landscape or a picture out of a game stays whole.
use crate::gfx::Pix;

const SIDE: usize = 468; // the square it comes out as
const M: usize = 192; // small enough to look at all of it
/// How light, whether it belongs to the figure, the side of the square. shape: how much higher than wide the window looks
pub fn figure(p: &Pix, shape: f64) -> (Vec<f32>, Vec<bool>, usize) {
    const Z: usize = SIDE;
    let (mut li, on, _) = window::<Z>(p, shape);
    // calm inside, sharp at its edges
    let o = li.clone();
    for j in 3..Z - 3 { for i in 3..Z - 3 {
        let (q, mut s, mut w) = (j * Z + i, 0.0, 0.0);
        for v in j - 3..=j + 3 { for u in i - 3..=i + 3 { let k = o[v * Z + u]; let f = 1.0 / (1.0 + (k - o[q]) * (k - o[q]) * 900.0); s += f * k; w += f } }
        li[q] = s / w;
    } }
    (li.into_iter().map(|l| l.clamp(0.0, 1.0) as f32).collect(), on, Z)
}
/// The picture in a square window: how light, what belongs to the figure, its colours; as light as it should be
pub fn window<const Z: usize>(p: &Pix, shape: f64) -> (Vec<f64>, Vec<bool>, Vec<[f32; 3]>) {
    let (iw, ih) = (p.w as f64, p.h as f64);
    // a soft look at one spot, u, v = 0 - 1, as an average over the size one dot of the result has in it
    let spot = |u: f64, v: f64, du: f64, dv: f64| -> [f64; 4] {
        let (x0, x1) = (((u - du / 2.0) * iw).floor().max(0.0) as usize, (((u + du / 2.0) * iw).ceil() as usize).clamp(1, p.w as usize));
        let (y0, y1) = (((v - dv / 2.0) * ih).floor().max(0.0) as usize, (((v + dv / 2.0) * ih).ceil() as usize).clamp(1, p.h as usize));
        let (mut s, mut n) = ([0.0; 4], 0.0);
        for y in y0.min(y1 - 1)..y1 { for x in x0.min(x1 - 1)..x1 { let q = (y * p.w as usize + x) * 4; for k in 0..4 { s[k] += p.d[q + k] as f64 } n += 1.0 } }
        [s[2] / n, s[1] / n, s[0] / n, s[3] / n]
    };
    let sd: Vec<[f64; 4]> = (0..M * M).map(|i| spot(((i % M) as f64 + 0.5) / M as f64, ((i / M) as f64 + 0.5) / M as f64, 1.0 / M as f64, 1.0 / M as f64)).collect();
    let part = |f: f64| (M as f64 * f) as usize;
    // the colour of the edge: is it one plain background?
    let mut rim = vec![];
    for i in 0..M { for j in 0..3 { rim.push(j * M + i); if i < part(0.4) { rim.extend([i * M + j, i * M + M - 1 - j]) } } }
    let mean: [f64; 3] = std::array::from_fn(|k| rim.iter().map(|q| sd[*q][k]).sum::<f64>() / rim.len() as f64);
    let far = |a: &[f64; 4], b: &[f64]| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f64>();
    let mut around = vec![];
    for i in 0..M { around.push(M + i); if i < part(0.55) { around.extend([i * M + 1, i * M + M - 2]) } }
    let odd = around.iter().filter(|q| far(&sd[**q], &mean) > 95.0).count() as f64 / around.len() as f64;
    let next = |k: usize| { let (x, y) = (k % M, k / M); [(x + 1 < M).then_some(k + 1), (x > 0).then(|| k.wrapping_sub(1)), (y + 1 < M).then_some(k + M), (y > 0).then(|| k.wrapping_sub(M))].into_iter().flatten() };
    let mut gone = vec![false; M * M];
    let cut = sd.iter().filter(|c| c[3] < 100.0).count() as f64 > (M * M) as f64 * 0.03; // see-through already
    if cut { for (g, c) in gone.iter_mut().zip(&sd) { *g = c[3] < 100.0 } } else {
        let mut st: Vec<usize> = (0..M).flat_map(|i| [Some(i), (i < part(0.75)).then_some(i * M), (i < part(0.75)).then_some(i * M + M - 1)]).flatten().collect();
        st.retain(|q| far(&sd[*q], &mean) < 190.0);
        for q in &st { gone[*q] = true }
        while let Some(k) = st.pop() { for q in next(k) { if !gone[q] && far(&sd[q], &sd[k]) < 34.0 && far(&sd[q], &mean) < 190.0 { gone[q] = true; st.push(q) } } }
    }
    // the biggest thing that is left
    let mut id = vec![0u32; M * M];
    let (mut big, mut all, mut who, mut foot, mut n) = (0usize, 0usize, 0u32, 0usize, 0u32);
    for s in 0..M * M {
        if gone[s] || id[s] != 0 { continue; }
        n += 1;
        id[s] = n;
        let (mut st, mut c, mut b) = (vec![s], 0, 0);
        while let Some(k) = st.pop() { c += 1; if k / M == M - 1 { b += 1 } for q in next(k) { if !gone[q] && id[q] == 0 { id[q] = n; st.push(q) } } }
        all += c;
        if c > big { (big, who, foot) = (c, n, b) }
    }
    let top = (0..M).filter(|i| gone[M + i]).count() as f64 / M as f64;
    let share = big as f64 / (M * M) as f64;
    let flat = cut || odd < 0.12 && top > 0.9 && big as f64 / all.max(1) as f64 > 0.9 && (0.16..0.85).contains(&share) && foot as f64 / M as f64 > 0.3;
    if flat && !cut { for (g, i) in gone.iter_mut().zip(&id) { if *i != who { *g = true } } }
    // where it lies in the window, -1 to 1
    let row = |j: usize| (0..M).filter(|i| !gone[j * M + i]).count();
    let (w, h, x0, y0);
    if flat && big > 0 {
        let t0 = (0..M).find(|j| row(*j) as f64 > M as f64 * 0.04).unwrap_or(0);
        let t1 = if cut { (0..M).rev().find(|j| row(*j) > 0).map_or(M, |j| j + 1) } else { M };
        let (mut l, mut r) = (M, 0);
        for j in t0..part(0.7).max(t0 + 1).min(M) { for i in 0..M { if !gone[j * M + i] { l = l.min(i); r = r.max(i) } } }
        if l > r { (l, r) = (0, M - 1) }
        let (a, b) = (t0 as f64 / M as f64, t1 as f64 / M as f64);
        let mut hh = 1.9 / (b - a).max(0.05);
        let mut ww = hh / shape * iw / ih;
        let wide = (r - l).max(1) as f64 / M as f64 * ww;
        if wide > 1.75 { ww *= 1.75 / wide; hh *= 1.75 / wide }
        (w, h, x0, y0) = (ww, hh, -ww * ((l + r) as f64 / 2.0 / M as f64), 1.02 - hh * b);
    } else {
        let (mut ww, mut hh) = (2.0, 2.0 * ih / iw * shape);
        if hh < 2.0 { ww *= 2.0 / hh; hh = 2.0 }
        (w, h, x0, y0) = (ww, hh, -ww / 2.0, -1.0 - (hh - 2.0) * 0.32);
    }
    let lum = |c: [f64; 4]| (c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11) / 255.0;
    let back = lum([mean[0], mean[1], mean[2], 255.0]);
    let (mut li, mut on) = (vec![back; Z * Z], vec![!flat; Z * Z]);
    let mut col = vec![std::array::from_fn::<f32, 3, _>(|k| (mean[k] / 255.0) as f32); Z * Z];
    let one = 2.0 / Z as f64;
    for j in 0..Z { for i in 0..Z {
        let (u, v) = (((i as f64 + 0.5) * one - 1.0 - x0) / w, ((j as f64 + 0.5) * one - 1.0 - y0) / h);
        if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) { continue; }
        let c = spot(u, v, one / w, one / h);
        li[j * Z + i] = lum(c);
        col[j * Z + i] = std::array::from_fn(|k| (c[k] / 255.0) as f32);
        if !flat { continue; }
        // the small mask, smooth between its dots
        let (x, y) = (u * M as f64 - 0.5, v * M as f64 - 0.5);
        let (a, b, fx, fy) = (x.floor(), y.floor(), x - x.floor(), y - y.floor());
        let m = |i: f64, j: f64| if gone[(j.clamp(0.0, M as f64 - 1.0) as usize) * M + i.clamp(0.0, M as f64 - 1.0) as usize] { 0.0 } else { 1.0 };
        on[j * Z + i] = (m(a, b) * (1.0 - fx) + m(a + 1.0, b) * fx) * (1.0 - fy) + (m(a, b + 1.0) * (1.0 - fx) + m(a + 1.0, b + 1.0) * fx) * fy > 0.55;
    } }
    // its darkest is dark and its lightest light, and a face in the shade comes up
    let mut s: Vec<f64> = (0..Z * Z).step_by(37).filter(|i| on[*i]).map(|i| li[i]).collect();
    s.sort_by(f64::total_cmp);
    let pick = |f: f64, or: f64| s.get((s.len() as f64 * f) as usize).copied().unwrap_or(or);
    let lo = pick(0.02, 0.0);
    let hi = pick(0.985, 1.0).max(lo + 0.25);
    for l in &mut li { *l = ((*l - lo) / (hi - lo)).max(0.0) }
    let (a, b) = (around_of::<Z>(|i| if on[i] { 1.0 } else { 0.0 }), around_of::<Z>(|i| if on[i] { li[i].min(1.0) } else { 0.0 }));
    for (i, l) in li.iter_mut().enumerate() {
        let up = (0.46 / (b[i] / a[i].max(0.05) + 0.08)).powf(0.8).clamp(0.66, 2.2);
        let bend = |v: f64| if v < 0.7 { v } else { 0.7 + 0.3 * (1.0 - (-(v - 0.7) / 0.3).exp()) };
        *l = bend(*l * up);
        for c in &mut col[i] { *c = bend(((*c as f64 - lo) / (hi - lo)).max(0.0) * up) as f32 }
    }
    (li, on, col)
}
/// The mean of what lies around each dot
fn around_of<const Z: usize>(f: impl Fn(usize) -> f64) -> Vec<f64> {
    let r0 = 25 * Z / SIDE;
    let mut s = vec![0.0; (Z + 1) * (Z + 1)];
    for j in 0..Z { let mut r = 0.0; for i in 0..Z { r += f(j * Z + i); s[(j + 1) * (Z + 1) + i + 1] = s[j * (Z + 1) + i + 1] + r } }
    (0..Z * Z).map(|q| {
        let (i, j) = (q % Z, q / Z);
        let (a, b, c, d) = (i.saturating_sub(r0), (i + r0 + 1).min(Z), j.saturating_sub(r0), (j + r0 + 1).min(Z));
        (s[d * (Z + 1) + b] - s[c * (Z + 1) + b] - s[d * (Z + 1) + a] + s[c * (Z + 1) + a]) / ((b - a) * (d - c)) as f64
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const Z: usize = SIDE;
    fn pic(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Pix { Pix { w, h, d: (0..w * h).flat_map(|i| f(i % w, i / w)).collect() } }
    #[test]
    fn figures_and_landscapes() {
        // someone in front of a plain wall: the wall goes
        let (_, on, z) = figure(&pic(300, 400, |x, y| if (x as i32 - 150).pow(2) + (y as i32 - 150).pow(2) < 70 * 70 || y > 210 && x.abs_diff(150) < 100 { [60, 90, 160, 255] } else { [220, 220, 220, 255] }), 1.0);
        assert!(!on[z + z / 2 * 0 + 2] && on[z * z * 3 / 4 + z / 2]);
        // a landscape: all of it stays
        let (l, on, _) = figure(&pic(500, 300, |x, y| [(x * 255 / 500) as u8, (y * 255 / 300) as u8, ((x ^ y) & 255) as u8, 255]), 1.0);
        assert!(on.iter().all(|x| *x) && l.iter().all(|v| (0.0..=1.0).contains(v)));
        // see-through already, one dot, all one colour, very long: never a crash
        for p in [pic(200, 200, |x, _| if x < 100 { [0; 4] } else { [9, 200, 90, 255] }), pic(1, 1, |_, _| [5, 5, 5, 255]), pic(64, 64, |_, _| [0; 4]), pic(900, 7, |_, _| [200, 10, 10, 255])] { assert_eq!(figure(&p, 1.4).0.len(), Z * Z) }
    }
}
