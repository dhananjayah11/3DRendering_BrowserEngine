//! zlib (JT 9) and XZ/LZMA2 (JT 10) segment decompression.

use crate::reader::{fail, need, Res};

const MAX_OUTPUT: usize = 1 << 30;

fn append(out: &mut Vec<u8>, data: &[u8]) -> Res<()> {
    need(out.len() + data.len() <= MAX_OUTPUT, "JT segment expands beyond the size limit")?;
    out.extend_from_slice(data);
    Ok(())
}
fn copy_back(out: &mut Vec<u8>, dist: u64, len: usize) -> Res<()> {
    need(dist > 0 && dist <= out.len() as u64, "Bad back-reference in compressed JT segment")?;
    need(out.len() + len <= MAX_OUTPUT, "JT segment expands beyond the size limit")?;
    let from = out.len() - dist as usize;
    if dist as usize >= len { out.extend_from_within(from..from + len); }
    else { for i in from..from + len { let x = out[i]; out.push(x); } }
    Ok(())
}

// ---------- zlib ----------

struct Huffman { count: [u16; 16], symbol: Vec<u16> }

impl Huffman {
    fn new(lengths: &[u8]) -> Self {
        let mut count = [0u16; 16];
        for &l in lengths { count[l as usize] += 1; }
        count[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 { offs[i] = offs[i - 1] + count[i - 1]; }
        let mut symbol = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l > 0 { symbol[offs[l as usize] as usize] = s as u16; offs[l as usize] += 1; }
        }
        Self { count, symbol }
    }
}

const LEN_BASE: [u16; 29] = [3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258];
const LEN_EXTRA: [u8; 29] = [0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0];
const DIST_BASE: [u16; 30] = [1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577];
const CODE_ORDER: [usize; 19] = [16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15];

struct Inflate<'a> { src: &'a [u8], p: usize, buf: u32, have: u32 }

impl Inflate<'_> {
    fn bits(&mut self, n: u32) -> Res<u32> {
        while self.have < n {
            let Some(&x) = self.src.get(self.p) else { return fail("Truncated zlib data") };
            self.p += 1;
            self.buf |= u32::from(x) << self.have;
            self.have += 8;
        }
        let v = self.buf & ((1 << n) - 1);
        self.buf >>= n;
        self.have -= n;
        Ok(v)
    }
    fn symbol(&mut self, h: &Huffman) -> Res<usize> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= self.bits(1)? as i32;
            let c = i32::from(h.count[len]);
            if code - c < first {
                return match h.symbol.get((index + code - first) as usize) { Some(&s) => Ok(s.into()), None => fail("Bad Huffman code in zlib data") };
            }
            index += c;
            first = (first + c) << 1;
            code <<= 1;
        }
        fail("Bad Huffman code in zlib data")
    }
}

