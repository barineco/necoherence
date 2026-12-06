#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 barineco
# SPDX-License-Identifier: AGPL-3.0-only

from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "packages/python/adapter/src")]

import necoherence.type_signatures as ts  # noqa: E402
from necoherence.signature_values import ValueFailure  # noqa: E402

PUBLIC_IDS = {
    "rec_alpha",
    "rec_beta",
    "int_low",
    "int_high",
    "alias_to_anon_array",
    "alias_to_anon_prod",
    "t1_outer",
    "t2_outer",
    "pub_rec_arr",
    "pub_holder",
    "pub_sealed",
    "pub_never",
    "pub_open",
}

ANON_IDS = {
    "anon_str_default",
    "anon_str_other",
    "anon_int_small",
    "anon_int_large",
    "anon_bytes",
    "anon_str_array",
    "anon_box",
    "anon_pair",
    "anon_choice",
    "anon_rec_arr",
    "t1_inner",
    "t2_inner",
    "anon_unused",
}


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


def build_synthetic_exchange() -> tuple[dict, dict]:
    profile_ref = {
        "identity": "quotient-e2e-profile",
        "revision": "1",
        "content_digest": "a" * 64,
    }
    library = {
        "schema": "ncoh-type-signatures@1",
        "identity": "quotient.e2e",
        "revision": "1",
        "profile": {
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
            "tag": {
                "key": "$kind",
                "format": None,
                "sealed": [
                    {
                        "tag": "seal.tok",
                        "fields": [
                            {
                                "key": "code",
                                "required": True,
                                "leaf": {
                                    "tag": "String",
                                    "value": {
                                        "format": None,
                                        "lengths": [],
                                        "wrapper": None,
                                        "const_value": None,
                                        "enum_values": None,
                                        "examples": [],
                                        "default_value": None,
                                    },
                                },
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    }
                ],
            },
        },
        "sources": [
            {
                "repository": "quotient-e2e",
                "revision": "1",
                "path": "synthetic",
                "content_digest": "b" * 64,
            }
        ],
        "provenance": [],
        "groups": [],
        "annotations": [],
        "nodes": [
            {
                "id": "alias_to_anon_prod",
                "shape": {"tag": "Alias", "fields": {"target": "anon_box"}},
            },
            {
                "id": "anon_str_default",
                "shape": {
                    "tag": "String",
                    "value": {
                        "format": None,
                        "lengths": [],
                        "wrapper": None,
                        "const_value": None,
                        "enum_values": None,
                        "examples": [],
                        "default_value": "ok",
                    },
                },
            },
            {
                "id": "anon_str_other",
                "shape": {
                    "tag": "String",
                    "value": {
                        "format": None,
                        "lengths": [{"unit": {"tag": "UnicodeScalars"}, "minimum": "1", "maximum": "32"}],
                        "wrapper": None,
                        "const_value": None,
                        "enum_values": None,
                        "examples": [],
                        "default_value": None,
                    },
                },
            },
            {
                "id": "anon_int_small",
                "shape": {
                    "tag": "Integer",
                    "value": {
                        "domain": "integer",
                        "minimum": "0",
                        "maximum": "10",
                        "const_value": None,
                        "enum_values": None,
                        "default_value": None,
                    },
                },
            },
            {
                "id": "anon_int_large",
                "shape": {
                    "tag": "Integer",
                    "value": {
                        "domain": "integer",
                        "minimum": "100",
                        "maximum": "200",
                        "const_value": None,
                        "enum_values": None,
                        "default_value": None,
                    },
                },
            },
            {
                "id": "anon_bytes",
                "shape": {"tag": "Bytes", "value": {"minimum": "1", "maximum": "16"}},
            },
            {
                "id": "anon_str_array",
                "shape": {
                    "tag": "Array",
                    "value": {
                        "item": {"type_id": "anon_str_other", "nullable": False},
                        "min_length": "1",
                        "max_length": "8",
                    },
                },
            },
            {
                "id": "anon_box",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "$kind",
                                "slot": {"type_id": "anon_str_other", "required": False, "nullable": False},
                            },
                            {
                                "wire_name": "tag",
                                "slot": {"type_id": "anon_str_other", "required": True, "nullable": False},
                            },
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "anon_pair",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "$kind",
                                "slot": {"type_id": "anon_str_other", "required": False, "nullable": False},
                            },
                            {
                                "wire_name": "first",
                                "slot": {"type_id": "anon_str_other", "required": True, "nullable": False},
                            },
                            {
                                "wire_name": "second",
                                "slot": {"type_id": "anon_str_other", "required": True, "nullable": False},
                            },
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "anon_choice",
                "shape": {
                    "tag": "TaggedUnion",
                    "value": {
                        "branches": [
                            {
                                "target": "anon_box",
                                "wire_tag": "k.a",
                                "selector": {"tag": "InternalTag"},
                            },
                            {
                                "target": "anon_pair",
                                "wire_tag": "k.b",
                                "selector": {"tag": "InternalTag"},
                            },
                        ]
                    },
                },
            },
            {
                "id": "anon_rec_arr",
                "shape": {
                    "tag": "Array",
                    "value": {
                        "item": {"type_id": "anon_rec_arr", "nullable": False},
                        "min_length": None,
                        "max_length": None,
                    },
                },
            },
            {
                "id": "anon_unused",
                "shape": {
                    "tag": "String",
                    "value": {
                        "format": None,
                        "lengths": [],
                        "wrapper": None,
                        "const_value": None,
                        "enum_values": None,
                        "examples": [],
                        "default_value": None,
                    },
                },
            },
            {
                "id": "rec_alpha",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "alpha",
                                "slot": {"type_id": "anon_str_default", "required": True, "nullable": False},
                            },
                            {
                                "wire_name": "num",
                                "slot": {"type_id": "anon_int_small", "required": False, "nullable": False},
                            },
                            {
                                "wire_name": "blob",
                                "slot": {"type_id": "anon_bytes", "required": False, "nullable": False},
                            },
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "rec_beta",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "beta",
                                "slot": {"type_id": "anon_str_other", "required": True, "nullable": False},
                            },
                            {
                                "wire_name": "limit",
                                "slot": {"type_id": "anon_int_large", "required": False, "nullable": False},
                            },
                            {
                                "wire_name": "payload",
                                "slot": {"type_id": "anon_bytes", "required": False, "nullable": False},
                            },
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "int_low",
                "shape": {
                    "tag": "Integer",
                    "value": {
                        "domain": "integer",
                        "minimum": "0",
                        "maximum": "10",
                        "const_value": None,
                        "enum_values": None,
                        "default_value": None,
                    },
                },
            },
            {
                "id": "int_high",
                "shape": {
                    "tag": "Integer",
                    "value": {
                        "domain": "integer",
                        "minimum": "100",
                        "maximum": "200",
                        "const_value": None,
                        "enum_values": None,
                        "default_value": None,
                    },
                },
            },
            {
                "id": "alias_to_anon_array",
                "shape": {"tag": "Alias", "fields": {"target": "anon_str_array"}},
            },
            {
                "id": "t1_outer",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "inner",
                                "slot": {"type_id": "t1_inner", "required": False, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "t1_inner",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "back",
                                "slot": {"type_id": "t1_outer", "required": False, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "t2_outer",
                "shape": {
                    "tag": "Array",
                    "value": {
                        "item": {"type_id": "t2_inner", "nullable": False},
                        "min_length": None,
                        "max_length": None,
                    },
                },
            },
            {
                "id": "t2_inner",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "back",
                                "slot": {"type_id": "t2_outer", "required": False, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "pub_rec_arr",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "nested",
                                "slot": {"type_id": "anon_rec_arr", "required": True, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "pub_holder",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "choice",
                                "slot": {"type_id": "anon_choice", "required": True, "nullable": False},
                            },
                            {
                                "wire_name": "pair",
                                "slot": {"type_id": "anon_pair", "required": False, "nullable": False},
                            },
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "pub_sealed",
                "shape": {"tag": "Sealed", "fields": {"tag": "seal.tok", "refinements": []}},
            },
            {
                "id": "pub_never",
                "shape": {"tag": "Never"},
            },
            {
                "id": "pub_open",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "id",
                                "slot": {"type_id": "anon_str_other", "required": True, "nullable": False},
                            }
                        ],
                        "extras": {
                            "tag": "Allow",
                            "fields": {
                                "key_format": None,
                                "value": {"type_id": "anon_str_other", "nullable": False},
                            },
                        },
                    },
                },
            },
        ],
        "definitions": [
            {"id": f"def_{name}", "wire_identity": f"Def_{name}", "shape": {"tag": "Value", "value": name}}
            for name in sorted(PUBLIC_IDS)
        ],
    }
    entrypoints = [{"identity": name, "definition": f"def_{name}"} for name in sorted(PUBLIC_IDS)]
    basis = ts.signature_basis(library, entrypoints, None)
    exchange = {
        "schema": "ncoh-checked-generation@5",
        "basis": basis,
        "signatures": library,
        "composition": None,
        "entrypoints": entrypoints,
    }
    expected = {
        "basis": basis,
        "observations": None,
    }
    return expected, exchange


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


