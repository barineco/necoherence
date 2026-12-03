// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use necoherence::compressed_graph::compressed_graph_sha256;

const WINDOW_SIZE: usize = 32_768;
const MAX_MATCH: usize = 258;
const MIN_MATCH: usize = 3;
const HASH_BITS: usize = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: usize = HASH_SIZE - 1;
const MAX_CHAIN_STEPS: usize = 32;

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

struct BitWriter {
    out: Vec<u8>,
    bit_buf: u32,
    bit_count: u8,
}

impl BitWriter {
    fn new(capacity: usize) -> Self {
        Self {
            out: Vec::with_capacity(capacity),
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn write_bits_lsb(&mut self, value: u32, count: u8) {
        if count == 0 {
            return;
        }
        self.bit_buf |= value << self.bit_count;
        self.bit_count += count;
        while self.bit_count >= 8 {
            self.out.push((self.bit_buf & 0xFF) as u8);
            self.bit_buf >>= 8;
            self.bit_count -= 8;
        }
    }

    fn write_huffman(&mut self, code: u32, len: u8) {
        let mut reversed = 0u32;
        for i in 0..len {
            reversed = (reversed << 1) | ((code >> i) & 1);
        }
        self.write_bits_lsb(reversed, len);
    }

    fn write_fixed_litlen(&mut self, sym: u16) {
        if sym <= 143 {
            self.write_huffman(0x30 + u32::from(sym), 8);
        } else if sym <= 255 {
            self.write_huffman(0x190 + u32::from(sym - 144), 9);
        } else if sym <= 279 {
            self.write_huffman(u32::from(sym - 256), 7);
        } else {
            self.write_huffman(0xC0 + u32::from(sym - 280), 8);
        }
    }

    fn write_length(&mut self, length: usize) {
        let mut idx = 0usize;
        for (i, &base) in LENGTH_BASE.iter().enumerate() {
            if length >= base {
                idx = i;
            } else {
                break;
            }
        }
        let base = LENGTH_BASE.get(idx).copied().unwrap_or(3);
        let extra = LENGTH_EXTRA.get(idx).copied().unwrap_or(0);
        self.write_fixed_litlen((257 + idx) as u16);
        self.write_bits_lsb((length - base) as u32, extra);
    }

    fn write_distance(&mut self, distance: usize) {
        let mut idx = 0usize;
        for (i, &base) in DIST_BASE.iter().enumerate() {
            if distance >= base {
                idx = i;
            } else {
                break;
            }
        }
        let base = DIST_BASE.get(idx).copied().unwrap_or(1);
        let extra = DIST_EXTRA.get(idx).copied().unwrap_or(0);
        self.write_huffman(idx as u32, 5);
        self.write_bits_lsb((distance - base) as u32, extra);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bit_count > 0 {
            self.out.push((self.bit_buf & 0xFF) as u8);
        }
        self.out
    }
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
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

fn hash3(input: &[u8], pos: usize) -> Option<usize> {
    let a = usize::from(*input.get(pos)?);
    let b = usize::from(*input.get(pos + 1)?);
    let c = usize::from(*input.get(pos + 2)?);
    Some(((a << 10) ^ (b << 5) ^ c) & HASH_MASK)
}

fn insert_hash(input: &[u8], pos: usize, head: &mut [u32], prev: &mut [u32]) -> Option<u32> {
    let h = hash3(input, pos)?;
    let old = head.get(h).copied().unwrap_or(u32::MAX);
    if let Some(slot) = prev.get_mut(pos & (WINDOW_SIZE - 1)) {
        *slot = old;
    }
    if let Some(slot) = head.get_mut(h) {
        *slot = pos as u32;
    }
    Some(old)
}

pub fn compress_deterministic_gzip(input: &[u8]) -> Vec<u8> {
    let mut writer = BitWriter::new(input.len() / 2 + 32);
    writer
        .out
        .extend_from_slice(&[0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255]);
    writer.write_bits_lsb(1, 1);
    writer.write_bits_lsb(1, 2);

    let mut head = vec![u32::MAX; HASH_SIZE];
    let mut prev = vec![u32::MAX; WINDOW_SIZE];
    let mut pos = 0usize;
    let len = input.len();

    while pos < len {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if pos + MIN_MATCH <= len {
            let mut candidate = insert_hash(input, pos, &mut head, &mut prev).unwrap_or(u32::MAX);
            let mut steps = 0usize;
            while candidate != u32::MAX && steps < MAX_CHAIN_STEPS {
                let cpos = candidate as usize;
                if pos <= cpos || pos - cpos > WINDOW_SIZE {
                    break;
                }
                let max_l = MAX_MATCH.min(len - pos);
                let mut mlen = 0usize;
                while mlen < max_l && input.get(cpos + mlen) == input.get(pos + mlen) {
                    mlen += 1;
                }
                if mlen >= MIN_MATCH && mlen > best_len {
                    best_len = mlen;
                    best_dist = pos - cpos;
                    if best_len == MAX_MATCH {
                        break;
                    }
                }
                let next = prev
                    .get(cpos & (WINDOW_SIZE - 1))
                    .copied()
                    .unwrap_or(u32::MAX);
                if next >= candidate {
                    break;
                }
                candidate = next;
                steps += 1;
            }
        }

        if best_len >= MIN_MATCH {
            writer.write_length(best_len);
            writer.write_distance(best_dist);
            for offset in 1..best_len {
                let _ = insert_hash(input, pos + offset, &mut head, &mut prev);
            }
            pos += best_len;
        } else {
            let byte = input.get(pos).copied().unwrap_or(0);
            writer.write_fixed_litlen(u16::from(byte));
            pos += 1;
        }
    }

    writer.write_fixed_litlen(256);
    let mut out = writer.finish();
    out.extend_from_slice(&crc32_ieee(input).to_le_bytes());
    out.extend_from_slice(&((input.len() as u64 & 0xFFFF_FFFF) as u32).to_le_bytes());
    out
}

pub fn compress_graph_asset(json_text: &str) -> (Vec<u8>, String) {
    let bytes = compress_deterministic_gzip(json_text.as_bytes());
    let sha256 = compressed_graph_sha256(&bytes);
    (bytes, sha256)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use necoherence::compressed_graph::{gunzip_single_member, DEFAULT_MAX_DECOMPRESSED_BYTES};

    #[test]
    fn deterministic_header_and_roundtrip() {
        for sample in [
            "".to_owned(),
            "{}".to_owned(),
            "AB".repeat(500),
            r#"{"schema":"ncoh-checked-generation@5","nodes":["#.to_owned()
                + &(0..50)
                    .map(|i| format!(r#"{{"id":"pub_{i:03}","shape":{{"tag":"String"}}}}"#))
                    .collect::<Vec<_>>()
                    .join(",")
                + "]}",
        ] {
            let (gz1, sha1) = compress_graph_asset(&sample);
            let (gz2, sha2) = compress_graph_asset(&sample);
            assert_eq!(gz1, gz2);
            assert_eq!(sha1, sha2);
            assert_eq!(&gz1[0..10], &[0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255]);
            let decoded = gunzip_single_member(&gz1, DEFAULT_MAX_DECOMPRESSED_BYTES).unwrap();
            assert_eq!(decoded, sample.as_bytes());
        }
    }
}
