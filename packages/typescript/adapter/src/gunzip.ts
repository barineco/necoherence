// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: MIT

export const DEFAULT_MAX_DECOMPRESSED_BYTES = 64 * 1024 * 1024;

export type GunzipFailure =
  | { readonly tag: "Decompression"; readonly detail: string }
  | { readonly tag: "SizeLimitExceeded"; readonly limit: number; readonly observed: number };

export type GunzipResult =
  | { readonly tag: "Ok"; readonly bytes: Uint8Array }
  | { readonly tag: "Failed"; readonly failure: GunzipFailure };

const CODE_LENGTH_ORDER = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15] as const;
const LENGTH_BASE = [
  3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
  163, 195, 227, 258,
] as const;
const LENGTH_EXTRA = [
  0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
] as const;
const DIST_BASE = [
  1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
  2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
] as const;
const DIST_EXTRA = [
  0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
] as const;

class DecompressionError extends Error {
  constructor(readonly detail: string) {
    super(detail);
  }
}

class SizeLimitError extends Error {
  constructor(readonly limit: number, readonly observed: number) {
    super(`size limit exceeded: ${observed} > ${limit}`);
  }
}

export function crc32Ieee(bytes: Uint8Array, start = 0, end = bytes.length): number {
  let crc = 0xffffffff;
  for (let i = start; i < end; i += 1) {
    crc ^= bytes[i]!;
    for (let k = 0; k < 8; k += 1) {
      crc = (crc & 1) !== 0 ? (0xedb88320 ^ (crc >>> 1)) >>> 0 : crc >>> 1;
    }
  }
  return (~crc) >>> 0;
}

class BitReader {
  pos: number;
  private bitBuf = 0;
  private bitCount = 0;

  constructor(private readonly data: Uint8Array, startPos: number) {
    this.pos = startPos;
  }

  readBits(count: number): number {
    if (count === 0) return 0;
    while (this.bitCount < count) {
      if (this.pos >= this.data.length) throw new DecompressionError("unexpected end of deflate stream");
      this.bitBuf |= this.data[this.pos]! << this.bitCount;
      this.pos += 1;
      this.bitCount += 8;
    }
    const mask = count === 32 ? 0xffffffff : (1 << count) - 1;
    const value = (this.bitBuf & mask) >>> 0;
    this.bitBuf >>>= count;
    this.bitCount -= count;
    return value;
  }

  alignToByte(): void {
    this.bitBuf = 0;
    this.bitCount = 0;
  }

  readByte(): number {
    if (this.pos >= this.data.length) throw new DecompressionError("unexpected end of deflate stream");
    const b = this.data[this.pos]!;
    this.pos += 1;
    return b;
  }
}

class HuffmanTable {
  private constructor(
    private readonly counts: Uint16Array,
    private readonly firstCode: Uint32Array,
    private readonly firstSymbol: Uint16Array,
    private readonly symbols: Uint16Array,
  ) {}

  static build(lengths: readonly number[], allowEmpty: boolean): HuffmanTable {
    const counts = new Uint16Array(16);
    let totalNonzero = 0;
    for (const len of lengths) {
      if (len < 0 || len > 15) throw new DecompressionError("invalid huffman code length");
      if (len > 0) {
        totalNonzero += 1;
        counts[len] = counts[len]! + 1;
      }
    }
    if (totalNonzero === 0) {
      if (allowEmpty) {
        return new HuffmanTable(counts, new Uint32Array(16), new Uint16Array(16), new Uint16Array(0));
      }
      throw new DecompressionError("empty huffman tree");
    }
    let left = 1;
    for (let bits = 1; bits <= 15; bits += 1) {
      left = (left << 1) - counts[bits]!;
      if (left < 0) throw new DecompressionError("oversubscribed huffman tree");
    }
    const singleOk = totalNonzero === 1 && counts[1] === 1;
    if (left > 0 && !singleOk) throw new DecompressionError("incomplete huffman tree");

    const firstCode = new Uint32Array(16);
    const firstSymbol = new Uint16Array(16);
    let code = 0;
    let offset = 0;
    for (let bits = 1; bits <= 15; bits += 1) {
      code = (code + counts[bits - 1]!) << 1;
      firstCode[bits] = code;
      firstSymbol[bits] = offset;
      offset += counts[bits]!;
    }
    const nextOffset = new Uint16Array(firstSymbol);
    const symbols = new Uint16Array(totalNonzero);
    for (let sym = 0; sym < lengths.length; sym += 1) {
      const len = lengths[sym]!;
      if (len > 0) {
        const idx = nextOffset[len]!;
        nextOffset[len] = idx + 1;
        symbols[idx] = sym;
      }
    }
    return new HuffmanTable(counts, firstCode, firstSymbol, symbols);
  }

