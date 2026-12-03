// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: MIT

use crate::semantic_exchange::{decode_signature_generation, GenerationFailure};
use crate::signature_admission::{admit_signature_generation, CheckedSignatureGeneration};
use crate::type_signatures::{ExpectedSignatureBasis, SignatureGenerationBasis};
use sha2::{Digest, Sha256};
use std::fmt;

pub const DEFAULT_MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum CompressedGraphFailure {
    AssetDigestMismatch { expected: String, actual: String },
    Decompression(String),
    SizeLimitExceeded { limit: usize, observed: usize },
    InvalidUtf8(String),
    Generation(GenerationFailure),
}

impl fmt::Display for CompressedGraphFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssetDigestMismatch { expected, actual } => {
                write!(
                    f,
                    "asset digest mismatch: expected {expected}, actual {actual}"
                )
            }
            Self::Decompression(detail) => write!(f, "decompression failure: {detail}"),
            Self::SizeLimitExceeded { limit, observed } => {
                write!(f, "size limit exceeded: limit {limit}, observed {observed}")
            }
            Self::InvalidUtf8(detail) => write!(f, "invalid utf-8: {detail}"),
            Self::Generation(failure) => write!(f, "{failure}"),
        }
    }
}

impl std::error::Error for CompressedGraphFailure {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationBasisMismatch {
    pub held: SignatureGenerationBasis,
    pub required: SignatureGenerationBasis,
}

impl fmt::Display for GenerationBasisMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "generation basis mismatch: held {}@{}, required {}@{}",
            self.held.library_identity,
            self.held.library_revision,
            self.required.library_identity,
            self.required.library_revision
        )
    }
}

impl std::error::Error for GenerationBasisMismatch {}

pub fn compressed_graph_sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn admit_compressed_signature_generation(
    expected: &ExpectedSignatureBasis,
    expected_asset_sha256: &str,
    compressed_bytes: &[u8],
) -> Result<CheckedSignatureGeneration, CompressedGraphFailure> {
    admit_compressed_signature_generation_with_limit(
        expected,
        expected_asset_sha256,
        compressed_bytes,
        DEFAULT_MAX_DECOMPRESSED_BYTES,
    )
}

pub fn admit_compressed_signature_generation_with_limit(
    expected: &ExpectedSignatureBasis,
    expected_asset_sha256: &str,
    compressed_bytes: &[u8],
    max_bytes: usize,
) -> Result<CheckedSignatureGeneration, CompressedGraphFailure> {
    let actual = compressed_graph_sha256(compressed_bytes);
    if actual != expected_asset_sha256 {
        return Err(CompressedGraphFailure::AssetDigestMismatch {
            expected: expected_asset_sha256.to_owned(),
            actual,
        });
    }
    let raw = gunzip_single_member(compressed_bytes, max_bytes)?;
    let text = String::from_utf8(raw)
        .map_err(|error| CompressedGraphFailure::InvalidUtf8(error.to_string()))?;
    let input = decode_signature_generation(&text).map_err(CompressedGraphFailure::Generation)?;
    admit_signature_generation(expected, input).map_err(|failure| {
        CompressedGraphFailure::Generation(GenerationFailure::Admission(Box::new(failure)))
    })
}

fn decomp(detail: &'static str) -> CompressedGraphFailure {
    CompressedGraphFailure::Decompression(detail.to_owned())
}

pub(crate) fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = 0xEDB8_8320u32 ^ (crc >> 1);
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn read_u16_le(bytes: &[u8], pos: usize) -> Result<u16, CompressedGraphFailure> {
    let b0 = bytes
        .get(pos)
        .copied()
        .ok_or_else(|| decomp("unexpected end of gzip input"))?;
    let b1 = bytes
        .get(pos + 1)
        .copied()
        .ok_or_else(|| decomp("unexpected end of gzip input"))?;
    Ok(u16::from_le_bytes([b0, b1]))
}

