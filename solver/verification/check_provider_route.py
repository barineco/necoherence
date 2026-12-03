#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 barineco
# SPDX-License-Identifier: AGPL-3.0-only

from __future__ import annotations

import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PROVIDER_ROUTE_CERTIFICATE_RULE = "necoherence-provider-route-certificate@1"


def encode_str(s: str) -> str:
    raw = s.encode("utf-8")
    return f"{len(raw)}:{s};"


def encode_nat(n: int) -> str:
    return f"N{n};"


def encode_list(items: list, fn) -> str:
    return f"L{len(items)}[" + "".join(fn(x) for x in items) + "]"


def encode_opt_str(s: str | None) -> str:
    if s is None:
        return "0;"
    return f"1:{encode_str(s)}"


def encode_pair(pair: list[str]) -> str:
    return f"P({encode_str(pair[0])}{encode_str(pair[1])})"


def step_transition_id(registration_id: str, target_role: str | None, input_sources: list[list[str]]) -> str:
    return (
        "step:"
        + encode_str(registration_id)
        + encode_opt_str(target_role)
        + encode_list(input_sources, encode_pair)
    )


def encode_rep(r: dict) -> str:
    return f"R({encode_str(r['identity'])}{encode_nat(r['revision'])})"


def encode_slot(slot: dict) -> str:
    return f"S({encode_str(slot['role'])}{encode_rep(slot['representation'])})"


def encode_cond(cond: dict) -> str:
    return f"C({encode_str(cond['key'])}{encode_str(cond['value'])})"


def encode_kind(kind: dict) -> str:
    if kind["tag"] == "operation":
        return "op:" + encode_list(kind["provided_guarantees"], encode_cond)
    return "proj;"


def encode_demand(d: dict) -> str:
    return f"D({encode_nat(d['pending'])}{encode_nat(d['in_flight'])}{encode_nat(d['concurrent'])})"


def sort_unique_strings(xs: list[str]) -> list[str]:
    return sorted(set(xs))


def compute_binding_digest(reg: dict) -> str:
    cert = reg["certificate"]
    payload = (
        "necoherence-provider-route-v1|"
        + encode_str(reg["registration_id"])
        + encode_kind(reg["kind"])
        + encode_str(reg["operation_identity"])
        + encode_str(reg["provider_identity"])
        + encode_nat(reg["provider_revision"])
        + encode_str(cert["source_identity"])
        + encode_str(cert["source_revision"])
        + encode_str(cert["owner_rule_revision"])
        + encode_str(cert["owner_certificate_digest"])
        + encode_str(cert["owner_artifact_ref"])
        + encode_list(reg["input_slots"], encode_slot)
        + encode_rep(reg["output_type"])
        + encode_list(reg["required_conditions"], encode_cond)
        + encode_demand(reg["resource_demand"])
        + encode_list(sort_unique_strings(cert["residuals"]), encode_str)
    )
    return hashlib.sha256(payload.encode("utf-8")).hexdigest()


def rep(identity: str, revision: int) -> dict:
    return {"identity": identity, "revision": revision}


def slot(role: str, identity: str, revision: int) -> dict:
    return {"role": role, "representation": rep(identity, revision)}


def cond(key: str, value: str) -> dict:
    return {"key": key, "value": value}


def demand_res(pending: int, in_flight: int, concurrent: int) -> dict:
    return {"pending": pending, "in_flight": in_flight, "concurrent": concurrent}


def budget(limit: int, pending: int | None = None, in_flight: int | None = None, concurrent: int | None = None) -> dict:
    return {
        "pending_maximum": {"resource": "pending", "maximum": limit if pending is None else pending},
        "in_flight_maximum": {"resource": "in_flight", "maximum": limit if in_flight is None else in_flight},
        "concurrent_maximum": {"resource": "concurrent", "maximum": limit if concurrent is None else concurrent},
    }


