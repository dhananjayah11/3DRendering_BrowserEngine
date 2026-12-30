//! Compressed integer packets and the hashes stored beside them.

use crate::reader::{fail, need, Reader, Res};

const MAX_VALUES: i32 = 100_000_000;
const MAX_DEPTH: u32 = 12;

/// MSB-first bit reader. Reads past the end return zeros, as the format's own packets rely on.
struct Bits<'a> { b: &'a [u8], words_le: bool, n: usize }

impl Bits<'_> {
    fn limit(&self) -> usize { self.b.len() * 8 }
    #[inline]
    fn word(&self, i: usize) -> u32 {
        let at = i * 4;
        match self.b.get(at..at + 4) {
            Some(s) => { let a = [s[0], s[1], s[2], s[3]]; if self.words_le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) } }
            None => {
                let mut a = [0; 4];
                if let Some(rest) = self.b.get(at..) { a[..rest.len()].copy_from_slice(rest); }
                u32::from_be_bytes(a)
            }
        }
    }
    #[inline]
    fn u32(&mut self, n: u32) -> u32 {
        if n == 0 { return 0; }
        let i = self.n >> 5;
        let pair = (u64::from(self.word(i)) << 32) | u64::from(self.word(i + 1));
        let v = (pair << (self.n & 31)) >> (64 - n);
        self.n += n as usize;
        v as u32
    }
    fn u(&mut self, n: u32) -> Res<i64> {
        need(n <= 63, "Bad packet field width")?;
        if n <= 32 { return Ok(self.u32(n).into()); }
        let high = i64::from(self.u32(n - 32));
        Ok((high << 32) | i64::from(self.u32(32)))
    }
    fn s(&mut self, n: u32) -> Res<i64> {
        let v = self.u(n)?;
        Ok(if n == 0 { 0 } else { v << (64 - n) >> (64 - n) })
    }
    fn nibbles(&mut self) -> i64 {
        let (mut v, mut n) = (0i64, 0);
        loop {
            v |= i64::from(self.u32(4)) << n;
            n += 4;
            if self.u32(1) == 0 || n >= 32 { break; }
        }
        if v >> (n - 1) & 1 == 1 { v - (1i64 << n) } else { v }
    }
}

fn fill(bits: &mut Bits, min: i64, max: i64, out: &mut [i32]) -> Res<()> {
    let width = if max > min { 64 - (max.wrapping_sub(min) as u64).leading_zeros() } else { 0 };
    for o in out { *o = bits.u(width)?.wrapping_add(min) as i32; }
    Ok(())
}

fn blocks(bits: &mut Bits, mean: i64, delta_bits: u32, run_bits: u32, out: &mut [i32]) -> Res<()> {
    let low = -(1i64 << (delta_bits - 1));
    let (mut width, mut i) = (0i64, 0);
    while i < out.len() {
        loop {
            let d = bits.s(delta_bits)?;
            width += d;
            if (d != low && d != -low - 1) || bits.n > bits.limit() { break; }
        }
        need((0..=32).contains(&width) && bits.n <= bits.limit(), "Bad bit-length packet")?;
        let run = bits.u32(run_bits) as usize;
        let end = (i + run).min(out.len());
        for o in &mut out[i..end] { *o = (bits.s(width as u32)? + mean) as i32; }
        i = end;
    }
    Ok(())
}

fn bit_length(bits: &mut Bits, major: u32, out: &mut [i32]) -> Res<()> {
    let blocked = bits.u32(1) == 1;
    if major >= 10 {
        if blocked { let mean = bits.nibbles(); return blocks(bits, mean, 4, 4, out); }
        let (min, max) = (bits.nibbles(), bits.nibbles());
        return fill(bits, min, max, out);
    }
    if blocked {
        let (mean, delta_bits, run_bits) = (bits.s(32)?, bits.u32(3), bits.u32(3));
        need(delta_bits > 0 && run_bits > 0, "Bad bit-length packet")?;
        return blocks(bits, mean, delta_bits, run_bits, out);
    }
    let (min_bits, max_bits) = (bits.u32(6), bits.u32(6));
    let (min, max) = (bits.s(min_bits)?, bits.s(max_bits)?);
    fill(bits, min, max, out)
}