pub(crate) fn inflate_zlib(src: &[u8]) -> Res<Vec<u8>> {
    need(src.len() > 2 && src[0] & 15 == 8 && u16::from_be_bytes([src[0], src[1]]) % 31 == 0, "Bad zlib header in JT segment")?;
    let mut z = Inflate { src, p: 2, buf: 0, have: 0 };
    let mut out = Vec::with_capacity(src.len() * 5 + 1024);
    loop {
        let last = z.bits(1)?;
        let (lit, dist) = match z.bits(2)? {
            0 => {
                z.buf = 0;
                z.have = 0;
                let Some(h) = src.get(z.p..z.p + 4) else { return fail("Truncated zlib data") };
                let len = usize::from(u16::from_le_bytes([h[0], h[1]]));
                z.p += 4;
                let Some(data) = src.get(z.p..z.p + len) else { return fail("Truncated zlib data") };
                append(&mut out, data)?;
                z.p += len;
                if last == 1 { return Ok(out); }
                continue;
            }
            1 => {
                let lit: Vec<u8> = (0..288).map(|i| match i { 0..=143 => 8, 144..=255 => 9, 256..=279 => 7, _ => 8 }).collect();
                (Huffman::new(&lit), Huffman::new(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (z.bits(5)? as usize + 257, z.bits(5)? as usize + 1, z.bits(4)? as usize + 4);
                let mut cl = [0u8; 19];
                for &i in &CODE_ORDER[..nc] { cl[i] = z.bits(3)? as u8; }
                let ch = Huffman::new(&cl);
                let mut ls: Vec<u8> = Vec::with_capacity(nl + nd);
                while ls.len() < nl + nd {
                    let s = z.symbol(&ch)?;
                    let (v, n) = match s {
                        0..=15 => (s as u8, 1),
                        16 => match ls.last() { Some(&v) => (v, 3 + z.bits(2)?), None => return fail("Bad Huffman code in zlib data") },
                        17 => (0, 3 + z.bits(3)?),
                        _ => (0, 11 + z.bits(7)?),
                    };
                    ls.extend(std::iter::repeat(v).take(n as usize));
                }
                (Huffman::new(&ls[..nl]), Huffman::new(&ls[nl..nl + nd]))
            }
            _ => return fail("Bad zlib block type"),
        };
        loop {
            let s = z.symbol(&lit)?;
            if s < 256 { append(&mut out, &[s as u8])?; continue; }
            if s == 256 { break; }
            need(s < 286, "Bad Huffman code in zlib data")?;
            let len = usize::from(LEN_BASE[s - 257]) + z.bits(LEN_EXTRA[s - 257].into())? as usize;
            let d = z.symbol(&dist)?;
            need(d < 30, "Bad Huffman code in zlib data")?;
            let extra = if d < 4 { 0 } else { (d as u32 >> 1) - 1 };
            let back = u64::from(DIST_BASE[d]) + u64::from(z.bits(extra)?);
            copy_back(&mut out, back, len)?;
        }
        if last == 1 { return Ok(out); }
    }
}

// ---------- XZ with a single LZMA2 filter ----------

struct Range<'a> { src: &'a [u8], p: usize, range: u32, code: u32 }

impl Range<'_> {
    #[inline]
    fn norm(&mut self) {
        if self.range < 1 << 24 {
            self.range <<= 8;
            // Reading past the chunk yields zeros; the chunk length check rejects it afterwards.
            self.code = (self.code << 8) | u32::from(self.src.get(self.p).copied().unwrap_or(0));
            self.p += 1;
        }
    }
    #[inline]
    fn bit(&mut self, m: &mut u16) -> usize {
        self.norm();
        let bound = (self.range >> 11) * u32::from(*m);
        if self.code < bound { self.range = bound; *m += (2048 - *m) >> 5; 0 }
        else { self.range -= bound; self.code -= bound; *m -= *m >> 5; 1 }
    }
    fn tree(&mut self, m: &mut [u16], n: u32) -> usize {
        let mut x = 1;
        for _ in 0..n { x = (x << 1) | self.bit(&mut m[x]); }
        x - (1 << n)
    }
    fn reverse(&mut self, m: &mut [u16], n: u32) -> u32 {
        let (mut x, mut v) = (1, 0);
        for i in 0..n { let b = self.bit(&mut m[x]); x = (x << 1) | b; v |= (b as u32) << i; }
        v
    }
    fn direct(&mut self, n: u32) -> u32 {
        let mut v = 0;
        for _ in 0..n {
            self.norm();
            self.range >>= 1;
            let b = u32::from(self.code >= self.range);
            if b == 1 { self.code -= self.range; }
            v = (v << 1) | b;
        }
        v
    }
    fn length(&mut self, m: &mut LenModel, ps: usize) -> usize {
        if self.bit(&mut m.choice[0]) == 0 { self.tree(&mut m.low[ps], 3) }
        else if self.bit(&mut m.choice[1]) == 0 { 8 + self.tree(&mut m.mid[ps], 3) }
        else { 16 + self.tree(&mut m.high, 8) }
    }
}

struct LenModel { choice: [u16; 2], low: [[u16; 8]; 16], mid: [[u16; 8]; 16], high: [u16; 256] }
impl LenModel { fn new() -> Self { Self { choice: [1024; 2], low: [[1024; 8]; 16], mid: [[1024; 8]; 16], high: [1024; 256] } } }

struct Model {
    lit: Vec<u16>, matched: [u16; 192], rep: [u16; 12], g0: [u16; 12], g1: [u16; 12], g2: [u16; 12], rep0: [u16; 192],
    slot: [[u16; 64]; 4], special: [u16; 128], align: [u16; 16], len: LenModel, rep_len: LenModel,
}
impl Model {
    fn new(literal_bits: u32) -> Self {
        Self {
            lit: vec![1024; 0x300 << literal_bits], matched: [1024; 192], rep: [1024; 12], g0: [1024; 12], g1: [1024; 12], g2: [1024; 12],
            rep0: [1024; 192], slot: [[1024; 64]; 4], special: [1024; 128], align: [1024; 16], len: LenModel::new(), rep_len: LenModel::new(),
        }
    }
}

