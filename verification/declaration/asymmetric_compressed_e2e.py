#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 barineco
# SPDX-License-Identifier: AGPL-3.0-only

from __future__ import annotations

import ast
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "packages/python/adapter/src")]

import necoherence.generated_runtime as gr
import necoherence.type_signatures as ts
from necoherence.signature_values import ValueFailure


def run_cmd(
    argv: list[str],
    *,
    cwd: Path,
    env: dict[str, str] | None = None,
    expect_ok: bool = True,
) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(
        argv,
        cwd=cwd,
        env=env if env is not None else os.environ,
        capture_output=True,
        text=True,
        check=False,
    )
    if expect_ok and result.returncode != 0:
        raise RuntimeError(
            f"command failed ({result.returncode}): {' '.join(argv)}\n"
            f"stdout:\n{result.stdout}\nstderr:\n{result.stderr}"
        )
    return result


def generator_binary() -> str:
    output = run_cmd(
        [
            "cargo",
            "build",
            "--quiet",
            "--manifest-path",
            str(ROOT / "generator/rust/Cargo.toml"),
            "--bin",
            "necoherence-generate",
            "--message-format=json",
        ],
        cwd=ROOT,
    ).stdout
    for line in output.splitlines():
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (
            msg.get("reason") == "compiler-artifact"
            and msg.get("target", {}).get("name") == "necoherence-generate"
            and msg.get("executable")
        ):
            return msg["executable"]
    raise RuntimeError("necoherence-generate executable not found")


def _plain_string(default_value: str | None = None) -> dict:
    return {
        "format": None,
        "lengths": [],
        "wrapper": None,
        "const_value": None,
        "enum_values": None,
        "examples": [],
        "default_value": default_value,
    }


def _base_profile(identity: str = "asym-e2e-profile", revision: str = "1") -> dict:
    profile_ref = {
        "identity": identity,
        "revision": revision,
        "content_digest": "a" * 64,
    }
    return {
        "reference": profile_ref,
        "source_refs": [],
        "integer_domains": [
            {
                "name": "integer",
                "reference": profile_ref,
                "range": {"tag": "Inclusive", "fields": {"minimum": "-1000", "maximum": "1000"}},
                "forms": [{"tag": "Number"}],
            }
        ],
        "default_integer_domain": "integer",
        "numbers": {"decimals": False},
        "grapheme_rules": None,
        "format_bindings": [],
        "bytes_policy": {
            "reference": profile_ref,
            "padding_optional": True,
            "alphabet": {"tag": "Standard"},
            "strict_pad_bits": True,
            "wrapper": None,
        },
        "wrappers": [],
        "tag": None,
    }


def build_parity_exchange(*, revision: str = "1") -> tuple[dict, dict]:
    source_id = {
        "repository": "asym-e2e",
        "revision": revision,
        "path": "schema.kdl",
        "content_digest": "b" * 64,
    }
    library = {
        "schema": "ncoh-type-signatures@1",
        "identity": "asym.e2e",
        "revision": revision,
        "profile": _base_profile(revision=revision),
        "sources": [source_id],
        "provenance": [],
        "groups": [],
        "annotations": [],
        "nodes": [
            {"id": "anon_str", "shape": {"tag": "String", "value": _plain_string("fallback")}},
            {
                "id": "anon_int",
                "shape": {
                    "tag": "Integer",
                    "value": {
                        "domain": "integer",
                        "minimum": "0",
                        "maximum": "100",
                        "const_value": None,
                        "enum_values": None,
                        "default_value": None,
                    },
                },
            },
            {
                "id": "pub_record",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "title",
                                "slot": {"type_id": "anon_str", "required": True, "nullable": False},
                            },
                            {
                                "wire_name": "score",
                                "slot": {"type_id": "anon_int", "required": False, "nullable": False},
                            },
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "pub_open",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "name",
                                "slot": {"type_id": "anon_str", "required": True, "nullable": False},
                            },
                            {
                                "wire_name": "note",
                                "slot": {"type_id": "anon_str", "required": False, "nullable": False},
                            },
                        ],
                        "extras": {
                            "tag": "Allow",
                            "fields": {
                                "key_format": None,
                                "value": {"type_id": "anon_str", "nullable": False},
                            },
                        },
                    },
                },
            },
            {
                "id": "pub_adversarial",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": wire_name,
                                "slot": {"type_id": "anon_str", "required": True, "nullable": False},
                            }
                            for wire_name in (
                                "self",
                                "outcome_id",
                                "extras",
                                "__class__",
                                "from",
                                "0a",
                                "a-b",
                                "a_b",
                            )
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "pub_unmat",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "code",
                                "slot": {"type_id": "anon_int", "required": True, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
        ],
        "definitions": [
            {"id": "def_record", "wire_identity": "RecordDef", "shape": {"tag": "Value", "value": "pub_record"}},
            {"id": "def_open", "wire_identity": "OpenDef", "shape": {"tag": "Value", "value": "pub_open"}},
            {
                "id": "def_adversarial",
                "wire_identity": "AdversarialDef",
                "shape": {"tag": "Value", "value": "pub_adversarial"},
            },
            {"id": "def_unmat", "wire_identity": "UnmatDef", "shape": {"tag": "Value", "value": "pub_unmat"}},
        ],
    }
    entrypoints = [
        {"identity": "ep_record", "definition": "def_record"},
        {"identity": "ep_open", "definition": "def_open"},
        {"identity": "ep_adversarial", "definition": "def_adversarial"},
        {"identity": "ep_unmat", "definition": "def_unmat"},
    ]
    basis = ts.signature_basis(library, entrypoints, None)
    exchange = {
        "schema": "ncoh-checked-generation@5",
        "basis": basis,
        "signatures": library,
        "composition": None,
        "entrypoints": entrypoints,
    }
    expected = {"basis": basis, "observations": None}
    return expected, exchange