def mk_reg(
    reg_id: str,
    kind: dict,
    op_id: str,
    prov_id: str,
    prov_rev: int,
    slots: list[dict],
    out_type: dict,
    conds: list[dict] | None = None,
    res: dict | None = None,
    residuals: list[str] | None = None,
) -> dict:
    reg = {
        "registration_id": reg_id,
        "kind": kind,
        "operation_identity": op_id,
        "provider_identity": prov_id,
        "provider_revision": prov_rev,
        "input_slots": slots,
        "output_type": out_type,
        "certificate": {
            "rule_revision": PROVIDER_ROUTE_CERTIFICATE_RULE,
            "source_identity": f"src:{prov_id}",
            "source_revision": f"v{prov_rev}",
            "owner_rule_revision": "owner-rule@1",
            "owner_certificate_digest": f"owner-digest:{reg_id}",
            "owner_artifact_ref": f"artifact:{reg_id}",
            "declared_digest": "",
            "residuals": list(residuals or []),
        },
        "required_conditions": list(conds or []),
        "resource_demand": res if res is not None else demand_res(1, 1, 1),
    }
    reg["certificate"]["declared_digest"] = compute_binding_digest(reg)
    return reg


def op_kind(guarantees: list[dict] | None = None) -> dict:
    return {"tag": "operation", "provided_guarantees": list(guarantees or [])}


def proj_kind() -> dict:
    return {"tag": "projection"}


def expect_reg(reg: dict) -> dict:
    return {
        "registration_id": reg["registration_id"],
        "expected_source_identity": reg["certificate"]["source_identity"],
        "expected_source_revision": reg["certificate"]["source_revision"],
        "expected_owner_rule_revision": reg["certificate"]["owner_rule_revision"],
        "expected_owner_certificate_digest": reg["certificate"]["owner_certificate_digest"],
        "expected_owner_artifact_ref": reg["certificate"]["owner_artifact_ref"],
        "expected_operation_identity": reg["operation_identity"],
        "expected_kind_tag": reg["kind"]["tag"],
        "expected_provider_identity": reg["provider_identity"],
        "expected_provider_revision": reg["provider_revision"],
        "expected_declared_digest": reg["certificate"]["declared_digest"],
        "expected_residuals": sort_unique_strings(reg["certificate"]["residuals"]),
    }


def avail_ok(reg_id: str) -> dict:
    return {"registration_id": reg_id, "availability": {"kind": "available"}}


def avail_no(reg_id: str, reason: str) -> dict:
    return {"registration_id": reg_id, "availability": {"kind": "unavailable", "reason": reason}}


def cost_entry(reg_id: str, cost: int) -> dict:
    return {
        "registration_id": reg_id,
        "cost_input": {
            "evidence": {
                "identifier": f"cost:{reg_id}",
                "digest": f"digest:{reg_id}",
                "artifact_path": f"cost/{reg_id}.json",
            },
            "estimated_cost": cost,
        },
    }


def default_limits(
    max_bindings: int = 64,
    max_search_steps: int = 64,
    max_candidates: int = 16,
    max_worklist_iterations: int = 32,
    max_projection_depth: int = 3,
) -> dict:
    return {
        "domain_bound": {
            "target_identity": "cmp:route",
            "index": 0,
            "revision": 1,
            "max_bindings": max_bindings,
            "max_search_steps": max_search_steps,
        },
        "max_candidates": max_candidates,
        "max_worklist_iterations": max_worklist_iterations,
        "max_projection_depth": max_projection_depth,
    }


def default_initial_state(limit: int = 10) -> dict:
    return {
        "policy": "fifo",
        "progression_budget": budget(limit),
        "configured_safety_limit": budget(limit),
    }


def default_context(
    start_mode: str = "execute_now",
    observed_at: int = 12,
    cap_observed_at: int = 10,
    max_age: int = 5,
    obs_limit: int = 10,
) -> dict:
    req_id = {"kind": "route", "provenance": "compare", "revision": 1}
    return {
        "request_identity": req_id,
        "environment_specification": {"max_observation_age": max_age},
        "capacity_observation": {
            "observed": budget(obs_limit),
            "observed_at": cap_observed_at,
        },
        "observed_at": observed_at,
        "footprint": {
            "reads": ["in"],
            "writes": ["out"],
            "effect_class": "pure",
        },
        "permission": {
            "kind": "permitted",
            "request_identity": req_id,
            "evidence": [],
        },
        "start_mode": start_mode,
    }