fn arithmetic(r: &mut Reader, major: u32, bits: &mut Bits, depth: u32, out: &mut [i32]) -> Res<()> {
    let old = major < 10;
    let mut ctx = Bits { b: r.b.get(r.p..).unwrap_or(&[]), words_le: false, n: 0 };
    let entries = ctx.u32(16) as usize;
    let symbol_bits = if old { ctx.u32(6) } else { 1 };
    let count_bits = ctx.u32(6);
    let value_bits = ctx.u32(if old { 6 } else { 7 });
    let min = i64::from(ctx.u32(32) as i32);
    need(entries > 0 && count_bits <= 32 && entries * (symbol_bits + count_bits + value_bits) as usize <= ctx.limit(), "Bad probability context")?;
    let (mut cum, mut val, mut escape) = (Vec::with_capacity(entries + 1), Vec::with_capacity(entries), usize::MAX);
    let mut total = 0i64;
    cum.push(0i64);
    for i in 0..entries {
        if (ctx.u(symbol_bits)? == 0) == old { escape = i; }
        total += ctx.u(count_bits)?;
        need(total <= i64::from(u32::MAX), "Bad probability context")?;
        cum.push(total);
        val.push(ctx.u(value_bits)?.wrapping_add(min) as i32);
    }
    need(total > 0, "Bad probability context")?;
    r.skip((ctx.n + 7) >> 3)?;
    let oob = if old || escape != usize::MAX { packet_at(r, major, depth + 1)? } else { Vec::new() };
    let mut oob = oob.into_iter();
    let (mut low, mut high, mut code) = (0i64, 0xffffi64, i64::from(bits.u32(16)));
    for o in out {
        let range = high - low + 1;
        let target = ((code - low + 1) * total - 1).div_euclid(range);
        let a = cum[1..entries].partition_point(|&c| c <= target);
        *o = if a == escape { match oob.next() { Some(v) => v, None => return fail("Out-of-band values are exhausted") } } else { val[a] };
        high = low + range * cum[a + 1] / total - 1;
        low += range * cum[a] / total;
        need(high >= low, "Bad arithmetic packet")?;
        loop {
            if (high ^ low) & 0x8000 != 0 {
                if low >> 14 != 1 || high >> 14 != 2 { break; }
                code ^= 0x4000;
                low &= 0x3fff;
                high |= 0x4000;
            }
            low = (low << 1) & 0xffff;
            high = ((high << 1) | 1) & 0xffff;
            code = ((code << 1) | i64::from(bits.u32(1))) & 0xffff;
        }
    }
    Ok(())
}

pub(crate) fn packet(r: &mut Reader, major: u32) -> Res<Vec<i32>> { packet_at(r, major, 0) }

fn packet_at(r: &mut Reader, major: u32, depth: u32) -> Res<Vec<i32>> {
    need(depth < MAX_DEPTH, "JT packets are nested too deeply")?;
    let n = r.i32()?;
    need((0..=MAX_VALUES).contains(&n), "Bad packet value count")?;
    if n == 0 { return Ok(Vec::new()); }
    let n = n as usize;
    let codec = r.u8()?;
    match codec {
        4 => {
            let chop = r.u8()?;
            if chop == 0 { return packet_at(r, major, depth + 1); }
            let (bias, span) = (r.i32()?, r.u8()?);
            let (msb, mut lsb) = (packet_at(r, major, depth + 1)?, packet_at(r, major, depth + 1)?);
            need(msb.len() == n && lsb.len() == n, "Bad chopper packet")?;
            let shift = u32::from(span).wrapping_sub(chop.into());
            for (l, m) in lsb.iter_mut().zip(msb) { *l = (*l | m.wrapping_shl(shift)).wrapping_add(bias); }
            Ok(lsb)
        }
        5 => {
            let (values, mut offsets) = (packet_at(r, major, depth + 1)?, packet_at(r, major, depth + 1)?);
            need(offsets.len() == n, "Bad move-to-front packet")?;
            let mut values = values.into_iter();
            let (mut window, mut used) = ([0i32; 16], 0usize);
            for o in &mut offsets {
                let v = if *o == -1 {
                    let Some(v) = values.next() else { return fail("Bad move-to-front packet") };
                    used = (used + 1).min(16);
                    window[..used].rotate_right(1);
                    v
                } else {
                    need(*o >= 0 && (*o as usize) < used, "Bad move-to-front packet")?;
                    let k = *o as usize;
                    window[..=k].rotate_right(1);
                    window[0]
                };
                window[0] = v;
                *o = v;
            }
            Ok(offsets)
        }
        0 | 1 | 3 => {
            let bit_count = r.i32()?;
            need(bit_count >= 0, "Bad packet length")?;
            let data = r.take((bit_count as usize).div_ceil(32) * 4)?;
            let mut bits = Bits { b: data, words_le: true, n: 0 };
            let mut out = vec![0i32; n];
            match codec {
                0 => for o in &mut out { *o = bits.u32(32) as i32; },
                1 => bit_length(&mut bits, major, &mut out)?,
                _ => arithmetic(r, major, &mut bits, depth, &mut out)?,
            }
            Ok(out)
        }
        _ => fail(format!("Unsupported JT packet codec {codec}")),
    }
}