def render_target(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    output_path: Path,
    target: str,
    extra: list[str] | None = None,
) -> str:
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
    return output_path.read_text(encoding="utf-8")


def verify_python(source_path: Path) -> None:
    spec = importlib.util.spec_from_file_location("generated_quotient_py", source_path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    sys.modules["generated_quotient_py"] = mod
    spec.loader.exec_module(mod)

    asset_bytes = (source_path.parent / mod.GRAPH_ASSET_FILE).read_bytes()
    rt = mod.initialize_from_bytes(asset_bytes)

    assert set(rt.codecs.keys()) == PUBLIC_IDS, sorted(rt.codecs.keys())
    assert set(mod.TYPE_NAMES.keys()) == PUBLIC_IDS, sorted(mod.TYPE_NAMES.keys())
    stub_text = source_path.with_suffix(".pyi").read_text(encoding="utf-8")
    for scalar_anon in ("anon_str_default", "anon_str_other", "anon_int_small", "anon_bytes", "anon_str_array", "anon_unused"):
        assert f"T_{scalar_anon}_" not in stub_text, scalar_anon

    def codec(name: str):
        dec_fn, enc_fn = rt.codecs[name]
        def_fn = lambda wire: rt.decode_with_defaults(name, wire)
        return dec_fn, enc_fn, def_fn

    dec_a, enc_a, def_a = codec("rec_alpha")
    val_a = dec_a({"alpha": "hi", "num": 5, "blob": "AQID"})
    assert val_a.alpha == "hi" and val_a.num == 5 and val_a.blob == b"\x01\x02\x03"
    assert enc_a(val_a) == {"alpha": "hi", "num": 5, "blob": "AQID"}
    defaulted = def_a("{}")
    assert defaulted.alpha == "ok"
    assert enc_a(defaulted) == {"alpha": "ok"}

    for bad in ({"alpha": "hi", "num": 50}, {"beta": "hi"}):
        try:
            dec_a(bad)
            raise AssertionError(f"rec_alpha accepted invalid {bad}")
        except ValueFailure:
            pass

    dec_b, enc_b, _ = codec("rec_beta")
    val_b = dec_b({"beta": "world", "limit": 150, "payload": "BAUG"})
    assert val_b.beta == "world" and val_b.limit == 150 and val_b.payload == b"\x04\x05\x06"
    assert enc_b(val_b) == {"beta": "world", "limit": 150, "payload": "BAUG"}
    for bad in ({"alpha": "hi", "num": 5}, {"beta": "world", "limit": 5}):
        try:
            dec_b(bad)
            raise AssertionError(f"rec_beta accepted invalid {bad}")
        except ValueFailure:
            pass

    dec_low, enc_low, _ = codec("int_low")
    dec_high, enc_high, _ = codec("int_high")
    assert dec_low(5) == 5 and enc_low(5) == 5
    assert dec_high(150) == 150 and enc_high(150) == 150
    for fn, bad in ((dec_low, 150), (dec_high, 5)):
        try:
            fn(bad)
            raise AssertionError(f"integer accepted out-of-range {bad}")
        except ValueFailure:
            pass

    dec_t1, enc_t1, _ = codec("t1_outer")
    v_t1 = dec_t1({"inner": {"back": {"inner": {}}}})
    assert enc_t1(v_t1) == {"inner": {"back": {"inner": {}}}}
    try:
        dec_t1([])
        raise AssertionError("t1_outer accepted array")
    except ValueFailure:
        pass

    dec_t2, enc_t2, _ = codec("t2_outer")
    v_t2 = dec_t2([{"back": [{"back": []}]}])
    assert enc_t2(v_t2) == [{"back": [{"back": []}]}]
    try:
        dec_t2({})
        raise AssertionError("t2_outer accepted object")
    except ValueFailure:
        pass

    dec_arr, enc_arr, _ = codec("alias_to_anon_array")
    assert enc_arr(dec_arr(["x", "y"])) == ["x", "y"]
    try:
        dec_arr([""])
        raise AssertionError("alias_to_anon_array accepted empty string")
    except ValueFailure:
        pass

    dec_box, enc_box, _ = codec("alias_to_anon_prod")
    v_box = dec_box({"tag": "v"})
    assert v_box.tag == "v" and enc_box(v_box) == {"tag": "v"}
    try:
        dec_box({"tag": ""})
        raise AssertionError("alias_to_anon_prod accepted empty tag")
    except ValueFailure:
        pass

    dec_ra, enc_ra, _ = codec("pub_rec_arr")
    assert enc_ra(dec_ra({"nested": [[], [[]]]})) == {"nested": [[], [[]]]}

    dec_h, enc_h, _ = codec("pub_holder")
    v_h = dec_h({"choice": {"$kind": "k.a", "tag": "v"}, "pair": {"second": "2", "first": "1"}})
    assert enc_h(v_h) == {"choice": {"$kind": "k.a", "tag": "v"}, "pair": {"second": "2", "first": "1"}}

    dec_s, enc_s, _ = codec("pub_sealed")
    assert enc_s(dec_s({"$kind": "seal.tok", "code": "abc"})) == {"$kind": "seal.tok", "code": "abc"}

    dec_n, _, _ = codec("pub_never")
    try:
        dec_n(None)
        raise AssertionError("pub_never accepted null")
    except ValueFailure:
        pass

    dec_o, enc_o, _ = codec("pub_open")
    assert enc_o(dec_o({"id": "main", "extra_k": "val"})) == {"id": "main", "extra_k": "val"}


def verify_typescript(source_path: Path, scratch: Path) -> None:
    ts_dir = scratch / "ts"
    ts_dir.mkdir()
    (ts_dir / "package.json").write_text('{"type":"module"}\n', encoding="utf-8")
    gen_js = ts_dir / "generated.js"
    gen_dts = ts_dir / "generated.d.ts"
    shutil.copyfile(source_path, gen_js)
    shutil.copyfile(source_path.with_suffix(".d.ts"), gen_dts)
    asset_src = source_path.with_name(f"{source_path.stem}.graph.json.gz")
    shutil.copyfile(asset_src, ts_dir / asset_src.name)
    ts_pkg = ROOT / "packages/typescript/adapter"
    tsc = ts_pkg / "node_modules/.bin/tsc"

    anon_hex_names = sorted(f"T_{name.encode('utf-8').hex()}" for name in ANON_IDS)
    dts_text = gen_dts.read_text(encoding="utf-8")
    for anon in ANON_IDS:
        assert f"Type_{anon}_" not in dts_text, anon
    for hex_name in anon_hex_names:
        assert hex_name not in dts_text, hex_name

    consumer = ts_dir / "consumer.ts"
    consumer.write_text(
        f"""
import {{ readFileSync }} from "node:fs";
import {{ resolve, dirname }} from "node:path";
import {{ fileURLToPath }} from "node:url";
import * as G from "./generated.js";
import {{ semanticValues as V }} from "{ts_pkg / 'src/index'}";

const here = dirname(fileURLToPath(import.meta.url));
const gzBytes = new Uint8Array(readFileSync(resolve(here, G.graphAssetFile)));
const init = G.initializeFromBytes(gzBytes);
if (init.tag !== "Initialized") throw new Error(`initializeFromBytes failed: ${{JSON.stringify(init.failure)}}`);
const rt = init.runtime;

function findCodec(id: keyof G.TypeMap): {{ decode(v: V.ExactJson): any; decodeWithDefaults(t: string): any; encode(v: any): V.ExactJson }} {{
  return {{
    decode: (v: V.ExactJson) => rt.decode(id, v),
    decodeWithDefaults: (t: string) => rt.decodeWithDefaults(id, t),
    encode: (v: any) => rt.encode(id, v),
  }};
}}

const recAlpha = findCodec("rec_alpha");
const recBeta = findCodec("rec_beta");
const intLow = findCodec("int_low");
const intHigh = findCodec("int_high");
const aliasArr = findCodec("alias_to_anon_array");
const aliasProd = findCodec("alias_to_anon_prod");
const t1 = findCodec("t1_outer");
const t2 = findCodec("t2_outer");
const recArr = findCodec("pub_rec_arr");
const holder = findCodec("pub_holder");
const sealed = findCodec("pub_sealed");
const neverCodec = findCodec("pub_never");
const openRec = findCodec("pub_open");

const aVal = recAlpha.decode(V.parseExact('{{"alpha":"hi","num":5,"blob":"AQID"}}'));
if (aVal.alpha !== "hi" || aVal.num !== 5n || !(aVal.blob instanceof Uint8Array) || aVal.blob.length !== 3) {{
  throw new Error("rec_alpha decode mismatch");
}}
const aEnc = V.encodeExact(recAlpha.encode(aVal));
if (aEnc !== V.encodeExact(V.parseExact('{{"alpha":"hi","num":5,"blob":"AQID"}}'))) {{
  throw new Error(`rec_alpha encode mismatch: got ${{aEnc}}`);
}}
const aDef = recAlpha.decodeWithDefaults("{{}}");
if (aDef.alpha !== "ok" || V.encodeExact(recAlpha.encode(aDef)) !== '{{"alpha":"ok"}}') {{
  throw new Error("rec_alpha defaults mismatch");
}}

for (const bad of ['{{"alpha":"hi","num":50}}', '{{"beta":"hi"}}']) {{
  let threw = false;
  try {{ recAlpha.decode(V.parseExact(bad)); }} catch {{ threw = true; }}
  if (!threw) throw new Error(`rec_alpha accepted ${{bad}}`);
}}

const bVal = recBeta.decode(V.parseExact('{{"beta":"world","limit":150,"payload":"BAUG"}}'));
if (bVal.beta !== "world" || bVal.limit !== 150n) throw new Error("rec_beta decode mismatch");
for (const bad of ['{{"alpha":"hi","num":5}}', '{{"beta":"world","limit":5}}']) {{
  let threw = false;
  try {{ recBeta.decode(V.parseExact(bad)); }} catch {{ threw = true; }}
  if (!threw) throw new Error(`rec_beta accepted ${{bad}}`);
}}

if (intLow.decode(V.parseExact("5")) !== 5n) throw new Error("int_low");
if (intHigh.decode(V.parseExact("150")) !== 150n) throw new Error("int_high");
for (const [codec, bad] of [[intLow, "150"], [intHigh, "5"]] as const) {{
  let threw = false;
  try {{ codec.decode(V.parseExact(bad)); }} catch {{ threw = true; }}
  if (!threw) throw new Error(`int accepted ${{bad}}`);
}}

const vT1 = t1.decode(V.parseExact('{{"inner":{{"back":{{"inner":{{}}}}}}}}'));
if (V.encodeExact(t1.encode(vT1)) !== '{{"inner":{{"back":{{"inner":{{}}}}}}}}') throw new Error("t1_outer mismatch");
const vT2 = t2.decode(V.parseExact('[{{"back":[{{"back":[]}}]}}]'));
if (V.encodeExact(t2.encode(vT2)) !== '[{{"back":[{{"back":[]}}]}}]') throw new Error("t2_outer mismatch");
const vArr = aliasArr.decode(V.parseExact('["x","y"]'));
if (V.encodeExact(aliasArr.encode(vArr)) !== '["x","y"]') throw new Error("alias_to_anon_array mismatch");
const vProd = aliasProd.decode(V.parseExact('{{"tag":"v"}}'));
if (V.encodeExact(aliasProd.encode(vProd)) !== '{{"tag":"v"}}') throw new Error("alias_to_anon_prod mismatch");
const vRecArr = recArr.decode(V.parseExact('{{"nested":[[],[[]]]}}'));
if (V.encodeExact(recArr.encode(vRecArr)) !== '{{"nested":[[],[[]]]}}') throw new Error("pub_rec_arr mismatch");
const vHolder = holder.decode(V.parseExact('{{"choice":{{"$kind":"k.a","tag":"v"}},"pair":{{"second":"2","first":"1"}}}}'));
if (V.encodeExact(holder.encode(vHolder)) !== V.encodeExact(V.parseExact('{{"choice":{{"$kind":"k.a","tag":"v"}},"pair":{{"second":"2","first":"1"}}}}'))) throw new Error("pub_holder mismatch");
const vSealed = sealed.decode(V.parseExact('{{"$kind":"seal.tok","code":"abc"}}'));
if (V.encodeExact(sealed.encode(vSealed)) !== '{{"$kind":"seal.tok","code":"abc"}}') throw new Error("pub_sealed mismatch");
const vOpen = openRec.decode(V.parseExact('{{"id":"main","extra_k":"val"}}'));
if (V.encodeExact(openRec.encode(vOpen)) !== V.encodeExact(V.parseExact('{{"id":"main","extra_k":"val"}}'))) throw new Error("pub_open mismatch");
for (const [codec, bad] of [[aliasArr, '[""]'], [aliasProd, '{{"tag":""}}'], [t1, '[]'], [t2, '{{}}'], [neverCodec, 'null']] as const) {{
  let threw = false;
  try {{ codec.decode(V.parseExact(bad)); }} catch {{ threw = true; }}
  if (!threw) throw new Error(`accepted invalid ${{bad}}`);
}}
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
                    "typeRoots": [str(ts_pkg / "node_modules/@types")],
                },
                "files": [str(gen_dts), str(consumer)],
            }
        ),
        encoding="utf-8",
    )
    run_cmd([str(tsc), "-p", str(tsconfig)], cwd=ts_pkg)
    run_cmd(["node", "--import", "tsx", str(consumer)], cwd=ts_pkg)

    neg = ts_dir / "negative.ts"
    neg.write_text(
        f'import {{ Type_anon_str_default_1, {anon_hex_names[0]} }} from "./generated.js";\n'
        f"export type X = Type_anon_str_default_1 | {anon_hex_names[0]};\n",
        encoding="utf-8",
    )
    neg_cfg = ts_dir / "tsconfig.neg.json"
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
                "files": [str(gen_dts), str(neg)],
            }
        ),
        encoding="utf-8",
    )
    res = run_cmd([str(tsc), "-p", str(neg_cfg)], cwd=ts_pkg, expect_ok=False)
    if res.returncode == 0:
        raise RuntimeError("TypeScript negative check unexpectedly compiled anonymous exports")


def verify_java(source_path: Path, scratch: Path) -> None:
    java_dir = scratch / "java"
    src_dir = java_dir / "src" / "quotient"
    out_dir = java_dir / "classes"
    src_dir.mkdir(parents=True)
    out_dir.mkdir(parents=True)
    shutil.copyfile(source_path, src_dir / "QuotientCheck.java")
    asset_src = source_path.with_name(f"{source_path.stem}.graph.json.gz")
    asset_dst = java_dir / asset_src.name
    shutil.copyfile(asset_src, asset_dst)

    consumer = src_dir / "Main.java"
    consumer.write_text(
        f"""package quotient;

import java.lang.reflect.Method;
import java.math.BigInteger;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import necoherence.semantic.SemanticValues.*;

public final class Main {{
  public static void main(String[] args) throws Exception {{
    var rt = QuotientCheck.initializeFromBytes(Files.readAllBytes(Path.of({json.dumps(str(asset_dst))})));
    Set<String> expectedPublic = Set.of(
        "rec_alpha", "rec_beta", "int_low", "int_high",
        "alias_to_anon_array", "alias_to_anon_prod", "t1_outer", "t2_outer",
        "pub_rec_arr", "pub_holder", "pub_sealed", "pub_never", "pub_open");
    if (!QuotientCheck.TYPE_NAMES.keySet().equals(expectedPublic)) {{
      throw new AssertionError("TYPE_NAMES mismatch: " + QuotientCheck.TYPE_NAMES.keySet());
    }}
    if (!rt.codecs().keySet().equals(expectedPublic)) {{
      throw new AssertionError("CODECS mismatch: " + rt.codecs().keySet());
    }}
    Set<String> classNames = new HashSet<>();
    for (Class<?> cls : QuotientCheck.class.getDeclaredClasses()) {{
      classNames.add(cls.getSimpleName());
    }}
    for (String forbidden : List.of("TypeAnonStrDefault", "TypeAnonStrOther", "TypeAnonIntSmall",
        "TypeAnonIntLarge", "TypeAnonBytes", "TypeAnonStrArray", "TypeAnonUnused")) {{
      if (classNames.contains(forbidden)) {{
        throw new AssertionError("anonymous class leaked: " + forbidden);
      }}
    }}
    for (Class<?> anonCls : List.of(
        QuotientCheck.TypeAnonBox.class,
        QuotientCheck.TypeAnonPair.class,
        QuotientCheck.TypeAnonChoice.class,
        QuotientCheck.TypeAnonRecArr.class,
        QuotientCheck.TypeT1Inner.class,
        QuotientCheck.TypeT2Inner.class)) {{
      for (Method m : anonCls.getDeclaredMethods()) {{
        if (Set.of("of", "fromWire", "decode", "decodeWithDefaults", "wire", "encode").contains(m.getName())) {{
          throw new AssertionError("anonymous composite leaked public method " + anonCls.getSimpleName() + "." + m.getName());
        }}
      }}
    }}

    var aVal = QuotientCheck.TypeRecAlpha.decode(rt, "{{\\"alpha\\":\\"hi\\",\\"num\\":5,\\"blob\\":\\"AQID\\"}}");
    if (!aVal.alpha().equals("hi") || !aVal.num().equals(Optional.of(BigInteger.valueOf(5)))
        || aVal.blob().isEmpty() || !Arrays.equals(aVal.blob().get().value(), new byte[]{{1, 2, 3}})) {{
      throw new AssertionError("rec_alpha decode mismatch");
    }}
    if (!aVal.encode(rt).equals("{{\\"alpha\\":\\"hi\\",\\"blob\\":\\"AQID\\",\\"num\\":5}}")) {{
      throw new AssertionError("rec_alpha encode mismatch: " + aVal.encode(rt));
    }}
    var aDef = QuotientCheck.TypeRecAlpha.decodeWithDefaults(rt, "{{}}");
    if (!aDef.alpha().equals("ok") || !aDef.encode(rt).equals("{{\\"alpha\\":\\"ok\\"}}")) {{
      throw new AssertionError("rec_alpha default mismatch");
    }}
    for (String bad : List.of("{{\\"alpha\\":\\"hi\\",\\"num\\":50}}", "{{\\"beta\\":\\"hi\\"}}")) {{
      boolean failed = false;
      try {{ QuotientCheck.TypeRecAlpha.decode(rt, bad); }} catch (ValueRejection e) {{ failed = true; }}
      if (!failed) throw new AssertionError("rec_alpha accepted " + bad);
    }}

    var bVal = QuotientCheck.TypeRecBeta.decode(rt, "{{\\"beta\\":\\"world\\",\\"limit\\":150,\\"payload\\":\\"BAUG\\"}}");
    if (!bVal.beta().equals("world") || !bVal.limit().equals(Optional.of(BigInteger.valueOf(150)))) {{
      throw new AssertionError("rec_beta decode mismatch");
    }}
    for (String bad : List.of("{{\\"alpha\\":\\"hi\\",\\"num\\":5}}", "{{\\"beta\\":\\"world\\",\\"limit\\":5}}")) {{
      boolean failed = false;
      try {{ QuotientCheck.TypeRecBeta.decode(rt, bad); }} catch (ValueRejection e) {{ failed = true; }}
      if (!failed) throw new AssertionError("rec_beta accepted " + bad);
    }}

    if (!QuotientCheck.TypeIntLow.decode(rt, "5").value().equals(BigInteger.valueOf(5))) throw new AssertionError("int_low");
    if (!QuotientCheck.TypeIntHigh.decode(rt, "150").value().equals(BigInteger.valueOf(150))) throw new AssertionError("int_high");
    boolean lowRejected = false;
    try {{ QuotientCheck.TypeIntLow.decode(rt, "150"); }} catch (ValueRejection e) {{ lowRejected = true; }}
    if (!lowRejected) throw new AssertionError("int_low accepted 150");
    boolean highRejected = false;
    try {{ QuotientCheck.TypeIntHigh.decode(rt, "5"); }} catch (ValueRejection e) {{ highRejected = true; }}
    if (!highRejected) throw new AssertionError("int_high accepted 5");

    var t1 = QuotientCheck.TypeT1Outer.decode(rt, "{{\\"inner\\":{{\\"back\\":{{\\"inner\\":{{}}}}}}}}");
    if (!t1.encode(rt).equals("{{\\"inner\\":{{\\"back\\":{{\\"inner\\":{{}}}}}}}}")) throw new AssertionError("t1_outer mismatch");
    var builtT1 = QuotientCheck.TypeT1Outer.of(rt, Optional.of(new QuotientCheck.TypeT1Inner(Optional.empty())));
    if (!builtT1.encode(rt).equals("{{\\"inner\\":{{}}}}")) throw new AssertionError("t1_outer of mismatch");

    var t2 = QuotientCheck.TypeT2Outer.decode(rt, "[{{\\"back\\":[{{\\"back\\":[]}}]}}]");
    if (!t2.encode(rt).equals("[{{\\"back\\":[{{\\"back\\":[]}}]}}]")) throw new AssertionError("t2_outer mismatch");

    var arr = QuotientCheck.TypeAliasToAnonArray.decode(rt, "[\\"x\\",\\"y\\"]");
    if (!arr.encode(rt).equals("[\\"x\\",\\"y\\"]")) throw new AssertionError("alias_to_anon_array mismatch");
    var prod = QuotientCheck.TypeAliasToAnonProd.decode(rt, "{{\\"tag\\":\\"v\\"}}");
    if (!prod.encode(rt).equals("{{\\"tag\\":\\"v\\"}}")) throw new AssertionError("alias_to_anon_prod mismatch");
    var builtProd = QuotientCheck.TypeAliasToAnonProd.of(rt, new QuotientCheck.TypeAnonBox(Optional.empty(), "v"));
    if (!builtProd.encode(rt).equals("{{\\"tag\\":\\"v\\"}}")) throw new AssertionError("alias_to_anon_prod of mismatch");
    boolean badProdRejected = false;
    try {{ QuotientCheck.TypeAliasToAnonProd.of(rt, new QuotientCheck.TypeAnonBox(Optional.empty(), "")); }} catch (ValueRejection e) {{ badProdRejected = true; }}
    if (!badProdRejected) throw new AssertionError("alias_to_anon_prod accepted empty tag");

    var nested = QuotientCheck.TypePubRecArr.decode(rt, "{{\\"nested\\":[[],[[]]]}}");
    if (!nested.encode(rt).equals("{{\\"nested\\":[[],[[]]]}}")) throw new AssertionError("pub_rec_arr mismatch");
    var builtNested = QuotientCheck.TypePubRecArr.of(rt, new QuotientCheck.TypeAnonRecArr(List.of(new QuotientCheck.TypeAnonRecArr(List.of()))));
    if (!builtNested.encode(rt).equals("{{\\"nested\\":[[]]}}")) throw new AssertionError("pub_rec_arr of mismatch");

    var held = QuotientCheck.TypePubHolder.of(rt,
        new QuotientCheck.TypeAnonChoiceBranch0(new QuotientCheck.TypeAnonBox(Optional.empty(), "v")),
        Optional.of(new QuotientCheck.TypeAnonPair(Optional.empty(), "1", "2")));
    if (!held.encode(rt).contains("\\"$kind\\":\\"k.a\\"")) throw new AssertionError("pub_holder union tag missing");

    var sealedVal = QuotientCheck.TypePubSealed.fromWire(rt,
        necoherence.semantic.TypeSignatures.parseWire("{{\\"$kind\\":\\"seal.tok\\",\\"code\\":\\"abc\\"}}"));
    if (!sealedVal.encode(rt).equals("{{\\"$kind\\":\\"seal.tok\\",\\"code\\":\\"abc\\"}}")) throw new AssertionError("pub_sealed mismatch");

    if (QuotientCheck.TypePubNever.values().length != 0) throw new AssertionError("pub_never must be uninhabited");
    boolean neverRejected = false;
    try {{ rt.codecs().get("pub_never").decoder().decode("null"); }} catch (ValueRejection e) {{ neverRejected = true; }}
    if (!neverRejected) throw new AssertionError("pub_never codec accepted null");

    var openVal = QuotientCheck.TypePubOpen.decode(rt, "{{\\"id\\":\\"main\\",\\"extra_k\\":\\"val\\"}}");
    if (!openVal.encode(rt).equals("{{\\"extra_k\\":\\"val\\",\\"id\\":\\"main\\"}}")) throw new AssertionError("pub_open mismatch");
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
    java_lib = os.environ["NCOH_JAVA_EXECUTION_CLASSPATH"]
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
            str(src_dir / "QuotientCheck.java"),
            str(consumer),
            *quotient_sources,
        ],
        cwd=ROOT,
    )
    run_cmd(
        ["java", "--class-path", f"{out_dir}{os.pathsep}{java_lib}", "quotient.Main"],
        cwd=ROOT,
    )


def verify_rust(source_path: Path, scratch_in_root: Path) -> None:
    rust_dir = scratch_in_root / "rust_e2e"
    (rust_dir / "src").mkdir(parents=True)
    shutil.copyfile(source_path, rust_dir / "src/generated.rs")
    asset_src = source_path.with_name(f"{source_path.stem}.graph.json.gz")
    shutil.copyfile(asset_src, rust_dir / "generated.graph.json.gz")
    (rust_dir / "Cargo.toml").write_text(
        '[package]\nname = "quotient_rust_e2e"\nversion = "0.1.0"\nedition = "2021"\n\n'
        "[workspace]\n\n"
        "[dependencies]\n"
        f'necoherence = {{ path = {json.dumps(str(ROOT / "packages/rust/adapter"))} }}\n',
        encoding="utf-8",
    )
    (rust_dir / "src/main.rs").write_text(
        r'''#![allow(non_camel_case_types, non_snake_case, dead_code, unused_imports)]
mod generated;
use generated::*;
use necoherence::semantic_codegen_runtime as rt;

fn ref_of<'a>(generation: &'a necoherence::signature_admission::CheckedSignatureGeneration, name: &str) -> &'a necoherence::semantic_types::TypeRef {
    &graph(generation)
        .nodes
        .iter()
        .find(|n| n.reference.definition_name.as_ref() == name)
        .unwrap()
        .reference
}

fn main() {
    let generation = initialize_from_bytes(include_bytes!("../generated.graph.json.gz")).unwrap();
    let cx = initialize(&generation).unwrap();

    let r_alpha = ref_of(&generation, "rec_alpha");
    let r_beta = ref_of(&generation, "rec_beta");
    let r_low = ref_of(&generation, "int_low");
    let r_high = ref_of(&generation, "int_high");
    let r_arr = ref_of(&generation, "alias_to_anon_array");
    let r_prod = ref_of(&generation, "alias_to_anon_prod");
    let r_t1 = ref_of(&generation, "t1_outer");
    let r_t2 = ref_of(&generation, "t2_outer");
    let r_rec_arr = ref_of(&generation, "pub_rec_arr");
    let r_holder = ref_of(&generation, "pub_holder");
    let r_sealed = ref_of(&generation, "pub_sealed");
    let r_never = ref_of(&generation, "pub_never");
    let r_open = ref_of(&generation, "pub_open");

    let a_val = decode::<rec_alpha>(&cx, r_alpha, r#"{"alpha":"hi","num":5,"blob":"AQID"}"#).unwrap();
    assert_eq!(a_val.alpha, "hi");
    assert_eq!(a_val.num, Some(5.into()));
    assert_eq!(a_val.blob.as_ref().map(|b| b.data.as_slice()), Some(&[1, 2, 3][..]));
    let a_wire = a_val.write_wire(&cx).unwrap();
    assert_eq!(rt::encode_json(&a_wire).unwrap(), r#"{"alpha":"hi","num":5,"blob":"AQID"}"#);
    let a_def = decode_with_defaults::<rec_alpha>(&cx, r_alpha, "{}").unwrap();
    assert_eq!(a_def.value().alpha, "ok");
    assert_eq!(a_def.encode().unwrap(), r#"{"alpha":"ok"}"#);
    assert!(decode::<rec_alpha>(&cx, r_alpha, r#"{"alpha":"hi","num":50}"#).is_err());
    assert!(decode::<rec_alpha>(&cx, r_alpha, r#"{"beta":"hi"}"#).is_err());

    let b_val = decode::<rec_beta>(&cx, r_beta, r#"{"beta":"world","limit":150,"payload":"BAUG"}"#).unwrap();
    assert_eq!(rt::encode_json(&b_val.write_wire(&cx).unwrap()).unwrap(), r#"{"beta":"world","limit":150,"payload":"BAUG"}"#);
    assert!(decode::<rec_beta>(&cx, r_beta, r#"{"alpha":"hi","num":5}"#).is_err());
    assert!(decode::<rec_beta>(&cx, r_beta, r#"{"beta":"world","limit":5}"#).is_err());

    assert_eq!(decode::<int_low>(&cx, r_low, "5").unwrap().0, 5.into());
    assert_eq!(decode::<int_high>(&cx, r_high, "150").unwrap().0, 150.into());
    assert!(decode::<int_low>(&cx, r_low, "150").is_err());
    assert!(decode::<int_high>(&cx, r_high, "5").is_err());

    let t1_val = decode::<t1_outer>(&cx, r_t1, r#"{"inner":{"back":{"inner":{}}}}"#).unwrap();
    assert_eq!(rt::encode_json(&t1_val.write_wire(&cx).unwrap()).unwrap(), r#"{"inner":{"back":{"inner":{}}}}"#);
    assert!(decode::<t1_outer>(&cx, r_t1, "[]").is_err());

    let t2_val = decode::<t2_outer>(&cx, r_t2, r#"[{"back":[{"back":[]}]}]"#).unwrap();
    assert_eq!(rt::encode_json(&t2_val.write_wire(&cx).unwrap()).unwrap(), r#"[{"back":[{"back":[]}]}]"#);
    assert!(decode::<t2_outer>(&cx, r_t2, "{}").is_err());

    let arr_val = decode::<alias_to_anon_array>(&cx, r_arr, r#"["x","y"]"#).unwrap();
    assert_eq!(rt::encode_json(&arr_val.write_wire(&cx).unwrap()).unwrap(), r#"["x","y"]"#);
    assert!(decode::<alias_to_anon_array>(&cx, r_arr, r#"[""]"#).is_err());

    let prod_val = decode::<alias_to_anon_prod>(&cx, r_prod, r#"{"tag":"v"}"#).unwrap();
    assert_eq!(rt::encode_json(&prod_val.write_wire(&cx).unwrap()).unwrap(), r#"{"tag":"v"}"#);
    assert!(decode::<alias_to_anon_prod>(&cx, r_prod, r#"{"tag":""}"#).is_err());

    let rec_arr_val = decode::<pub_rec_arr>(&cx, r_rec_arr, r#"{"nested":[[],[[]]]}"#).unwrap();
    assert_eq!(rt::encode_json(&rec_arr_val.write_wire(&cx).unwrap()).unwrap(), r#"{"nested":[[],[[]]]}"#);

    let holder_val = decode::<pub_holder>(&cx, r_holder, r#"{"choice":{"$kind":"k.a","tag":"v"},"pair":{"second":"2","first":"1"}}"#).unwrap();
    assert!(holder_val.write_wire(&cx).is_ok());

    let sealed_val = decode::<pub_sealed>(&cx, r_sealed, r#"{"$kind":"seal.tok","code":"abc"}"#).unwrap();
    assert!(sealed_val.write_wire(&cx).is_ok());

    assert!(decode::<pub_never>(&cx, r_never, "null").is_err());

    let open_val = decode::<pub_open>(&cx, r_open, r#"{"id":"main","extra_k":"val"}"#).unwrap();
    assert_eq!(open_val.id, "main");
    assert!(open_val.write_wire(&cx).is_ok());

    for anon_id in ["anon_str_default", "anon_unused", "anon_str_array", "t1_inner", "t2_inner", "anon_rec_arr", "anon_choice", "anon_box", "anon_pair"] {
        assert!(matches!(lookup_type(&cx, anon_id), rt::MaterializationLookup::NotMaterialized(_)), "{anon_id} must be NotMaterialized");
    }
}
''',
        encoding="utf-8",
    )
    run_cmd(["cargo", "run", "--quiet", "--manifest-path", str(rust_dir / "Cargo.toml")], cwd=ROOT)

    for forbidden_scalar in ("anon_str_default", "anon_unused", "anon_str_array"):
        (rust_dir / "src/main.rs").write_text(
            f"#![allow(dead_code)]\nmod generated;\nfn main() {{ let _: Option<generated::{forbidden_scalar}> = None; }}\n",
            encoding="utf-8",
        )
        res = run_cmd(
            ["cargo", "check", "--quiet", "--manifest-path", str(rust_dir / "Cargo.toml")],
            cwd=ROOT,
            expect_ok=False,
        )
        if res.returncode == 0:
            raise RuntimeError(f"Rust negative check unexpectedly compiled anonymous scalar/array type {forbidden_scalar}")

    for anon_composite in ("t1_inner", "t2_inner", "anon_rec_arr", "anon_choice", "anon_box", "anon_pair"):
        (rust_dir / "src/main.rs").write_text(
            f"#![allow(dead_code)]\nmod generated;\nfn assert_wire<T: generated::WireValue>() {{}}\nfn main() {{ assert_wire::<generated::{anon_composite}>(); }}\n",
            encoding="utf-8",
        )
        res = run_cmd(
            ["cargo", "check", "--quiet", "--manifest-path", str(rust_dir / "Cargo.toml")],
            cwd=ROOT,
            expect_ok=False,
        )
        if res.returncode == 0:
            raise RuntimeError(f"Rust negative check unexpectedly allowed WireValue for anonymous composite {anon_composite}")


def verify_gleam(source_path: Path, scratch_in_root: Path, expected_text: str, exchange_text: str) -> None:
    gleam_dir = scratch_in_root / "gleam_e2e"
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
    shutil.copyfile(source_path, gleam_dir / "src/generated_quotient.gleam")
    basis_lit = json.dumps(expected_text, ensure_ascii=False)
    exchange_lit = json.dumps(exchange_text, ensure_ascii=False)
    (gleam_dir / "src/quotient_check.gleam").write_text(
        f"""import generated_quotient as g
import gleam/option.{{Some}}
import necoherence/exact_json as kdl
import necoherence/semantic_signatures as signatures

const basis_text = {basis_lit}
const exchange_text = {exchange_lit}

pub fn main() {{
  let assert Ok(checked) = signatures.admit_generation(basis_text, exchange_text)
  let assert Ok(ctx) = g.initialize(checked)
"""
        + r'''
  let assert Ok(a_val) = g.decode_recalpha(ctx, "{\"alpha\":\"hi\",\"blob\":\"AQ\",\"num\":5}")
  let assert Ok(a_enc) = g.encode_recalpha(ctx, a_val)
  let assert "{\"alpha\":\"hi\",\"blob\":\"AQ\",\"num\":5}" = a_enc
  let assert Ok(a_def) = g.with_defaults_recalpha(ctx, "{}")
  let assert Ok("{\"alpha\":\"ok\"}") = g.encode_recalpha(ctx, a_def)
  let assert Error(_) = g.decode_recalpha(ctx, "{\"alpha\":\"hi\",\"num\":50}")
  let assert Error(_) = g.decode_recalpha(ctx, "{\"beta\":\"hi\"}")

  let assert Ok(b_val) = g.decode_recbeta(ctx, "{\"beta\":\"world\",\"limit\":150,\"payload\":\"BAUG\"}")
  let assert Ok("{\"beta\":\"world\",\"limit\":150,\"payload\":\"BAUG\"}") = g.encode_recbeta(ctx, b_val)
  let assert Error(_) = g.decode_recbeta(ctx, "{\"alpha\":\"hi\",\"num\":5}")
  let assert Error(_) = g.decode_recbeta(ctx, "{\"beta\":\"world\",\"limit\":5}")

  let assert Ok(low_val) = g.decode_intlow(ctx, "5")
  let assert 5 = g.value_intlow(low_val)
  let assert Error(_) = g.decode_intlow(ctx, "150")
  let assert Ok(high_val) = g.decode_inthigh(ctx, "150")
  let assert 150 = g.value_inthigh(high_val)
  let assert Error(_) = g.decode_inthigh(ctx, "5")

  let assert Ok(t1_val) = g.decode_t1outer(ctx, "{\"inner\":{\"back\":{\"inner\":{}}}}")
  let assert Ok("{\"inner\":{\"back\":{\"inner\":{}}}}") = g.encode_t1outer(ctx, t1_val)
  let assert Error(_) = g.decode_t1outer(ctx, "[]")

  let assert Ok(t2_val) = g.decode_t2outer(ctx, "[{\"back\":[{\"back\":[]}]}]")
  let assert Ok("[{\"back\":[{\"back\":[]}]}]") = g.encode_t2outer(ctx, t2_val)
  let assert Error(_) = g.decode_t2outer(ctx, "{}")

  let assert Ok(arr_val) = g.decode_aliastoanonarray(ctx, "[\"x\",\"y\"]")
  let assert Ok("[\"x\",\"y\"]") = g.encode_aliastoanonarray(ctx, arr_val)
  let assert Error(_) = g.decode_aliastoanonarray(ctx, "[\"\"]")

  let assert Ok(prod_val) = g.decode_aliastoanonprod(ctx, "{\"tag\":\"v\"}")
  let assert Ok("{\"tag\":\"v\"}") = g.encode_aliastoanonprod(ctx, prod_val)
  let assert Error(_) = g.decode_aliastoanonprod(ctx, "{\"tag\":\"\"}")

  let assert Ok(rec_arr_val) = g.decode_pubrecarr(ctx, "{\"nested\":[[],[[]]]}")
  let assert Ok("{\"nested\":[[],[[]]]}") = g.encode_pubrecarr(ctx, rec_arr_val)

  let assert Ok(holder_val) = g.decode_pubholder(ctx, "{\"choice\":{\"$kind\":\"k.a\",\"tag\":\"v\"},\"pair\":{\"second\":\"2\",\"first\":\"1\"}}")
  let assert Ok("{\"choice\":{\"$kind\":\"k.a\",\"tag\":\"v\"},\"pair\":{\"first\":\"1\",\"second\":\"2\"}}") = g.encode_pubholder(ctx, holder_val)
  let pair_members = [#("second", kdl.JsonValueStr("2")), #("first", kdl.JsonValueStr("1"))]
  let choice_members = [#("$kind", kdl.JsonValueStr("k.a")), #("tag", kdl.JsonValueStr("v"))]
  let raw_reversed = kdl.JsonValueObj([#("pair", kdl.JsonValueObj(pair_members)), #("choice", kdl.JsonValueObj(choice_members))])
  let assert Ok(rev_val) = g.from_value_pubholder(ctx, raw_reversed)
  let assert Ok("{\"pair\":{\"second\":\"2\",\"first\":\"1\"},\"choice\":{\"$kind\":\"k.a\",\"tag\":\"v\"}}") = g.encode_pubholder(ctx, rev_val)

  let assert Ok(sealed_val) = g.decode_pubsealed(ctx, "{\"$kind\":\"seal.tok\",\"code\":\"abc\"}")
  let assert Ok("{\"$kind\":\"seal.tok\",\"code\":\"abc\"}") = g.encode_pubsealed(ctx, sealed_val)

  let assert Error(_) = g.decode_pubnever(ctx, "null")

  let assert Ok(open_val) = g.decode_pubopen(ctx, "{\"id\":\"main\",\"extra_k\":\"val\"}")
  let assert Ok("{\"extra_k\":\"val\",\"id\":\"main\"}") = g.encode_pubopen(ctx, open_val)
  let _ = Some(prod_val)
  Nil
}
''',
        encoding="utf-8",
    )
    run_cmd(["gleam", "run", "-m", "quotient_check"], cwd=gleam_dir)

    for expr in (
        "g.decode_anonstrdefault",
        "g.ref_anonstrdefault",
        "g.decode_t1inner",
        "g.decode_anonrecarr",
        "g.decode_anonchoice",
    ):
        (gleam_dir / "src/quotient_check.gleam").write_text(
            f"import generated_quotient as g\npub fn main() {{ let _ = {expr}\n Nil }}\n",
            encoding="utf-8",
        )
        res = run_cmd(["gleam", "build"], cwd=gleam_dir, expect_ok=False)
        if res.returncode == 0:
            raise RuntimeError(f"Gleam negative check unexpectedly compiled {expr}")


def main() -> int:
    expected, exchange = build_synthetic_exchange()
    gen_bin = generator_binary()
    with tempfile.TemporaryDirectory(prefix="ncoh-quotient-e2e-", dir=ROOT) as directory:
        scratch = Path(directory)
        expected_path = scratch / "expected.json"
        input_path = scratch / "exchange.json"
        expected_path.write_text(json.dumps(expected, separators=(",", ":")), encoding="utf-8")
        input_path.write_text(json.dumps(exchange, separators=(",", ":")), encoding="utf-8")

        rust_src = scratch / "generated.rs"
        py_src = scratch / "generated.py"
        ts_src = scratch / "generated.js"
        java_src = scratch / "QuotientCheck.java"
        gleam_src = scratch / "generated.gleam"

        render_target(gen_bin, expected_path, input_path, rust_src, "rust")
        render_target(gen_bin, expected_path, input_path, py_src, "python")
        render_target(
            gen_bin,
            expected_path,
            input_path,
            ts_src,
            "typescript",
            ["--runtime", str(ROOT / "packages/typescript/adapter/src/index")],
        )
        render_target(
            gen_bin,
            expected_path,
            input_path,
            java_src,
            "java",
            ["--java-package", "quotient", "--java-class", "QuotientCheck"],
        )
        render_target(gen_bin, expected_path, input_path, gleam_src, "gleam")

        verify_python(py_src)
        verify_typescript(ts_src, scratch)
        verify_java(java_src, scratch)
        verify_rust(rust_src, scratch)
        verify_gleam(
            gleam_src,
            scratch,
            expected_path.read_text(encoding="utf-8"),
            input_path.read_text(encoding="utf-8"),
        )

    print(
        json.dumps(
            {
                "status": "passed",
                "targets": ["rust", "python", "typescript", "java", "gleam"],
                "public_surface_count": len(PUBLIC_IDS),
                "anonymous_suppressed_count": len(ANON_IDS),
            },
            sort_keys=True,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