  decode(reader: BitReader): number {
    if (this.symbols.length === 0) throw new DecompressionError("empty huffman tree");
    let code = 0;
    for (let bits = 1; bits <= 15; bits += 1) {
      code = (code << 1) | reader.readBits(1);
      const count = this.counts[bits]!;
      const first = this.firstCode[bits]!;
      if (code >= first && code - first < count) {
        return this.symbols[this.firstSymbol[bits]! + (code - first)]!;
      }
    }
    throw new DecompressionError("invalid huffman code");
  }
}

function buildFixedTables(): readonly [HuffmanTable, HuffmanTable] {
  const litlen: number[] = [];
  for (let i = 0; i < 288; i += 1) {
    litlen.push(i <= 143 ? 8 : i <= 255 ? 9 : i <= 279 ? 7 : 8);
  }
  const dist: number[] = [];
  for (let i = 0; i < 32; i += 1) dist.push(5);
  return [HuffmanTable.build(litlen, false), HuffmanTable.build(dist, false)];
}

const FIXED_TABLES = buildFixedTables();

function readDynamicTables(reader: BitReader): readonly [HuffmanTable, HuffmanTable] {
  const hlit = reader.readBits(5) + 257;
  const hdist = reader.readBits(5) + 1;
  const hclen = reader.readBits(4) + 4;
  if (hlit > 286 || hdist > 30) throw new DecompressionError("invalid dynamic huffman header");
  const clLengths = new Array<number>(19).fill(0);
  for (let i = 0; i < hclen; i += 1) {
    clLengths[CODE_LENGTH_ORDER[i]!] = reader.readBits(3);
  }
  const clTable = HuffmanTable.build(clLengths, false);
  const total = hlit + hdist;
  const lengths: number[] = [];
  while (lengths.length < total) {
    const sym = clTable.decode(reader);
    if (sym <= 15) {
      lengths.push(sym);
    } else if (sym === 16) {
      if (lengths.length === 0) throw new DecompressionError("invalid repeat code in huffman header");
      const prev = lengths[lengths.length - 1]!;
      const repeat = reader.readBits(2) + 3;
      if (lengths.length + repeat > total) throw new DecompressionError("huffman code length overflow");
      for (let i = 0; i < repeat; i += 1) lengths.push(prev);
    } else if (sym === 17) {
      const repeat = reader.readBits(3) + 3;
      if (lengths.length + repeat > total) throw new DecompressionError("huffman code length overflow");
      for (let i = 0; i < repeat; i += 1) lengths.push(0);
    } else if (sym === 18) {
      const repeat = reader.readBits(7) + 11;
      if (lengths.length + repeat > total) throw new DecompressionError("huffman code length overflow");
      for (let i = 0; i < repeat; i += 1) lengths.push(0);
    } else {
      throw new DecompressionError("invalid code length symbol");
    }
  }
  const litlenSlice = lengths.slice(0, hlit);
  if (litlenSlice[256] === 0) throw new DecompressionError("missing end-of-block symbol");
  const distSlice = lengths.slice(hlit);
  return [HuffmanTable.build(litlenSlice, false), HuffmanTable.build(distSlice, true)];
}

class OutputBuffer {
  private buf: Uint8Array;
  length = 0;

  constructor(private readonly maxBytes: number) {
    this.buf = new Uint8Array(Math.min(Math.max(maxBytes, 0), 4096));
  }

  push(byte: number): void {
    if (this.length >= this.maxBytes) {
      throw new SizeLimitError(this.maxBytes, this.maxBytes + 1);
    }
    if (this.length === this.buf.length) {
      const nextSize = Math.min(this.maxBytes, Math.max(this.buf.length * 2, 256));
      const next = new Uint8Array(nextSize);
      next.set(this.buf);
      this.buf = next;
    }
    this.buf[this.length] = byte;
    this.length += 1;
  }

  at(index: number): number {
    return this.buf[index]!;
  }

  finish(): Uint8Array {
    return this.buf.subarray(0, this.length);
  }
}

function decodeHuffmanBlock(
  reader: BitReader,
  litlen: HuffmanTable,
  dist: HuffmanTable,
  out: OutputBuffer,
): void {
  for (;;) {
    const sym = litlen.decode(reader);
    if (sym < 256) {
      out.push(sym);
    } else if (sym === 256) {
      return;
    } else if (sym <= 285) {
      const lIdx = sym - 257;
      const length = LENGTH_BASE[lIdx]! + reader.readBits(LENGTH_EXTRA[lIdx]!);
      const dSym = dist.decode(reader);
      if (dSym > 29) throw new DecompressionError("invalid distance code");
      const distance = DIST_BASE[dSym]! + reader.readBits(DIST_EXTRA[dSym]!);
      if (distance === 0 || distance > out.length) {
        throw new DecompressionError("invalid backreference distance");
      }
      for (let i = 0; i < length; i += 1) {
        out.push(out.at(out.length - distance));
      }
    } else {
      throw new DecompressionError("invalid literal/length symbol");
    }
  }
}