/// Undo the lag-1 predictor, which starts at the fifth value.
pub(crate) fn lag1(mut a: Vec<i32>) -> Vec<i32> {
    for i in 4..a.len() { a[i] = a[i].wrapping_add(a[i - 1]); }
    a
}

struct Mix { a: u32, b: u32, c: u32 }
impl Mix {
    fn new(seed: u32) -> Self { Self { a: 0x9e37_79b9, b: 0x9e37_79b9, c: seed } }
    #[inline]
    fn add(&mut self, a: u32, b: u32, c: u32) {
        self.a = self.a.wrapping_add(a);
        self.b = self.b.wrapping_add(b);
        self.c = self.c.wrapping_add(c);
        for (x, y, z) in [(13, 8, 13), (12, 16, 5), (3, 10, 15)] {
            self.a = self.a.wrapping_sub(self.b).wrapping_sub(self.c) ^ (self.c >> x);
            self.b = self.b.wrapping_sub(self.c).wrapping_sub(self.a) ^ (self.a << y);
            self.c = self.c.wrapping_sub(self.a).wrapping_sub(self.b) ^ (self.b >> z);
        }
    }
}

pub(crate) fn hash32(x: &[i32], seed: u32) -> u32 {
    let mut m = Mix::new(seed);
    let blocks = x.chunks_exact(3);
    let rest = blocks.remainder();
    for w in blocks { m.add(w[0] as u32, w[1] as u32, w[2] as u32); }
    let at = |i: usize| rest.get(i).map_or(0, |&v| v as u32);
    m.add(at(0), at(1), x.len() as u32);
    m.c
}
pub(crate) fn hash32_each(x: &[i32], seed: u32) -> u32 { x.iter().fold(seed, |h, v| hash32(std::slice::from_ref(v), h)) }

/// Shorts are packed in pairs; the final block leaves the low half of `c` for the length.
pub(crate) fn hash16(x: &[i32], seed: u32) -> u32 {
    let mut m = Mix::new(seed);
    let pair = |w: &[i32], i: usize| {
        let s = |k: usize| w.get(k).map_or(0, |&v| v as u32 & 0xffff);
        s(i) | s(i + 1) << 16
    };
    let blocks = x.chunks_exact(6);
    let rest = blocks.remainder();
    for w in blocks { m.add(pair(w, 0), pair(w, 2), pair(w, 4)); }
    let tail = rest.get(4).map_or(0, |&v| v as u32 & 0xffff);
    m.add(pair(rest, 0), pair(rest, 2), (x.len() as u32).wrapping_add(tail << 16));
    m.c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet_bytes(n: i32, codec: u8, words: &[u32]) -> Vec<u8> {
        let mut b = n.to_le_bytes().to_vec();
        b.push(codec);
        b.extend((words.len() as i32 * 32).to_le_bytes());
        for w in words { b.extend(w.to_le_bytes()); }
        b
    }

    #[test] fn move_to_front_reuses_recent_values() {
        let mut b = 4i32.to_le_bytes().to_vec();
        b.push(5);
        b.extend(packet_bytes(2, 0, &[7, 9]));
        b.extend(packet_bytes(4, 0, &[u32::MAX, u32::MAX, 1, 0]));
        assert_eq!(packet(&mut Reader::new(&b, 0), 10).unwrap(), [7, 9, 7, 7]);
    }
    #[test] fn hostile_packets_fail_without_panicking() {
        let mut nested = Vec::new();
        for _ in 0..40 { nested.extend(1i32.to_le_bytes()); nested.extend([4, 0]); }
        assert!(packet(&mut Reader::new(&nested, 0), 10).is_err());
        assert!(packet(&mut Reader::new(&packet_bytes(i32::MAX, 0, &[]), 0), 10).is_err());
        for codec in [1, 3] {
            for seed in 0..500u32 {
                let words: Vec<u32> = (1..9).map(|i| seed.wrapping_mul(0x9e37_79b1).wrapping_mul(i) ^ (seed << i)).collect();
                let mut b = packet_bytes(50, codec, &words);
                for w in &words { b.extend(w.to_be_bytes()); }
                for major in [9, 10] { let _ = packet(&mut Reader::new(&b, 0), major); }
            }
        }
    }
}