pub(crate) fn decode_xz(src: &[u8]) -> Res<Vec<u8>> {
    need(src.starts_with(&[0xfd, 0x37, 0x7a, 0x58]) && src.len() > 12, "Bad XZ header in JT segment")?;
    let mut p = 12 + (usize::from(src[12]) + 1) * 4;
    let mut out: Vec<u8> = Vec::with_capacity(src.len() * 5 + 1024);
    let (mut lc, mut lp, mut pb) = (0u32, 0u32, 0u32);
    let (mut state, mut rep) = (0usize, [0u32; 4]);
    let mut model: Option<Box<Model>> = None;
    loop {
        let Some(&control) = src.get(p) else { return fail("Truncated XZ data") };
        p += 1;
        if control == 0 { return Ok(out); }
        let Some(h) = src.get(p..p + 2) else { return fail("Truncated XZ data") };
        let low = usize::from(u16::from_be_bytes([h[0], h[1]]));
        p += 2;
        if control < 0x80 {
            need(control <= 2, "Bad LZMA2 chunk")?;
            let Some(data) = src.get(p..p + low + 1) else { return fail("Truncated XZ data") };
            append(&mut out, data)?;
            p += low + 1;
            continue;
        }
        let size = ((usize::from(control & 31) << 16) | low) + 1;
        let Some(h) = src.get(p..p + 3) else { return fail("Truncated XZ data") };
        let packed = usize::from(u16::from_be_bytes([h[0], h[1]])) + 1;
        p += 2;
        let reset = control >> 5 & 3;
        if reset >= 2 {
            let x = u32::from(h[2]);
            p += 1;
            (lc, lp, pb) = (x % 9, x / 9 % 5, x / 45);
            need(lc + lp <= 4 && pb <= 4, "Bad LZMA2 stream")?;
        }
        if reset >= 1 { state = 0; rep = [0; 4]; model = Some(Box::new(Model::new(lc + lp))); }
        let Some(m) = model.as_deref_mut() else { return fail("Bad LZMA2 stream") };
        need(packed >= 5, "Bad LZMA2 stream")?;
        let Some(chunk) = src.get(p..p + packed) else { return fail("Truncated XZ data") };
        p += packed;
        let mut r = Range { src: chunk, p: 5, range: u32::MAX, code: u32::from_be_bytes([chunk[1], chunk[2], chunk[3], chunk[4]]) };
        need(out.len() + size <= MAX_OUTPUT, "JT segment expands beyond the size limit")?;
        let stop = out.len() + size;
        while out.len() < stop {
            let ps = out.len() & ((1 << pb) - 1);
            let sp = state * 16 + ps;
            if r.bit(&mut m.matched[sp]) == 0 {
                let prev = usize::from(out.last().copied().unwrap_or(0));
                let off = 0x300 * (((out.len() & ((1 << lp) - 1)) << lc) + (prev >> (8 - lc)));
                let lit = &mut m.lit[off..off + 0x300];
                let mut x = 1;
                if state >= 7 {
                    let back = rep[0] as usize;
                    need(back < out.len(), "Bad back-reference in compressed JT segment")?;
                    let mut mb = usize::from(out[out.len() - back - 1]);
                    while x < 256 {
                        let want = mb >> 7 & 1;
                        mb <<= 1;
                        let b = r.bit(&mut lit[((1 + want) << 8) + x]);
                        x = (x << 1) | b;
                        if b != want { break; }
                    }
                }
                while x < 256 { x = (x << 1) | r.bit(&mut lit[x]); }
                out.push(x as u8);
                state = match state { 0..=3 => 0, 4..=9 => state - 3, _ => state - 6 };
                continue;
            }
            let len;
            if r.bit(&mut m.rep[state]) == 1 {
                if r.bit(&mut m.g0[state]) == 0 {
                    if r.bit(&mut m.rep0[sp]) == 0 {
                        state = if state < 7 { 9 } else { 11 };
                        copy_back(&mut out, u64::from(rep[0]) + 1, 1)?;
                        continue;
                    }
                } else {
                    let which = if r.bit(&mut m.g1[state]) == 0 { 1 } else if r.bit(&mut m.g2[state]) == 0 { 2 } else { 3 };
                    rep[..=which].rotate_right(1);
                }
                len = r.length(&mut m.rep_len, ps) + 2;
                state = if state < 7 { 8 } else { 11 };
            } else {
                rep.rotate_right(1);
                len = r.length(&mut m.len, ps) + 2;
                state = if state < 7 { 7 } else { 10 };
                let slot = r.tree(&mut m.slot[(len - 2).min(3)], 6) as u32;
                rep[0] = if slot < 4 { slot } else {
                    let n = (slot >> 1) - 1;
                    let base = (2 | (slot & 1)) << n;
                    if slot < 14 { base + r.reverse(&mut m.special[(base - slot) as usize..], n) }
                    else { base + (r.direct(n - 4) << 4) + r.reverse(&mut m.align, 4) }
                };
            }
            copy_back(&mut out, u64::from(rep[0]) + 1, len)?;
        }
        need(out.len() == stop && r.p <= chunk.len(), "Bad LZMA2 chunk length")?;
    }
}