def build_n_type_exchange(count: int) -> tuple[dict, dict]:
    source_id = {
        "repository": "asym-scale",
        "revision": "1",
        "path": "scale.kdl",
        "content_digest": "c" * 64,
    }
    nodes = [{"id": "shared_str", "shape": {"tag": "String", "value": _plain_string()}}]
    definitions = []
    entrypoints = []
    for i in range(count):
        tid = f"item_{i:03d}"
        did = f"def_{i:03d}"
        nodes.append(
            {
                "id": tid,
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": f"k_{i:03d}",
                                "slot": {"type_id": "shared_str", "required": True, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            }
        )
        definitions.append({"id": did, "wire_identity": f"Item{i:03d}", "shape": {"tag": "Value", "value": tid}})
        entrypoints.append({"identity": f"ep_{i:03d}", "definition": did})
    library = {
        "schema": "ncoh-type-signatures@1",
        "identity": f"asym.scale.{count}",
        "revision": "1",
        "profile": _base_profile("asym-scale-profile", "1"),
        "sources": [source_id],
        "provenance": [],
        "groups": [],
        "annotations": [],
        "nodes": nodes,
        "definitions": definitions,
    }
    basis = ts.signature_basis(library, entrypoints, None)
    exchange = {
        "schema": "ncoh-checked-generation@5",
        "basis": basis,
        "signatures": library,
        "composition": None,
        "entrypoints": entrypoints,
    }
    expected = {"basis": basis, "observations": None}
    return expected, exchange


class _BitWriter:
    def __init__(self) -> None:
        self.out = bytearray()
        self.acc = 0
        self.bits = 0

    def write_lsb(self, value: int, count: int) -> None:
        for i in range(count):
            self.acc |= ((value >> i) & 1) << self.bits
            self.bits += 1
            if self.bits == 8:
                self.out.append(self.acc)
                self.acc = 0
                self.bits = 0

    def write_msb(self, value: int, count: int) -> None:
        for i in range(count - 1, -1, -1):
            self.acc |= ((value >> i) & 1) << self.bits
            self.bits += 1
            if self.bits == 8:
                self.out.append(self.acc)
                self.acc = 0
                self.bits = 0

    def align_byte(self) -> None:
        if self.bits:
            self.out.append(self.acc)
            self.acc = 0
            self.bits = 0

    def finish(self) -> bytes:
        self.align_byte()
        return bytes(self.out)


def _gzip_wrap(
    deflate_bytes: bytes,
    raw: bytes,
    *,
    cm: int = 8,
    flg: int = 0,
    extra: bytes | None = None,
    fname: bytes | None = None,
    fcomment: bytes | None = None,
    fhcrc: bool = False,
    corrupt_fhcrc: bool = False,
) -> bytes:
    header = bytearray([0x1F, 0x8B, cm, flg, 0, 0, 0, 0, 0, 0xFF])
    if extra is not None:
        header.extend(struct.pack("<H", len(extra)))
        header.extend(extra)
    if fname is not None:
        header.extend(fname + b"\x00")
    if fcomment is not None:
        header.extend(fcomment + b"\x00")
    if fhcrc:
        crc16 = zlib.crc32(header) & 0xFFFF
        if corrupt_fhcrc:
            crc16 ^= 0x0001
        header.extend(struct.pack("<H", crc16))
    trailer = struct.pack("<II", zlib.crc32(raw) & 0xFFFFFFFF, len(raw) & 0xFFFFFFFF)
    return bytes(header) + deflate_bytes + trailer


def _deflate_stored(raw: bytes) -> bytes:
    out = bytearray()
    pos = 0
    while True:
        chunk = raw[pos : pos + 65535]
        pos += len(chunk)
        final = 1 if pos >= len(raw) else 0
        out.append(final)
        n = len(chunk)
        out.extend(struct.pack("<HH", n, n ^ 0xFFFF))
        out.extend(chunk)
        if final:
            break
    return bytes(out)


def _deflate_fixed(raw: bytes) -> bytes:
    bw = _BitWriter()
    bw.write_lsb(1, 1)
    bw.write_lsb(1, 2)
    for b in raw:
        if b <= 143:
            bw.write_msb(0x30 + b, 8)
        else:
            bw.write_msb(0x190 + (b - 144), 9)
    bw.write_msb(0, 7)
    return bw.finish()


def _deflate_fixed_overlapping(prefix: bytes, repeat_byte: int, repeat_len: int, suffix: bytes) -> bytes:
    assert repeat_len == 20
    bw = _BitWriter()
    bw.write_lsb(1, 1)
    bw.write_lsb(1, 2)
    for b in prefix + bytes([repeat_byte]):
        if b <= 143:
            bw.write_msb(0x30 + b, 8)
        else:
            bw.write_msb(0x190 + (b - 144), 9)
    bw.write_msb(13, 7)
    bw.write_lsb(1, 2)
    bw.write_msb(0, 5)
    for b in suffix:
        if b <= 143:
            bw.write_msb(0x30 + b, 8)
        else:
            bw.write_msb(0x190 + (b - 144), 9)
    bw.write_msb(0, 7)
    return bw.finish()


def _deflate_dynamic(raw: bytes) -> bytes:
    comp = zlib.compressobj(level=9, method=zlib.DEFLATED, wbits=-15)
    data = comp.compress(raw) + comp.flush()
    assert ((data[0] >> 1) & 0x03) == 2, "expected dynamic Huffman BTYPE=10"
    return data


def build_rfc_vectors(exchange_json: str, tampered_json: str) -> dict[str, dict]:
    raw = exchange_json.encode("utf-8")
    assert raw.endswith(b"}")
    overlap_prefix = raw[:-1]
    overlap_suffix = b"}"
    overlap_raw = overlap_prefix + (b" " * 21) + overlap_suffix

    btype00 = _gzip_wrap(_deflate_stored(raw), raw)
    btype01 = _gzip_wrap(_deflate_fixed(raw), raw)
    btype10 = _gzip_wrap(_deflate_dynamic(raw), raw)
    overlap = _gzip_wrap(_deflate_fixed_overlapping(overlap_prefix, ord(" "), 20, overlap_suffix), overlap_raw)
    opt_headers = _gzip_wrap(
        _deflate_dynamic(raw),
        raw,
        flg=0x04 | 0x08 | 0x10 | 0x02,
        extra=b"NCOH",
        fname=b"graph.json",
        fcomment=b"interop",
        fhcrc=True,
    )
    bad_fhcrc = _gzip_wrap(
        _deflate_dynamic(raw),
        raw,
        flg=0x02,
        fhcrc=True,
        corrupt_fhcrc=True,
    )
    bad_cm = _gzip_wrap(_deflate_dynamic(raw), raw, cm=9)
    bad_flg = _gzip_wrap(_deflate_dynamic(raw), raw, flg=0x20)
    bw11 = _BitWriter()
    bw11.write_lsb(1, 1)
    bw11.write_lsb(3, 2)
    bad_btype11 = _gzip_wrap(bw11.finish(), raw)
    trailing = btype10 + b"\x00"
    multi_member = btype10 + btype10
    invalid_utf8_raw = b"\xff\xfe\xfd"
    invalid_utf8 = _gzip_wrap(_deflate_stored(invalid_utf8_raw), invalid_utf8_raw)
    tampered_raw = tampered_json.encode("utf-8")
    tampered = _gzip_wrap(_deflate_dynamic(tampered_raw), tampered_raw)

    assert zlib.decompress(overlap, 16 + 15) == overlap_raw
    assert zlib.decompress(btype00, 16 + 15) == raw
    assert zlib.decompress(btype01, 16 + 15) == raw
    assert zlib.decompress(opt_headers, 16 + 15) == raw

    def entry(data: bytes, raw_len: int) -> dict:
        return {
            "hex": data.hex(),
            "sha256": hashlib.sha256(data).hexdigest(),
            "raw_len": raw_len,
        }

    return {
        "btype00": entry(btype00, len(raw)),
        "btype01": entry(btype01, len(raw)),
        "btype10": entry(btype10, len(raw)),
        "overlap": entry(overlap, len(overlap_raw)),
        "opt_headers": entry(opt_headers, len(raw)),
        "bad_fhcrc": entry(bad_fhcrc, len(raw)),
        "bad_cm": entry(bad_cm, len(raw)),
        "bad_flg": entry(bad_flg, len(raw)),
        "bad_btype11": entry(bad_btype11, len(raw)),
        "trailing": entry(trailing, len(raw)),
        "multi_member": entry(multi_member, len(raw) * 2),
        "invalid_utf8": entry(invalid_utf8, len(invalid_utf8_raw)),
        "tampered": entry(tampered, len(tampered_raw)),
    }


def render_target(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    output_path: Path,
    target: str,
    extra: list[str] | None = None,
) -> None:
    argv = [
        gen_bin,
        "--target",
        target,
        "--expected",
        str(expected_path),
        "--input",
        str(input_path),
        "--output",
        str(output_path),
    ]
    if extra:
        argv.extend(extra)
    run_cmd(argv, cwd=ROOT)


def verify_cli(gen_bin: str, expected_path: Path, input_path: Path, scratch: Path) -> None:
    for target, out_name in (("rust", "a.rs"), ("java", "A.java"), ("gleam", "a.gleam")):
        extra = ["--java-package", "cli", "--java-class", "A"] if target == "java" else []
        res = run_cmd(
            [
                gen_bin,
                "--target",
                target,
                "--expected",
                str(expected_path),
                "--input",
                str(input_path),
                "--output",
                str(scratch / out_name),
                "--stub-output",
                str(scratch / "bad.stub"),
                *extra,
            ],
            cwd=ROOT,
            expect_ok=False,
        )
        assert res.returncode != 0, target
        assert json.loads(res.stderr) == {
            "result": "failed",
            "failure": {"kind": "request", "reason": "stub_unsupported"},
        }, (target, res.stderr)

    for bad_ext in ("out.cjs", "out.ts", "out.mts", "out.cts"):
        res = run_cmd(
            [
                gen_bin,
                "--target",
                "typescript",
                "--expected",
                str(expected_path),
                "--input",
                str(input_path),
                "--output",
                str(scratch / bad_ext),
            ],
            cwd=ROOT,
            expect_ok=False,
        )
        assert res.returncode != 0, bad_ext
        assert json.loads(res.stderr) == {
            "result": "failed",
            "failure": {"kind": "request", "reason": "output_extension"},
        }, (bad_ext, res.stderr)

    mjs_out = scratch / "esm_check.mjs"
    render_target(gen_bin, expected_path, input_path, mjs_out, "typescript")
    assert mjs_out.exists()
    assert mjs_out.with_suffix(".d.mts").exists()

    shared_dir = scratch / "shared_assets"
    shared_dir.mkdir()
    sub_dir = scratch / "sub_out"
    sub_dir.mkdir()
    shared_asset = shared_dir / "model.graph.json.gz"
    py_sub = sub_dir / "gen.py"
    render_target(
        gen_bin,
        expected_path,
        input_path,
        py_sub,
        "python",
        ["--graph-asset", str(shared_asset)],
    )
    assert shared_asset.exists()
    assert "GRAPH_ASSET_FILE = '../shared_assets/model.graph.json.gz'" in py_sub.read_text(encoding="utf-8")


def verify_python_e2e(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    demand_path: Path,
    other_expected_text: str,
    other_exchange_text: str,
    shared_asset: Path,
    vectors: dict[str, dict],
    scratch: Path,
) -> dict:
    py_dir = scratch / "py_e2e"
    py_dir.mkdir()
    gen_py = py_dir / "generated.py"
    render_target(
        gen_bin,
        expected_path,
        input_path,
        gen_py,
        "python",
        ["--demand", str(demand_path), "--graph-asset", str(py_dir / "missing.graph.json.gz")],
    )
    missing_asset = py_dir / "missing.graph.json.gz"
    assert missing_asset.read_bytes() == shared_asset.read_bytes()
    missing_asset.unlink()

    spec = importlib.util.spec_from_file_location("asym_gen_py", gen_py)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    sys.modules["asym_gen_py"] = mod
    spec.loader.exec_module(mod)
    assert mod.GRAPH_ASSET_FILE == "missing.graph.json.gz"
    assert mod.GRAPH_ASSET_SHA256 == hashlib.sha256(shared_asset.read_bytes()).hexdigest()
    assert len(mod.MATERIALIZED_SCOPE_DIGEST) == 64

    rt = mod.initialize_from_bytes(shared_asset.read_bytes())
    assert rt.checked.input["basis"]["library_identity"] == "asym.e2e"

    rec = rt.decode("pub_record", {"score": 7, "title": "hi"})
    assert rec.title == "hi" and rec.score == 7
    assert list(rt.encode("pub_record", rec).keys()) == ["score", "title"]
    defaulted = rt.decode_with_defaults("pub_record", "{}")
    assert defaulted.title == "fallback"

    inv_path = None
    inv_cond = None
    try:
        rt.decode("pub_record", {"title": "hi", "score": 999})
        raise AssertionError("pub_record accepted score 999")
    except ValueFailure as err:
        inv_cond = err.condition.tag.value
        inv_path = [step.value for step in err.value_path]

    adv_wire = {
        "self": "v_self",
        "outcome_id": "v_oid",
        "extras": "v_ext",
        "__class__": "v_cls",
        "from": "v_from",
        "0a": "v_0a",
        "a-b": "v_dash",
        "a_b": "v_under",
    }
    adv = rt.decode("pub_adversarial", adv_wire)
    mapped = dict(gr.python_field_attributes(list(adv_wire.keys())))
    for wire_k, expected_v in adv_wire.items():
        assert getattr(adv, mapped[wire_k]) == expected_v
    assert rt.encode("pub_adversarial", adv) == adv_wire
    rebuilt = rt.record("pub_adversarial", **{mapped[k]: v for k, v in adv_wire.items()})
    assert rt.encode("pub_adversarial", rebuilt) == adv_wire

    assert isinstance(rt.lookup_type("pub_unmat"), ts.NotMaterialized)
    assert isinstance(rt.lookup_type("no_such"), ts.UnknownTarget)

    other_checked = ts.admit_signature_generation(
        ts.decode_expected_signature_basis(other_expected_text), other_exchange_text
    )
    try:
        mod.initialize(other_checked)
        raise AssertionError("Python initialize accepted mismatched basis")
    except ts.GenerationBasisMismatch:
        pass

    expected_basis = mod.SIGNATURE_GENERATION_BASIS
    for ok_key in ("btype00", "btype01", "btype10", "overlap", "opt_headers"):
        vec = vectors[ok_key]
        raw_bytes = bytes.fromhex(vec["hex"])
        checked = gr.admit_compressed_signature_generation(
            expected_basis, vec["sha256"], raw_bytes, max_bytes=vec["raw_len"]
        )
        assert checked.input["basis"] == expected_basis.basis
        try:
            gr.admit_compressed_signature_generation(
                expected_basis, vec["sha256"], raw_bytes, max_bytes=vec["raw_len"] - 1
            )
            raise AssertionError(f"Python accepted size > max_bytes for {ok_key}")
        except gr.CompressedSizeLimitExceeded:
            pass

    try:
        gr.admit_compressed_signature_generation(
            expected_basis, "0" * 64, shared_asset.read_bytes()
        )
        raise AssertionError("Python accepted digest mismatch")
    except gr.CompressedAssetDigestMismatch:
        pass

    for bad_key in ("bad_fhcrc", "bad_cm", "bad_flg", "bad_btype11", "trailing", "multi_member"):
        vec = vectors[bad_key]
        try:
            gr.admit_compressed_signature_generation(
                expected_basis, vec["sha256"], bytes.fromhex(vec["hex"])
            )
            raise AssertionError(f"Python accepted invalid gzip {bad_key}")
        except gr.CompressedDecompressionFailure:
            pass

    utf8_vec = vectors["invalid_utf8"]
    try:
        gr.admit_compressed_signature_generation(
            expected_basis, utf8_vec["sha256"], bytes.fromhex(utf8_vec["hex"])
        )
        raise AssertionError("Python accepted invalid UTF-8")
    except gr.CompressedInvalidUtf8:
        pass

    tamp_vec = vectors["tampered"]
    try:
        gr.admit_compressed_signature_generation(
            expected_basis, tamp_vec["sha256"], bytes.fromhex(tamp_vec["hex"])
        )
        raise AssertionError("Python accepted tampered recompressed JSON")
    except gr.CompressedGenerationFailure as err:
        assert isinstance(err.cause, ts.Certificate)

    pos_py = py_dir / "consumer_pos.py"
    pos_py.write_text(
        "\n".join(
            [
                "from __future__ import annotations",
                "import generated",
                "def check(data: bytes) -> tuple[str, str, str]:",
                "    rt = generated.initialize_from_bytes(data)",
                "    _codecs = rt.CODECS",
                "    _shapes = rt.entrypoint_shapes",
                "    rec = rt.decode('pub_record', {'title': 'ok'})",
                "    adv = rt.decode('pub_adversarial', {})",
                f"    vals = (adv.{mapped['self']}, adv.{mapped['outcome_id']}, adv.{mapped['extras']}, adv.{mapped['__class__']}, adv.{mapped['from']}, adv.{mapped['0a']}, adv.{mapped['a-b']}, adv.{mapped['a_b']})",
                "    return (rec.title, vals[0], vals[7])",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    mypy_env = {
        **os.environ,
        "MYPYPATH": os.pathsep.join(
            [
                str(py_dir),
                str(ROOT / "packages/python/adapter/src"),
                *(p for p in os.environ.get("PYTHONPATH", "").split(os.pathsep) if p),
            ]
        ),
    }
    run_cmd(["mypy", "--strict", "--follow-imports=silent", str(pos_py)], cwd=py_dir, env=mypy_env)

    for label, line, expected_code in (
        ("bad_attr", "    _x = rec.nonexistent", "attr-defined"),
        ("bad_type", "    _n: int = rec.title", "assignment"),
        ("unmat_id", "    _u = rt.decode('pub_unmat', {})", "call-overload"),
    ):
        neg_py = py_dir / f"consumer_neg_{label}.py"
        neg_py.write_text(
            "\n".join(
                [
                    "from __future__ import annotations",
                    "import generated",
                    "def check(data: bytes) -> None:",
                    "    rt = generated.initialize_from_bytes(data)",
                    "    rec = rt.decode('pub_record', {'title': 'ok'})",
                    line,
                ]
            )
            + "\n",
            encoding="utf-8",
        )
        res = run_cmd(
            ["mypy", "--strict", "--follow-imports=silent", str(neg_py)],
            cwd=py_dir,
            env=mypy_env,
            expect_ok=False,
        )
        assert res.returncode != 0, label
        assert expected_code in (res.stdout + res.stderr), (label, res.stdout, res.stderr)

    return {"invalid_condition": inv_cond, "invalid_path": inv_path, "default_title": defaulted.title}


def verify_typescript_e2e(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    demand_path: Path,
    other_expected_text: str,
    other_exchange_text: str,
    shared_asset: Path,
    vectors: dict[str, dict],
    scratch: Path,
) -> dict:
    ts_dir = scratch / "ts_e2e"
    ts_dir.mkdir()
    (ts_dir / "package.json").write_text('{"type":"module"}\n', encoding="utf-8")
    ts_pkg = ROOT / "packages/typescript/adapter"
    tsc = ts_pkg / "node_modules/.bin/tsc"
    runtime_spec = str(ts_pkg / "src/index")

    gen_js = ts_dir / "generated.js"
    render_target(
        gen_bin,
        expected_path,
        input_path,
        gen_js,
        "typescript",
        [
            "--demand",
            str(demand_path),
            "--runtime",
            runtime_spec,
            "--graph-asset",
            str(ts_dir / "missing.graph.json.gz"),
        ],
    )
    missing_asset = ts_dir / "missing.graph.json.gz"
    assert missing_asset.read_bytes() == shared_asset.read_bytes()
    missing_asset.unlink()

    consumer = ts_dir / "consumer.ts"
    consumer.write_text(
        f"""
import * as G from "./generated.js";
import {{ semanticSignatures as S, semanticValues as V }} from "{runtime_spec}";

if (G.graphAssetFile !== "missing.graph.json.gz") throw new Error("asset file mismatch");
if (G.graphAssetSha256 !== {json.dumps(hashlib.sha256(shared_asset.read_bytes()).hexdigest())}) throw new Error("asset sha mismatch");
if (G.materializedScopeDigest.length !== 64) throw new Error("scope digest");

function fromHex(hex: string): Uint8Array {{
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i += 1) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return out;
}}

const sharedBytes = fromHex({json.dumps(shared_asset.read_bytes().hex())});
const init = G.initializeFromBytes(sharedBytes);
if (init.tag !== "Initialized") throw new Error(`init failed: ${{JSON.stringify(init.failure)}}`);
const rt = init.runtime;

const rec = rt.decode("pub_record", V.parseExact('{{"score":7,"title":"hi"}}'));
if (rec.title !== "hi" || rec.score !== 7n) throw new Error("rec decode");
const encRec = rt.encode("pub_record", rec);
if (encRec.tag !== "Object") throw new Error("expected Object");
if (JSON.stringify(encRec.members.map(m => m.key)) !== '["score","title"]') {{
  throw new Error(`member order lost: ${{JSON.stringify(encRec.members.map(m => m.key))}}`);
}}
const openRec: G.TypeMap["pub_open"] = rt.decode("pub_open", V.parseExact('{{"name":"x","extra":"y"}}'));
if (openRec.name !== "x") throw new Error("open decode");
const defaulted = rt.decodeWithDefaults("pub_record", "{{}}");
if (defaulted.title !== "fallback") throw new Error("default mismatch");

let invCond = "";
let invPath: string[] = [];
try {{
  rt.decode("pub_record", V.parseExact('{{"title":"hi","score":999}}'));
  throw new Error("accepted invalid score");
}} catch (err) {{
  if (!(err instanceof V.SemanticValueError)) throw err;
  invCond = err.failure.condition.tag;
  invPath = err.failure.path.map(String);
}}

if (rt.lookupType("pub_unmat").tag !== "NotMaterialized") throw new Error("unmat lookup");
if (rt.lookupType("no_such").tag !== "UnknownTarget") throw new Error("unknown lookup");

const otherAdmitted = S.admitSignatureGeneration(
  JSON.parse({json.dumps(other_expected_text)}) as S.ExpectedSignatureBasis,
  {json.dumps(other_exchange_text)},
);
if (otherAdmitted.tag !== "Admitted") throw new Error("other admit failed");
const mismatch = G.initialize(otherAdmitted.checked);
if (mismatch.tag !== "Failed" || mismatch.failure.tag !== "GenerationBasisMismatch") {{
  throw new Error(`expected GenerationBasisMismatch, got ${{JSON.stringify(mismatch)}}`);
}}

const vectors = {json.dumps(vectors)} as Record<string, {{ hex: string; sha256: string; raw_len: number }}>;
for (const key of ["btype00", "btype01", "btype10", "overlap", "opt_headers"]) {{
  const vec = vectors[key]!;
  const bytes = fromHex(vec.hex);
  const ok = S.admitCompressedSignatureGeneration(G.generationBasis, vec.sha256, bytes, vec.raw_len);
  if (ok.tag !== "Admitted") throw new Error(`TS rejected valid vector ${{key}}: ${{JSON.stringify(ok.failure)}}`);
  const over = S.admitCompressedSignatureGeneration(G.generationBasis, vec.sha256, bytes, vec.raw_len - 1);
  if (over.tag !== "Failed" || over.failure.tag !== "SizeLimitExceeded") throw new Error(`TS did not reject size limit on ${{key}}`);
}}

const digestErr = S.admitCompressedSignatureGeneration(G.generationBasis, "0".repeat(64), sharedBytes);
if (digestErr.tag !== "Failed" || digestErr.failure.tag !== "AssetDigestMismatch") throw new Error("expected AssetDigestMismatch");

for (const key of ["bad_fhcrc", "bad_cm", "bad_flg", "bad_btype11", "trailing", "multi_member"]) {{
  const vec = vectors[key]!;
  const err = S.admitCompressedSignatureGeneration(G.generationBasis, vec.sha256, fromHex(vec.hex));
  if (err.tag !== "Failed" || err.failure.tag !== "Decompression") throw new Error(`TS did not reject ${{key}}: ${{JSON.stringify(err)}}`);
}}

const utf8Vec = vectors["invalid_utf8"]!;
const utf8Err = S.admitCompressedSignatureGeneration(G.generationBasis, utf8Vec.sha256, fromHex(utf8Vec.hex));
if (utf8Err.tag !== "Failed" || utf8Err.failure.tag !== "InvalidUtf8") throw new Error(`expected InvalidUtf8, got ${{JSON.stringify(utf8Err)}}`);

const tampVec = vectors["tampered"]!;
const tampErr = S.admitCompressedSignatureGeneration(G.generationBasis, tampVec.sha256, fromHex(tampVec.hex));
if (tampErr.tag !== "Failed" || tampErr.failure.tag !== "Admission" || tampErr.failure.failure.tag !== "Certificate") {{
  throw new Error(`expected Admission/Certificate, got ${{JSON.stringify(tampErr)}}`);
}}

console.log(JSON.stringify({{ invalid_condition: invCond, invalid_path: invPath, default_title: defaulted.title }}));
""",
        encoding="utf-8",
    )

    tsconfig = ts_dir / "tsconfig.json"
    tsconfig.write_text(
        json.dumps(
            {
                "compilerOptions": {
                    "target": "ES2022",
                    "module": "ESNext",
                    "moduleResolution": "Bundler",
                    "strict": True,
                    "noEmit": True,
                    "skipLibCheck": True,
                },
                "files": [str(gen_js.with_suffix(".d.ts")), str(consumer)],
            }
        ),
        encoding="utf-8",
    )
    run_cmd([str(tsc), "-p", str(tsconfig)], cwd=ts_pkg)
    out = run_cmd(["node", "--import", "tsx", str(consumer)], cwd=ts_pkg).stdout.strip()

    for label, body, expected_code in (
        ("bad_field", 'const r: G.TypeMap["pub_record"] = { title: "ok", extra_bad: 1 }; void r;', "TS2353"),
        ("type_mismatch", 'const r: G.TypeMap["pub_record"] = { title: 123 }; void r;', "TS2322"),
        ("unmat_id", 'declare const rt: G.Runtime; rt.decode("pub_unmat", {} as any);', "TS2345"),
    ):
        neg = ts_dir / f"neg_{label}.ts"
        neg.write_text(f'import type * as G from "./generated.js";\n{body}\n', encoding="utf-8")
        neg_cfg = ts_dir / f"tsconfig.neg.{label}.json"
        neg_cfg.write_text(
            json.dumps(
                {
                    "compilerOptions": {
                        "target": "ES2022",
                        "module": "ESNext",
                        "moduleResolution": "Bundler",
                        "strict": True,
                        "noEmit": True,
                        "skipLibCheck": True,
                    },
                    "files": [str(gen_js.with_suffix(".d.ts")), str(neg)],
                }
            ),
            encoding="utf-8",
        )
        res = run_cmd([str(tsc), "-p", str(neg_cfg)], cwd=ts_pkg, expect_ok=False)
        diag = res.stdout + res.stderr
        assert res.returncode != 0 and expected_code in diag, (label, expected_code, diag)

    return json.loads(out)


def verify_java_e2e(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    demand_path: Path,
    other_expected_text: str,
    other_exchange_text: str,
    shared_asset: Path,
    vectors: dict[str, dict],
    scratch: Path,
) -> dict:
    java_dir = scratch / "java_e2e"
    src_dir = java_dir / "src" / "asym"
    out_dir = java_dir / "classes"
    src_dir.mkdir(parents=True)
    out_dir.mkdir(parents=True)

    gen_java = src_dir / "AsymGen.java"
    missing_asset = java_dir / "missing.graph.json.gz"
    render_target(
        gen_bin,
        expected_path,
        input_path,
        gen_java,
        "java",
        [
            "--demand",
            str(demand_path),
            "--java-package",
            "asym",
            "--java-class",
            "AsymGen",
            "--graph-asset",
            str(missing_asset),
        ],
    )
    assert missing_asset.read_bytes() == shared_asset.read_bytes()
    missing_asset.unlink()

    vec_dir = java_dir / "vectors"
    vec_dir.mkdir()
    for name, vec in vectors.items():
        (vec_dir / f"{name}.bin").write_bytes(bytes.fromhex(vec["hex"]))
    shared_copy = vec_dir / "shared.gz"
    shared_copy.write_bytes(shared_asset.read_bytes())

    java_vec_entries = ",\n      ".join(
        f'Map.entry({json.dumps(k)}, new String[]{{{json.dumps(str(vec_dir / f"{k}.bin"))}, {json.dumps(v["sha256"])}, {json.dumps(str(v["raw_len"]))}}})'
        for k, v in vectors.items()
    )
    consumer = src_dir / "Main.java"
    consumer.write_text(
        f"""package asym;

import java.math.BigInteger;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import necoherence.semantic.SemanticGeneration.*;
import necoherence.semantic.SemanticValues.*;
import necoherence.semantic.TypeSignatures;

public final class Main {{
  public static void main(String[] args) throws Exception {{
    if (!AsymGen.GRAPH_ASSET_SHA256.equals({json.dumps(hashlib.sha256(shared_asset.read_bytes()).hexdigest())})) {{
      throw new AssertionError("sha256 mismatch");
    }}
    if (AsymGen.MATERIALIZED_SCOPE_DIGEST.length() != 64) throw new AssertionError("scope digest");
    if (AsymGen.materializationManifest().publicTypes().isEmpty()) throw new AssertionError("manifest");

    byte[] shared = Files.readAllBytes(Path.of({json.dumps(str(shared_copy))}));
    var rt = AsymGen.initializeFromBytes(shared);

    var rec = AsymGen.TypePubRecord.decode(rt, "{{\\"score\\":7,\\"title\\":\\"hi\\"}}");
    if (!rec.title().equals("hi") || !rec.score().equals(Optional.of(BigInteger.valueOf(7)))) {{
      throw new AssertionError("rec decode");
    }}
    var encRec = rec.encode(rt);
    if (!encRec.equals("{{\\"score\\":7,\\"title\\":\\"hi\\"}}")) {{
      throw new AssertionError("member order lost: " + encRec);
    }}
    var defRec = AsymGen.TypePubRecord.decodeWithDefaults(rt, "{{}}");
    if (!defRec.title().equals("fallback")) throw new AssertionError("default mismatch");

    String invCond = "";
    String invField = "";
    try {{
      AsymGen.TypePubRecord.decode(rt, "{{\\"title\\":\\"hi\\",\\"score\\":999}}");
      throw new AssertionError("accepted invalid score");
    }} catch (ValueRejection err) {{
      invCond = err.failure().condition() == SimpleValueCondition.ABOVE_MAXIMUM
          ? "AboveMaximum"
          : err.failure().condition().toString();
      var steps = err.failure().valuePath();
      if (!steps.isEmpty() && steps.get(0) instanceof necoherence.composition.SemanticComposition.Field fs) {{
        invField = fs.wireName();
      }}
    }}

    if (!(rt.lookupType("pub_unmat") instanceof TypeSignatures.NotMaterialized<?>)) throw new AssertionError("unmat");
    if (!(rt.lookupType("no_such") instanceof TypeSignatures.UnknownTarget<?>)) throw new AssertionError("unknown");

    var otherChecked = TypeSignatures.admitGeneration(
        GenerationBasis.decode({json.dumps(other_expected_text)}),
        {json.dumps(other_exchange_text)});
    try {{
      AsymGen.initialize(otherChecked);
      throw new AssertionError("Java initialize accepted mismatched basis");
    }} catch (TypeSignatures.GenerationBasisMismatch expected) {{
    }}

    Map<String, String[]> vecs = Map.ofEntries(
      {java_vec_entries}
    );
    var basis = AsymGen.signatureBasis();
    for (String okKey : List.of("btype00", "btype01", "btype10", "overlap", "opt_headers")) {{
      String[] v = vecs.get(okKey);
      byte[] data = Files.readAllBytes(Path.of(v[0]));
      int rawLen = Integer.parseInt(v[2]);
      TypeSignatures.admitCompressedGeneration(basis, v[1], data, rawLen);
      boolean limited = false;
      try {{
        TypeSignatures.admitCompressedGeneration(basis, v[1], data, rawLen - 1);
      }} catch (TypeSignatures.CompressedGraphFailure err) {{
        if (err.kind() == TypeSignatures.CompressedGraphFailure.Kind.SIZE_LIMIT_EXCEEDED) limited = true;
      }}
      if (!limited) throw new AssertionError("Java did not enforce max_bytes for " + okKey);
    }}

    try {{
      TypeSignatures.admitCompressedGeneration(basis, "0".repeat(64), shared);
      throw new AssertionError("Java accepted digest mismatch");
    }} catch (TypeSignatures.CompressedGraphFailure err) {{
      if (err.kind() != TypeSignatures.CompressedGraphFailure.Kind.ASSET_DIGEST_MISMATCH) throw new AssertionError("kind " + err.kind());
    }}

    for (String badKey : List.of("bad_fhcrc", "bad_cm", "bad_flg", "bad_btype11", "trailing", "multi_member")) {{
      String[] v = vecs.get(badKey);
      boolean decompFailed = false;
      try {{
        TypeSignatures.admitCompressedGeneration(basis, v[1], Files.readAllBytes(Path.of(v[0])));
      }} catch (TypeSignatures.CompressedGraphFailure err) {{
        if (err.kind() == TypeSignatures.CompressedGraphFailure.Kind.DECOMPRESSION) decompFailed = true;
      }}
      if (!decompFailed) throw new AssertionError("Java did not reject " + badKey);
    }}

    String[] utf8V = vecs.get("invalid_utf8");
    try {{
      TypeSignatures.admitCompressedGeneration(basis, utf8V[1], Files.readAllBytes(Path.of(utf8V[0])));
      throw new AssertionError("Java accepted invalid UTF-8");
    }} catch (TypeSignatures.CompressedGraphFailure err) {{
      if (err.kind() != TypeSignatures.CompressedGraphFailure.Kind.INVALID_UTF8) throw new AssertionError("kind " + err.kind());
    }}

    String[] tampV = vecs.get("tampered");
    try {{
      TypeSignatures.admitCompressedGeneration(basis, tampV[1], Files.readAllBytes(Path.of(tampV[0])));
      throw new AssertionError("Java accepted tampered");
    }} catch (TypeSignatures.CompressedGraphFailure err) {{
      if (err.kind() != TypeSignatures.CompressedGraphFailure.Kind.GENERATION || err.generationFailure() == null || err.generationFailure().mismatch() == null) {{
        throw new AssertionError("expected GENERATION/mismatch, got " + err.kind());
      }}
    }}

    System.out.println("{{\\"invalid_condition\\":\\"" + invCond + "\\",\\"invalid_path\\":[\\"" + invField + "\\"],\\"default_title\\":\\"" + defRec.title() + "\\"}}");
  }}
}}
""",
        encoding="utf-8",
    )

    nq_roots = [
        os.environ["NCOH_NECO_QUOTIENT_JAVA"],
        os.environ["NCOH_NECO_QUOTIENT_APPLICATION_JAVA"],
        os.environ["NCOH_NECO_QUOTIENT_RETENTION_JAVA"],
        os.environ["NCOH_NECO_QUOTIENT_ENCODING_JAVA"],
    ]
    java_lib = os.environ.get("NCOH_JAVA_EXECUTION_CLASSPATH")
    if not java_lib:
        built = java_dir / "adapter_classes"
        built.mkdir()
        adapter_sources = sorted(str(p) for p in (ROOT / "packages/java/adapter/src/main/java").rglob("*.java"))
        quotient_sources = sorted(str(p) for root in nq_roots for p in Path(root).rglob("*.java"))
        run_cmd(["javac", "--release", "21", "-d", str(built), *adapter_sources, *quotient_sources], cwd=ROOT)
        java_lib = str(built)
    quotient_sources = sorted(str(p) for root in nq_roots for p in Path(root).rglob("*.java"))
    run_cmd(
        [
            "javac",
            "--release",
            "21",
            "-cp",
            java_lib,
            "-sourcepath",
            os.pathsep.join(nq_roots),
            "-d",
            str(out_dir),
            str(gen_java),
            str(consumer),
            *quotient_sources,
        ],
        cwd=ROOT,
    )
    out = run_cmd(["java", "--class-path", f"{out_dir}{os.pathsep}{java_lib}", "asym.Main"], cwd=ROOT).stdout.strip()
    return json.loads(out)


def verify_rust_e2e(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    demand_path: Path,
    other_expected_text: str,
    other_exchange_text: str,
    comp_expected_path: Path,
    comp_input_path: Path,
    shared_asset: Path,
    vectors: dict[str, dict],
    scratch_in_root: Path,
) -> dict:
    rust_dir = scratch_in_root / "rust_asym_e2e"
    (rust_dir / "src").mkdir(parents=True)
    gen_rs = rust_dir / "src/generated.rs"
    missing_asset = rust_dir / "missing.graph.json.gz"
    render_target(
        gen_bin,
        expected_path,
        input_path,
        gen_rs,
        "rust",
        ["--demand", str(demand_path), "--graph-asset", str(missing_asset)],
    )
    assert missing_asset.read_bytes() == shared_asset.read_bytes()
    missing_asset.unlink()

    comp_rs = rust_dir / "src/gen_comp.rs"
    comp_asset = rust_dir / "comp.graph.json.gz"
    render_target(
        gen_bin,
        comp_expected_path,
        comp_input_path,
        comp_rs,
        "rust",
        ["--graph-asset", str(comp_asset)],
    )

    vec_dir = rust_dir / "vectors"
    vec_dir.mkdir()
    for name, vec in vectors.items():
        (vec_dir / f"{name}.bin").write_bytes(bytes.fromhex(vec["hex"]))
    shared_copy = vec_dir / "shared.gz"
    shared_copy.write_bytes(shared_asset.read_bytes())

    (rust_dir / "Cargo.toml").write_text(
        '[package]\nname = "asym_rust_e2e"\nversion = "0.1.0"\nedition = "2021"\n\n'
        "[workspace]\n\n"
        "[dependencies]\n"
        f'necoherence = {{ path = {json.dumps(str(ROOT / "packages/rust/adapter"))} }}\n',
        encoding="utf-8",
    )

    vec_checks = []
    for k in ("btype00", "btype01", "btype10", "overlap", "opt_headers"):
        v = vectors[k]
        path_str = json.dumps(str(vec_dir / f"{k}.bin"))
        sha = json.dumps(v["sha256"])
        raw_len = v["raw_len"]
        vec_checks.append(
            f"""
    {{
        let data = std::fs::read({path_str}).unwrap();
        let ok = admit_compressed_signature_generation_with_limit(&expected_basis, {sha}, &data, {raw_len}).unwrap();
        assert_eq!(ok.input().basis, expected_basis.basis);
        assert!(matches!(
            admit_compressed_signature_generation_with_limit(&expected_basis, {sha}, &data, {raw_len - 1}),
            Err(CompressedGraphFailure::SizeLimitExceeded {{ .. }})
        ));
    }}"""
        )
    for k in ("bad_fhcrc", "bad_cm", "bad_flg", "bad_btype11", "trailing", "multi_member"):
        v = vectors[k]
        path_str = json.dumps(str(vec_dir / f"{k}.bin"))
        sha = json.dumps(v["sha256"])
        vec_checks.append(
            f"""
    {{
        let data = std::fs::read({path_str}).unwrap();
        assert!(matches!(
            admit_compressed_signature_generation(&expected_basis, {sha}, &data),
            Err(CompressedGraphFailure::Decompression(_))
        ));
    }}"""
        )

    (rust_dir / "src/main.rs").write_text(
        f"""#![allow(non_camel_case_types, non_snake_case, dead_code, unused_imports)]
mod generated;
mod gen_comp;

use generated::WireValue as _;
use necoherence::compressed_graph::{{
    admit_compressed_signature_generation, admit_compressed_signature_generation_with_limit,
    CompressedGraphFailure,
}};
use necoherence::semantic_codegen_runtime as rt;
use necoherence::semantic_exchange::{{decode_expected_signature_basis, signature_generation_context, GenerationFailure}};
use necoherence::signature_admission::AdmissionFailure;
use necoherence::type_signatures::MaterializationLookup;

fn main() {{
    assert_eq!(generated::GRAPH_ASSET_SHA256, {json.dumps(hashlib.sha256(shared_asset.read_bytes()).hexdigest())});
    assert_eq!(generated::MATERIALIZED_SCOPE_DIGEST.len(), 64);

    let shared = std::fs::read({json.dumps(str(shared_copy))}).unwrap();
    let checked = generated::initialize_from_bytes(&shared).unwrap();
    let cx = generated::initialize(&checked).unwrap();

    let r_rec = cx.type_ref("pub_record").unwrap();
    let rec = generated::decode::<generated::pub_record>(&cx, r_rec, r#"{{"score":7,"title":"hi"}}"#).unwrap();
    assert_eq!(rt::encode_json(&rec.write_wire(&cx).unwrap()).unwrap(), r#"{{"title":"hi","score":7}}"#);
    let ordered_rec = generated::decode_with_defaults::<generated::pub_record>(&cx, r_rec, r#"{{"score":7,"title":"hi"}}"#).unwrap();
    assert_eq!(ordered_rec.encode().unwrap(), r#"{{"score":7,"title":"hi"}}"#);
    let r_open = cx.type_ref("pub_open").unwrap();
    let open_rec = generated::decode::<generated::pub_open>(&cx, r_open, r#"{{"name":"x","b":"2","a":"1"}}"#).unwrap();
    assert_eq!(open_rec.extras.len(), 2);
    let def_rec = generated::decode_with_defaults::<generated::pub_record>(&cx, r_rec, "{{}}").unwrap();
    assert_eq!(def_rec.encode().unwrap(), r#"{{"title":"fallback"}}"#);

    let err = generated::decode::<generated::pub_record>(&cx, r_rec, r#"{{"title":"hi","score":999}}"#).unwrap_err();
    let rt::RuntimeFailure::Validation(necoherence::semantic_validation::ValidationFailure::Value(vf)) = err else {{
        panic!("expected Validation ValueFailure");
    }};
    let inv_cond = format!("{{:?}}", vf.condition).split(['(', '{{', ' ']).next().unwrap().to_owned();
    let inv_field = match vf.value_path.first() {{
        Some(necoherence::semantic_types::PathStep::Field(name)) => name.clone(),
        _ => String::new(),
    }};

    assert!(matches!(generated::lookup_type(&cx, "pub_unmat"), MaterializationLookup::NotMaterialized(_)));
    assert!(matches!(generated::lookup_type(&cx, "no_such"), MaterializationLookup::UnknownTarget(_)));

    let other_checked = signature_generation_context(
        &decode_expected_signature_basis({json.dumps(other_expected_text)}).unwrap(),
        {json.dumps(other_exchange_text)},
    ).unwrap();
    assert!(generated::initialize(&other_checked).is_err());
    assert!(matches!(
        gen_comp::composed::prepare(&other_checked),
        Err(gen_comp::composed::PrepareFailure::BasisMismatch(_))
    ));

    let expected_basis = decode_expected_signature_basis(generated::SIGNATURE_GENERATION_BASIS).unwrap();
    {"".join(vec_checks)}

    assert!(matches!(
        admit_compressed_signature_generation(&expected_basis, &"0".repeat(64), &shared),
        Err(CompressedGraphFailure::AssetDigestMismatch {{ .. }})
    ));

    let utf8_data = std::fs::read({json.dumps(str(vec_dir / "invalid_utf8.bin"))}).unwrap();
    assert!(matches!(
        admit_compressed_signature_generation(&expected_basis, {json.dumps(vectors["invalid_utf8"]["sha256"])}, &utf8_data),
        Err(CompressedGraphFailure::InvalidUtf8(_))
    ));

    let tamp_data = std::fs::read({json.dumps(str(vec_dir / "tampered.bin"))}).unwrap();
    assert!(matches!(
        admit_compressed_signature_generation(&expected_basis, {json.dumps(vectors["tampered"]["sha256"])}, &tamp_data),
        Err(CompressedGraphFailure::Generation(GenerationFailure::Admission(ref inner)))
            if matches!(inner.as_ref(), AdmissionFailure::Certificate(_))
    ));

    println!("{{{{\\"invalid_condition\\":\\"{{inv_cond}}\\",\\"invalid_path\\":[\\"{{inv_field}}\\"],\\"default_title\\":\\"fallback\\"}}}}");
}}
""",
        encoding="utf-8",
    )
    out = run_cmd(["cargo", "run", "--quiet", "--manifest-path", str(rust_dir / "Cargo.toml")], cwd=ROOT).stdout.strip()
    return json.loads(out)


def verify_gleam_e2e(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    demand_path: Path,
    other_expected_text: str,
    other_exchange_text: str,
    shared_asset: Path,
    vectors: dict[str, dict],
    scratch_in_root: Path,
) -> dict:
    gleam_dir = scratch_in_root / "gleam_asym_e2e"
    driver_template = ROOT / "verification/execution/gleam_driver"
    shutil.copytree(driver_template, gleam_dir, ignore=shutil.ignore_patterns("build", ".DS_Store"))
    (gleam_dir / ".gitignore").write_text("/build\n", encoding="utf-8")

    def resolved(match: re.Match[str]) -> str:
        target = (driver_template / match.group(1)).resolve()
        return f'path = "{target}"'

    for name in ("gleam.toml", "manifest.toml"):
        text = (gleam_dir / name).read_text(encoding="utf-8")
        (gleam_dir / name).write_text(re.sub(r'path = "([^"]+)"', resolved, text), encoding="utf-8")

    for existing in (gleam_dir / "src").glob("*.gleam"):
        existing.unlink()

    gen_gleam = gleam_dir / "src/asym_gen.gleam"
    missing_asset = gleam_dir / "missing.graph.json.gz"
    render_target(
        gen_bin,
        expected_path,
        input_path,
        gen_gleam,
        "gleam",
        ["--demand", str(demand_path), "--graph-asset", str(missing_asset)],
    )
    assert missing_asset.read_bytes() == shared_asset.read_bytes()
    missing_asset.unlink()

    vec_dir = gleam_dir / "vectors"
    vec_dir.mkdir()
    for name, vec in vectors.items():
        (vec_dir / f"{name}.bin").write_bytes(bytes.fromhex(vec["hex"]))
    shared_copy = vec_dir / "shared.gz"
    shared_copy.write_bytes(shared_asset.read_bytes())

    ok_checks = []
    for k in ("btype00", "btype01", "btype10", "overlap", "opt_headers"):
        v = vectors[k]
        ok_checks.append(
            f"""
  let assert Ok(v_{k}) = read_file({json.dumps(str(vec_dir / f"{k}.bin"))})
  let assert Ok(_) = signatures.admit_compressed_generation_with_limit(g.embedded_basis, {json.dumps(v["sha256"])}, v_{k}, {v["raw_len"]})
  let assert Error(signatures.SizeLimitExceeded(_, _)) = signatures.admit_compressed_generation_with_limit(g.embedded_basis, {json.dumps(v["sha256"])}, v_{k}, {v["raw_len"] - 1})"""
        )
    bad_checks = []
    for k in ("bad_fhcrc", "bad_cm", "bad_flg", "bad_btype11", "trailing", "multi_member"):
        v = vectors[k]
        bad_checks.append(
            f"""
  let assert Ok(v_{k}) = read_file({json.dumps(str(vec_dir / f"{k}.bin"))})
  let assert Error(signatures.Decompression(_)) = signatures.admit_compressed_generation(g.embedded_basis, {json.dumps(v["sha256"])}, v_{k})"""
        )

    (gleam_dir / "src/asym_check.gleam").write_text(
        f"""import asym_gen as g
import gleam/dynamic
import gleam/io
import gleam/string
import necoherence/admission_failure as admission
import necoherence/semantic_generation_runtime as runtime
import necoherence/semantic_signatures as signatures
import necoherence/semantic_types as types
import necoherence/semantic_validation as validation

@external(erlang, "file", "read_file")
fn read_file(path: String) -> Result(BitArray, dynamic.Dynamic)

pub fn main() {{
  let assert True = g.graph_asset_sha256 == {json.dumps(hashlib.sha256(shared_asset.read_bytes()).hexdigest())}
  let assert True = string.length(g.materialized_scope_digest) == 64

  let assert Ok(shared) = read_file({json.dumps(str(shared_copy))})
  let assert Ok(ctx) = g.initialize_from_bytes(shared)

  let assert Ok(rec) = g.decode_pubrecord(ctx, "{{\\"score\\":7,\\"title\\":\\"hi\\"}}")
  let assert Ok("{{\\"score\\":7,\\"title\\":\\"hi\\"}}") = g.encode_pubrecord(ctx, rec)
  let assert Ok(def_rec) = g.with_defaults_pubrecord(ctx, "{{}}")
  let assert Ok("{{\\"title\\":\\"fallback\\"}}") = g.encode_pubrecord(ctx, def_rec)
  let assert Error(runtime.Constraint(validation.Rejected(vf))) = g.decode_pubrecord(ctx, "{{\\"title\\":\\"hi\\",\\"score\\":999}}")
  let assert types.AboveMaximumCondition = vf.condition
  let assert [types.Field("score")] = vf.value_path

  let assert signatures.NotMaterialized(target_ref: "pub_unmat", ..) = g.lookup_type(ctx, "pub_unmat")
  let assert signatures.UnknownTarget(target_ref: "no_such") = g.lookup_type(ctx, "no_such")

  let assert Ok(other_checked) = signatures.admit_generation({json.dumps(other_expected_text)}, {json.dumps(other_exchange_text)})
  let assert Error(signatures.GenerationBasisMismatch(_, _)) = g.initialize(other_checked)
  {"".join(ok_checks)}
  {"".join(bad_checks)}

  let assert Error(signatures.AssetDigestMismatch(_, _)) = signatures.admit_compressed_generation(g.embedded_basis, string.repeat("0", 64), shared)

  let assert Ok(v_utf8) = read_file({json.dumps(str(vec_dir / "invalid_utf8.bin"))})
  let assert Error(signatures.InvalidUtf8(_)) = signatures.admit_compressed_generation(g.embedded_basis, {json.dumps(vectors["invalid_utf8"]["sha256"])}, v_utf8)

  let assert Ok(v_tamp) = read_file({json.dumps(str(vec_dir / "tampered.bin"))})
  let assert Error(signatures.Admission(admission.Certificate(_))) = signatures.admit_compressed_generation(g.embedded_basis, {json.dumps(vectors["tampered"]["sha256"])}, v_tamp)

  io.println("{{\\"invalid_condition\\":\\"AboveMaximum\\",\\"invalid_path\\":[\\"score\\"],\\"default_title\\":\\"fallback\\"}}")
}}
""",
        encoding="utf-8",
    )
    out = run_cmd(["gleam", "run", "-m", "asym_check"], cwd=gleam_dir).stdout.strip().splitlines()[-1]
    return json.loads(out)


def verify_python_composition_mypy(gen_bin: str, comp_fixture: dict, scratch: Path) -> None:
    import copy
    import necoherence.semantic_composition as _sc
    import necoherence.semantic_execution as _se
    import necoherence.signature_values as _sv

    comp_dir = scratch / "py_comp_mypy"
    comp_dir.mkdir()
    ex = copy.deepcopy(json.loads(comp_fixture["exchange"]))
    refused_arm = ex["composition"]["derivation"]["plan"]["root"]["node"]["fields"]["arms"][1][1]
    reason_binding = refused_arm["node"]["fields"]["invocation"]["bindings"][0][1]
    ex["composition"]["derivation"]["plan"]["root"]["node"]["fields"]["arms"][1][1] = {
        "rank": "1",
        "node": {
            "tag": "Return",
            "value": {
                "tag": "Failure",
                "fields": {"embedding": "declared_fail", "value": reason_binding},
            },
        },
    }
    failure_decl = {
        "id": "declared_fail",
        "origin": {
            "tag": "Function",
            "fields": {
                "function": ex["composition"]["problem"]["signatures"][0]["reference"],
                "outcome": "refused",
            },
        },
        "contract": {"type_id": "unit", "required": True, "nullable": False},
        "final_resources": [],
    }
    ex["composition"]["problem"]["goal"]["failures"] = [failure_decl]
    ex["composition"]["derivation"]["witness"]["input_snapshot"]["goal"]["failures"] = [failure_decl]
    basis = ts.signature_basis(ex["signatures"], ex["entrypoints"], ex["composition"])
    ex["basis"] = basis
    exp_obs = ts.GoalObservations.of_composition(ex["composition"]).value
    exp_doc = {"basis": basis, "observations": exp_obs}
    exp_path = comp_dir / "expected.json"
    in_path = comp_dir / "exchange.json"
    exp_path.write_text(json.dumps(exp_doc, separators=(",", ":")), encoding="utf-8")
    in_path.write_text(json.dumps(ex, separators=(",", ":")), encoding="utf-8")

    gen_py = comp_dir / "gen_comp.py"
    render_target(gen_bin, exp_path, in_path, gen_py, "python")
    assert gen_py.with_suffix(".pyi").exists()

    consumer = comp_dir / "comp_consumer.py"
    consumer.write_text(
        "\n".join(
            [
                "from __future__ import annotations",
                "import gen_comp",
                "def inspect_result(res: gen_comp.Result) -> tuple[str, bool | None]:",
                "    if res.outcome_id is None:",
                "        return (res.type_id, res.result)",
                "    return (res.type_id, res.value)",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    mypy_env = {
        **os.environ,
        "MYPYPATH": os.pathsep.join(
            [
                str(comp_dir),
                str(ROOT / "packages/python/adapter/src"),
                *(p for p in os.environ.get("PYTHONPATH", "").split(os.pathsep) if p),
            ]
        ),
    }
    run_cmd(["mypy", "--strict", "--follow-imports=silent", str(consumer)], cwd=comp_dir, env=mypy_env)

    spec = importlib.util.spec_from_file_location("gen_comp_mypy_check", gen_py)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    rt = mod.initialize_from_bytes(gen_py.with_name("gen_comp.graph.json.gz").read_bytes())
    decoded_fail = rt._decode_result(_se.DeclaredFailure(_sc.OutcomeId("declared_fail"), _sv.PresentValue(None)))
    assert decoded_fail.type_id == "ResultFailure0"
    assert decoded_fail.outcome_id == "declared_fail"
    assert decoded_fail.value is None


def verify_scaling_and_ast(gen_bin: str, scratch: Path) -> dict:
    ts_pkg = ROOT / "packages/typescript/adapter"
    results = {}
    py_counts = []
    ts_counts = []
    for n in (20, 200):
        exp, ex = build_n_type_exchange(n)
        exp_p = scratch / f"scale_{n}_expected.json"
        ex_p = scratch / f"scale_{n}_exchange.json"
        ex_text = json.dumps(ex, separators=(",", ":"))
        exp_p.write_text(json.dumps(exp, separators=(",", ":")), encoding="utf-8")
        ex_p.write_text(ex_text, encoding="utf-8")

        py_out = scratch / f"scale_{n}.py"
        ts_out = scratch / f"scale_{n}.js"
        rs_out = scratch / f"scale_{n}.rs"
        java_out = scratch / f"Scale{n}.java"
        gleam_out = scratch / f"scale_{n}.gleam"
        shared_gz = scratch / f"scale_{n}.graph.json.gz"

        render_target(gen_bin, exp_p, ex_p, py_out, "python", ["--graph-asset", str(shared_gz)])
        render_target(gen_bin, exp_p, ex_p, ts_out, "typescript", ["--graph-asset", str(shared_gz)])
        render_target(gen_bin, exp_p, ex_p, rs_out, "rust", ["--graph-asset", str(shared_gz)])
        render_target(
            gen_bin,
            exp_p,
            ex_p,
            java_out,
            "java",
            ["--java-package", "scale", "--java-class", f"Scale{n}", "--graph-asset", str(shared_gz)],
        )
        render_target(gen_bin, exp_p, ex_p, gleam_out, "gleam", ["--graph-asset", str(shared_gz)])

        py_tree = ast.parse(py_out.read_text(encoding="utf-8"))
        py_classes = sum(1 for node in py_tree.body if isinstance(node, ast.ClassDef))
        py_defs = sum(1 for node in py_tree.body if isinstance(node, ast.FunctionDef))
        assert py_classes == 0, (n, py_classes)
        py_counts.append((py_classes, py_defs))

        ts_ast_out = run_cmd(
            [
                "node",
                "-e",
                (
                    "import fs from 'node:fs';"
                    "import ts from 'typescript';"
                    f"const sf = ts.createSourceFile('gen.js', fs.readFileSync({json.dumps(str(ts_out))}, 'utf8'), ts.ScriptTarget.ES2022, true, ts.ScriptKind.JS);"
                    "console.log(sf.statements.length);"
                ),
            ],
            cwd=ts_pkg,
        ).stdout.strip()
        ts_counts.append(int(ts_ast_out))

        gz_bytes = shared_gz.stat().st_size
        raw_bytes = len(ex_text.encode("utf-8"))
        results[str(n)] = {
            "exchange_json_bytes": raw_bytes,
            "compressed_graph_bytes": gz_bytes,
            "compression_ratio": round(raw_bytes / gz_bytes, 2),
            "rust_bytes": rs_out.stat().st_size,
            "python_py_bytes": py_out.stat().st_size,
            "python_pyi_bytes": py_out.with_suffix(".pyi").stat().st_size,
            "ts_js_bytes": ts_out.stat().st_size,
            "ts_dts_bytes": ts_out.with_suffix(".d.ts").stat().st_size,
            "java_bytes": java_out.stat().st_size,
            "gleam_bytes": gleam_out.stat().st_size,
            "py_top_classes_defs": list(py_counts[-1]),
            "ts_js_top_statements": ts_counts[-1],
        }
    assert py_counts[0] == py_counts[1], py_counts
    assert ts_counts[0] == ts_counts[1], ts_counts
    return results


def main() -> int:
    gen_bin = generator_binary()
    expected, exchange = build_parity_exchange(revision="1")
    other_expected, other_exchange = build_parity_exchange(revision="2")
    expected_text = json.dumps(expected, separators=(",", ":"))
    exchange_text = json.dumps(exchange, separators=(",", ":"))
    other_expected_text = json.dumps(other_expected, separators=(",", ":"))
    other_exchange_text = json.dumps(other_exchange, separators=(",", ":"))
    tampered_text = exchange_text.replace('"revision":"1"', '"revision":"9"', 1)

    comp_fixture = json.loads(
        (
            ROOT
            / "verification/declaration/signature_admission/examples/accepted-composition.request.json"
        ).read_text(encoding="utf-8")
    )

    vectors = build_rfc_vectors(exchange_text, tampered_text)

    with tempfile.TemporaryDirectory(prefix="ncoh-asym-e2e-", dir=ROOT) as directory:
        scratch = Path(directory)
        expected_path = scratch / "expected.json"
        input_path = scratch / "exchange.json"
        demand_path = scratch / "demand.json"
        comp_expected_path = scratch / "comp_expected.json"
        comp_input_path = scratch / "comp_exchange.json"
        expected_path.write_text(expected_text, encoding="utf-8")
        input_path.write_text(exchange_text, encoding="utf-8")
        demand_path.write_text(
            '{"goals":["ep_record","ep_open","ep_adversarial"]}', encoding="utf-8"
        )
        gleam_demand_path = scratch / "gleam_demand.json"
        gleam_demand_path.write_text(
            '{"goals":["ep_record","ep_open"]}', encoding="utf-8"
        )
        comp_expected_path.write_text(
            json.dumps(comp_fixture["expected_basis"], separators=(",", ":")), encoding="utf-8"
        )
        comp_input_path.write_text(comp_fixture["exchange"], encoding="utf-8")

        verify_cli(gen_bin, expected_path, input_path, scratch)

        shared_asset = scratch / "shared.graph.json.gz"
        render_target(
            gen_bin,
            expected_path,
            input_path,
            scratch / "ref_full.rs",
            "rust",
            ["--graph-asset", str(shared_asset)],
        )
        subset_asset = scratch / "subset.graph.json.gz"
        render_target(
            gen_bin,
            expected_path,
            input_path,
            scratch / "ref_sub.rs",
            "rust",
            ["--demand", str(demand_path), "--graph-asset", str(subset_asset)],
        )
        assert shared_asset.read_bytes() == subset_asset.read_bytes()

        py_res = verify_python_e2e(
            gen_bin,
            expected_path,
            input_path,
            demand_path,
            other_expected_text,
            other_exchange_text,
            shared_asset,
            vectors,
            scratch,
        )
        ts_res = verify_typescript_e2e(
            gen_bin,
            expected_path,
            input_path,
            demand_path,
            other_expected_text,
            other_exchange_text,
            shared_asset,
            vectors,
            scratch,
        )
        java_res = verify_java_e2e(
            gen_bin,
            expected_path,
            input_path,
            demand_path,
            other_expected_text,
            other_exchange_text,
            shared_asset,
            vectors,
            scratch,
        )
        rust_res = verify_rust_e2e(
            gen_bin,
            expected_path,
            input_path,
            demand_path,
            other_expected_text,
            other_exchange_text,
            comp_expected_path,
            comp_input_path,
            shared_asset,
            vectors,
            scratch,
        )
        gleam_res = verify_gleam_e2e(
            gen_bin,
            expected_path,
            input_path,
            gleam_demand_path,
            other_expected_text,
            other_exchange_text,
            shared_asset,
            vectors,
            scratch,
        )

        assert py_res["default_title"] == ts_res["default_title"] == java_res["default_title"] == rust_res["default_title"] == gleam_res["default_title"] == "fallback"
        assert py_res["invalid_path"] == ts_res["invalid_path"] == java_res["invalid_path"] == rust_res["invalid_path"] == gleam_res["invalid_path"] == ["score"]
        assert (
            py_res["invalid_condition"]
            == ts_res["invalid_condition"]
            == java_res["invalid_condition"]
            == rust_res["invalid_condition"]
            == gleam_res["invalid_condition"]
        ), (py_res, ts_res, java_res, rust_res, gleam_res)

        verify_python_composition_mypy(gen_bin, comp_fixture, scratch)
        scaling = verify_scaling_and_ast(gen_bin, scratch)

    print(
        json.dumps(
            {
                "status": "passed",
                "targets": ["rust", "python", "typescript", "java", "gleam"],
                "rfc_vectors": sorted(vectors.keys()),
                "scaling": scaling,
            },
            sort_keys=True,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