fn read_u32_le(bytes: &[u8], pos: usize) -> Result<u32, CompressedGraphFailure> {
    let b0 = bytes
        .get(pos)
        .copied()
        .ok_or_else(|| decomp("unexpected end of gzip input"))?;
    let b1 = bytes
        .get(pos + 1)
        .copied()
        .ok_or_else(|| decomp("unexpected end of gzip input"))?;
    let b2 = bytes
        .get(pos + 2)
        .copied()
        .ok_or_else(|| decomp("unexpected end of gzip input"))?;
    let b3 = bytes
        .get(pos + 3)
        .copied()
        .ok_or_else(|| decomp("unexpected end of gzip input"))?;
    Ok(u32::from_le_bytes([b0, b1, b2, b3]))
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u32,
    bit_count: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self {
            data,
            pos,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn read_bits(&mut self, count: u8) -> Result<u32, CompressedGraphFailure> {
        if count == 0 {
            return Ok(0);
        }
        while self.bit_count < count {
            let byte = self
                .data
                .get(self.pos)
                .copied()
                .ok_or_else(|| decomp("unexpected end of deflate stream"))?;
            self.pos += 1;
            self.bit_buf |= u32::from(byte) << self.bit_count;
            self.bit_count += 8;
        }
        let mask = if count == 32 {
            u32::MAX
        } else {
            (1u32 << count) - 1
        };
        let value = self.bit_buf & mask;
        self.bit_buf >>= count;
        self.bit_count -= count;
        Ok(value)
    }

    fn align_to_byte(&mut self) {
        self.bit_buf = 0;
        self.bit_count = 0;
    }

    fn read_byte(&mut self) -> Result<u8, CompressedGraphFailure> {
        let byte = self
            .data
            .get(self.pos)
            .copied()
            .ok_or_else(|| decomp("unexpected end of deflate stream"))?;
        self.pos += 1;
        Ok(byte)
    }
}

struct HuffmanTable {
    counts: [u16; 16],
    first_code: [u32; 16],
    first_symbol: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn build(lengths: &[u8], allow_empty: bool) -> Result<Self, CompressedGraphFailure> {
        let mut counts = [0u16; 16];
        let mut total_nonzero = 0usize;
        for &len in lengths {
            if len > 15 {
                return Err(decomp("invalid huffman code length"));
            }
            if len > 0 {
                total_nonzero += 1;
                if let Some(slot) = counts.get_mut(usize::from(len)) {
                    *slot += 1;
                }
            }
        }
        if total_nonzero == 0 {
            if allow_empty {
                return Ok(Self {
                    counts,
                    first_code: [0u32; 16],
                    first_symbol: [0u16; 16],
                    symbols: Vec::new(),
                });
            }
            return Err(decomp("empty huffman tree"));
        }
        let mut left: i32 = 1;
        for bits in 1..=15usize {
            let count = i32::from(counts.get(bits).copied().unwrap_or(0));
            left = (left << 1) - count;
            if left < 0 {
                return Err(decomp("oversubscribed huffman tree"));
            }
        }
        let single_symbol_ok = total_nonzero == 1 && counts.get(1).copied().unwrap_or(0) == 1;
        if left > 0 && !single_symbol_ok {
            return Err(decomp("incomplete huffman tree"));
        }
        let mut first_code = [0u32; 16];
        let mut first_symbol = [0u16; 16];
        let mut code = 0u32;
        let mut offset = 0u16;
        for bits in 1..=15usize {
            let prev_count = u32::from(counts.get(bits - 1).copied().unwrap_or(0));
            code = (code + prev_count) << 1;
            if let Some(slot) = first_code.get_mut(bits) {
                *slot = code;
            }
            if let Some(slot) = first_symbol.get_mut(bits) {
                *slot = offset;
            }
            offset = offset.saturating_add(counts.get(bits).copied().unwrap_or(0));
        }
        let mut next_offset = first_symbol;
        let mut symbols = vec![0u16; total_nonzero];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let b = usize::from(len);
                let pos = next_offset
                    .get_mut(b)
                    .ok_or_else(|| decomp("invalid huffman length"))?;
                let idx = usize::from(*pos);
                *pos += 1;
                let dest = symbols
                    .get_mut(idx)
                    .ok_or_else(|| decomp("invalid huffman table"))?;
                *dest = sym as u16;
            }
        }
        Ok(Self {
            counts,
            first_code,
            first_symbol,
            symbols,
        })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, CompressedGraphFailure> {
        if self.symbols.is_empty() {
            return Err(decomp("empty huffman tree"));
        }
        let mut code = 0u32;
        for bits in 1..=15usize {
            code = (code << 1) | reader.read_bits(1)?;
            let count = u32::from(self.counts.get(bits).copied().unwrap_or(0));
            let first = self.first_code.get(bits).copied().unwrap_or(0);
            if code >= first && code - first < count {
                let base = usize::from(self.first_symbol.get(bits).copied().unwrap_or(0));
                let idx = base + (code - first) as usize;
                return self
                    .symbols
                    .get(idx)
                    .copied()
                    .ok_or_else(|| decomp("invalid huffman symbol"));
            }
        }
        Err(decomp("invalid huffman code"))
    }
}