def make_case(
    name: str,
    registrations: list[dict],
    demand: dict,
    availabilities: list[dict] | None = None,
    expectations: list[dict] | None = None,
    cost_inputs: list[dict] | None = None,
    limits: dict | None = None,
    initial_state: dict | None = None,
    context: dict | None = None,
    certificate_checks: list[dict] | None = None,
    override_candidates: list[dict] | None = None,
    restrict_exclude_registration_id: str | None = None,
) -> dict:
    return {
        "name": name,
        "registrations": registrations,
        "availabilities": [avail_ok(r["registration_id"]) for r in registrations]
        if availabilities is None
        else availabilities,
        "demand": demand,
        "expectations": [expect_reg(r) for r in registrations]
        if expectations is None
        else expectations,
        "cost_inputs": [cost_entry(r["registration_id"], 10) for r in registrations]
        if cost_inputs is None
        else cost_inputs,
        "limits": default_limits() if limits is None else limits,
        "initial_state": default_initial_state() if initial_state is None else initial_state,
        "context": default_context() if context is None else context,
        "certificate_checks": list(certificate_checks or []),
        "override_candidates": override_candidates,
        "restrict_exclude_registration_id": restrict_exclude_registration_id,
    }


def build_cases() -> list[dict]:
    cases: list[dict] = []

    reg_direct = mk_reg(
        "reg-direct",
        op_kind([cond("g", "exact")]),
        "op:solve",
        "prov-direct",
        1,
        [slot("lhs", "rep:a", 1)],
        rep("rep:out", 1),
        res=demand_res(1, 1, 1),
    )
    reg_proj = mk_reg(
        "reg-proj",
        proj_kind(),
        "op:proj",
        "prov-proj",
        1,
        [slot("src", "rep:a", 1)],
        rep("rep:b", 1),
        res=demand_res(1, 0, 0),
    )
    reg_via_b = mk_reg(
        "reg-via-b",
        op_kind([cond("g", "exact")]),
        "op:solve",
        "prov-b",
        2,
        [slot("lhs", "rep:b", 1)],
        rep("rep:out", 1),
        res=demand_res(1, 1, 1),
    )
    demand_basic = {
        "operation_identity": "op:solve",
        "available_inputs": [
            {"role": "lhs", "representation": rep("rep:a", 1), "token_identity": "tok-0"}
        ],
        "required_output": rep("rep:out", 1),
        "environment_conditions": [],
        "required_guarantees": [cond("g", "exact")],
    }
    cases.append(
        make_case(
            "two_hop_cheaper_than_direct_execute_now",
            [reg_direct, reg_proj, reg_via_b],
            demand_basic,
            cost_inputs=[
                cost_entry("reg-direct", 80),
                cost_entry("reg-proj", 10),
                cost_entry("reg-via-b", 15),
            ],
            context=default_context(start_mode="execute_now"),
        )
    )
    cases.append(
        make_case(
            "start_mode_submit_only",
            [reg_direct, reg_proj, reg_via_b],
            demand_basic,
            cost_inputs=[
                cost_entry("reg-direct", 80),
                cost_entry("reg-proj", 10),
                cost_entry("reg-via-b", 15),
            ],
            context=default_context(start_mode="submit_only"),
        )
    )
    cases.append(
        make_case(
            "start_mode_remain_pending",
            [reg_direct, reg_proj, reg_via_b],
            demand_basic,
            cost_inputs=[
                cost_entry("reg-direct", 80),
                cost_entry("reg-proj", 10),
                cost_entry("reg-via-b", 15),
            ],
            context=default_context(start_mode="remain_pending"),
        )
    )

    reg_bin = mk_reg(
        "reg-bin",
        op_kind(),
        "op:combine",
        "prov-bin",
        1,
        [slot("lhs", "rep:x", 1), slot("rhs", "rep:y", 1)],
        rep("rep:out", 1),
    )
    reg_proj_xy = mk_reg(
        "reg-proj-xy",
        proj_kind(),
        "op:proj",
        "prov-xy",
        1,
        [slot("arg", "rep:x", 1)],
        rep("rep:y", 1),
        res=demand_res(1, 0, 0),
    )
    reg_unrelated = mk_reg(
        "reg-unrelated",
        op_kind(),
        "op:other",
        "prov-other",
        1,
        [slot("lhs", "rep:x", 1)],
        rep("rep:out", 1),
    )
    cases.append(
        make_case(
            "two_arg_same_type_role_separation_and_unrelated_op",
            [reg_bin, reg_proj_xy, reg_unrelated],
            {
                "operation_identity": "op:combine",
                "available_inputs": [
                    {"role": "lhs", "representation": rep("rep:x", 1), "token_identity": "tok-l"},
                    {"role": "rhs", "representation": rep("rep:x", 1), "token_identity": "tok-r"},
                ],
                "required_output": rep("rep:out", 1),
                "environment_conditions": [],
                "required_guarantees": [],
            },
        )
    )

    reg_ab = mk_reg("reg-ab", proj_kind(), "op:p", "p-ab", 1, [slot("in", "t:a", 1)], rep("t:b", 1), res=demand_res(1, 0, 0))
    reg_ac = mk_reg("reg-ac", proj_kind(), "op:p", "p-ac", 1, [slot("in", "t:a", 1)], rep("t:c", 1), res=demand_res(1, 0, 0))
    reg_bd = mk_reg("reg-bd", proj_kind(), "op:p", "p-bd", 1, [slot("in", "t:b", 1)], rep("t:d", 1), res=demand_res(1, 0, 0))
    reg_cd = mk_reg("reg-cd", proj_kind(), "op:p", "p-cd", 1, [slot("in", "t:c", 1)], rep("t:d", 1), res=demand_res(1, 0, 0))
    reg_ba = mk_reg("reg-ba", proj_kind(), "op:p", "p-ba", 1, [slot("in", "t:b", 1)], rep("t:a", 1), res=demand_res(1, 0, 0))
    reg_op_d = mk_reg("reg-op-d", op_kind(), "op:final", "p-op", 1, [slot("x", "t:d", 1)], rep("t:out", 1))
    cases.append(
        make_case(
            "diamond_and_cyclic_projection_chain_blocking",
            [reg_ab, reg_ac, reg_bd, reg_cd, reg_ba, reg_op_d],
            {
                "operation_identity": "op:final",
                "available_inputs": [
                    {"role": "x", "representation": rep("t:a", 1), "token_identity": "tok-0"}
                ],
                "required_output": rep("t:out", 1),
                "environment_conditions": [],
                "required_guarantees": [],
            },
            limits=default_limits(max_projection_depth=4),
        )
    )

    demand_eval = {
        "operation_identity": "op:eval",
        "available_inputs": [
            {"role": "x", "representation": rep("t:a", 1), "token_identity": "tok-0"}
        ],
        "required_output": rep("t:out", 1),
        "environment_conditions": [],
        "required_guarantees": [],
    }
    reg_stale0 = mk_reg("reg-stale0", op_kind(), "op:eval", "p0", 1, [slot("x", "t:a", 2)], rep("t:out", 1))
    cases.append(make_case("depth0_revision_mismatch", [reg_stale0], demand_eval))

    reg_proj_ab = mk_reg("reg-proj-ab", proj_kind(), "op:p", "pp", 1, [slot("in", "t:a", 1)], rep("t:b", 1), res=demand_res(1, 0, 0))
    reg_stale1 = mk_reg("reg-stale1", op_kind(), "op:eval", "p1", 1, [slot("x", "t:b", 2)], rep("t:out", 1))
    cases.append(make_case("depth1_revision_mismatch", [reg_proj_ab, reg_stale1], demand_eval))

    reg_out_rev = mk_reg("reg-out-rev", op_kind(), "op:eval", "p2", 1, [slot("x", "t:a", 1)], rep("t:out", 2))
    cases.append(make_case("output_revision_mismatch", [reg_out_rev], demand_eval))

    reg_ok = mk_reg("reg-ok", op_kind([cond("g", "ok")]), "op:eval", "p-ok", 1, [slot("x", "t:a", 1)], rep("t:out", 1), conds=[cond("env", "profile-a")])
    exp_ok = expect_reg(reg_ok)
    tampered_owner = copy.deepcopy(reg_ok)
    tampered_owner["certificate"]["owner_certificate_digest"] = "tampered-owner"
    tampered_demand = copy.deepcopy(reg_ok)
    tampered_demand["resource_demand"]["pending"] = 9
    tampered_source = copy.deepcopy(reg_ok)
    tampered_source["certificate"]["source_identity"] = "src:tampered"
    tampered_rule = copy.deepcopy(reg_ok)
    tampered_rule["certificate"]["rule_revision"] = "wrong-rule@9"
    reg_res_actual = mk_reg("reg-res", op_kind(), "op:eval", "p-res", 1, [slot("x", "t:a", 1)], rep("t:out", 1), residuals=["res:actual"])
    exp_res_expected = expect_reg(reg_res_actual)
    exp_res_expected["expected_residuals"] = ["res:expected"]
    reg_res_comma = mk_reg("reg-res-c", op_kind(), "op:eval", "p-rc", 1, [slot("x", "t:a", 1)], rep("t:out", 1), residuals=["a, b"])
    exp_res_split = expect_reg(reg_res_comma)
    exp_res_split["expected_residuals"] = ["a", "b"]
    reg_res_split = mk_reg("reg-res-s", op_kind(), "op:eval", "p-rs", 1, [slot("x", "t:a", 1)], rep("t:out", 1), residuals=["a", "b"])
    exp_res_comma = expect_reg(reg_res_split)
    exp_res_comma["expected_residuals"] = ["a, b"]
    cases.append(
        make_case(
            "certificate_tampering_all_stages",
            [tampered_demand, reg_res_actual],
            demand_eval,
            expectations=[exp_ok, exp_res_expected],
            certificate_checks=[
                {"label": "valid", "registration": reg_ok, "expectation": exp_ok},
                {"label": "tampered_owner", "registration": tampered_owner, "expectation": exp_ok},
                {"label": "tampered_demand", "registration": tampered_demand, "expectation": exp_ok},
                {"label": "tampered_source", "registration": tampered_source, "expectation": exp_ok},
                {"label": "tampered_rule", "registration": tampered_rule, "expectation": exp_ok},
                {"label": "tampered_residual", "registration": reg_res_actual, "expectation": exp_res_expected},
                {"label": "residual_comma_vs_split", "registration": reg_res_comma, "expectation": exp_res_split},
                {"label": "residual_split_vs_comma", "registration": reg_res_split, "expectation": exp_res_comma},
            ],
        )
    )

    reg_fresh = mk_reg("reg-fresh", op_kind(), "op:eval", "pf", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    reg_triv = mk_reg("reg-triv", proj_kind(), "op:p", "pt", 1, [slot("in", "t:a", 1)], rep("t:a", 1))
    cases.append(
        make_case(
            "duplicate_registration_and_trivial_projection",
            [reg_fresh, copy.deepcopy(reg_fresh), reg_triv],
            demand_eval,
        )
    )
    cases.append(
        make_case(
            "duplicate_demand_input_role",
            [reg_fresh],
            {
                "operation_identity": "op:eval",
                "available_inputs": [
                    {"role": "x", "representation": rep("t:a", 1), "token_identity": "tok-0"},
                    {"role": "x", "representation": rep("t:a", 1), "token_identity": "tok-1"},
                ],
                "required_output": rep("t:out", 1),
                "environment_conditions": [],
                "required_guarantees": [],
            },
        )
    )

    reg_unavail = mk_reg("reg-unavail", op_kind(), "op:eval", "pu", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    reg_avail_missing = mk_reg("reg-avail-missing", op_kind(), "op:eval", "pm", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    reg_cond = mk_reg("reg-cond", op_kind([cond("g", "strong")]), "op:eval", "pc", 1, [slot("x", "t:a", 1)], rep("t:out", 1), conds=[cond("env", "required")])
    reg_guar = mk_reg("reg-guar", op_kind([cond("g", "weak")]), "op:eval", "pg", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    cases.append(
        make_case(
            "availability_missing_unavailable_applicability_and_guarantee_rejected",
            [reg_unavail, reg_avail_missing, reg_cond, reg_guar],
            {
                "operation_identity": "op:eval",
                "available_inputs": [
                    {"role": "x", "representation": rep("t:a", 1), "token_identity": "tok-0"}
                ],
                "required_output": rep("t:out", 1),
                "environment_conditions": [],
                "required_guarantees": [cond("g", "strong")],
            },
            availabilities=[
                avail_no("reg-unavail", "offline"),
                avail_ok("reg-cond"),
                avail_ok("reg-guar"),
            ],
        )
    )
    cases.append(
        make_case(
            "no_registrations",
            [],
            demand_eval,
        )
    )
    cases.append(
        make_case(
            "cost_input_missing_rejected",
            [reg_fresh],
            demand_eval,
            cost_inputs=[],
        )
    )
    cases.append(
        make_case(
            "duplicate_cost_input_rejected",
            [reg_fresh],
            demand_eval,
            cost_inputs=[cost_entry("reg-fresh", 5), cost_entry("reg-fresh", 7)],
        )
    )

    cases.append(
        make_case(
            "stale_capacity_observation_preserves_state",
            [reg_fresh],
            demand_eval,
            context=default_context(observed_at=20, cap_observed_at=10, max_age=5),
        )
    )
    reg_heavy = mk_reg("reg-heavy", op_kind(), "op:eval", "ph", 1, [slot("x", "t:a", 1)], rep("t:out", 1), res=demand_res(100, 1, 1))
    cases.append(
        make_case(
            "safety_limit_exceeded_preserves_state",
            [reg_heavy],
            demand_eval,
            initial_state=default_initial_state(limit=5),
            context=default_context(obs_limit=5),
        )
    )

    cases.append(
        make_case(
            "max_bindings_one_stale_and_fresh_coexist",
            [reg_stale0, reg_fresh],
            demand_eval,
            limits=default_limits(max_bindings=1, max_projection_depth=0),
        )
    )
    cases.append(
        make_case(
            "max_worklist_iterations_zero",
            [reg_fresh],
            demand_eval,
            limits=default_limits(max_worklist_iterations=0),
        )
    )
    cases.append(
        make_case(
            "max_candidates_zero",
            [reg_fresh],
            demand_eval,
            limits=default_limits(max_candidates=0),
        )
    )

    reg_op_b = mk_reg("reg-op-b", op_kind(), "op:eval", "pb2", 1, [slot("x", "t:b", 1)], rep("t:out", 1))
    cases.append(
        make_case(
            "unreachable_closure_via_restrict_solver_input",
            [reg_proj_ab, reg_op_b],
            demand_eval,
            restrict_exclude_registration_id="reg-proj-ab",
        )
    )

    cases.append(
        make_case(
            "forged_candidate_rejected_by_select_admitted_route",
            [reg_fresh],
            demand_eval,
            override_candidates=[
                {
                    "steps": [
                        {
                            "registration_id": "reg-fresh",
                            "target_role": None,
                            "input_sources": [["x", "in:1:x;5:tok-0;"]],
                        }
                    ],
                    "reachability_witness": {
                        "path": ["forged-transition-id"],
                        "final_marking": {"places": []},
                    },
                }
            ],
        )
    )

    reg_fresh2 = mk_reg("reg-fresh2", op_kind(), "op:eval", "pf2", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    cases.append(
        make_case(
            "binding_bound_exhausted",
            [reg_fresh, reg_fresh2],
            demand_eval,
            limits=default_limits(max_bindings=1, max_projection_depth=0),
        )
    )

    reg_dup_slot = mk_reg("reg-dup-slot", op_kind(), "op:eval", "pds", 1, [slot("x", "t:a", 1), slot("x", "t:a", 1)], rep("t:out", 1))
    reg_dup_av = mk_reg("reg-dup-av", op_kind(), "op:eval", "pda", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    reg_miss_exp = mk_reg("reg-miss-exp", op_kind(), "op:eval", "pme", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    reg_dup_exp = mk_reg("reg-dup-exp", op_kind(), "op:eval", "pde", 1, [slot("x", "t:a", 1)], rep("t:out", 1))
    cases.append(
        make_case(
            "expectation_missing_duplicate_availability_and_slot_role",
            [reg_dup_slot, reg_dup_av, reg_miss_exp, reg_dup_exp],
            demand_eval,
            availabilities=[
                avail_ok("reg-dup-slot"),
                avail_ok("reg-dup-av"),
                avail_ok("reg-dup-av"),
                avail_ok("reg-miss-exp"),
                avail_ok("reg-dup-exp"),
            ],
            expectations=[
                expect_reg(reg_dup_slot),
                expect_reg(reg_dup_av),
                expect_reg(reg_dup_exp),
                expect_reg(reg_dup_exp),
            ],
        )
    )

    denied_ctx = default_context()
    denied_ctx["permission"] = {
        "kind": "denied",
        "request_identity": denied_ctx["request_identity"],
        "reason": "policy-denied",
    }
    cases.append(
        make_case(
            "meaning_denied_preserves_state",
            [reg_fresh],
            demand_eval,
            context=denied_ctx,
        )
    )

    coord_ctx = default_context()
    coord_ctx["capacity_observation"]["observed"]["pending_maximum"]["resource"] = "mismatch-coord"
    cases.append(
        make_case(
            "resource_coordinate_mismatch_preserves_state",
            [reg_fresh],
            demand_eval,
            context=coord_ctx,
        )
    )

    reg_cyc_ab = mk_reg("reg-cyc-ab", proj_kind(), "op:p", "p-cab", 1, [slot("in", "t:a", 1)], rep("t:b", 1), res=demand_res(1, 0, 0))
    reg_cyc_ba = mk_reg("reg-cyc-ba", proj_kind(), "op:p", "p-cba", 1, [slot("in", "t:b", 1)], rep("t:a", 1), res=demand_res(1, 0, 0))
    s1_id = step_transition_id("reg-cyc-ab", "x", [["in", "in:1:x;5:tok-0;"]])
    s2_id = step_transition_id("reg-cyc-ba", "x", [["in", s1_id]])
    s3_id = step_transition_id("reg-cyc-ab", "x", [["in", s2_id]])
    s4_id = step_transition_id("reg-op-b", None, [["x", s3_id]])
    cases.append(
        make_case(
            "cyclic_projection_chain_override_rejected",
            [reg_cyc_ab, reg_cyc_ba, reg_op_b],
            demand_eval,
            override_candidates=[
                {
                    "steps": [
                        {"registration_id": "reg-cyc-ab", "target_role": "x", "input_sources": [["in", "in:1:x;5:tok-0;"]]},
                        {"registration_id": "reg-cyc-ba", "target_role": "x", "input_sources": [["in", s1_id]]},
                        {"registration_id": "reg-cyc-ab", "target_role": "x", "input_sources": [["in", s2_id]]},
                        {"registration_id": "reg-op-b", "target_role": None, "input_sources": [["x", s3_id]]},
                    ],
                    "reachability_witness": {
                        "path": [s1_id, s2_id, s3_id, s4_id],
                        "final_marking": {"places": []},
                    },
                }
            ],
        )
    )

    cases.append(
        make_case(
            "arbitrary_precision_limits_above_u64_max",
            [reg_fresh],
            demand_eval,
            limits=default_limits(
                max_candidates=2**64,
                max_worklist_iterations=2**64,
                max_projection_depth=2,
            ),
        )
    )

    return cases


def run_command(cmd: list[str], cwd: Path, env: dict[str, str] | None = None) -> str:
    proc = subprocess.run(
        cmd,
        cwd=str(cwd),
        env=env,
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        sys.stderr.write(f"command failed ({proc.returncode}): {' '.join(cmd)}\n")
        if proc.stdout:
            sys.stderr.write(f"stdout:\n{proc.stdout}\n")
        if proc.stderr:
            sys.stderr.write(f"stderr:\n{proc.stderr}\n")
        raise SystemExit(1)
    return proc.stdout


def compare_outputs(lean_doc: dict, rust_doc: dict) -> None:
    lean_wf = lean_doc.get("witness_failure_keys")
    rust_wf = rust_doc.get("witness_failure_keys")
    if lean_wf != rust_wf:
        sys.stderr.write("Lean vs Rust mismatch in witness_failure_keys:\n")
        sys.stderr.write(f"  lean: {json.dumps(lean_wf, ensure_ascii=False)}\n")
        sys.stderr.write(f"  rust: {json.dumps(rust_wf, ensure_ascii=False)}\n")
        raise SystemExit(1)
    assert isinstance(lean_wf, list) and len(lean_wf) == 22
    keys = [entry["key"] for entry in lean_wf]
    assert len(set(keys)) == len(keys), "duplicate residual key among WitnessFailure samples"
    for idx in range(20):
        tag = f"22:{idx:02d}"
        assert any(tag in k for k in keys), f"missing WitnessFailure constructor tag {tag}"
    lean_results = lean_doc["results"]
    rust_results = rust_doc["results"]
    if len(lean_results) != len(rust_results):
        sys.stderr.write(f"case count mismatch: lean={len(lean_results)} rust={len(rust_results)}\n")
        raise SystemExit(1)
    for lean_case, rust_case in zip(lean_results, rust_results):
        if lean_case != rust_case:
            name = lean_case.get("case", "<unknown>")
            sys.stderr.write(f"Lean vs Rust mismatch in case '{name}':\n")
            for key in sorted(set(lean_case.keys()) | set(rust_case.keys())):
                if lean_case.get(key) != rust_case.get(key):
                    sys.stderr.write(f"  field '{key}':\n")
                    sys.stderr.write(f"    lean: {json.dumps(lean_case.get(key), ensure_ascii=False)}\n")
                    sys.stderr.write(f"    rust: {json.dumps(rust_case.get(key), ensure_ascii=False)}\n")
            raise SystemExit(1)


def main() -> int:
    cases = build_cases()
    with tempfile.TemporaryDirectory(prefix="necoherence-provider-route-") as tmpdir:
        cases_path = Path(tmpdir) / "provider_route_cases.json"
        cases_path.write_text(json.dumps({"cases": cases}, ensure_ascii=False), encoding="utf-8")

        run_command(
            ["lake", "build", "NecoherenceSolver", "NecoherenceSolverTest"],
            cwd=ROOT / "solver" / "lean",
        )
        lean_env = dict(os.environ)
        lean_env["PR_CASES"] = str(cases_path)
        lean_stdout = run_command(
            ["lake", "env", "lean", "../verification/provider_route_lean_runner.lean"],
            cwd=ROOT / "solver" / "lean",
            env=lean_env,
        )
        rust_stdout = run_command(
            [
                "cargo",
                "run",
                "--quiet",
                "--manifest-path",
                str(ROOT / "solver" / "rust" / "Cargo.toml"),
                "--example",
                "provider_route_compare",
                "--",
                str(cases_path),
            ],
            cwd=ROOT,
        )

    lean_doc = json.loads(lean_stdout)
    rust_doc = json.loads(rust_stdout)
    compare_outputs(lean_doc, rust_doc)

    for case_result in lean_doc["results"]:
        if case_result["case"] == "two_hop_cheaper_than_direct_execute_now":
            assert case_result["selection"]["outcome"]["kind"] == "selected"
            assert case_result["selection"]["outcome"]["registration_path"] == ["reg-proj", "reg-via-b"]
        elif case_result["case"] == "unreachable_closure_via_restrict_solver_input":
            assert case_result["restrict_check"]["status"] == "checked"
            assert case_result["restrict_check"]["reachability"]["status"] == "unreachable"
        elif case_result["case"] == "forged_candidate_rejected_by_select_admitted_route":
            assert case_result["selection"]["outcome"]["kind"] == "residual"
            assert case_result["selection"]["outcome"]["residual_kind"]["kind"] == "witness_verification_failed"
            assert case_result["selection"]["next_state_unchanged"] is True
        elif case_result["case"] == "certificate_tampering_all_stages":
            by_label = {item["label"]: item for item in case_result["certificate_checks"]}
            assert by_label["tampered_residual"]["status"] == "err"
            assert by_label["residual_comma_vs_split"]["status"] == "err"
            assert by_label["residual_split_vs_comma"]["status"] == "err"
            assert by_label["residual_comma_vs_split"]["failure_key"] != by_label["residual_split_vs_comma"]["failure_key"]
        elif case_result["case"] == "cyclic_projection_chain_override_rejected":
            assert case_result["selection"]["outcome"]["kind"] == "residual"
            assert case_result["selection"]["outcome"]["residual_kind"]["kind"] == "witness_verification_failed"
            assert any("18:10:reg-cyc-ab;1:x;" in r["canonical_key"] for r in case_result["selection"]["outcome"]["candidate_residuals"])
        elif case_result["case"] == "meaning_denied_preserves_state":
            assert case_result["selection"]["outcome"]["kind"] == "residual"
            assert case_result["selection"]["outcome"]["residual_kind"]["kind"] == "resource_admission_rejected"
            assert case_result["selection"]["next_state_unchanged"] is True
        elif case_result["case"] == "resource_coordinate_mismatch_preserves_state":
            assert case_result["selection"]["outcome"]["kind"] == "residual"
            assert case_result["selection"]["outcome"]["residual_kind"]["kind"] == "resource_admission_rejected"
            assert case_result["selection"]["next_state_unchanged"] is True
        elif case_result["case"] == "arbitrary_precision_limits_above_u64_max":
            assert case_result["selection"]["outcome"]["kind"] == "selected"

    print(f"provider-route Lean/Rust comparison passed ({len(cases)} cases, exact field equality)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