function readU16Le(data: Uint8Array, pos: number): number {
  if (pos + 2 > data.length) throw new DecompressionError("unexpected end of gzip input");
  return data[pos]! | (data[pos + 1]! << 8);
}

function readU32Le(data: Uint8Array, pos: number): number {
  if (pos + 4 > data.length) throw new DecompressionError("unexpected end of gzip input");
  return (
    (data[pos]! | (data[pos + 1]! << 8) | (data[pos + 2]! << 16) | (data[pos + 3]! << 24)) >>> 0
  );
}

export function gunzipSingleMember(
  compressed: Uint8Array,
  maxBytes: number = DEFAULT_MAX_DECOMPRESSED_BYTES,
): GunzipResult {
  if (!Number.isInteger(maxBytes) || maxBytes < 0) {
    return { tag: "Failed", failure: { tag: "Decompression", detail: "invalid max_bytes" } };
  }
  try {
    if (compressed.length < 18) throw new DecompressionError("gzip input too short");
    if (compressed[0] !== 0x1f || compressed[1] !== 0x8b) {
      throw new DecompressionError("invalid gzip magic");
    }
    if (compressed[2] !== 8) throw new DecompressionError("unsupported gzip compression method");
    const flg = compressed[3]!;
    if ((flg & 0xe0) !== 0) throw new DecompressionError("reserved gzip header flags set");
    let pos = 10;
    if ((flg & 0x04) !== 0) {
      const xlen = readU16Le(compressed, pos);
      pos += 2 + xlen;
      if (pos > compressed.length) throw new DecompressionError("truncated gzip extra field");
    }
    if ((flg & 0x08) !== 0) {
      while (pos < compressed.length && compressed[pos] !== 0) pos += 1;
      if (pos >= compressed.length) throw new DecompressionError("unterminated gzip filename");
      pos += 1;
    }
    if ((flg & 0x10) !== 0) {
      while (pos < compressed.length && compressed[pos] !== 0) pos += 1;
      if (pos >= compressed.length) throw new DecompressionError("unterminated gzip comment");
      pos += 1;
    }
    if ((flg & 0x02) !== 0) {
      const expectedHcrc = crc32Ieee(compressed, 0, pos) & 0xffff;
      const observedHcrc = readU16Le(compressed, pos);
      if (observedHcrc !== expectedHcrc) throw new DecompressionError("gzip header crc16 mismatch");
      pos += 2;
    }

    const reader = new BitReader(compressed, pos);
    const out = new OutputBuffer(maxBytes);
    for (;;) {
      const bfinal = reader.readBits(1);
      const btype = reader.readBits(2);
      if (btype === 0) {
        reader.alignToByte();
        const lo = reader.readByte();
        const hi = reader.readByte();
        const len = lo | (hi << 8);
        const nlo = reader.readByte();
        const nhi = reader.readByte();
        const nlen = nlo | (nhi << 8);
        if (len !== ((~nlen) & 0xffff)) throw new DecompressionError("stored block length mismatch");
        for (let i = 0; i < len; i += 1) {
          out.push(reader.readByte());
        }
      } else if (btype === 1) {
        decodeHuffmanBlock(reader, FIXED_TABLES[0], FIXED_TABLES[1], out);
      } else if (btype === 2) {
        const [litlen, dist] = readDynamicTables(reader);
        decodeHuffmanBlock(reader, litlen, dist, out);
      } else {
        throw new DecompressionError("invalid deflate block type");
      }
      if (bfinal === 1) break;
    }

    reader.alignToByte();
    const trailerPos = reader.pos;
    if (trailerPos + 8 > compressed.length) throw new DecompressionError("truncated gzip trailer");
    if (trailerPos + 8 < compressed.length) {
      throw new DecompressionError("trailing bytes or multi-member gzip stream rejected");
    }
    const bytes = out.finish();
    const expectedCrc = readU32Le(compressed, trailerPos);
    const expectedIsize = readU32Le(compressed, trailerPos + 4);
    if (crc32Ieee(bytes) !== expectedCrc) throw new DecompressionError("gzip crc32 mismatch");
    if ((bytes.length >>> 0) !== expectedIsize) throw new DecompressionError("gzip isize mismatch");
    return { tag: "Ok", bytes };
  } catch (error) {
    if (error instanceof SizeLimitError) {
      return {
        tag: "Failed",
        failure: { tag: "SizeLimitExceeded", limit: error.limit, observed: error.observed },
      };
    }
    if (error instanceof DecompressionError) {
      return { tag: "Failed", failure: { tag: "Decompression", detail: error.detail } };
    }
    throw error;
  }
}
