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

import necoherence.type_signatures as ts
from necoherence.signature_values import ValueFailure
from neco_quotient_certificate import (
    Condition,
    Matched,
    Mismatched,
    PrerequisiteEstablished,
    ProjectionDifferent,
    ProjectionMatched,
    UncheckedBySource,
)

NON_BMP_MANIFEST = {
    "definitions": ["d\uE000", "d\U00010000", 'd"x\\y'],
    "entrypoints": ["e\U00010000", "e\uE000"],
    "public_types": ["p\U00010000", "p\uE000"],
    "types": ["t\uE000", "t\U00010000", "t\n"],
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


def build_synthetic_exchange(
    *,
    revision: str = "1",
    beta_max: str = "100",
) -> tuple[dict, dict]:
    profile_ref = {
        "identity": "demand-e2e-profile",
        "revision": "1",
        "content_digest": "a" * 64,
    }
    source_id = {
        "repository": "demand-e2e",
        "revision": "1",
        "path": "synthetic.kdl",
        "content_digest": "b" * 64,
    }
    plain_str = {
        "format": None,
        "lengths": [],
        "wrapper": None,
        "const_value": None,
        "enum_values": None,
        "examples": [],
        "default_value": None,
    }
    library = {
        "schema": "ncoh-type-signatures@1",
        "identity": "demand.e2e",
        "revision": revision,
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
            "tag": None,
        },
        "sources": [source_id],
        "provenance": [],
        "groups": [
            {
                "id": "all",
                "members": ["def_alpha", "def_beta", "def_op", "def_sym"],
            }
        ],
        "annotations": [],
        "nodes": [
            {
                "id": "anon_str",
                "shape": {"tag": "String", "value": plain_str},
            },
            {
                "id": "anon_int",
                "shape": {
                    "tag": "Integer",
                    "value": {
                        "domain": "integer",
                        "minimum": "0",
                        "maximum": beta_max,
                        "const_value": None,
                        "enum_values": None,
                        "default_value": None,
                    },
                },
            },
            {
                "id": "pub_alpha",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "alpha",
                                "slot": {"type_id": "anon_str", "required": True, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "pub_beta",
                "shape": {
                    "tag": "Product",
                    "value": {
                        "fields": [
                            {
                                "wire_name": "count",
                                "slot": {"type_id": "anon_int", "required": True, "nullable": False},
                            }
                        ],
                        "extras": {"tag": "Reject"},
                    },
                },
            },
            {
                "id": "pub_gamma",
                "shape": {
                    "tag": "String",
                    "value": {
                        "format": None,
                        "lengths": [{"unit": {"tag": "UnicodeScalars"}, "minimum": "1", "maximum": "16"}],
                        "wrapper": None,
                        "const_value": None,
                        "enum_values": None,
                        "examples": [],
                        "default_value": None,
                    },
                },
            },
        ],
        "definitions": [
            {
                "id": "def_alpha",
                "wire_identity": "AlphaRecord",
                "shape": {"tag": "Value", "value": "pub_alpha"},
            },
            {
                "id": "def_beta",
                "wire_identity": "BetaRecord",
                "shape": {"tag": "Value", "value": "pub_beta"},
            },
            {
                "id": "def_op",
                "wire_identity": "FetchGamma",
                "shape": {
                    "tag": "Operation",
                    "value": {
                        "effect": {"tag": "DataOnly"},
                        "inputs": [
                            {
                                "id": "req",
                                "contract": {"type_id": "pub_alpha", "required": True, "nullable": False},
                            }
                        ],
                        "outcomes": [
                            {
                                "id": "ok",
                                "form": {"tag": "Success"},
                                "cause": {
                                    "tag": "ValueContract",
                                    "fields": {"origin": {"source": source_id, "locator": ["root"]}},
                                },
                                "value_ports": [
                                    {
                                        "id": "body",
                                        "contract": {"type_id": "pub_gamma", "required": True, "nullable": False},
                                    }
                                ],
                                "produced_resources": [],
                            }
                        ],
                    },
                },
            },
            {
                "id": "def_sym",
                "wire_identity": "TagSym",
                "shape": {"tag": "Symbol", "value": "v1"},
            },
        ],
    }
    entrypoints = [
        {"identity": "ep_alpha", "definition": "def_alpha"},
        {"identity": "ep_beta", "definition": "def_beta"},
        {"identity": "ep_op", "definition": "def_op"},
    ]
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
    demand_path: Path | None = None,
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
    if demand_path is not None:
        argv.extend(["--demand", str(demand_path)])
    if extra:
        argv.extend(extra)
    run_cmd(argv, cwd=ROOT)
    return output_path.read_text(encoding="utf-8")


def verify_cli_errors(
    gen_bin: str,
    expected_path: Path,
    input_path: Path,
    comp_expected_path: Path,
    comp_input_path: Path,
    scratch: Path,
) -> None:
    out_path = scratch / "cli_err_out.rs"
    missing_res = run_cmd(
        [
            gen_bin,
            "--target",
            "rust",
            "--expected",
            str(expected_path),
            "--input",
            str(input_path),
            "--output",
            str(out_path),
            "--demand",
            str(scratch / "missing_demand.json"),
        ],
        cwd=ROOT,
        expect_ok=False,
    )
    assert missing_res.returncode != 0
    payload = json.loads(missing_res.stderr)
    assert payload == {
        "result": "failed",
        "failure": {"kind": "request", "reason": "demand_file"},
    }, payload

    cases = [
        ("bad_json.json", "{not json", {"kind": "request", "reason": "demand_json"}),
        ("unknown_key.json", '{"extra":[]}', {"kind": "request", "reason": "demand_json"}),
        (
            "unknown_type.json",
            '{"types":["no_such_type"]}',
            {"kind": "invalid_demand", "reason": "unknown_type", "target": "no_such_type"},
        ),
        (
            "non_public.json",
            '{"types":["anon_str"]}',
            {"kind": "invalid_demand", "reason": "non_public_type", "target": "anon_str"},
        ),
        (
            "unknown_def.json",
            '{"definitions":["no_such_def"]}',
            {"kind": "invalid_demand", "reason": "unknown_definition", "target": "no_such_def"},
        ),
        (
            "unknown_goal.json",
            '{"goals":["no_such_goal"]}',
            {"kind": "invalid_demand", "reason": "unknown_goal", "target": "no_such_goal"},
        ),
    ]
    for filename, text, expected_payload in cases:
        dpath = scratch / filename
        dpath.write_text(text, encoding="utf-8")
        res = run_cmd(
            [
                gen_bin,
                "--target",
                "rust",
                "--expected",
                str(expected_path),
                "--input",
                str(input_path),
                "--output",
                str(out_path),
                "--demand",
                str(dpath),
            ],
            cwd=ROOT,
            expect_ok=False,
        )
        assert res.returncode != 0, filename
        actual = json.loads(res.stderr)
        assert actual == {"result": "failed", "failure": expected_payload}, (
            filename,
            actual,
            expected_payload,
        )

    comp_incomplete = scratch / "comp_incomplete.json"
    comp_incomplete.write_text('{"types":["truth","unit"]}', encoding="utf-8")
    comp_res = run_cmd(
        [
            gen_bin,
            "--target",
            "rust",
            "--expected",
            str(comp_expected_path),
            "--input",
            str(comp_input_path),
            "--output",
            str(out_path),
            "--demand",
            str(comp_incomplete),
        ],
        cwd=ROOT,
        expect_ok=False,
    )
    assert comp_res.returncode != 0
    comp_actual = json.loads(comp_res.stderr)
    assert comp_actual == {
        "result": "failed",
        "failure": {
            "kind": "invalid_demand",
            "reason": "composition_scope_incomplete",
            "target": "operation",
        },
    }, comp_actual


def load_py_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def verify_python(
    s1_path: Path,
    s2_path: Path,
    full_path: Path,
    empty_path: Path,
    comp_path: Path,
    expected_a: dict,
    exchange_a: dict,
    expected_diff_graph: dict,
    exchange_diff_graph: dict,
    expected_diff_rev: dict,
    exchange_diff_rev: dict,
    comp_expected_text: str,
    comp_exchange_text: str,
) -> str:
    py_non_bmp = ts.materialized_scope_digest(
        ts.MaterializationManifest(
            definitions=tuple(NON_BMP_MANIFEST["definitions"]),
            entrypoints=tuple(NON_BMP_MANIFEST["entrypoints"]),
            public_types=tuple(NON_BMP_MANIFEST["public_types"]),
            types=tuple(NON_BMP_MANIFEST["types"]),
        )
    )
    assert len(py_non_bmp) == 64

    exp_a = ts.decode_expected_signature_basis(json.dumps(expected_a))
    checked_a = ts.admit_signature_generation(exp_a, json.dumps(exchange_a))
    exp_dg = ts.decode_expected_signature_basis(json.dumps(expected_diff_graph))
    checked_dg = ts.admit_signature_generation(exp_dg, json.dumps(exchange_diff_graph))
    exp_dr = ts.decode_expected_signature_basis(json.dumps(expected_diff_rev))
    checked_dr = ts.admit_signature_generation(exp_dr, json.dumps(exchange_diff_rev))
    checked_comp = ts.admit_signature_generation(
        ts.decode_expected_signature_basis(comp_expected_text), comp_exchange_text
    )

    m1 = load_py_module("gen_demand_py_s1", s1_path)
    m2 = load_py_module("gen_demand_py_s2", s2_path)
    mf = load_py_module("gen_demand_py_full", full_path)
    me = load_py_module("gen_demand_py_empty", empty_path)
    mc = load_py_module("gen_demand_py_comp", comp_path)

    rt1 = m1.initialize(checked_a)
    rt2 = m2.initialize(checked_a)
    rtf = mf.initialize(checked_a)
    rte = me.initialize(checked_a)
    rtc = mc.initialize(checked_comp)

    assert set(rt1.codecs.keys()) == {"pub_alpha"}
    assert set(m1.TYPE_NAMES.keys()) == {"pub_alpha"}
    assert set(rt1.entrypoints.keys()) == {"ep_alpha"}
    assert set(rtf.entrypoints.keys()) == {"ep_alpha", "ep_beta", "ep_op"}
    assert set(rt2.codecs.keys()) == {"pub_alpha", "pub_beta"}
    assert set(rtf.codecs.keys()) == {"pub_alpha", "pub_beta", "pub_gamma"}
    s1_stub = s1_path.with_suffix(".pyi").read_text(encoding="utf-8")
    assert "pub_beta" not in s1_stub
    assert "pub_gamma" not in s1_stub
    assert "FetchGamma" not in s1_stub
    assert "TagSym" not in s1_stub

    dec1, enc1 = rt1.codecs["pub_alpha"]
    decf, encf = rtf.codecs["pub_alpha"]
    assert enc1(dec1({"alpha": "hello"})) == {"alpha": "hello"}
    assert encf(decf({"alpha": "hello"})) == {"alpha": "hello"}
    for fn in (dec1, decf):
        try:
            fn({"alpha": 123})
            raise AssertionError("pub_alpha accepted int")
        except ValueFailure:
            pass

    lu_a1 = rt1.lookup_type("pub_alpha")
    assert isinstance(lu_a1, ts.Materialized)
    lu_b1 = rt1.lookup_type("pub_beta")
    assert isinstance(lu_b1, ts.NotMaterialized)
    assert lu_b1.target_ref == "pub_beta" and lu_b1.materialized_scope_digest == m1.MATERIALIZED_SCOPE_DIGEST
    lu_g1 = rt1.lookup_type("pub_gamma")
    assert isinstance(lu_g1, ts.NotMaterialized)
    lu_u1 = rt1.lookup_type("no_such_type")
    assert isinstance(lu_u1, ts.UnknownTarget) and lu_u1.target_ref == "no_such_type"

    lu_b2 = rt2.lookup_type("pub_beta")
    assert isinstance(lu_b2, ts.Materialized)
    lu_g2 = rt2.lookup_type("pub_gamma")
    assert isinstance(lu_g2, ts.NotMaterialized) and lu_g2.materialized_scope_digest == m2.MATERIALIZED_SCOPE_DIGEST

    d_a1 = m1.lookup_definition("def_alpha")
    assert isinstance(d_a1, ts.Materialized) and d_a1.value == ts.MaterializedDefinition("def_alpha", "AlphaRecord", "Value")
    d_b1 = m1.lookup_definition("def_beta")
    assert isinstance(d_b1, ts.NotMaterialized) and d_b1.materialized_scope_digest == m1.MATERIALIZED_SCOPE_DIGEST
    d_o1 = m1.lookup_definition("def_op")
    assert isinstance(d_o1, ts.NotMaterialized)
    d_u1 = m1.lookup_definition("no_such_def")
    assert isinstance(d_u1, ts.UnknownTarget) and d_u1.target_ref == "no_such_def"
    assert isinstance(m2.lookup_definition("def_beta"), ts.Materialized)
    assert isinstance(m2.lookup_definition("def_op"), ts.NotMaterialized)

    rt1.validate_value("pub_beta", {"count": 42})
    try:
        rt1.validate_value("pub_beta", {"count": 999})
        raise AssertionError("validate_value accepted out-of-range count")
    except ValueFailure:
        pass

    req_s1 = m1.materialization_requirement()
    req_s2 = m2.materialization_requirement()
    assert req_s1.basis["graph_sha256"] == req_s2.basis["graph_sha256"]
    assert req_s1.materialized_scope_digest != req_s2.materialized_scope_digest

    try:
        ts.MaterializationManifest.canonical("abc", (), (), ())
        raise AssertionError("canonical accepted bare str")
    except TypeError:
        pass
    try:
        getattr(ts, "MaterializationManifest")((123,), (), (), ())
        raise AssertionError("MaterializationManifest accepted non-str element")
    except TypeError:
        pass

    admitted = m1.initialize_with_requirement(checked_a, req_s1)
    assert admitted.requirement == req_s1

    unsorted_s2 = ts.MaterializationManifest(
        definitions=("def_beta", "def_alpha", "def_beta"),
        entrypoints=("ep_beta", "ep_alpha", "ep_beta"),
        public_types=("pub_beta", "pub_alpha", "pub_beta"),
        types=("pub_beta", "pub_alpha", "anon_str", "anon_int", "pub_beta"),
    )
    admitted_unsorted = ts.admit_materialization_requirement(checked_a, req_s2, unsorted_s2, req_s2)
    assert admitted_unsorted.manifest == m2.MATERIALIZATION_MANIFEST

    assert me.MATERIALIZATION_MANIFEST == ts.MaterializationManifest((), (), (), ())
    assert set(rte.codecs.keys()) == set()
    admitted_empty = me.initialize_with_requirement(checked_a, me.materialization_requirement())
    assert admitted_empty.manifest == ts.MaterializationManifest((), (), (), ())
    lu_empty_alpha = rte.lookup_type("pub_alpha")
    assert isinstance(lu_empty_alpha, ts.NotMaterialized)
    assert lu_empty_alpha.materialized_scope_digest == me.MATERIALIZED_SCOPE_DIGEST
    assert isinstance(rte.lookup_type("no_such_type"), ts.UnknownTarget)
    assert isinstance(me.lookup_definition("def_alpha"), ts.NotMaterialized)
    rte.validate_value("pub_alpha", {"alpha": "ok"})
    try:
        rte.validate_value("pub_alpha", {"alpha": 123})
        raise AssertionError("empty demand validate_value accepted invalid pub_alpha")
    except ValueFailure:
        pass

    admitted_comp = mc.initialize_with_requirement(checked_comp, mc.materialization_requirement())
    assert admitted_comp.requirement == mc.materialization_requirement()
    d_comp_op = mc.lookup_definition("operation")
    assert isinstance(d_comp_op, ts.Materialized) and d_comp_op.value.kind == "Operation"
    d_comp_val = mc.lookup_definition("value")
    assert isinstance(d_comp_val, ts.NotMaterialized)
    assert d_comp_val.materialized_scope_digest == mc.MATERIALIZED_SCOPE_DIGEST
    assert isinstance(mc.lookup_definition("no_such"), ts.UnknownTarget)
    assert isinstance(rtc.lookup_type("truth"), ts.Materialized)
    assert isinstance(rtc.lookup_type("unit"), ts.Materialized)

    req_diff_rev = ts.MaterializationRequirement(
        basis=dict(req_s1.basis, library_revision="2"),
        materialized_scope_digest=req_s1.materialized_scope_digest,
    )
    try:
        m1.initialize_with_requirement(checked_a, req_diff_rev)
        raise AssertionError("source mismatch accepted")
    except ts.MaterializationRequirementMismatch as err:
        assert isinstance(err.mismatch.status_at(Condition.SOURCE), Mismatched)
        assert isinstance(err.mismatch.status_at(Condition.COORDINATE), UncheckedBySource)

    try:
        m1.initialize_with_requirement(checked_a, req_s2)
        raise AssertionError("coordinate scope mismatch accepted")
    except ts.MaterializationRequirementMismatch as err:
        assert isinstance(err.mismatch.status_at(Condition.SOURCE), Matched)
        assert isinstance(err.mismatch.status_at(Condition.COORDINATE), Mismatched)

    req_diff_graph_same_scope = ts.MaterializationRequirement(
        basis=dict(req_s1.basis, graph_sha256="f" * 64),
        materialized_scope_digest=req_s1.materialized_scope_digest,
    )
    try:
        m1.initialize_with_requirement(checked_a, req_diff_graph_same_scope)
        raise AssertionError("coordinate graph mismatch accepted")
    except ts.MaterializationRequirementMismatch as err:
        assert isinstance(err.mismatch.status_at(Condition.SOURCE), Matched)
        assert isinstance(err.mismatch.status_at(Condition.COORDINATE), Mismatched)

    try:
        ts.admit_materialization_requirement(checked_a, req_s1, m2.MATERIALIZATION_MANIFEST, req_s1)
        raise AssertionError("tampered manifest accepted")
    except ts.MaterializationRequirementMismatch as err:
        assert isinstance(err.mismatch.status_at(Condition.SOURCE), Matched)
        assert isinstance(err.mismatch.status_at(Condition.COORDINATE), Matched)
        assert isinstance(err.mismatch.status_at(Condition.DIGEST), Mismatched)
        assert isinstance(err.mismatch.checks.decode, PrerequisiteEstablished)
        digests = err.mismatch.checks.decode.children
        assert isinstance(digests["materialized_scope"], ProjectionDifferent)
        assert isinstance(digests["graph"], ProjectionMatched)
        assert isinstance(digests["basis"], ProjectionMatched)

    try:
        m1.initialize_with_requirement(checked_dg, req_s1)
        raise AssertionError("diff graph checked accepted")
    except ts.MaterializationRequirementMismatch as err:
        assert isinstance(err.mismatch.status_at(Condition.DIGEST), Mismatched)
        assert isinstance(err.mismatch.checks.decode, PrerequisiteEstablished)
        digests = err.mismatch.checks.decode.children
        assert isinstance(digests["graph"], ProjectionDifferent)
        assert isinstance(digests["basis"], ProjectionDifferent)
        assert isinstance(digests["materialized_scope"], ProjectionMatched)

    try:
        m1.initialize_with_requirement(checked_dr, req_s1)
        raise AssertionError("same graph diff rev checked accepted")
    except ts.MaterializationRequirementMismatch as err:
        assert isinstance(err.mismatch.status_at(Condition.DIGEST), Mismatched)
        assert isinstance(err.mismatch.checks.decode, PrerequisiteEstablished)
        digests = err.mismatch.checks.decode.children
        assert isinstance(digests["graph"], ProjectionMatched)
        assert isinstance(digests["basis"], ProjectionDifferent)
        assert isinstance(digests["materialized_scope"], ProjectionMatched)

    return py_non_bmp


def verify_typescript(
    s1_path: Path,
    s2_path: Path,
    full_path: Path,
    empty_path: Path,
    comp_path: Path,
    scratch: Path,
    expected_a: str,
    exchange_a: str,
    expected_dg: str,
    exchange_dg: str,
    expected_dr: str,
    exchange_dr: str,
    comp_expected: str,
    comp_exchange: str,
    expected_non_bmp_digest: str,
) -> None:
    ts_dir = scratch / "ts"
    ts_dir.mkdir()
    (ts_dir / "package.json").write_text('{"type":"module"}\n', encoding="utf-8")
    g1 = ts_dir / "gen_s1.js"
    g2 = ts_dir / "gen_s2.js"
    gf = ts_dir / "gen_full.js"
    ge = ts_dir / "gen_empty.js"
    gc = ts_dir / "gen_comp.js"
    for src, dst in ((s1_path, g1), (s2_path, g2), (full_path, gf), (empty_path, ge), (comp_path, gc)):
        shutil.copyfile(src, dst)
        shutil.copyfile(src.with_suffix(".d.ts"), dst.with_suffix(".d.ts"))
    ts_pkg = ROOT / "packages/typescript/adapter"
    tsc = ts_pkg / "node_modules/.bin/tsc"

    consumer = ts_dir / "consumer.ts"
    consumer.write_text(
        f"""
import * as G1 from "./gen_s1.js";
import * as G2 from "./gen_s2.js";
import * as GF from "./gen_full.js";
import * as GE from "./gen_empty.js";
import * as GC from "./gen_comp.js";
import {{ semanticSignatures as S, semanticValues as V }} from "{ts_pkg / 'src/index'}";

const nonBmpDigest = S.materializedScopeDigest({json.dumps(NON_BMP_MANIFEST, ensure_ascii=False)});
if (nonBmpDigest !== {json.dumps(expected_non_bmp_digest)}) {{
  throw new Error(`TS non-BMP digest mismatch: ${{nonBmpDigest}}`);
}}

const keys1 = Object.keys(G1);
if (keys1.some(k => k.includes("pub_beta") || k.includes("pub_gamma") || k.includes("def_beta") || k.includes("def_op") || k.includes("def_sym") || k.includes("FetchGamma") || k.includes("TagSym"))) {{
  throw new Error(`TS S1 leaked unmaterialized export: ${{keys1.join(",")}}`);
}}

function admitChecked(expectedJson: string, exchangeJson: string): S.CheckedSignatureGeneration {{
  const expected = JSON.parse(expectedJson) as S.ExpectedSignatureBasis;
  const admitted = S.admitSignatureGeneration(expected, exchangeJson);
  if (admitted.tag !== "Admitted") throw new Error(`admit failed: ${{JSON.stringify(admitted.failure)}}`);
  return admitted.checked;
}}

const checkedA = admitChecked({json.dumps(expected_a)}, {json.dumps(exchange_a)});
const checkedDg = admitChecked({json.dumps(expected_dg)}, {json.dumps(exchange_dg)});
const checkedDr = admitChecked({json.dumps(expected_dr)}, {json.dumps(exchange_dr)});
const checkedComp = admitChecked({json.dumps(comp_expected)}, {json.dumps(comp_exchange)});

const init1 = G1.initialize(checkedA);
if (init1.tag !== "Initialized") throw new Error("G1.initialize failed");
const rt1 = init1.runtime;
const init2 = G2.initialize(checkedA);
if (init2.tag !== "Initialized") throw new Error("G2.initialize failed");
const rt2 = init2.runtime;
const initF = GF.initialize(checkedA);
if (initF.tag !== "Initialized") throw new Error("GF.initialize failed");
const rtF = initF.runtime;
const initE = GE.initialize(checkedA);
if (initE.tag !== "Initialized") throw new Error("GE.initialize failed");
const rtE = initE.runtime;
const initC = GC.initialize(checkedComp);
if (initC.tag !== "Initialized") throw new Error("GC.initialize failed");
const rtC = initC.runtime;

if (V.encodeExact(rt1.encode("pub_alpha", rt1.decode("pub_alpha", V.parseExact('{{"alpha":"hello"}}')))) !== '{{"alpha":"hello"}}') throw new Error("s1 alpha roundtrip");
if (V.encodeExact(rtF.encode("pub_alpha", rtF.decode("pub_alpha", V.parseExact('{{"alpha":"hello"}}')))) !== '{{"alpha":"hello"}}') throw new Error("full alpha roundtrip");

const luA1 = rt1.lookupType("pub_alpha");
if (luA1.tag !== "Materialized") throw new Error("pub_alpha not materialized");
const luB1 = rt1.lookupType("pub_beta");
if (luB1.tag !== "NotMaterialized" || luB1.target_ref !== "pub_beta" || luB1.materialized_scope_digest !== G1.materializedScopeDigest) throw new Error("pub_beta lookup");
const luG1 = rt1.lookupType("pub_gamma");
if (luG1.tag !== "NotMaterialized") throw new Error("pub_gamma lookup");
const luU1 = rt1.lookupType("no_such_type");
if (luU1.tag !== "UnknownTarget" || luU1.target_ref !== "no_such_type") throw new Error("unknown type lookup");

if (rt2.lookupType("pub_beta").tag !== "Materialized") throw new Error("s2 pub_beta not materialized");
const luG2 = rt2.lookupType("pub_gamma");
if (luG2.tag !== "NotMaterialized" || luG2.materialized_scope_digest !== G2.materializedScopeDigest) throw new Error("s2 pub_gamma");

const dA1 = G1.lookupDefinition("def_alpha");
if (dA1.tag !== "Materialized" || dA1.value.definition_id !== "def_alpha" || dA1.value.kind !== "Value") throw new Error("def_alpha lookup");
if (G1.lookupDefinition("def_beta").tag !== "NotMaterialized") throw new Error("def_beta lookup");
if (G1.lookupDefinition("def_op").tag !== "NotMaterialized") throw new Error("def_op lookup");
if (G1.lookupDefinition("no_such_def").tag !== "UnknownTarget") throw new Error("unknown def lookup");
if (G2.lookupDefinition("def_beta").tag !== "Materialized") throw new Error("s2 def_beta");
if (G2.lookupDefinition("def_op").tag !== "NotMaterialized") throw new Error("s2 def_op");

rt1.validateValue("pub_beta", V.parseExact('{{"count":42}}'));
let badRejected = false;
try {{ rt1.validateValue("pub_beta", V.parseExact('{{"count":999}}')); }} catch {{ badRejected = true; }}
if (!badRejected) throw new Error("validateValue accepted invalid pub_beta");

const reqS1 = G1.materializationRequirement;
const reqS2 = G2.materializationRequirement;
if (reqS1.basis.graph_sha256 !== reqS2.basis.graph_sha256) throw new Error("graph sha must match");
if (reqS1.materialized_scope_digest === reqS2.materialized_scope_digest) throw new Error("scope digest must differ");

let extraBasisRejected = false;
try {{ S.canonicalBasisDigest({{ ...reqS1.basis, extra: 1 }} as any); }} catch {{ extraBasisRejected = true; }}
if (!extraBasisRejected) throw new Error("canonicalBasisDigest accepted extra field");

let badManifestRejected = false;
try {{ S.materializedScopeDigest({{ definitions: [123], entrypoints: [], public_types: [], types: [] }} as any); }} catch {{ badManifestRejected = true; }}
if (!badManifestRejected) throw new Error("materializedScopeDigest accepted non-string element");

let badReqDigestRejected = false;
try {{ S.admitMaterializationRequirement(checkedA, {{ basis: reqS1.basis, materialized_scope_digest: 123 }} as any, G1.materializationManifest, reqS1); }} catch {{ badReqDigestRejected = true; }}
if (!badReqDigestRejected) throw new Error("admitMaterializationRequirement accepted non-string scope digest");

let badReqExtraRejected = false;
try {{ S.admitMaterializationRequirement(checkedA, {{ ...reqS1, extra: 1 }} as any, G1.materializationManifest, reqS1); }} catch {{ badReqExtraRejected = true; }}
if (!badReqExtraRejected) throw new Error("admitMaterializationRequirement accepted extra field on requirement");

const mutableExpected = {{
  basis: structuredClone(reqS1.basis),
  materialized_scope_digest: reqS1.materialized_scope_digest,
}};
const okRes = G1.initializeWithRequirement(checkedA, mutableExpected);
if (okRes.tag !== "Admitted") throw new Error("expected Admitted");
(mutableExpected.basis as {{ graph_sha256: string }}).graph_sha256 = "0".repeat(64);
(mutableExpected as {{ materialized_scope_digest: string }}).materialized_scope_digest = "0".repeat(64);
if (okRes.checked.requirement.basis.graph_sha256 !== reqS1.basis.graph_sha256) throw new Error("requirement basis mutated after admission");
if (okRes.checked.requirement.materialized_scope_digest !== reqS1.materialized_scope_digest) throw new Error("requirement digest mutated after admission");
if (okRes.checked.admission.expected.coordinate.materialized_scope_digest !== reqS1.materialized_scope_digest) throw new Error("admission coordinate mutated after admission");

const unsortedS2: S.MaterializationManifest = {{
  definitions: ["def_beta", "def_alpha", "def_beta"],
  entrypoints: ["ep_beta", "ep_alpha", "ep_beta"],
  public_types: ["pub_beta", "pub_alpha", "pub_beta"],
  types: ["pub_beta", "pub_alpha", "anon_str", "anon_int", "pub_beta"],
}};
const okUnsorted = S.admitMaterializationRequirement(checkedA, reqS2, unsortedS2, reqS2);
if (okUnsorted.tag !== "Admitted" || JSON.stringify(okUnsorted.checked.manifest) !== JSON.stringify(G2.materializationManifest)) {{
  throw new Error("unsorted manifest not canonicalized in TS");
}}

if (GE.materializationManifest.types.length !== 0 || GE.materializationManifest.definitions.length !== 0 || GE.materializationManifest.entrypoints.length !== 0 || GE.materializationManifest.public_types.length !== 0) {{
  throw new Error("empty manifest must be empty");
}}
if (GE.initializeWithRequirement(checkedA, GE.materializationRequirement).tag !== "Admitted") throw new Error("empty admit failed");
const luEmptyA = rtE.lookupType("pub_alpha");
if (luEmptyA.tag !== "NotMaterialized" || luEmptyA.materialized_scope_digest !== GE.materializedScopeDigest) throw new Error("empty lookup pub_alpha");
if (rtE.lookupType("no_such_type").tag !== "UnknownTarget") throw new Error("empty lookup unknown");
if (GE.lookupDefinition("def_alpha").tag !== "NotMaterialized") throw new Error("empty lookup def_alpha");
rtE.validateValue("pub_alpha", V.parseExact('{{"alpha":"ok"}}'));
let emptyBadRejected = false;
try {{ rtE.validateValue("pub_alpha", V.parseExact('{{"alpha":123}}')); }} catch {{ emptyBadRejected = true; }}
if (!emptyBadRejected) throw new Error("empty validateValue accepted invalid pub_alpha");

if (GC.initializeWithRequirement(checkedComp, GC.materializationRequirement).tag !== "Admitted") throw new Error("comp admit failed");
const compOp = GC.lookupDefinition("operation");
if (compOp.tag !== "Materialized" || compOp.value.kind !== "Operation") throw new Error("comp lookup operation");
const compVal = GC.lookupDefinition("value");
if (compVal.tag !== "NotMaterialized" || compVal.materialized_scope_digest !== GC.materializedScopeDigest) throw new Error("comp lookup value");
if (GC.lookupDefinition("no_such").tag !== "UnknownTarget") throw new Error("comp lookup unknown");
if (rtC.lookupType("truth").tag !== "Materialized") throw new Error("comp lookup truth");
if (rtC.lookupType("unit").tag !== "Materialized") throw new Error("comp lookup unit");

const reqDiffRev: S.MaterializationRequirement = {{
  basis: {{ ...reqS1.basis, library_revision: "2" }},
  materialized_scope_digest: reqS1.materialized_scope_digest,
}};
const errSource = G1.initializeWithRequirement(checkedA, reqDiffRev);
if (errSource.tag !== "Mismatch" || errSource.mismatch.mismatch.statusAt("source").kind !== "mismatched" || errSource.mismatch.mismatch.statusAt("coordinate").kind !== "unchecked_by_source") {{
  throw new Error("source mismatch check failed");
}}

const errCoordScope = G1.initializeWithRequirement(checkedA, reqS2);
if (errCoordScope.tag !== "Mismatch" || errCoordScope.mismatch.mismatch.statusAt("source").kind !== "matched" || errCoordScope.mismatch.mismatch.statusAt("coordinate").kind !== "mismatched") {{
  throw new Error("coord scope mismatch check failed");
}}

const reqDiffGraphSameScope: S.MaterializationRequirement = {{
  basis: {{ ...reqS1.basis, graph_sha256: "f".repeat(64) }},
  materialized_scope_digest: reqS1.materialized_scope_digest,
}};
const errCoordGraph = G1.initializeWithRequirement(checkedA, reqDiffGraphSameScope);
if (errCoordGraph.tag !== "Mismatch" || errCoordGraph.mismatch.mismatch.statusAt("source").kind !== "matched" || errCoordGraph.mismatch.mismatch.statusAt("coordinate").kind !== "mismatched") {{
  throw new Error("coord graph mismatch check failed");
}}

const errTampered = S.admitMaterializationRequirement(checkedA, reqS1, G2.materializationManifest, reqS1);
if (errTampered.tag !== "Mismatch" || errTampered.mismatch.mismatch.statusAt("digest").kind !== "mismatched") throw new Error("tampered manifest accepted");
const td = errTampered.mismatch.mismatch.checks.decode;
if (td.kind !== "established" || td.children.get("materialized_scope")?.kind !== "different" || td.children.get("graph")?.kind !== "matched" || td.children.get("basis")?.kind !== "matched") {{
  throw new Error("tampered manifest digest breakdown wrong");
}}

const errDg = G1.initializeWithRequirement(checkedDg, reqS1);
if (errDg.tag !== "Mismatch" || errDg.mismatch.mismatch.statusAt("digest").kind !== "mismatched") throw new Error("diff graph checked accepted");
const dgd = errDg.mismatch.mismatch.checks.decode;
if (dgd.kind !== "established" || dgd.children.get("graph")?.kind !== "different" || dgd.children.get("basis")?.kind !== "different" || dgd.children.get("materialized_scope")?.kind !== "matched") {{
  throw new Error("diff graph digest breakdown wrong");
}}

const errDr = G1.initializeWithRequirement(checkedDr, reqS1);
if (errDr.tag !== "Mismatch" || errDr.mismatch.mismatch.statusAt("digest").kind !== "mismatched") throw new Error("same graph diff rev accepted");
const drd = errDr.mismatch.mismatch.checks.decode;
if (drd.kind !== "established" || drd.children.get("graph")?.kind !== "matched" || drd.children.get("basis")?.kind !== "different" || drd.children.get("materialized_scope")?.kind !== "matched") {{
  throw new Error("same graph diff rev digest breakdown wrong");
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
                },
                "files": [
                    str(g1.with_suffix(".d.ts")),
                    str(g2.with_suffix(".d.ts")),
                    str(gf.with_suffix(".d.ts")),
                    str(ge.with_suffix(".d.ts")),
                    str(gc.with_suffix(".d.ts")),
                    str(consumer),
                ],
            }
        ),
        encoding="utf-8",
    )
    run_cmd([str(tsc), "-p", str(tsconfig)], cwd=ts_pkg)
    run_cmd(["node", "--import", "tsx", str(consumer)], cwd=ts_pkg)

    gf_dts_text = gf.with_suffix(".d.ts").read_text(encoding="utf-8")
    beta_match = re.search(r"export (?:interface|type) (Type_pub_beta_[0-9]+)", gf_dts_text)
    assert beta_match is not None
    beta_ts_name = beta_match.group(1)
    sym_match = re.search(r'export declare const (N_[0-9a-f]+): "v1";', gf_dts_text)
    assert sym_match is not None
    sym_ts_name = sym_match.group(1)
    assert sym_ts_name not in g1.with_suffix(".d.ts").read_text(encoding="utf-8")
    for label, source_text, expected_sym in (
        ("beta", f'import {{ {beta_ts_name} }} from "./gen_s1.js";\nexport type X = {beta_ts_name};\n', beta_ts_name),
        ("sym", f'import {{ {sym_ts_name} }} from "./gen_s1.js";\nexport const x = {sym_ts_name};\n', sym_ts_name),
        (
            "sealed_forge",
            f'import {{ semanticSignatures as S }} from "{ts_pkg / "src/index"}";\n'
            'declare const r: S.MaterializationRequirement;\n'
            'declare const a: S.MaterializationAdmission;\n'
            'declare const m: S.MaterializationManifest;\n'
            'export const forged: S.CheckedMaterializationScope = { requirement: r, admission: a, manifest: m };\n',
            "CheckedMaterializationScope",
        ),
        (
            "sealed_ctor",
            f'import {{ semanticSignatures as S }} from "{ts_pkg / "src/index"}";\n'
            'export const forged = new (S.CheckedMaterializationScope as typeof S.CheckedMaterializationScope)();\n',
            "CheckedMaterializationScope",
        ),
    ):
        neg = ts_dir / f"negative_{label}.ts"
        neg.write_text(source_text, encoding="utf-8")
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
                    "files": [str(g1.with_suffix(".d.ts")), str(neg)],
                }
            ),
            encoding="utf-8",
        )
        res = run_cmd([str(tsc), "-p", str(neg_cfg)], cwd=ts_pkg, expect_ok=False)
        if res.returncode == 0:
            raise RuntimeError(f"TypeScript negative check unexpectedly compiled {expected_sym}")
        diag = res.stdout + res.stderr
        if expected_sym not in diag:
            raise RuntimeError(f"TypeScript negative diagnostic did not mention {expected_sym}:\n{diag}")


def java_string_literal(text: str) -> str:
    return json.dumps(text, ensure_ascii=True)


def verify_java(
    s1_path: Path,
    s2_path: Path,
    full_path: Path,
    empty_path: Path,
    comp_path: Path,
    scratch: Path,
    expected_a: str,
    exchange_a: str,
    expected_dg: str,
    exchange_dg: str,
    expected_dr: str,
    exchange_dr: str,
    comp_expected: str,
    comp_exchange: str,
    expected_non_bmp_digest: str,
) -> None:
    java_dir = scratch / "java"
    src_dir = java_dir / "src" / "demand"
    out_dir = java_dir / "classes"
    src_dir.mkdir(parents=True)
    out_dir.mkdir(parents=True)
    shutil.copyfile(s1_path, src_dir / "DemandS1.java")
    shutil.copyfile(s2_path, src_dir / "DemandS2.java")
    shutil.copyfile(full_path, src_dir / "DemandFull.java")
    shutil.copyfile(empty_path, src_dir / "DemandEmpty.java")
    shutil.copyfile(comp_path, src_dir / "DemandComp.java")

    consumer = src_dir / "Main.java"
    consumer.write_text(
        f"""package demand;

import java.util.*;
import neco.quotient.Condition;
import neco.quotient.Prerequisite;
import neco.quotient.ProjectionResult;
import neco.quotient.Status;
import necoherence.semantic.SemanticGeneration.*;
import necoherence.semantic.SemanticValues.*;
import necoherence.semantic.TypeSignatures;

public final class Main {{
  public static void main(String[] args) throws Exception {{
    var nonBmp = new TypeSignatures.MaterializationManifest(
        List.of({", ".join(java_string_literal(x) for x in NON_BMP_MANIFEST["definitions"])}),
        List.of({", ".join(java_string_literal(x) for x in NON_BMP_MANIFEST["entrypoints"])}),
        List.of({", ".join(java_string_literal(x) for x in NON_BMP_MANIFEST["public_types"])}),
        List.of({", ".join(java_string_literal(x) for x in NON_BMP_MANIFEST["types"])}));
    String digest = TypeSignatures.materializedScopeDigest(nonBmp);
    if (!digest.equals({java_string_literal(expected_non_bmp_digest)})) {{
      throw new AssertionError("Java non-BMP digest mismatch: " + digest);
    }}

    CheckedGeneration checkedA = TypeSignatures.admitGeneration(GenerationBasis.decode({java_string_literal(expected_a)}), {java_string_literal(exchange_a)});
    CheckedGeneration checkedDg = TypeSignatures.admitGeneration(GenerationBasis.decode({java_string_literal(expected_dg)}), {java_string_literal(exchange_dg)});
    CheckedGeneration checkedDr = TypeSignatures.admitGeneration(GenerationBasis.decode({java_string_literal(expected_dr)}), {java_string_literal(exchange_dr)});
    CheckedGeneration checkedComp = TypeSignatures.admitGeneration(GenerationBasis.decode({java_string_literal(comp_expected)}), {java_string_literal(comp_exchange)});

    var rt1 = DemandS1.initialize(checkedA);
    var rt2 = DemandS2.initialize(checkedA);
    var rtF = DemandFull.initialize(checkedA);
    var rtE = DemandEmpty.initialize(checkedA);
    var rtC = DemandComp.initialize(checkedComp);

    if (!DemandS1.TYPE_NAMES.keySet().equals(Set.of("pub_alpha"))) throw new AssertionError("S1 TYPE_NAMES");
    if (!rt1.codecs().keySet().equals(Set.of("pub_alpha"))) throw new AssertionError("S1 CODECS");
    if (!rt1.declarations().keySet().equals(Set.of("def_alpha"))) throw new AssertionError("S1 DECLARATIONS");
    if (!DemandS2.TYPE_NAMES.keySet().equals(Set.of("pub_alpha", "pub_beta"))) throw new AssertionError("S2 TYPE_NAMES");
    if (!DemandFull.TYPE_NAMES.keySet().equals(Set.of("pub_alpha", "pub_beta", "pub_gamma"))) throw new AssertionError("Full TYPE_NAMES");
    for (Class<?> cls : DemandS1.class.getDeclaredClasses()) {{
      String n = cls.getSimpleName();
      if (n.contains("PubBeta") || n.contains("PubGamma") || n.contains("DefOp") || n.contains("DefSym")) {{
        throw new AssertionError("S1 leaked class: " + n);
      }}
    }}
    for (var field : DemandS1.class.getDeclaredFields()) {{
      String n = field.getName();
      if (n.contains("DefOp") || n.contains("DefSym")) {{
        throw new AssertionError("S1 leaked field: " + n);
      }}
    }}

    var mutableDefs = new ArrayList<>(List.of("def_alpha"));
    var copiedManifest = new TypeSignatures.MaterializationManifest(mutableDefs, List.of(), List.of(), List.of());
    mutableDefs.add("mutated");
    if (!copiedManifest.definitions().equals(List.of("def_alpha"))) throw new AssertionError("Java manifest did not defensively copy");
    boolean nullManifestRejected = false;
    try {{ TypeSignatures.MaterializationManifest.canonical(Collections.singletonList(null), List.of(), List.of(), List.of()); }} catch (NullPointerException e) {{ nullManifestRejected = true; }}
    if (!nullManifestRejected) throw new AssertionError("Java canonical accepted null element");

    DemandFull.TypePubBeta _posBeta = null;
    DemandFull.DefOpOperationInput _posOp = null;
    if (_posBeta != null || _posOp != null) throw new AssertionError("unreachable");

    var a1 = DemandS1.TypePubAlpha.decode(rt1, "{{\\"alpha\\":\\"hello\\"}}");
    var af = DemandFull.TypePubAlpha.decode(rtF, "{{\\"alpha\\":\\"hello\\"}}");
    if (!a1.encode(rt1).equals(af.encode(rtF))) throw new AssertionError("alpha roundtrip mismatch");

    if (!(rt1.lookupType("pub_alpha") instanceof TypeSignatures.Materialized<?>)) throw new AssertionError("lookup pub_alpha");
    if (!(rt1.lookupType("pub_beta") instanceof TypeSignatures.NotMaterialized<?> nmB1
        && nmB1.targetRef().equals("pub_beta")
        && nmB1.materializedScopeDigest().equals(DemandS1.MATERIALIZED_SCOPE_DIGEST))) throw new AssertionError("lookup pub_beta");
    if (!(rt1.lookupType("pub_gamma") instanceof TypeSignatures.NotMaterialized<?>)) throw new AssertionError("lookup pub_gamma");
    if (!(rt1.lookupType("no_such_type") instanceof TypeSignatures.UnknownTarget<?> ut1
        && ut1.targetRef().equals("no_such_type"))) throw new AssertionError("lookup unknown type");

    if (!(rt2.lookupType("pub_beta") instanceof TypeSignatures.Materialized<?>)) throw new AssertionError("s2 pub_beta");
    if (!(rt2.lookupType("pub_gamma") instanceof TypeSignatures.NotMaterialized<?> nmG2
        && nmG2.materializedScopeDigest().equals(DemandS2.MATERIALIZED_SCOPE_DIGEST))) throw new AssertionError("s2 pub_gamma");

    if (!(DemandS1.lookupDefinition("def_alpha") instanceof TypeSignatures.Materialized<TypeSignatures.MaterializedDefinition> dmA
        && dmA.value().definitionId().equals("def_alpha")
        && dmA.value().kind() == TypeSignatures.DefinitionKind.VALUE)) throw new AssertionError("lookup def_alpha");
    if (!(DemandS1.lookupDefinition("def_beta") instanceof TypeSignatures.NotMaterialized<?>)) throw new AssertionError("lookup def_beta");
    if (!(DemandS1.lookupDefinition("def_op") instanceof TypeSignatures.NotMaterialized<?>)) throw new AssertionError("lookup def_op");
    if (!(DemandS1.lookupDefinition("no_such_def") instanceof TypeSignatures.UnknownTarget<?>)) throw new AssertionError("lookup unknown def");
    if (!(DemandS2.lookupDefinition("def_beta") instanceof TypeSignatures.Materialized<?>)) throw new AssertionError("s2 def_beta");
    if (!(DemandS2.lookupDefinition("def_op") instanceof TypeSignatures.NotMaterialized<?>)) throw new AssertionError("s2 def_op");

    rt1.validateValue("pub_beta", TypeSignatures.parseWire("{{\\"count\\":42}}"));
    boolean rejected = false;
    try {{ rt1.validateValue("pub_beta", TypeSignatures.parseWire("{{\\"count\\":999}}")); }} catch (ValueRejection e) {{ rejected = true; }}
    if (!rejected) throw new AssertionError("validateValue accepted invalid pub_beta");

    var reqS1 = DemandS1.materializationRequirement();
    var reqS2 = DemandS2.materializationRequirement();
    if (DemandS1.initializeWithRequirement(checkedA, reqS1).requirement().equals(reqS1) == false) throw new AssertionError("admit ok");

    var unsortedS2 = new TypeSignatures.MaterializationManifest(
        List.of("def_beta", "def_alpha", "def_beta"),
        List.of("ep_beta", "ep_alpha", "ep_beta"),
        List.of("pub_beta", "pub_alpha", "pub_beta"),
        List.of("pub_beta", "pub_alpha", "anon_str", "anon_int", "pub_beta"));
    var admittedUnsorted = TypeSignatures.admitMaterializationRequirement(checkedA, reqS2, unsortedS2, reqS2);
    if (!admittedUnsorted.manifest().equals(DemandS2.materializationManifest())) throw new AssertionError("unsorted manifest not canonicalized in Java");

    if (!DemandEmpty.materializationManifest().types().isEmpty()
        || !DemandEmpty.materializationManifest().definitions().isEmpty()
        || !DemandEmpty.materializationManifest().entrypoints().isEmpty()
        || !DemandEmpty.materializationManifest().publicTypes().isEmpty()) throw new AssertionError("empty manifest");
    if (!DemandEmpty.initializeWithRequirement(checkedA, DemandEmpty.materializationRequirement()).requirement().equals(DemandEmpty.materializationRequirement())) throw new AssertionError("empty admit");
    if (!(rtE.lookupType("pub_alpha") instanceof TypeSignatures.NotMaterialized<?> nmEA
        && nmEA.materializedScopeDigest().equals(DemandEmpty.MATERIALIZED_SCOPE_DIGEST))) throw new AssertionError("empty lookup pub_alpha");
    if (!(rtE.lookupType("no_such_type") instanceof TypeSignatures.UnknownTarget<?>)) throw new AssertionError("empty lookup unknown");
    if (!(DemandEmpty.lookupDefinition("def_alpha") instanceof TypeSignatures.NotMaterialized<?>)) throw new AssertionError("empty lookup def_alpha");
    rtE.validateValue("pub_alpha", TypeSignatures.parseWire("{{\\"alpha\\":\\"ok\\"}}"));
    boolean emptyRejected = false;
    try {{ rtE.validateValue("pub_alpha", TypeSignatures.parseWire("{{\\"alpha\\":123}}")); }} catch (ValueRejection e) {{ emptyRejected = true; }}
    if (!emptyRejected) throw new AssertionError("empty validateValue accepted invalid");

    if (!DemandComp.initializeWithRequirement(checkedComp, DemandComp.materializationRequirement()).requirement().equals(DemandComp.materializationRequirement())) throw new AssertionError("comp admit");
    if (!(DemandComp.lookupDefinition("operation") instanceof TypeSignatures.Materialized<TypeSignatures.MaterializedDefinition> dmCompOp
        && dmCompOp.value().kind() == TypeSignatures.DefinitionKind.OPERATION)) throw new AssertionError("comp lookup operation");
    if (!(DemandComp.lookupDefinition("value") instanceof TypeSignatures.NotMaterialized<?> nmCompVal
        && nmCompVal.materializedScopeDigest().equals(DemandComp.MATERIALIZED_SCOPE_DIGEST))) throw new AssertionError("comp lookup value");
    if (!(DemandComp.lookupDefinition("no_such") instanceof TypeSignatures.UnknownTarget<?>)) throw new AssertionError("comp lookup unknown");
    if (!(rtC.lookupType("truth") instanceof TypeSignatures.Materialized<?>)) throw new AssertionError("comp lookup truth");
    if (!(rtC.lookupType("unit") instanceof TypeSignatures.Materialized<?>)) throw new AssertionError("comp lookup unit");

    var reqDiffRev = new TypeSignatures.MaterializationRequirement(
        TypeSignatures.replace(reqS1.basis(), "library_revision", new StringValue("2")),
        reqS1.materializedScopeDigest());
    try {{
      DemandS1.initializeWithRequirement(checkedA, reqDiffRev);
      throw new AssertionError("source mismatch accepted");
    }} catch (TypeSignatures.MaterializationRequirementMismatch err) {{
      if (!(err.mismatch().statusAt(Condition.SOURCE) instanceof Status.Mismatched)) throw new AssertionError("source status");
      if (!(err.mismatch().statusAt(Condition.COORDINATE) instanceof Status.UncheckedBySource)) throw new AssertionError("coord status");
    }}

    try {{
      DemandS1.initializeWithRequirement(checkedA, reqS2);
      throw new AssertionError("coord scope mismatch accepted");
    }} catch (TypeSignatures.MaterializationRequirementMismatch err) {{
      if (!(err.mismatch().statusAt(Condition.SOURCE) instanceof Status.Matched)) throw new AssertionError("coord scope source");
      if (!(err.mismatch().statusAt(Condition.COORDINATE) instanceof Status.Mismatched)) throw new AssertionError("coord scope coord");
    }}

    var reqDiffGraphSameScope = new TypeSignatures.MaterializationRequirement(
        TypeSignatures.replace(reqS1.basis(), "graph_sha256", new StringValue("f".repeat(64))),
        reqS1.materializedScopeDigest());
    try {{
      DemandS1.initializeWithRequirement(checkedA, reqDiffGraphSameScope);
      throw new AssertionError("coord graph mismatch accepted");
    }} catch (TypeSignatures.MaterializationRequirementMismatch err) {{
      if (!(err.mismatch().statusAt(Condition.SOURCE) instanceof Status.Matched)) throw new AssertionError("coord graph source");
      if (!(err.mismatch().statusAt(Condition.COORDINATE) instanceof Status.Mismatched)) throw new AssertionError("coord graph coord");
    }}

    try {{
      TypeSignatures.admitMaterializationRequirement(checkedA, reqS1, DemandS2.materializationManifest(), reqS1);
      throw new AssertionError("tampered manifest accepted");
    }} catch (TypeSignatures.MaterializationRequirementMismatch err) {{
      if (!(err.mismatch().statusAt(Condition.DIGEST) instanceof Status.Mismatched)) throw new AssertionError("tampered digest");
      var est = (Prerequisite.Established<?, neco.quotient.DigestChecks>) err.mismatch().checks().decode();
      if (!(est.children().results().get("materialized_scope") instanceof ProjectionResult.Different)) throw new AssertionError("tampered scope");
      if (!(est.children().results().get("graph") instanceof ProjectionResult.Matched)) throw new AssertionError("tampered graph");
      if (!(est.children().results().get("basis") instanceof ProjectionResult.Matched)) throw new AssertionError("tampered basis");
    }}

    try {{
      DemandS1.initializeWithRequirement(checkedDg, reqS1);
      throw new AssertionError("diff graph accepted");
    }} catch (TypeSignatures.MaterializationRequirementMismatch err) {{
      if (!(err.mismatch().statusAt(Condition.DIGEST) instanceof Status.Mismatched)) throw new AssertionError("dg digest");
      var est = (Prerequisite.Established<?, neco.quotient.DigestChecks>) err.mismatch().checks().decode();
      if (!(est.children().results().get("graph") instanceof ProjectionResult.Different)) throw new AssertionError("dg graph");
      if (!(est.children().results().get("basis") instanceof ProjectionResult.Different)) throw new AssertionError("dg basis");
      if (!(est.children().results().get("materialized_scope") instanceof ProjectionResult.Matched)) throw new AssertionError("dg scope");
    }}

    try {{
      DemandS1.initializeWithRequirement(checkedDr, reqS1);
      throw new AssertionError("diff rev checked accepted");
    }} catch (TypeSignatures.MaterializationRequirementMismatch err) {{
      if (!(err.mismatch().statusAt(Condition.DIGEST) instanceof Status.Mismatched)) throw new AssertionError("dr digest");
      var est = (Prerequisite.Established<?, neco.quotient.DigestChecks>) err.mismatch().checks().decode();
      if (!(est.children().results().get("graph") instanceof ProjectionResult.Matched)) throw new AssertionError("dr graph");
      if (!(est.children().results().get("basis") instanceof ProjectionResult.Different)) throw new AssertionError("dr basis");
      if (!(est.children().results().get("materialized_scope") instanceof ProjectionResult.Matched)) throw new AssertionError("dr scope");
    }}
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
            str(src_dir / "DemandS1.java"),
            str(src_dir / "DemandS2.java"),
            str(src_dir / "DemandFull.java"),
            str(src_dir / "DemandEmpty.java"),
            str(src_dir / "DemandComp.java"),
            str(consumer),
            *quotient_sources,
        ],
        cwd=ROOT,
    )
    run_cmd(
        ["java", "--class-path", f"{out_dir}{os.pathsep}{java_lib}", "demand.Main"],
        cwd=ROOT,
    )

    for cls_name, source_text, expected_sym in (
        ("NegativeType", "package demand;\npublic final class NegativeType { DemandS1.TypePubBeta bad; }\n", "TypePubBeta"),
        ("NegativeOp", "package demand;\npublic final class NegativeOp { DemandS1.DefOpOperationInput bad; }\n", "DefOpOperationInput"),
        (
            "NegativeSealed",
            "package demand;\nimport necoherence.semantic.TypeSignatures;\npublic final class NegativeSealed { Object x = new TypeSignatures.CheckedMaterializationScope(null, null); }\n",
            "CheckedMaterializationScope",
        ),
    ):
        neg = src_dir / f"{cls_name}.java"
        neg.write_text(source_text, encoding="utf-8")
        neg_res = run_cmd(
            [
                "javac",
                "--release",
                "21",
                "-cp",
                f"{out_dir}{os.pathsep}{java_lib}",
                "-d",
                str(out_dir),
                str(neg),
            ],
            cwd=ROOT,
            expect_ok=False,
        )
        if neg_res.returncode == 0:
            raise RuntimeError(f"Java negative check unexpectedly compiled {expected_sym}")
        diag = neg_res.stdout + neg_res.stderr
        if expected_sym not in diag:
            raise RuntimeError(f"Java negative diagnostic did not mention {expected_sym}:\n{diag}")


def verify_rust(
    s1_path: Path,
    s2_path: Path,
    full_path: Path,
    empty_path: Path,
    comp_path: Path,
    scratch_in_root: Path,
    expected_a: str,
    exchange_a: str,
    expected_dg: str,
    exchange_dg: str,
    expected_dr: str,
    exchange_dr: str,
    comp_expected: str,
    comp_exchange: str,
    expected_non_bmp_digest: str,
) -> None:
    rust_dir = scratch_in_root / "rust_e2e"
    (rust_dir / "src").mkdir(parents=True)
    shutil.copyfile(s1_path, rust_dir / "src/gen_s1.rs")
    shutil.copyfile(s2_path, rust_dir / "src/gen_s2.rs")
    shutil.copyfile(full_path, rust_dir / "src/gen_full.rs")
    shutil.copyfile(empty_path, rust_dir / "src/gen_empty.rs")
    shutil.copyfile(comp_path, rust_dir / "src/gen_comp.rs")
    (rust_dir / "Cargo.toml").write_text(
        '[package]\nname = "demand_rust_e2e"\nversion = "0.1.0"\nedition = "2021"\n\n'
        "[workspace]\n\n"
        "[dependencies]\n"
        f'necoherence = {{ path = {json.dumps(str(ROOT / "packages/rust/adapter"))} }}\n'
        'neco-quotient-certificate = "=0.3.0"\n',
        encoding="utf-8",
    )
    defs_rs = ", ".join(json.dumps(x, ensure_ascii=False) + ".into()" for x in NON_BMP_MANIFEST["definitions"])
    eps_rs = ", ".join(json.dumps(x, ensure_ascii=False) + ".into()" for x in NON_BMP_MANIFEST["entrypoints"])
    pubs_rs = ", ".join(json.dumps(x, ensure_ascii=False) + ".into()" for x in NON_BMP_MANIFEST["public_types"])
    types_rs = ", ".join(json.dumps(x, ensure_ascii=False) + ".into()" for x in NON_BMP_MANIFEST["types"])

    (rust_dir / "src/main.rs").write_text(
        f"""#![allow(non_camel_case_types, non_snake_case, dead_code, unused_imports)]
mod gen_s1;
mod gen_s2;
mod gen_full;
mod gen_empty;
mod gen_comp;

use neco_quotient_certificate::{{Condition, Prerequisite, ProjectionResult, Status}};
use necoherence::semantic_codegen_runtime as rt;
use necoherence::semantic_exchange::{{decode_expected_signature_basis, signature_generation_context}};
use necoherence::signature_admission::MaterializationAdmissionFailure;
use necoherence::type_signatures::{{DefinitionKind, MaterializationLookup, MaterializationManifest, MaterializationRequirement}};
use gen_s1::WireValue as _;
use gen_full::WireValue as _;

fn main() {{
    let non_bmp = MaterializationManifest {{
        definitions: vec![{defs_rs}],
        entrypoints: vec![{eps_rs}],
        public_types: vec![{pubs_rs}],
        types: vec![{types_rs}],
    }};
    assert_eq!(rt::materialized_scope_digest(&non_bmp), {json.dumps(expected_non_bmp_digest)});

    let checked_a = signature_generation_context(
        &decode_expected_signature_basis({json.dumps(expected_a)}).unwrap(),
        {json.dumps(exchange_a)},
    ).unwrap();
    let checked_dg = signature_generation_context(
        &decode_expected_signature_basis({json.dumps(expected_dg)}).unwrap(),
        {json.dumps(exchange_dg)},
    ).unwrap();
    let checked_dr = signature_generation_context(
        &decode_expected_signature_basis({json.dumps(expected_dr)}).unwrap(),
        {json.dumps(exchange_dr)},
    ).unwrap();
    let checked_comp = signature_generation_context(
        &decode_expected_signature_basis({json.dumps(comp_expected)}).unwrap(),
        {json.dumps(comp_exchange)},
    ).unwrap();

    let cx1 = gen_s1::initialize(&checked_a).unwrap();
    let cx2 = gen_s2::initialize(&checked_a).unwrap();
    let cxf = gen_full::initialize(&checked_a).unwrap();
    let cxe = gen_empty::initialize(&checked_a).unwrap();
    let cxc = gen_comp::initialize(&checked_comp).unwrap();
    let r_alpha = &gen_s1::graph(&checked_a).nodes.iter().find(|n| n.reference.definition_name.as_ref() == "pub_alpha").unwrap().reference;
    let _: Option<gen_full::FetchGammaInput> = None;
    let a1 = gen_s1::decode::<gen_s1::pub_alpha>(&cx1, r_alpha, r#"{{"alpha":"hello"}}"#).unwrap();
    let af = gen_full::decode::<gen_full::pub_alpha>(&cxf, r_alpha, r#"{{"alpha":"hello"}}"#).unwrap();
    assert_eq!(
        rt::encode_json(&a1.write_wire(&cx1).unwrap()).unwrap(),
        rt::encode_json(&af.write_wire(&cxf).unwrap()).unwrap(),
    );

    assert!(matches!(gen_s1::lookup_type(&cx1, "pub_alpha"), MaterializationLookup::Materialized(_)));
    assert!(matches!(
        gen_s1::lookup_type(&cx1, "pub_beta"),
        MaterializationLookup::NotMaterialized(ref nm)
            if nm.target_ref == "pub_beta" && nm.materialized_scope_digest == gen_s1::MATERIALIZED_SCOPE_DIGEST
    ));
    assert!(matches!(gen_s1::lookup_type(&cx1, "pub_gamma"), MaterializationLookup::NotMaterialized(_)));
    assert!(matches!(
        gen_s1::lookup_type(&cx1, "no_such_type"),
        MaterializationLookup::UnknownTarget(ref ut) if ut.target_ref == "no_such_type"
    ));

    assert!(matches!(gen_s2::lookup_type(&cx2, "pub_beta"), MaterializationLookup::Materialized(_)));
    assert!(matches!(
        gen_s2::lookup_type(&cx2, "pub_gamma"),
        MaterializationLookup::NotMaterialized(ref nm)
            if nm.materialized_scope_digest == gen_s2::MATERIALIZED_SCOPE_DIGEST
    ));

    assert!(matches!(
        gen_s1::lookup_definition("def_alpha"),
        MaterializationLookup::Materialized(ref d) if d.definition_id == "def_alpha" && d.kind == DefinitionKind::Value
    ));
    assert!(matches!(gen_s1::lookup_definition("def_beta"), MaterializationLookup::NotMaterialized(_)));
    assert!(matches!(gen_s1::lookup_definition("def_op"), MaterializationLookup::NotMaterialized(_)));
    assert!(matches!(gen_s1::lookup_definition("no_such_def"), MaterializationLookup::UnknownTarget(_)));
    assert!(matches!(gen_s2::lookup_definition("def_beta"), MaterializationLookup::Materialized(_)));
    assert!(matches!(gen_s2::lookup_definition("def_op"), MaterializationLookup::NotMaterialized(_)));

    cx1.validate_value("pub_beta", &rt::decode_json(r#"{{"count":42}}"#).unwrap()).unwrap();
    assert!(cx1.validate_value("pub_beta", &rt::decode_json(r#"{{"count":999}}"#).unwrap()).is_err());

    let req_s1 = gen_s1::materialization_requirement();
    let req_s2 = gen_s2::materialization_requirement();
    assert_eq!(req_s1.basis.graph_sha256, req_s2.basis.graph_sha256);
    assert_ne!(req_s1.materialized_scope_digest, req_s2.materialized_scope_digest);
    assert_eq!(gen_s1::initialize_with_requirement(&checked_a, &req_s1).unwrap().requirement(), &req_s1);

    let unsorted_s2 = MaterializationManifest {{
        definitions: vec!["def_beta".into(), "def_alpha".into(), "def_beta".into()],
        entrypoints: vec!["ep_beta".into(), "ep_alpha".into(), "ep_beta".into()],
        public_types: vec!["pub_beta".into(), "pub_alpha".into(), "pub_beta".into()],
        types: vec!["pub_beta".into(), "pub_alpha".into(), "anon_str".into(), "anon_int".into(), "pub_beta".into()],
    }};
    let admitted_unsorted = rt::admit_materialization_requirement(&checked_a, &req_s2, unsorted_s2, &req_s2).unwrap();
    assert_eq!(admitted_unsorted.manifest(), &gen_s2::materialization_manifest());

    let empty_manifest = gen_empty::materialization_manifest();
    assert!(empty_manifest.definitions.is_empty() && empty_manifest.entrypoints.is_empty() && empty_manifest.public_types.is_empty() && empty_manifest.types.is_empty());
    let req_empty = gen_empty::materialization_requirement();
    assert_eq!(gen_empty::initialize_with_requirement(&checked_a, &req_empty).unwrap().requirement(), &req_empty);
    assert!(matches!(
        gen_empty::lookup_type(&cxe, "pub_alpha"),
        MaterializationLookup::NotMaterialized(ref nm) if nm.materialized_scope_digest == gen_empty::MATERIALIZED_SCOPE_DIGEST
    ));
    assert!(matches!(gen_empty::lookup_type(&cxe, "no_such_type"), MaterializationLookup::UnknownTarget(_)));
    assert!(matches!(gen_empty::lookup_definition("def_alpha"), MaterializationLookup::NotMaterialized(_)));
    cxe.validate_value("pub_alpha", &rt::decode_json(r#"{{"alpha":"ok"}}"#).unwrap()).unwrap();
    assert!(cxe.validate_value("pub_alpha", &rt::decode_json(r#"{{"alpha":123}}"#).unwrap()).is_err());

    let req_comp = gen_comp::materialization_requirement();
    assert_eq!(gen_comp::initialize_with_requirement(&checked_comp, &req_comp).unwrap().requirement(), &req_comp);
    assert!(matches!(
        gen_comp::lookup_definition("operation"),
        MaterializationLookup::Materialized(ref d) if d.kind == DefinitionKind::Operation
    ));
    assert!(matches!(
        gen_comp::lookup_definition("value"),
        MaterializationLookup::NotMaterialized(ref nm) if nm.materialized_scope_digest == gen_comp::MATERIALIZED_SCOPE_DIGEST
    ));
    assert!(matches!(gen_comp::lookup_definition("no_such"), MaterializationLookup::UnknownTarget(_)));
    assert!(matches!(gen_comp::lookup_type(&cxc, "truth"), MaterializationLookup::Materialized(_)));
    assert!(matches!(gen_comp::lookup_type(&cxc, "unit"), MaterializationLookup::Materialized(_)));

    let mut req_diff_rev = req_s1.clone();
    req_diff_rev.basis.library_revision = "2".into();
    let MaterializationAdmissionFailure::Mismatch(err_src) = gen_s1::initialize_with_requirement(&checked_a, &req_diff_rev).unwrap_err() else {{ panic!("expected mismatch"); }};
    assert!(matches!(err_src.mismatch.status_at(Condition::Source), Status::Mismatched));
    assert!(matches!(err_src.mismatch.status_at(Condition::Coordinate), Status::UncheckedBySource(_)));

    let MaterializationAdmissionFailure::Mismatch(err_cs) = gen_s1::initialize_with_requirement(&checked_a, &req_s2).unwrap_err() else {{ panic!("expected mismatch"); }};
    assert!(matches!(err_cs.mismatch.status_at(Condition::Source), Status::Matched));
    assert!(matches!(err_cs.mismatch.status_at(Condition::Coordinate), Status::Mismatched));

    let mut req_dg_same = req_s1.clone();
    req_dg_same.basis.graph_sha256 = "f".repeat(64);
    let MaterializationAdmissionFailure::Mismatch(err_cg) = gen_s1::initialize_with_requirement(&checked_a, &req_dg_same).unwrap_err() else {{ panic!("expected mismatch"); }};
    assert!(matches!(err_cg.mismatch.status_at(Condition::Source), Status::Matched));
    assert!(matches!(err_cg.mismatch.status_at(Condition::Coordinate), Status::Mismatched));

    let MaterializationAdmissionFailure::Mismatch(err_tamper) = rt::admit_materialization_requirement(&checked_a, &req_s1, gen_s2::materialization_manifest(), &req_s1).unwrap_err() else {{ panic!("expected mismatch"); }};
    assert!(matches!(err_tamper.mismatch.status_at(Condition::Digest), Status::Mismatched));
    let Prerequisite::Established(td) = err_tamper.mismatch.checks().decode() else {{ panic!("expected decode established"); }};
    assert!(matches!(td.get("materialized_scope"), Some(ProjectionResult::Different {{ .. }})));
    assert!(matches!(td.get("graph"), Some(ProjectionResult::Matched(_))));
    assert!(matches!(td.get("basis"), Some(ProjectionResult::Matched(_))));

    let MaterializationAdmissionFailure::Mismatch(err_dg) = gen_s1::initialize_with_requirement(&checked_dg, &req_s1).unwrap_err() else {{ panic!("expected mismatch"); }};
    assert!(matches!(err_dg.mismatch.status_at(Condition::Digest), Status::Mismatched));
    let Prerequisite::Established(dgd) = err_dg.mismatch.checks().decode() else {{ panic!("expected decode established"); }};
    assert!(matches!(dgd.get("graph"), Some(ProjectionResult::Different {{ .. }})));
    assert!(matches!(dgd.get("basis"), Some(ProjectionResult::Different {{ .. }})));
    assert!(matches!(dgd.get("materialized_scope"), Some(ProjectionResult::Matched(_))));

    let MaterializationAdmissionFailure::Mismatch(err_dr) = gen_s1::initialize_with_requirement(&checked_dr, &req_s1).unwrap_err() else {{ panic!("expected mismatch"); }};
    assert!(matches!(err_dr.mismatch.status_at(Condition::Digest), Status::Mismatched));
    let Prerequisite::Established(drd) = err_dr.mismatch.checks().decode() else {{ panic!("expected decode established"); }};
    assert!(matches!(drd.get("graph"), Some(ProjectionResult::Matched(_))));
    assert!(matches!(drd.get("basis"), Some(ProjectionResult::Different {{ .. }})));
    assert!(matches!(drd.get("materialized_scope"), Some(ProjectionResult::Matched(_))));
}}
""",
        encoding="utf-8",
    )
    run_cmd(["cargo", "run", "--quiet", "--manifest-path", str(rust_dir / "Cargo.toml")], cwd=ROOT)

    for item_name, expected_sym in (("gen_s1::pub_beta", "pub_beta"), ("gen_s1::FetchGammaInput", "FetchGammaInput")):
        (rust_dir / "src/main.rs").write_text(
            f"#![allow(dead_code)]\nmod gen_s1;\nfn main() {{ let _: Option<{item_name}> = None; }}\n",
            encoding="utf-8",
        )
        neg = run_cmd(
            ["cargo", "check", "--quiet", "--manifest-path", str(rust_dir / "Cargo.toml")],
            cwd=ROOT,
            expect_ok=False,
        )
        if neg.returncode == 0:
            raise RuntimeError(f"Rust negative check unexpectedly compiled {item_name}")
        diag = neg.stdout + neg.stderr
        if expected_sym not in diag:
            raise RuntimeError(f"Rust negative diagnostic did not mention {expected_sym}:\n{diag}")


def gleam_string_literal(text: str) -> str:
    out = ['"']
    for ch in text:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ord(ch) < 0x20 or ord(ch) > 0x7E:
            out.append(f"\\u{{{ord(ch):X}}}")
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def verify_gleam(
    s1_path: Path,
    s2_path: Path,
    full_path: Path,
    empty_path: Path,
    comp_path: Path,
    scratch_in_root: Path,
    expected_a: str,
    exchange_a: str,
    expected_dg: str,
    exchange_dg: str,
    expected_dr: str,
    exchange_dr: str,
    comp_expected: str,
    comp_exchange: str,
    expected_non_bmp_digest: str,
) -> None:
    gleam_dir = scratch_in_root / "gleam_e2e"
    driver_template = ROOT / "verification/execution/gleam_driver"
    shutil.copytree(driver_template, gleam_dir, ignore=shutil.ignore_patterns("build", ".DS_Store"))
    (gleam_dir / ".gitignore").write_text("/build\n", encoding="utf-8")

    def resolved(match: re.Match[str]) -> str:
        target = (driver_template / match.group(1)).resolve()
        return f'path = "{target}"'

    for name in ("gleam.toml", "manifest.toml"):
        text = (gleam_dir / name).read_text(encoding="utf-8")
        text = re.sub(r'path = "([^"]+)"', resolved, text)
        if name == "gleam.toml":
            text += 'neco_quotient_certificate = "== 0.2.0"\n'
        else:
            text += 'neco_quotient_certificate = { version = "== 0.2.0" }\n'
        (gleam_dir / name).write_text(text, encoding="utf-8")

    for existing in (gleam_dir / "src").glob("*.gleam"):
        existing.unlink()
    shutil.copyfile(s1_path, gleam_dir / "src/gen_s1.gleam")
    shutil.copyfile(s2_path, gleam_dir / "src/gen_s2.gleam")
    shutil.copyfile(full_path, gleam_dir / "src/gen_full.gleam")
    shutil.copyfile(empty_path, gleam_dir / "src/gen_empty.gleam")
    shutil.copyfile(comp_path, gleam_dir / "src/gen_comp.gleam")

    defs_g = ", ".join(gleam_string_literal(x) for x in NON_BMP_MANIFEST["definitions"])
    eps_g = ", ".join(gleam_string_literal(x) for x in NON_BMP_MANIFEST["entrypoints"])
    pubs_g = ", ".join(gleam_string_literal(x) for x in NON_BMP_MANIFEST["public_types"])
    types_g = ", ".join(gleam_string_literal(x) for x in NON_BMP_MANIFEST["types"])

    (gleam_dir / "src/demand_check.gleam").write_text(
        f"""import gen_comp as gc
import gen_empty as ge
import gen_full as gf
import gen_s1 as g1
import gen_s2 as g2
import gleam/dict
import gleam/string
import neco_quotient_certificate/digest as qd
import neco_quotient_certificate/failure as qf
import necoherence/exact_json as kdl
import necoherence/semantic_signatures as signatures

const exp_a = {gleam_string_literal(expected_a)}
const ex_a = {gleam_string_literal(exchange_a)}
const exp_dg = {gleam_string_literal(expected_dg)}
const ex_dg = {gleam_string_literal(exchange_dg)}
const exp_dr = {gleam_string_literal(expected_dr)}
const ex_dr = {gleam_string_literal(exchange_dr)}
const exp_comp = {gleam_string_literal(comp_expected)}
const ex_comp = {gleam_string_literal(comp_exchange)}
const expected_non_bmp = {gleam_string_literal(expected_non_bmp_digest)}

pub fn main() {{
  let non_bmp = signatures.MaterializationManifest(
    definitions: [{defs_g}],
    entrypoints: [{eps_g}],
    public_types: [{pubs_g}],
    types: [{types_g}],
  )
  let actual_non_bmp = signatures.materialized_scope_digest(non_bmp)
  let assert True = actual_non_bmp == expected_non_bmp

  let assert Ok(checked_a) = signatures.admit_generation(exp_a, ex_a)
  let assert Ok(checked_dg) = signatures.admit_generation(exp_dg, ex_dg)
  let assert Ok(checked_dr) = signatures.admit_generation(exp_dr, ex_dr)
  let assert Ok(checked_comp) = signatures.admit_generation(exp_comp, ex_comp)

  let req_s1 = g1.materialization_requirement()
  let req_s2 = g2.materialization_requirement()
  let assert True = req_s1.basis.graph_sha256 == req_s2.basis.graph_sha256
  let assert False = req_s1.materialized_scope_digest == req_s2.materialized_scope_digest

  let assert Ok(ctx1) = g1.initialize_with_requirement(checked_a, req_s1)
  let assert Ok(ctx2) = g2.initialize_with_requirement(checked_a, req_s2)
  let assert Ok(ctxf) = gf.initialize(checked_a)
  let assert Ok(ctxe) = ge.initialize_with_requirement(checked_a, ge.materialization_requirement())
  let assert Ok(ctxc) = gc.initialize_with_requirement(checked_comp, gc.materialization_requirement())

  let unsorted_s2 = signatures.MaterializationManifest(
    definitions: ["def_beta", "def_alpha", "def_beta"],
    entrypoints: ["ep_beta", "ep_alpha", "ep_beta"],
    public_types: ["pub_beta", "pub_alpha", "pub_beta"],
    types: ["pub_beta", "pub_alpha", "anon_str", "anon_int", "pub_beta"],
  )
  let assert Ok(admitted_unsorted) = signatures.admit_materialization_requirement(checked_a, req_s2, unsorted_s2, req_s2)
  let assert True = signatures.checked_materialization_manifest(admitted_unsorted) == g2.materialization_manifest()

  let assert True = ge.materialization_manifest() == signatures.MaterializationManifest([], [], [], [])
  let assert signatures.NotMaterialized(target_ref: "pub_alpha", materialized_scope_digest: d_ea) = ge.lookup_type(ctxe, "pub_alpha")
  let assert True = d_ea == ge.materialized_scope_digest
  let assert signatures.UnknownTarget(target_ref: "no_such_type") = ge.lookup_type(ctxe, "no_such_type")
  let assert signatures.NotMaterialized(target_ref: "def_alpha", ..) = ge.lookup_definition("def_alpha")
  let ok_alpha = kdl.JsonValueObj([#("alpha", kdl.JsonValueStr("ok"))])
  let bad_alpha = kdl.JsonValueObj([#("alpha", kdl.JsonValueNum(123))])
  let assert Ok(Nil) = ge.validate_value(ctxe, "pub_alpha", ok_alpha)
  let assert Error(_) = ge.validate_value(ctxe, "pub_alpha", bad_alpha)

  let assert signatures.Materialized(signatures.MaterializedDefinition(definition_id: "operation", kind: signatures.OperationDefinition, ..)) = gc.lookup_definition("operation")
  let assert signatures.NotMaterialized(target_ref: "value", materialized_scope_digest: d_cv) = gc.lookup_definition("value")
  let assert True = d_cv == gc.materialized_scope_digest
  let assert signatures.UnknownTarget(target_ref: "no_such") = gc.lookup_definition("no_such")
  let assert signatures.Materialized(_) = gc.lookup_type(ctxc, "truth")
  let assert signatures.Materialized(_) = gc.lookup_type(ctxc, "unit")

  let assert Ok(a1) = g1.decode_pubalpha(ctx1, "{{\\"alpha\\":\\"hello\\"}}")
  let assert Ok(af) = gf.decode_pubalpha(ctxf, "{{\\"alpha\\":\\"hello\\"}}")
  let assert Ok(e1) = g1.encode_pubalpha(ctx1, a1)
  let assert Ok(ef) = gf.encode_pubalpha(ctxf, af)
  let assert True = e1 == ef

  let assert signatures.Materialized(_) = g1.lookup_type(ctx1, "pub_alpha")
  let assert signatures.NotMaterialized(target_ref: "pub_beta", materialized_scope_digest: d_b1) = g1.lookup_type(ctx1, "pub_beta")
  let assert True = d_b1 == g1.materialized_scope_digest
  let assert signatures.NotMaterialized(target_ref: "pub_gamma", ..) = g1.lookup_type(ctx1, "pub_gamma")
  let assert signatures.UnknownTarget(target_ref: "no_such_type") = g1.lookup_type(ctx1, "no_such_type")

  let assert signatures.Materialized(_) = g2.lookup_type(ctx2, "pub_beta")
  let assert signatures.NotMaterialized(target_ref: "pub_gamma", materialized_scope_digest: d_g2) = g2.lookup_type(ctx2, "pub_gamma")
  let assert True = d_g2 == g2.materialized_scope_digest

  let assert signatures.Materialized(signatures.MaterializedDefinition(definition_id: "def_alpha", wire_identity: "AlphaRecord", kind: signatures.ValueDefinition)) = g1.lookup_definition("def_alpha")
  let assert signatures.NotMaterialized(target_ref: "def_beta", ..) = g1.lookup_definition("def_beta")
  let assert signatures.NotMaterialized(target_ref: "def_op", ..) = g1.lookup_definition("def_op")
  let assert signatures.UnknownTarget(target_ref: "no_such_def") = g1.lookup_definition("no_such_def")
  let assert signatures.Materialized(_) = g2.lookup_definition("def_beta")
  let assert signatures.NotMaterialized(target_ref: "def_op", ..) = g2.lookup_definition("def_op")

  let ok_beta = kdl.JsonValueObj([#("count", kdl.JsonValueNum(42))])
  let bad_beta = kdl.JsonValueObj([#("count", kdl.JsonValueNum(999))])
  let assert Ok(Nil) = g1.validate_value(ctx1, "pub_beta", ok_beta)
  let assert Error(_) = g1.validate_value(ctx1, "pub_beta", bad_beta)

  let req_diff_rev = signatures.MaterializationRequirement(
    basis: signatures.GenerationRequirement(..req_s1.basis, library_revision: "2"),
    materialized_scope_digest: req_s1.materialized_scope_digest,
  )
  let assert Error(err_src) = g1.initialize_with_requirement(checked_a, req_diff_rev)
  let assert qf.Mismatched = qf.mismatch_status_at(err_src.mismatch, qf.Source)
  let assert qf.UncheckedBySource(_) = qf.mismatch_status_at(err_src.mismatch, qf.Coordinate)

  let assert Error(err_cs) = g1.initialize_with_requirement(checked_a, req_s2)
  let assert qf.Matched = qf.mismatch_status_at(err_cs.mismatch, qf.Source)
  let assert qf.Mismatched = qf.mismatch_status_at(err_cs.mismatch, qf.Coordinate)

  let req_dg_same = signatures.MaterializationRequirement(
    basis: signatures.GenerationRequirement(..req_s1.basis, graph_sha256: string.repeat("f", 64)),
    materialized_scope_digest: req_s1.materialized_scope_digest,
  )
  let assert Error(err_cg) = g1.initialize_with_requirement(checked_a, req_dg_same)
  let assert qf.Matched = qf.mismatch_status_at(err_cg.mismatch, qf.Source)
  let assert qf.Mismatched = qf.mismatch_status_at(err_cg.mismatch, qf.Coordinate)

  let assert Error(err_tamper) = signatures.admit_materialization_requirement(checked_a, req_s1, g2.materialization_manifest(), req_s1)
  let assert qf.Mismatched = qf.mismatch_status_at(err_tamper.mismatch, qf.Digest)
  let assert qf.Established(td) = qf.mismatch_checks(err_tamper.mismatch).decode
  let assert Ok(qd.Different(_, _)) = dict.get(td, "materialized_scope")
  let assert Ok(qd.Matched(_)) = dict.get(td, "graph")
  let assert Ok(qd.Matched(_)) = dict.get(td, "basis")

  let assert Error(err_dg) = g1.initialize_with_requirement(checked_dg, req_s1)
  let assert qf.Mismatched = qf.mismatch_status_at(err_dg.mismatch, qf.Digest)
  let assert qf.Established(dgd) = qf.mismatch_checks(err_dg.mismatch).decode
  let assert Ok(qd.Different(_, _)) = dict.get(dgd, "graph")
  let assert Ok(qd.Different(_, _)) = dict.get(dgd, "basis")
  let assert Ok(qd.Matched(_)) = dict.get(dgd, "materialized_scope")

  let assert Error(err_dr) = g1.initialize_with_requirement(checked_dr, req_s1)
  let assert qf.Mismatched = qf.mismatch_status_at(err_dr.mismatch, qf.Digest)
  let assert qf.Established(drd) = qf.mismatch_checks(err_dr.mismatch).decode
  let assert Ok(qd.Matched(_)) = dict.get(drd, "graph")
  let assert Ok(qd.Different(_, _)) = dict.get(drd, "basis")
  let assert Ok(qd.Matched(_)) = dict.get(drd, "materialized_scope")
  Nil
}}
""",
        encoding="utf-8",
    )
    run_cmd(["gleam", "run", "-m", "demand_check"], cwd=gleam_dir)

    gf_text = full_path.read_text(encoding="utf-8")
    op_match = re.search(r'pub const ([a-z0-9_]+_identity) = "FetchGamma"', gf_text)
    assert op_match is not None
    sym_match = re.search(r'pub const ([a-z0-9_]+): String = "v1"', gf_text)
    assert sym_match is not None
    for sym_name in ("decode_pubbeta", "ref_pubbeta", op_match.group(1), sym_match.group(1)):
        (gleam_dir / "src/demand_check.gleam").write_text(
            f"import gen_s1 as g1\npub fn main() {{ let _ = g1.{sym_name}\n Nil }}\n",
            encoding="utf-8",
        )
        res = run_cmd(["gleam", "build"], cwd=gleam_dir, expect_ok=False)
        if res.returncode == 0:
            raise RuntimeError(f"Gleam negative check unexpectedly compiled g1.{sym_name}")
        diag = res.stdout + res.stderr
        if sym_name not in diag:
            raise RuntimeError(f"Gleam negative diagnostic did not mention {sym_name}:\n{diag}")


def main() -> int:
    expected_a, exchange_a = build_synthetic_exchange(revision="1", beta_max="100")
    expected_dg, exchange_dg = build_synthetic_exchange(revision="1", beta_max="200")
    expected_dr, exchange_dr = build_synthetic_exchange(revision="2", beta_max="100")

    expected_a_text = json.dumps(expected_a, separators=(",", ":"))
    exchange_a_text = json.dumps(exchange_a, separators=(",", ":"))
    expected_dg_text = json.dumps(expected_dg, separators=(",", ":"))
    exchange_dg_text = json.dumps(exchange_dg, separators=(",", ":"))
    expected_dr_text = json.dumps(expected_dr, separators=(",", ":"))
    exchange_dr_text = json.dumps(exchange_dr, separators=(",", ":"))

    comp_fixture = json.loads(
        (
            ROOT
            / "verification/declaration/signature_admission/examples/accepted-composition.request.json"
        ).read_text(encoding="utf-8")
    )
    comp_expected_text = json.dumps(comp_fixture["expected_basis"], separators=(",", ":"))
    comp_exchange_text = comp_fixture["exchange"]

    gen_bin = generator_binary()
    with tempfile.TemporaryDirectory(prefix="ncoh-demand-e2e-", dir=ROOT) as directory:
        scratch = Path(directory)
        expected_path = scratch / "expected.json"
        input_path = scratch / "exchange.json"
        expected_path.write_text(expected_a_text, encoding="utf-8")
        input_path.write_text(exchange_a_text, encoding="utf-8")

        comp_expected_path = scratch / "comp_expected.json"
        comp_input_path = scratch / "comp_exchange.json"
        comp_expected_path.write_text(comp_expected_text, encoding="utf-8")
        comp_input_path.write_text(comp_exchange_text, encoding="utf-8")

        s1_demand = scratch / "demand_s1.json"
        s2_demand = scratch / "demand_s2.json"
        empty_demand = scratch / "demand_empty.json"
        comp_demand = scratch / "demand_comp.json"
        s1_demand.write_text('{"goals":["ep_alpha"]}', encoding="utf-8")
        s2_demand.write_text('{"goals":["ep_alpha","ep_beta"]}', encoding="utf-8")
        empty_demand.write_text('{"types":[],"definitions":[],"goals":[]}', encoding="utf-8")
        comp_demand.write_text('{"definitions":["operation"]}', encoding="utf-8")

        verify_cli_errors(
            gen_bin,
            expected_path,
            input_path,
            comp_expected_path,
            comp_input_path,
            scratch,
        )

        ts_runtime = str(ROOT / "packages/typescript/adapter/src/index")
        paths: dict[str, dict[str, Path]] = {}
        render_specs = (
            ("s1", expected_path, input_path, s1_demand, "DemandS1"),
            ("s2", expected_path, input_path, s2_demand, "DemandS2"),
            ("full", expected_path, input_path, None, "DemandFull"),
            ("empty", expected_path, input_path, empty_demand, "DemandEmpty"),
            ("comp", comp_expected_path, comp_input_path, comp_demand, "DemandComp"),
        )
        for label, exp_p, inp_p, demand, cls in render_specs:
            paths[label] = {
                "rust": scratch / f"gen_{label}.rs",
                "python": scratch / f"gen_{label}.py",
                "typescript": scratch / f"gen_{label}.js",
                "java": scratch / f"{cls}.java",
                "gleam": scratch / f"gen_{label}.gleam",
            }
            render_target(gen_bin, exp_p, inp_p, paths[label]["rust"], "rust", demand)
            render_target(gen_bin, exp_p, inp_p, paths[label]["python"], "python", demand)
            render_target(
                gen_bin,
                exp_p,
                inp_p,
                paths[label]["typescript"],
                "typescript",
                demand,
                ["--runtime", ts_runtime],
            )
            render_target(
                gen_bin,
                exp_p,
                inp_p,
                paths[label]["java"],
                "java",
                demand,
                ["--java-package", "demand", "--java-class", cls],
            )
            render_target(gen_bin, exp_p, inp_p, paths[label]["gleam"], "gleam", demand)

        non_bmp_digest = verify_python(
            paths["s1"]["python"],
            paths["s2"]["python"],
            paths["full"]["python"],
            paths["empty"]["python"],
            paths["comp"]["python"],
            expected_a,
            exchange_a,
            expected_dg,
            exchange_dg,
            expected_dr,
            exchange_dr,
            comp_expected_text,
            comp_exchange_text,
        )
        verify_typescript(
            paths["s1"]["typescript"],
            paths["s2"]["typescript"],
            paths["full"]["typescript"],
            paths["empty"]["typescript"],
            paths["comp"]["typescript"],
            scratch,
            expected_a_text,
            exchange_a_text,
            expected_dg_text,
            exchange_dg_text,
            expected_dr_text,
            exchange_dr_text,
            comp_expected_text,
            comp_exchange_text,
            non_bmp_digest,
        )
        verify_java(
            paths["s1"]["java"],
            paths["s2"]["java"],
            paths["full"]["java"],
            paths["empty"]["java"],
            paths["comp"]["java"],
            scratch,
            expected_a_text,
            exchange_a_text,
            expected_dg_text,
            exchange_dg_text,
            expected_dr_text,
            exchange_dr_text,
            comp_expected_text,
            comp_exchange_text,
            non_bmp_digest,
        )
        verify_rust(
            paths["s1"]["rust"],
            paths["s2"]["rust"],
            paths["full"]["rust"],
            paths["empty"]["rust"],
            paths["comp"]["rust"],
            scratch,
            expected_a_text,
            exchange_a_text,
            expected_dg_text,
            exchange_dg_text,
            expected_dr_text,
            exchange_dr_text,
            comp_expected_text,
            comp_exchange_text,
            non_bmp_digest,
        )
        verify_gleam(
            paths["s1"]["gleam"],
            paths["s2"]["gleam"],
            paths["full"]["gleam"],
            paths["empty"]["gleam"],
            paths["comp"]["gleam"],
            scratch,
            expected_a_text,
            exchange_a_text,
            expected_dg_text,
            exchange_dg_text,
            expected_dr_text,
            exchange_dr_text,
            comp_expected_text,
            comp_exchange_text,
            non_bmp_digest,
        )

    print(
        json.dumps(
            {
                "status": "passed",
                "targets": ["rust", "python", "typescript", "java", "gleam"],
                "non_bmp_digest": non_bmp_digest,
            },
            sort_keys=True,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