const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

const LENGTH_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];

const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn fixed_tables() -> Result<(HuffmanTable, HuffmanTable), CompressedGraphFailure> {
    let mut litlen = [0u8; 288];
    for (i, slot) in litlen.iter_mut().enumerate() {
        *slot = if i <= 143 {
            8
        } else if i <= 255 {
            9
        } else if i <= 279 {
            7
        } else {
            8
        };
    }
    let dist = [5u8; 32];
    Ok((
        HuffmanTable::build(&litlen, false)?,
        HuffmanTable::build(&dist, false)?,
    ))
}

fn read_dynamic_tables(
    reader: &mut BitReader<'_>,
) -> Result<(HuffmanTable, HuffmanTable), CompressedGraphFailure> {
    let hlit = (reader.read_bits(5)? as usize) + 257;
    let hdist = (reader.read_bits(5)? as usize) + 1;
    let hclen = (reader.read_bits(4)? as usize) + 4;
    if hlit > 286 || hdist > 30 {
        return Err(decomp("invalid dynamic huffman header"));
    }
    let mut cl_lengths = [0u8; 19];
    for &idx in CODE_LENGTH_ORDER.iter().take(hclen) {
        let len = reader.read_bits(3)? as u8;
        if let Some(slot) = cl_lengths.get_mut(idx) {
            *slot = len;
        }
    }
    let cl_table = HuffmanTable::build(&cl_lengths, false)?;
    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = cl_table.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = lengths
                    .last()
                    .copied()
                    .ok_or_else(|| decomp("invalid repeat code in huffman header"))?;
                let repeat = (reader.read_bits(2)? as usize) + 3;
                if lengths.len() + repeat > total {
                    return Err(decomp("huffman code length overflow"));
                }
                lengths.extend(std::iter::repeat_n(prev, repeat));
            }
            17 => {
                let repeat = (reader.read_bits(3)? as usize) + 3;
                if lengths.len() + repeat > total {
                    return Err(decomp("huffman code length overflow"));
                }
                lengths.extend(std::iter::repeat_n(0, repeat));
            }
            18 => {
                let repeat = (reader.read_bits(7)? as usize) + 11;
                if lengths.len() + repeat > total {
                    return Err(decomp("huffman code length overflow"));
                }
                lengths.extend(std::iter::repeat_n(0, repeat));
            }
            _ => return Err(decomp("invalid code length symbol")),
        }
    }
    let litlen_slice = lengths
        .get(..hlit)
        .ok_or_else(|| decomp("invalid literal/length slice"))?;
    if litlen_slice.get(256).copied().unwrap_or(0) == 0 {
        return Err(decomp("missing end-of-block symbol"));
    }
    let dist_slice = lengths
        .get(hlit..)
        .ok_or_else(|| decomp("invalid distance slice"))?;
    Ok((
        HuffmanTable::build(litlen_slice, false)?,
        HuffmanTable::build(dist_slice, true)?,
    ))
}

