use std::fmt;

/// Why a JT file or one of its shapes could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError(pub String);
impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for DecodeError {}

pub(crate) type Res<T> = Result<T, DecodeError>;

pub(crate) fn fail<T>(message: impl Into<String>) -> Res<T> { Err(DecodeError(message.into())) }
pub(crate) fn need(ok: bool, message: &'static str) -> Res<()> { if ok { Ok(()) } else { fail(message) } }

pub(crate) type Guid = [u8; 16];

/// Little-endian cursor. `b` ends where the current element ends.
pub(crate) struct Reader<'a> { pub b: &'a [u8], pub p: usize }

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8], p: usize) -> Self { Self { b, p } }
    pub fn left(&self) -> usize { self.b.len().saturating_sub(self.p) }
    pub fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        let s = self.p.checked_add(n).and_then(|end| self.b.get(self.p..end));
        match s { Some(s) => { self.p += n; Ok(s) } None => fail("JT data is truncated") }
    }
    pub fn skip(&mut self, n: usize) -> Res<()> { self.take(n).map(|_| ()) }
    fn array<const N: usize>(&mut self) -> Res<[u8; N]> {
        let mut a = [0; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }
    pub fn u8(&mut self) -> Res<u8> { Ok(self.array::<1>()?[0]) }
    pub fn u16(&mut self) -> Res<u16> { self.array().map(u16::from_le_bytes) }
    pub fn i32(&mut self) -> Res<i32> { self.array().map(i32::from_le_bytes) }
    pub fn u32(&mut self) -> Res<u32> { self.array().map(u32::from_le_bytes) }
    pub fn u64(&mut self) -> Res<u64> { self.array().map(u64::from_le_bytes) }
    pub fn f32(&mut self) -> Res<f32> { self.array().map(f32::from_le_bytes) }
    pub fn f64(&mut self) -> Res<f64> { self.array().map(f64::from_le_bytes) }
    pub fn guid(&mut self) -> Res<Guid> { self.array() }
    /// An element count that must fit in the remaining bytes.
    pub fn count(&mut self, unit: usize) -> Res<usize> {
        let n = self.i32()?;
        need(n >= 0 && n as u64 * unit as u64 <= self.left() as u64, "JT count is out of range")?;
        Ok(n as usize)
    }
    pub fn string(&mut self) -> Res<String> {
        let n = self.count(2)?;
        let units: Vec<u16> = self.take(n * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Ok(String::from_utf16_lossy(&units))
    }
}
