//! Small JSON reader (only to copy your things over from the Rainmeter version).
#[derive(Debug)]
pub enum J { S(String), N(f64), A(Vec<J>), O(Vec<(String, J)>), Nil }
impl J {
    pub fn get(&self, k: &str) -> &J {
        if let J::O(v) = self { for (n, x) in v { if n == k { return x; } } }
        &J::Nil
    }
    pub fn arr(&self) -> &[J] { if let J::A(v) = self { v } else { &[] } }
    pub fn obj(&self) -> &[(String, J)] { if let J::O(v) = self { v } else { &[] } }
    pub fn str(&self) -> &str { if let J::S(s) = self { s } else { "" } }
    pub fn num(&self) -> f64 { if let J::N(n) = self { *n } else { 0.0 } }
}

/// Small JSON reader; a broken file gives Nil, never a crash.
pub fn json(t: &str) -> J {
    let c: Vec<char> = t.trim_start_matches('\u{feff}').chars().collect();
    let mut i = 0;
    val(&c, &mut i, 0).unwrap_or(J::Nil)
}
fn ws(c: &[char], i: &mut usize) { while c.get(*i).is_some_and(|x| x.is_whitespace()) { *i += 1 } }
fn val(c: &[char], i: &mut usize, deep: u32) -> Option<J> {
    if deep > 60 { return None; }
    ws(c, i);
    match *c.get(*i)? {
        '"' => text(c, i).map(J::S),
        '[' => {
            *i += 1;
            let mut v = vec![];
            loop {
                ws(c, i);
                match *c.get(*i)? { ']' => { *i += 1; return Some(J::A(v)); } ',' => *i += 1, _ => v.push(val(c, i, deep + 1)?) }
            }
        }
        '{' => {
            *i += 1;
            let mut v = vec![];
            loop {
                ws(c, i);
                match *c.get(*i)? {
                    '}' => { *i += 1; return Some(J::O(v)); }
                    ',' => *i += 1,
                    _ => {
                        let k = text(c, i)?;
                        ws(c, i);
                        if *c.get(*i)? != ':' { return None; }
                        *i += 1;
                        v.push((k, val(c, i, deep + 1)?));
                    }
                }
            }
        }
        _ => {
            let a = *i;
            while c.get(*i).is_some_and(|x| !",]} \r\n\t".contains(*x)) { *i += 1 }
            if a == *i { return None; }
            let w: String = c[a..*i].iter().collect();
            Some(match w.as_str() { "true" => J::N(1.0), "false" => J::N(0.0), _ => w.parse().map(J::N).unwrap_or(J::Nil) })
        }
    }
}
fn text(c: &[char], i: &mut usize) -> Option<String> {
    if *c.get(*i)? != '"' { return None; }
    *i += 1;
    let mut u: Vec<u16> = vec![];
    loop {
        let x = *c.get(*i)?;
        *i += 1;
        let y = match x {
            '"' => return Some(String::from_utf16_lossy(&u)),
            '\\' => {
                let e = *c.get(*i)?;
                *i += 1;
                match e {
                    'n' => '\n', 't' => '\t', 'r' => '\r', 'b' => '\u{8}', 'f' => '\u{c}',
                    'u' => {
                        let h: String = c.get(*i..*i + 4)?.iter().collect();
                        *i += 4;
                        u.push(u16::from_str_radix(&h, 16).ok()?);
                        continue;
                    }
                    e => e,
                }
            }
            x => x,
        };
        u.extend_from_slice(y.encode_utf16(&mut [0; 2]));
    }
}