fn push_byte(out: &mut Vec<u8>, byte: u8, max_bytes: usize) -> Result<(), CompressedGraphFailure> {
    if out.len() >= max_bytes {
        return Err(CompressedGraphFailure::SizeLimitExceeded {
            limit: max_bytes,
            observed: max_bytes.saturating_add(1),
        });
    }
    out.push(byte);
    Ok(())
}

fn decode_huffman_block(
    reader: &mut BitReader<'_>,
    litlen: &HuffmanTable,
    dist: &HuffmanTable,
    out: &mut Vec<u8>,
    max_bytes: usize,
) -> Result<(), CompressedGraphFailure> {
    loop {
        let sym = litlen.decode(reader)?;
        if sym < 256 {
            push_byte(out, sym as u8, max_bytes)?;
        } else if sym == 256 {
            return Ok(());
        } else if sym <= 285 {
            let l_idx = usize::from(sym - 257);
            let l_base = LENGTH_BASE
                .get(l_idx)
                .copied()
                .ok_or_else(|| decomp("invalid length code"))?;
            let l_extra = LENGTH_EXTRA
                .get(l_idx)
                .copied()
                .ok_or_else(|| decomp("invalid length code"))?;
            let length = l_base + (reader.read_bits(l_extra)? as usize);

            let d_sym = dist.decode(reader)?;
            if d_sym > 29 {
                return Err(decomp("invalid distance code"));
            }
            let d_idx = usize::from(d_sym);
            let d_base = DIST_BASE
                .get(d_idx)
                .copied()
                .ok_or_else(|| decomp("invalid distance code"))?;
            let d_extra = DIST_EXTRA
                .get(d_idx)
                .copied()
                .ok_or_else(|| decomp("invalid distance code"))?;
            let distance = d_base + (reader.read_bits(d_extra)? as usize);
            if distance == 0 || distance > out.len() {
                return Err(decomp("invalid backreference distance"));
            }
            for _ in 0..length {
                let src_idx = out.len() - distance;
                let byte = out
                    .get(src_idx)
                    .copied()
                    .ok_or_else(|| decomp("invalid backreference distance"))?;
                push_byte(out, byte, max_bytes)?;
            }
        } else {
            return Err(decomp("invalid literal/length symbol"));
        }
    }
}

