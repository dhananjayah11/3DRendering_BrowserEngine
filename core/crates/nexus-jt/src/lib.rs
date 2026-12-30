//! Independent, bounds-checked JT 9.x/10.x decoder.
//!
//! [`decode`] turns a file into triangle meshes. The strict 10.4/10.5 container
//! reader below ([`parse_jt`]) remains for inspecting segments.

#![forbid(unsafe_code)]

mod compress;
mod packet;
mod pmi;
mod reader;
mod scene;
mod shape;

pub use pmi::Annotation;
pub use reader::DecodeError;
pub use scene::{decode, decode_with_threads, Model, Part};
pub use shape::Mesh;

/// Increase whenever the same file would decode to different output; saved meshes are then rebuilt.
pub const DECODER_VERSION: u32 = 3;

use std::fmt;

const HEADER_LEN: usize = 109;
const TOC_ENTRY_LEN: usize = 32;
const SEGMENT_HEADER_LEN: usize = 24;
const MAX_TOC_ENTRIES: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteOrder { LittleEndian, BigEndian }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JtHeader {
    pub version: String,
    pub byte_order: ByteOrder,
    pub toc_offset: u64,
    pub lsg_segment_id: [u8; 16],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub segment_id: [u8; 16],
    pub offset: u64,
    pub length: u32,
    pub attributes: u32,
    /// The segment type is stored in bits 24..31 of the attributes word.
    pub segment_type: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentInfo {
    pub segment_id: [u8; 16],
    pub segment_type: i32,
    pub declared_length: u32,
    pub payload_offset: u64,
    pub payload_length: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JtFile {
    pub header: JtHeader,
    pub toc: Vec<TocEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JtError {
    Truncated(&'static str),
    InvalidByteOrder(u8),
    UnsupportedVersion(String),
    InvalidTocOffset(u64),
    InvalidTocCount(i32),
    OutOfBounds(&'static str),
    InvalidSegmentLength(u32),
    SegmentHeaderMismatch,
}

impl fmt::Display for JtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "JT parse error: {self:?}") }
}
impl std::error::Error for JtError {}

fn u32_at(b: &[u8], p: usize, order: ByteOrder) -> Result<u32, JtError> {
    let s = b.get(p..p + 4).ok_or(JtError::Truncated("u32"))?;
    let a: [u8; 4] = s.try_into().map_err(|_| JtError::Truncated("u32"))?;
    Ok(match order { ByteOrder::LittleEndian => u32::from_le_bytes(a), ByteOrder::BigEndian => u32::from_be_bytes(a) })
}
fn u64_at(b: &[u8], p: usize, order: ByteOrder) -> Result<u64, JtError> {
    let s = b.get(p..p + 8).ok_or(JtError::Truncated("u64"))?;
    let a: [u8; 8] = s.try_into().map_err(|_| JtError::Truncated("u64"))?;
    Ok(match order { ByteOrder::LittleEndian => u64::from_le_bytes(a), ByteOrder::BigEndian => u64::from_be_bytes(a) })
}

pub fn parse_header(bytes: &[u8]) -> Result<JtHeader, JtError> {
    if bytes.len() < HEADER_LEN { return Err(JtError::Truncated("JT 10.4/10.5 file header")); }
    let version = String::from_utf8_lossy(&bytes[0..80]).trim_matches(char::from(0)).trim().to_string();
    let mut fields = version.split_ascii_whitespace();
    if fields.next() != Some("Version") || !matches!(fields.next(), Some("10.4" | "10.5")) {
        return Err(JtError::UnsupportedVersion(version));
    }
    let byte_order = match bytes[80] {
        0 => ByteOrder::LittleEndian,
        1 => ByteOrder::BigEndian,
        v => return Err(JtError::InvalidByteOrder(v)),
    };
    let toc_offset = u64_at(bytes, 85, byte_order)?;
    if toc_offset < HEADER_LEN as u64 || toc_offset >= bytes.len() as u64 {
        return Err(JtError::InvalidTocOffset(toc_offset));
    }
    let mut lsg_segment_id = [0u8; 16];
    lsg_segment_id.copy_from_slice(&bytes[93..109]);
    Ok(JtHeader { version, byte_order, toc_offset, lsg_segment_id })
}

pub fn parse_jt(bytes: &[u8]) -> Result<JtFile, JtError> {
    let header = parse_header(bytes)?;
    let toc_pos = usize::try_from(header.toc_offset).map_err(|_| JtError::InvalidTocOffset(header.toc_offset))?;
    let count = u32_at(bytes, toc_pos, header.byte_order)? as i32;
    if count < 0 || count as usize > MAX_TOC_ENTRIES { return Err(JtError::InvalidTocCount(count)); }
    let count = count as usize;
    let toc_bytes = count.checked_mul(TOC_ENTRY_LEN).ok_or(JtError::OutOfBounds("TOC size overflow"))?;
    let toc_end = toc_pos.checked_add(4).and_then(|v| v.checked_add(toc_bytes)).ok_or(JtError::OutOfBounds("TOC end overflow"))?;
    if toc_end > bytes.len() { return Err(JtError::OutOfBounds("TOC entries exceed file length")); }

    let mut toc = Vec::with_capacity(count);
    let mut p = toc_pos + 4;
    for _ in 0..count {
        let mut segment_id = [0u8; 16];
        segment_id.copy_from_slice(&bytes[p..p + 16]);
        let offset = u64_at(bytes, p + 16, header.byte_order)?;
        let length = u32_at(bytes, p + 24, header.byte_order)?;
        let attributes = u32_at(bytes, p + 28, header.byte_order)?;
        let end = offset.checked_add(length as u64).ok_or(JtError::OutOfBounds("segment range overflow"))?;
        if length < SEGMENT_HEADER_LEN as u32 || end > bytes.len() as u64 {
            return Err(JtError::OutOfBounds("segment range outside file"));
        }
        toc.push(TocEntry { segment_id, offset, length, attributes, segment_type: (attributes >> 24) as u8 });
        p += TOC_ENTRY_LEN;
    }
    Ok(JtFile { header, toc })
}

impl JtFile {
    /// Validate the in-band segment header against its TOC entry.
    pub fn segment_info<'a>(&self, bytes: &'a [u8], entry: &TocEntry) -> Result<SegmentInfo, JtError> {
        let start = usize::try_from(entry.offset).map_err(|_| JtError::OutOfBounds("segment offset"))?;
        let end = start.checked_add(entry.length as usize).ok_or(JtError::OutOfBounds("segment end"))?;
        let segment = bytes.get(start..end).ok_or(JtError::OutOfBounds("segment slice"))?;
        let mut id = [0u8; 16];
        id.copy_from_slice(segment.get(..16).ok_or(JtError::Truncated("segment ID"))?);
        let ty = u32_at(segment, 16, self.header.byte_order)? as i32;
        let declared = u32_at(segment, 20, self.header.byte_order)?;
        if id != entry.segment_id || declared != entry.length || ty != i32::from(entry.segment_type) { return Err(JtError::SegmentHeaderMismatch); }
        if declared < SEGMENT_HEADER_LEN as u32 { return Err(JtError::InvalidSegmentLength(declared)); }
        Ok(SegmentInfo { segment_id: id, segment_type: ty, declared_length: declared,
            payload_offset: entry.offset + SEGMENT_HEADER_LEN as u64,
            payload_length: declared - SEGMENT_HEADER_LEN as u32 })
    }

    pub fn segment_payload<'a>(&self, bytes: &'a [u8], entry: &TocEntry) -> Result<&'a [u8], JtError> {
        let info = self.segment_info(bytes, entry)?;
        let start = usize::try_from(info.payload_offset).map_err(|_| JtError::OutOfBounds("payload offset"))?;
        let end = start.checked_add(info.payload_length as usize).ok_or(JtError::OutOfBounds("payload end"))?;
        bytes.get(start..end).ok_or(JtError::OutOfBounds("payload slice"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put_u32(b: &mut [u8], p: usize, v: u32) { b[p..p+4].copy_from_slice(&v.to_le_bytes()); }
    fn put_u64(b: &mut [u8], p: usize, v: u64) { b[p..p+8].copy_from_slice(&v.to_le_bytes()); }

    fn sample() -> Vec<u8> {
        let toc = HEADER_LEN;
        let seg = toc + 4 + TOC_ENTRY_LEN;
        let mut b = vec![0u8; seg + SEGMENT_HEADER_LEN + 4];
        let ver = b"Version 10.5";
        b[..ver.len()].copy_from_slice(ver);
        b[80] = 0;
        put_u64(&mut b, 85, toc as u64);
        for i in 0..16 { b[93+i] = (i + 1) as u8; }
        put_u32(&mut b, toc, 1);
        for i in 0..16 { b[toc+4+i] = (i + 1) as u8; b[seg+i] = (i + 1) as u8; }
        put_u64(&mut b, toc+20, seg as u64);
        put_u32(&mut b, toc+28, (SEGMENT_HEADER_LEN + 4) as u32);
        put_u32(&mut b, toc+32, 1u32 << 24);
        put_u32(&mut b, seg+16, 1);
        put_u32(&mut b, seg+20, (SEGMENT_HEADER_LEN + 4) as u32);
        b[seg+24..seg+28].copy_from_slice(&[1,2,3,4]);
        b
    }
    #[test] fn parses_header_and_toc() { let f = parse_jt(&sample()).unwrap(); assert_eq!(f.toc.len(), 1); assert_eq!(f.toc[0].segment_type, 1); }
    #[test] fn validates_segment_and_reads_payload() { let b = sample(); let f = parse_jt(&b).unwrap(); assert_eq!(f.segment_payload(&b, &f.toc[0]).unwrap(), &[1,2,3,4]); }
    #[test] fn rejects_truncated_input() { assert!(parse_jt(&[0u8; 20]).is_err()); }
    #[test] fn rejects_segment_type_mismatch() {
        let mut b = sample();
        let f = parse_jt(&b).unwrap();
        put_u32(&mut b, f.toc[0].offset as usize + 16, 7);
        assert_eq!(f.segment_info(&b, &f.toc[0]), Err(JtError::SegmentHeaderMismatch));
    }
    #[test] fn rejects_truncated_segment() {
        let mut b = sample();
        b.pop();
        assert!(matches!(parse_jt(&b), Err(JtError::OutOfBounds(_))));
    }
    #[test] fn rejects_bad_byte_order() { let mut b = sample(); b[80] = 9; assert_eq!(parse_header(&b), Err(JtError::InvalidByteOrder(9))); }
    #[test] fn accepts_jt_10_4_header() {
        let mut b = sample();
        b[..80].fill(0);
        b[..12].copy_from_slice(b"Version 10.4");
        let h = parse_header(&b).unwrap();
        assert!(h.version.starts_with("Version 10.4"));
    }
    #[test] fn rejects_unsupported_container_version() {
        let mut b = sample();
        b[..80].fill(0);
        b[..11].copy_from_slice(b"Version 9.5");
        assert!(matches!(parse_header(&b), Err(JtError::UnsupportedVersion(_))));
    }
}