pub fn gunzip_single_member(
    compressed: &[u8],
    max_bytes: usize,
) -> Result<Vec<u8>, CompressedGraphFailure> {
    if compressed.len() < 18 {
        return Err(decomp("gzip input too short"));
    }
    let id1 = compressed.first().copied().unwrap_or(0);
    let id2 = compressed.get(1).copied().unwrap_or(0);
    if id1 != 0x1F || id2 != 0x8B {
        return Err(decomp("invalid gzip magic"));
    }
    let cm = compressed.get(2).copied().unwrap_or(0);
    if cm != 8 {
        return Err(decomp("unsupported gzip compression method"));
    }
    let flg = compressed.get(3).copied().unwrap_or(0);
    if (flg & 0xE0) != 0 {
        return Err(decomp("reserved gzip header flags set"));
    }
    let mut pos = 10usize;
    if (flg & 0x04) != 0 {
        let xlen = usize::from(read_u16_le(compressed, pos)?);
        pos = pos
            .checked_add(2)
            .and_then(|p| p.checked_add(xlen))
            .ok_or_else(|| decomp("gzip extra field overflow"))?;
        if pos > compressed.len() {
            return Err(decomp("truncated gzip extra field"));
        }
    }
    if (flg & 0x08) != 0 {
        loop {
            let b = compressed
                .get(pos)
                .copied()
                .ok_or_else(|| decomp("unterminated gzip filename"))?;
            pos += 1;
            if b == 0 {
                break;
            }
        }
    }
    if (flg & 0x10) != 0 {
        loop {
            let b = compressed
                .get(pos)
                .copied()
                .ok_or_else(|| decomp("unterminated gzip comment"))?;
            pos += 1;
            if b == 0 {
                break;
            }
        }
    }
    if (flg & 0x02) != 0 {
        let header_slice = compressed
            .get(..pos)
            .ok_or_else(|| decomp("truncated gzip header"))?;
        let expected_hcrc = (crc32_ieee(header_slice) & 0xFFFF) as u16;
        let observed_hcrc = read_u16_le(compressed, pos)?;
        if observed_hcrc != expected_hcrc {
            return Err(decomp("gzip header crc16 mismatch"));
        }
        pos += 2;
    }

    let mut reader = BitReader::new(compressed, pos);
    let mut out = Vec::new();
    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;
        match btype {
            0 => {
                reader.align_to_byte();
                let lo = reader.read_byte()?;
                let hi = reader.read_byte()?;
                let len = u16::from_le_bytes([lo, hi]);
                let nlo = reader.read_byte()?;
                let nhi = reader.read_byte()?;
                let nlen = u16::from_le_bytes([nlo, nhi]);
                if len != !nlen {
                    return Err(decomp("stored block length mismatch"));
                }
                for _ in 0..usize::from(len) {
                    let byte = reader.read_byte()?;
                    push_byte(&mut out, byte, max_bytes)?;
                }
            }
            1 => {
                let (litlen, dist) = fixed_tables()?;
                decode_huffman_block(&mut reader, &litlen, &dist, &mut out, max_bytes)?;
            }
            2 => {
                let (litlen, dist) = read_dynamic_tables(&mut reader)?;
                decode_huffman_block(&mut reader, &litlen, &dist, &mut out, max_bytes)?;
            }
            _ => return Err(decomp("invalid deflate block type")),
        }
        if bfinal == 1 {
            break;
        }
    }

    reader.align_to_byte();
    let trailer_pos = reader.pos;
    if trailer_pos + 8 > compressed.len() {
        return Err(decomp("truncated gzip trailer"));
    }
    if trailer_pos + 8 < compressed.len() {
        return Err(decomp(
            "trailing bytes or multi-member gzip stream rejected",
        ));
    }
    let expected_crc = read_u32_le(compressed, trailer_pos)?;
    let expected_isize = read_u32_le(compressed, trailer_pos + 4)?;
    let actual_crc = crc32_ieee(&out);
    if actual_crc != expected_crc {
        return Err(decomp("gzip crc32 mismatch"));
    }
    let actual_isize = (out.len() as u64 & 0xFFFF_FFFF) as u32;
    if actual_isize != expected_isize {
        return Err(decomp("gzip isize mismatch"));
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn gzip_stored_member(
        payload: &[u8],
        flg: u8,
        extra: &[u8],
        fname: Option<&[u8]>,
        fcomment: Option<&[u8]>,
        bad_hcrc: bool,
    ) -> Vec<u8> {
        let mut out = vec![0x1F, 0x8B, 8, flg, 0, 0, 0, 0, 0, 255];
        if (flg & 0x04) != 0 {
            out.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            out.extend_from_slice(extra);
        }
        if (flg & 0x08) != 0 {
            if let Some(name) = fname {
                out.extend_from_slice(name);
            }
            out.push(0);
        }
        if (flg & 0x10) != 0 {
            if let Some(comment) = fcomment {
                out.extend_from_slice(comment);
            }
            out.push(0);
        }
        if (flg & 0x02) != 0 {
            let mut hcrc = (crc32_ieee(&out) & 0xFFFF) as u16;
            if bad_hcrc {
                hcrc ^= 0x00FF;
            }
            out.extend_from_slice(&hcrc.to_le_bytes());
        }
        out.push(0x01);
        let len = payload.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(payload);
        out.extend_from_slice(&crc32_ieee(payload).to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out
    }

    fn write_bits_lsb(
        buf: &mut Vec<u8>,
        bit_buf: &mut u32,
        bit_count: &mut u8,
        val: u32,
        count: u8,
    ) {
        *bit_buf |= val << *bit_count;
        *bit_count += count;
        while *bit_count >= 8 {
            buf.push((*bit_buf & 0xFF) as u8);
            *bit_buf >>= 8;
            *bit_count -= 8;
        }
    }

    fn write_huffman_code(
        buf: &mut Vec<u8>,
        bit_buf: &mut u32,
        bit_count: &mut u8,
        code: u32,
        len: u8,
    ) {
        let mut rev = 0u32;
        for i in 0..len {
            rev = (rev << 1) | ((code >> i) & 1);
        }
        write_bits_lsb(buf, bit_buf, bit_count, rev, len);
    }

    fn wrap_gzip(deflate: &[u8], raw: &[u8]) -> Vec<u8> {
        let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255];
        out.extend_from_slice(deflate);
        out.extend_from_slice(&crc32_ieee(raw).to_le_bytes());
        out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        out
    }

    #[test]
    fn stored_block_and_optional_headers_roundtrip() {
        let payload = b"hello stored rfc1952!";
        let gz = gzip_stored_member(
            payload,
            0x02 | 0x04 | 0x08 | 0x10,
            b"EX",
            Some(b"test.json"),
            Some(b"note"),
            false,
        );
        let decoded = gunzip_single_member(&gz, DEFAULT_MAX_DECOMPRESSED_BYTES).unwrap();
        assert_eq!(decoded, payload);
    }

    #[test]
    fn fixed_huffman_with_overlapping_backreference() {
        let mut deflate = Vec::new();
        let mut bb = 0u32;
        let mut bc = 0u8;
        write_bits_lsb(&mut deflate, &mut bb, &mut bc, 1, 1);
        write_bits_lsb(&mut deflate, &mut bb, &mut bc, 1, 2);
        write_huffman_code(&mut deflate, &mut bb, &mut bc, 0x30 + u32::from(b'A'), 8);
        write_huffman_code(&mut deflate, &mut bb, &mut bc, 0x30 + u32::from(b'B'), 8);
        write_huffman_code(&mut deflate, &mut bb, &mut bc, 9, 7);
        write_bits_lsb(&mut deflate, &mut bb, &mut bc, 0, 1);
        write_huffman_code(&mut deflate, &mut bb, &mut bc, 1, 5);
        write_huffman_code(&mut deflate, &mut bb, &mut bc, 0, 7);
        if bc > 0 {
            deflate.push((bb & 0xFF) as u8);
        }
        let expected = b"ABABABABABABA";
        let gz = wrap_gzip(&deflate, expected);
        assert_eq!(gunzip_single_member(&gz, 64).unwrap(), expected);
    }

    #[test]
    fn dynamic_huffman_and_multi_block_roundtrip() {
        let mut multi = Vec::new();
        let mut bb = 0u32;
        let mut bc = 0u8;
        write_bits_lsb(&mut multi, &mut bb, &mut bc, 0, 1);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, 0, 2);
        if bc > 0 {
            multi.push((bb & 0xFF) as u8);
            bb = 0;
            bc = 0;
        }
        let p1 = b"block1:";
        multi.extend_from_slice(&(p1.len() as u16).to_le_bytes());
        multi.extend_from_slice(&(!(p1.len() as u16)).to_le_bytes());
        multi.extend_from_slice(p1);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, 1, 1);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, 2, 2);
        let hlit = 257usize;
        let hdist = 1usize;
        let hclen = 19usize;
        write_bits_lsb(&mut multi, &mut bb, &mut bc, (hlit - 257) as u32, 5);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, (hdist - 1) as u32, 5);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, (hclen - 4) as u32, 4);
        let mut cl_lens = [0u8; 19];
        cl_lens[1] = 2;
        cl_lens[18] = 1;
        cl_lens[0] = 2;
        for &idx in &CODE_LENGTH_ORDER {
            write_bits_lsb(&mut multi, &mut bb, &mut bc, u32::from(cl_lens[idx]), 3);
        }
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0, 1);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, (65 - 11) as u32, 7);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0b11, 2);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0, 1);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, (138 - 11) as u32, 7);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0, 1);
        write_bits_lsb(&mut multi, &mut bb, &mut bc, (52 - 11) as u32, 7);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0b11, 2);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0b10, 2);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0, 1);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 0, 1);
        write_huffman_code(&mut multi, &mut bb, &mut bc, 1, 1);
        if bc > 0 {
            multi.push((bb & 0xFF) as u8);
        }
        let raw = b"block1:AA";
        let full = wrap_gzip(&multi, raw);
        assert_eq!(gunzip_single_member(&full, 64).unwrap(), raw);
    }

    #[test]
    fn rejects_invalid_headers_trailing_multimember_and_limits() {
        let payload = b"12345678";
        let valid = gzip_stored_member(payload, 0, &[], None, None, false);
        assert_eq!(gunzip_single_member(&valid, 8).unwrap(), payload);
        assert_eq!(
            gunzip_single_member(&valid, 7),
            Err(CompressedGraphFailure::SizeLimitExceeded {
                limit: 7,
                observed: 8,
            })
        );

        let mut bad_cm = valid.clone();
        bad_cm[2] = 7;
        assert!(matches!(
            gunzip_single_member(&bad_cm, 64),
            Err(CompressedGraphFailure::Decompression(_))
        ));

        let mut bad_flg = valid.clone();
        bad_flg[3] = 0x20;
        assert!(matches!(
            gunzip_single_member(&bad_flg, 64),
            Err(CompressedGraphFailure::Decompression(_))
        ));

        let bad_hcrc = gzip_stored_member(payload, 0x02, &[], None, None, true);
        assert!(matches!(
            gunzip_single_member(&bad_hcrc, 64),
            Err(CompressedGraphFailure::Decompression(_))
        ));

        let bad_btype = wrap_gzip(&[0b0000_0111], b"");
        assert!(matches!(
            gunzip_single_member(&bad_btype, 64),
            Err(CompressedGraphFailure::Decompression(_))
        ));

        let mut trailing = valid.clone();
        trailing.push(0x00);
        assert!(matches!(
            gunzip_single_member(&trailing, 64),
            Err(CompressedGraphFailure::Decompression(_))
        ));

        let mut multi_member = valid.clone();
        multi_member.extend_from_slice(&valid);
        assert!(matches!(
            gunzip_single_member(&multi_member, 64),
            Err(CompressedGraphFailure::Decompression(_))
        ));

        let mut bad_crc = valid.clone();
        let last_crc_idx = bad_crc.len() - 8;
        bad_crc[last_crc_idx] ^= 0xFF;
        assert!(matches!(
            gunzip_single_member(&bad_crc, 64),
            Err(CompressedGraphFailure::Decompression(_))
        ));
    }

    #[test]
    fn admit_reports_digest_mismatch_and_invalid_utf8() {
        let expected = ExpectedSignatureBasis {
            basis: SignatureGenerationBasis {
                signature_schema: "ncoh-type-signatures@1".into(),
                library_identity: "x".into(),
                library_revision: "1".into(),
                profile: crate::semantic_types::ProfileRef {
                    identity: "p".into(),
                    revision: "1".into(),
                    content_digest: "a".repeat(64),
                },
                graph_sha256: "b".repeat(64),
                provenance_sha256: "c".repeat(64),
                metadata_sha256: "d".repeat(64),
                problem_sha256: None,
                observations_sha256: None,
                entrypoints_sha256: "e".repeat(64),
            },
            observations: None,
        };
        let bad_utf8_gz = gzip_stored_member(&[0xFF, 0xFE, 0xFD], 0, &[], None, None, false);
        let sha = compressed_graph_sha256(&bad_utf8_gz);
        assert!(matches!(
            admit_compressed_signature_generation(&expected, "0".repeat(64).as_str(), &bad_utf8_gz),
            Err(CompressedGraphFailure::AssetDigestMismatch { .. })
        ));
        assert!(matches!(
            admit_compressed_signature_generation(&expected, &sha, &bad_utf8_gz),
            Err(CompressedGraphFailure::InvalidUtf8(_))
        ));
    }
}
