// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use std::env;
use std::fs;
use std::io::Write;
use std::sync::Arc;

use necoherence::dynamic_admission::{
    admission_progression, admission_provenance, admission_safety_limit, admission_state_of,
    AdmissionDecision, AdmissionProvenance, CapacityObservation, DynamicAdmissionState,
    EnvironmentSpecification,
};
use necoherence::provider_route::{
    admit_provider_certificate, canonical_residual_key, encode_coordinate,
    registration_binding_digest, select_admitted_route, AvailableInput, CandidateInspection,
    CandidateResidual, CandidateRoute, CandidateStep, CandidateValidationFailure,
    CertificateExpectation, ConditionEntry, InputSlot, InspectionStatus, ProviderAvailability,
    ProviderAvailabilityEntry, ProviderCertificateRef, ProviderCostEntry, ProviderRegistration,
    RegistrationKind, RegistrationKindTag, RepresentationType, RouteCostInput, RouteDemand,
    RouteResidualKind, RouteSelectionContext, RouteSelectionOutcome, RouteStartMode, SelectedStep,
};
use necoherence::request_progression::{
    empty, progression_budget, progression_current_identity, progression_entries,
    progression_policy, progression_revision, AdapterCommand, ConfiguredSafetyLimit, CostSelection,
    EvidenceVersion, MeaningPermission, PermissionDenial, RequestEffectClass, RequestEntry,
    RequestFootprint, RequestIdentity, RequestPhase, RequestPolicy, ResourceBudget, ResourceDemand,
};
use necoherence::semantic_composition::{
    FailureEmbeddingId, InclusionFailure, InputId, OutcomeId, PortId, ProducerRef,
    ProjectionFailure, SiteId, TypeObligation, TypeObligationReason, TypePair, ValueRef,
    WitnessFailure,
};
use necoherence::semantic_types::{
    OccurrenceRef, PathStep, ProfileRef, SemanticObligation, SemanticReason, SlotContract,
    SourceRef, TypeRef,
};
use necoherence::typed_mapping::{
    ClosureWitness, ColoredToken, DomainBound, InvalidReason, Marking, ReachabilityResult,
    ReachabilityWitness, TokenKind, UnknownReason,
};
use necoherence::Nat;
use necoherence_solver::provider_route_solver::{
    build_candidate_solver_input, inspect_candidates, restrict_solver_input, CandidateBuildOutcome,
    CandidateSearchLimits,
};
use necoherence_solver::typed_mapping_solver::check_reachability;

#[derive(Clone, Debug)]
enum J {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

struct Reader<'a> {
    text: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            pos: 0,
        }
    }

    fn fail<T>(&self, message: &str) -> Result<T, String> {
        Err(format!("{message} at offset {}", self.pos))
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.text.get(self.pos) {
            if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.pos).copied()
    }

    fn expect(&mut self, b: u8) -> Result<(), String> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            self.fail(&format!("expected '{}'", b as char))
        }
    }

    fn value(&mut self) -> Result<J, String> {
        self.skip_ws();
        match self.peek() {
            None => self.fail("unexpected end of input"),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(J::Str(self.string()?)),
            Some(b't') => self.keyword("true", J::Bool(true)),
            Some(b'f') => self.keyword("false", J::Bool(false)),
            Some(b'n') => self.keyword("null", J::Null),
            Some(_) => self.number(),
        }
    }

    fn keyword(&mut self, word: &str, value: J) -> Result<J, String> {
        let end = self.pos.saturating_add(word.len());
        if self.text.get(self.pos..end) == Some(word.as_bytes()) {
            self.pos = end;
            Ok(value)
        } else {
            self.fail(&format!("expected {word}"))
        }
    }

    fn number(&mut self) -> Result<J, String> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let digits = self
            .text
            .get(start..self.pos)
            .and_then(|slice| std::str::from_utf8(slice).ok())
            .ok_or_else(|| "bad number slice".to_owned())?;
        if digits.is_empty() {
            return self.fail("expected number");
        }
        digits
            .parse::<Nat>()
            .map(|_| J::Num(digits.to_owned()))
            .map_err(|e| format!("bad number {digits}: {e}"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            match self.peek() {
                None => return self.fail("unterminated string"),
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    match self.peek() {
                        Some(b'"') => out.push('"'),
                        Some(b'\\') => out.push('\\'),
                        Some(b'/') => out.push('/'),
                        Some(b'n') => out.push('\n'),
                        Some(b't') => out.push('\t'),
                        Some(b'r') => out.push('\r'),
                        Some(b'b') => out.push('\u{0008}'),
                        Some(b'f') => out.push('\u{000C}'),
                        Some(b'u') => {
                            let hex = self.text.get(self.pos + 1..self.pos + 5);
                            if let Some(hex) = hex {
                                let code = std::str::from_utf8(hex)
                                    .ok()
                                    .and_then(|h| u32::from_str_radix(h, 16).ok());
                                match code.and_then(char::from_u32) {
                                    Some(c) => {
                                        out.push(c);
                                        self.pos += 4;
                                    }
                                    None => return self.fail("bad \\u escape"),
                                }
                            } else {
                                return self.fail("bad \\u escape");
                            }
                        }
                        _ => return self.fail("bad escape"),
                    }
                    self.pos += 1;
                }
                Some(_) => {
                    let rest = self
                        .text
                        .get(self.pos..)
                        .and_then(|slice| std::str::from_utf8(slice).ok())
                        .ok_or_else(|| "bad utf-8 slice".to_owned())?;
                    let mut chars = rest.chars();
                    match chars.next() {
                        Some(c) => {
                            out.push(c);
                            self.pos += c.len_utf8();
                        }
                        None => return self.fail("unterminated string"),
                    }
                }
            }
        }
    }

    fn array(&mut self) -> Result<J, String> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(J::Arr(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(J::Arr(items));
                }
                _ => return self.fail("expected ',' or ']'"),
            }
        }
    }

    fn object(&mut self) -> Result<J, String> {
        self.expect(b'{')?;
        let mut fields = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(J::Obj(fields));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.value()?;
            fields.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(J::Obj(fields));
                }
                _ => return self.fail("expected ',' or '}'"),
            }
        }
    }
}

fn get<'a>(j: &'a J, key: &str) -> Result<&'a J, String> {
    match j {
        J::Obj(fields) => fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
            .ok_or_else(|| format!("missing field {key}")),
        _ => Err(format!("expected object for field {key}")),
    }
}

fn jstr<'a>(j: &'a J, key: &str) -> Result<&'a str, String> {
    match get(j, key)? {
        J::Str(s) => Ok(s),
        _ => Err(format!("field {key} is not a string")),
    }
}

fn jopt_str(j: &J, key: &str) -> Result<Option<String>, String> {
    match get(j, key)? {
        J::Null => Ok(None),
        J::Str(s) => Ok(Some(s.clone())),
        _ => Err(format!("field {key} is not null or string")),
    }
}

fn jnat(j: &J, key: &str) -> Result<Nat, String> {
    match get(j, key)? {
        J::Num(digits) => digits
            .parse::<Nat>()
            .map_err(|e| format!("field {key} invalid nat {digits}: {e}")),
        _ => Err(format!("field {key} is not a number")),
    }
}

fn jarr<'a>(j: &'a J, key: &str) -> Result<&'a [J], String> {
    match get(j, key)? {
        J::Arr(items) => Ok(items),
        _ => Err(format!("field {key} is not an array")),
    }
}

fn jstrs(j: &J, key: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for item in jarr(j, key)? {
        match item {
            J::Str(s) => out.push(s.clone()),
            _ => return Err(format!("field {key} has a non-string item")),
        }
    }
    Ok(out)
}

fn dec_token(j: &J) -> Result<ColoredToken, String> {
    let kind = match jstr(j, "kind")? {
        "input" => TokenKind::Input,
        "output" => TokenKind::Output,
        "failure" => TokenKind::Failure,
        "effect" => TokenKind::Effect,
        "observation" => TokenKind::Observation,
        "accepted" => TokenKind::Accepted,
        other => return Err(format!("unknown token kind {other}")),
    };
    Ok(ColoredToken {
        target: jstr(j, "target")?.to_owned(),
        index: jnat(j, "index")?,
        revision: jnat(j, "revision")?,
        kind,
    })
}

fn dec_marking(j: &J) -> Result<Marking, String> {
    let mut places = Vec::new();
    for entry in jarr(j, "places")? {
        let place = jstr(entry, "place")?.to_owned();
        let mut tokens = Vec::new();
        for tok in jarr(entry, "tokens")? {
            tokens.push(dec_token(tok)?);
        }
        places.push((place, tokens));
    }
    Ok(Marking { places })
}

fn dec_bound(j: &J) -> Result<DomainBound, String> {
    Ok(DomainBound {
        target_identity: jstr(j, "target_identity")?.to_owned(),
        index: jnat(j, "index")?,
        revision: jnat(j, "revision")?,
        max_bindings: jnat(j, "max_bindings")?,
        max_search_steps: jnat(j, "max_search_steps")?,
    })
}

fn dec_rep(j: &J) -> Result<RepresentationType, String> {
    Ok(RepresentationType {
        identity: jstr(j, "identity")?.to_owned(),
        revision: jnat(j, "revision")?,
    })
}

fn dec_slot(j: &J) -> Result<InputSlot, String> {
    Ok(InputSlot {
        role: jstr(j, "role")?.to_owned(),
        representation: dec_rep(get(j, "representation")?)?,
    })
}

fn dec_cond(j: &J) -> Result<ConditionEntry, String> {
    Ok(ConditionEntry {
        key: jstr(j, "key")?.to_owned(),
        value: jstr(j, "value")?.to_owned(),
    })
}

fn dec_kind(j: &J) -> Result<RegistrationKind, String> {
    match jstr(j, "tag")? {
        "operation" => {
            let mut gs = Vec::new();
            for item in jarr(j, "provided_guarantees")? {
                gs.push(dec_cond(item)?);
            }
            Ok(RegistrationKind::Operation {
                provided_guarantees: gs,
            })
        }
        "projection" => Ok(RegistrationKind::Projection),
        other => Err(format!("unknown registration kind tag {other}")),
    }
}

fn dec_kind_tag(s: &str) -> Result<RegistrationKindTag, String> {
    match s {
        "operation" => Ok(RegistrationKindTag::Operation),
        "projection" => Ok(RegistrationKindTag::Projection),
        other => Err(format!("unknown registration kind tag {other}")),
    }
}

fn dec_demand(j: &J) -> Result<ResourceDemand, String> {
    Ok(ResourceDemand {
        pending: jnat(j, "pending")?,
        in_flight: jnat(j, "in_flight")?,
        concurrent: jnat(j, "concurrent")?,
    })
}

fn dec_cert_ref(j: &J) -> Result<ProviderCertificateRef, String> {
    Ok(ProviderCertificateRef {
        rule_revision: jstr(j, "rule_revision")?.to_owned(),
        source_identity: jstr(j, "source_identity")?.to_owned(),
        source_revision: jstr(j, "source_revision")?.to_owned(),
        owner_rule_revision: jstr(j, "owner_rule_revision")?.to_owned(),
        owner_certificate_digest: jstr(j, "owner_certificate_digest")?.to_owned(),
        owner_artifact_ref: jstr(j, "owner_artifact_ref")?.to_owned(),
        declared_digest: jstr(j, "declared_digest")?.to_owned(),
        residuals: jstrs(j, "residuals")?,
    })
}

fn dec_registration(j: &J) -> Result<ProviderRegistration, String> {
    let mut slots = Vec::new();
    for item in jarr(j, "input_slots")? {
        slots.push(dec_slot(item)?);
    }
    let mut conds = Vec::new();
    for item in jarr(j, "required_conditions")? {
        conds.push(dec_cond(item)?);
    }
    Ok(ProviderRegistration {
        registration_id: jstr(j, "registration_id")?.to_owned(),
        kind: dec_kind(get(j, "kind")?)?,
        operation_identity: jstr(j, "operation_identity")?.to_owned(),
        provider_identity: jstr(j, "provider_identity")?.to_owned(),
        provider_revision: jnat(j, "provider_revision")?,
        input_slots: slots,
        output_type: dec_rep(get(j, "output_type")?)?,
        certificate: dec_cert_ref(get(j, "certificate")?)?,
        required_conditions: conds,
        resource_demand: dec_demand(get(j, "resource_demand")?)?,
    })
}

fn dec_availability(j: &J) -> Result<ProviderAvailability, String> {
    match jstr(j, "kind")? {
        "available" => Ok(ProviderAvailability::Available),
        "unavailable" => Ok(ProviderAvailability::Unavailable(
            jstr(j, "reason")?.to_owned(),
        )),
        other => Err(format!("unknown availability kind {other}")),
    }
}

fn dec_availability_entry(j: &J) -> Result<ProviderAvailabilityEntry, String> {
    Ok(ProviderAvailabilityEntry {
        registration_id: jstr(j, "registration_id")?.to_owned(),
        availability: dec_availability(get(j, "availability")?)?,
    })
}

fn dec_available_input(j: &J) -> Result<AvailableInput, String> {
    Ok(AvailableInput {
        role: jstr(j, "role")?.to_owned(),
        representation: dec_rep(get(j, "representation")?)?,
        token_identity: jstr(j, "token_identity")?.to_owned(),
    })
}

fn dec_route_demand(j: &J) -> Result<RouteDemand, String> {
    let mut inputs = Vec::new();
    for item in jarr(j, "available_inputs")? {
        inputs.push(dec_available_input(item)?);
    }
    let mut env_conds = Vec::new();
    for item in jarr(j, "environment_conditions")? {
        env_conds.push(dec_cond(item)?);
    }
    let mut req_guars = Vec::new();
    for item in jarr(j, "required_guarantees")? {
        req_guars.push(dec_cond(item)?);
    }
    Ok(RouteDemand {
        operation_identity: jstr(j, "operation_identity")?.to_owned(),
        available_inputs: inputs,
        required_output: dec_rep(get(j, "required_output")?)?,
        environment_conditions: env_conds,
        required_guarantees: req_guars,
    })
}

fn dec_expectation(j: &J) -> Result<CertificateExpectation, String> {
    Ok(CertificateExpectation {
        registration_id: jstr(j, "registration_id")?.to_owned(),
        expected_source_identity: jstr(j, "expected_source_identity")?.to_owned(),
        expected_source_revision: jstr(j, "expected_source_revision")?.to_owned(),
        expected_owner_rule_revision: jstr(j, "expected_owner_rule_revision")?.to_owned(),
        expected_owner_certificate_digest: jstr(j, "expected_owner_certificate_digest")?.to_owned(),
        expected_owner_artifact_ref: jstr(j, "expected_owner_artifact_ref")?.to_owned(),
        expected_operation_identity: jstr(j, "expected_operation_identity")?.to_owned(),
        expected_kind_tag: dec_kind_tag(jstr(j, "expected_kind_tag")?)?,
        expected_provider_identity: jstr(j, "expected_provider_identity")?.to_owned(),
        expected_provider_revision: jnat(j, "expected_provider_revision")?,
        expected_declared_digest: jstr(j, "expected_declared_digest")?.to_owned(),
        expected_residuals: jstrs(j, "expected_residuals")?,
    })
}

fn dec_evidence(j: &J) -> Result<EvidenceVersion, String> {
    Ok(EvidenceVersion {
        identifier: jstr(j, "identifier")?.to_owned(),
        digest: jstr(j, "digest")?.to_owned(),
        artifact_path: jstr(j, "artifact_path")?.to_owned(),
    })
}

fn dec_cost_entry(j: &J) -> Result<ProviderCostEntry, String> {
    let ci = get(j, "cost_input")?;
    Ok(ProviderCostEntry {
        registration_id: jstr(j, "registration_id")?.to_owned(),
        cost_input: RouteCostInput {
            evidence: dec_evidence(get(ci, "evidence")?)?,
            estimated_cost: jnat(ci, "estimated_cost")?,
        },
    })
}

fn dec_limits(j: &J) -> Result<CandidateSearchLimits, String> {
    Ok(CandidateSearchLimits {
        domain_bound: dec_bound(get(j, "domain_bound")?)?,
        max_candidates: jnat(j, "max_candidates")?,
        max_worklist_iterations: jnat(j, "max_worklist_iterations")?,
        max_projection_depth: jnat(j, "max_projection_depth")?,
    })
}

fn dec_policy(s: &str) -> Result<RequestPolicy, String> {
    match s {
        "fifo" => Ok(RequestPolicy::Fifo),
        "latest_wins" => Ok(RequestPolicy::LatestWins),
        "all_execute" => Ok(RequestPolicy::AllExecute),
        other => Err(format!("unknown policy {other}")),
    }
}

fn dec_limit(j: &J) -> Result<ConfiguredSafetyLimit, String> {
    Ok(ConfiguredSafetyLimit {
        resource: jstr(j, "resource")?.to_owned(),
        maximum: jnat(j, "maximum")?,
    })
}

fn dec_budget(j: &J) -> Result<ResourceBudget, String> {
    Ok(ResourceBudget {
        pending_maximum: dec_limit(get(j, "pending_maximum")?)?,
        in_flight_maximum: dec_limit(get(j, "in_flight_maximum")?)?,
        concurrent_maximum: dec_limit(get(j, "concurrent_maximum")?)?,
    })
}

fn dec_req_id(j: &J) -> Result<RequestIdentity, String> {
    Ok(RequestIdentity {
        kind: jstr(j, "kind")?.to_owned(),
        provenance: jstr(j, "provenance")?.to_owned(),
        revision: jnat(j, "revision")?,
    })
}

fn dec_effect_class(s: &str) -> Result<RequestEffectClass, String> {
    match s {
        "pure" => Ok(RequestEffectClass::Pure),
        "ordered_effect" => Ok(RequestEffectClass::OrderedEffect),
        other => Err(format!("unknown effect class {other}")),
    }
}

fn dec_footprint(j: &J) -> Result<RequestFootprint, String> {
    Ok(RequestFootprint {
        reads: jstrs(j, "reads")?,
        writes: jstrs(j, "writes")?,
        effect_class: dec_effect_class(jstr(j, "effect_class")?)?,
    })
}

fn dec_permission(j: &J) -> Result<MeaningPermission, String> {
    let req_id = dec_req_id(get(j, "request_identity")?)?;
    match jstr(j, "kind")? {
        "permitted" => {
            let mut ev = Vec::new();
            for item in jarr(j, "evidence")? {
                ev.push(dec_evidence(item)?);
            }
            Ok(MeaningPermission::Permitted(req_id, ev))
        }
        "ordered" => {
            let mut ev = Vec::new();
            for item in jarr(j, "evidence")? {
                ev.push(dec_evidence(item)?);
            }
            Ok(MeaningPermission::Ordered(req_id, ev))
        }
        "denied" => Ok(MeaningPermission::Denied(
            req_id,
            PermissionDenial::Denial(jstr(j, "reason")?.to_owned()),
        )),
        other => Err(format!("unknown permission kind {other}")),
    }
}

fn dec_start_mode(s: &str) -> Result<RouteStartMode, String> {
    match s {
        "submit_only" => Ok(RouteStartMode::SubmitOnly),
        "execute_now" => Ok(RouteStartMode::ExecuteNow),
        "remain_pending" => Ok(RouteStartMode::RemainPending),
        other => Err(format!("unknown start mode {other}")),
    }
}

fn dec_initial_state(j: &J) -> Result<DynamicAdmissionState, String> {
    let policy = dec_policy(jstr(j, "policy")?)?;
    let prog_budget = dec_budget(get(j, "progression_budget")?)?;
    let safety = dec_budget(get(j, "configured_safety_limit")?)?;
    Ok(admission_state_of(
        empty(policy, prog_budget),
        safety,
        AdmissionProvenance {
            future_uses: Vec::new(),
            outstanding_signals: Vec::new(),
        },
    ))
}

fn dec_context(j: &J, bound: DomainBound) -> Result<RouteSelectionContext, String> {
    let env_j = get(j, "environment_specification")?;
    let cap_j = get(j, "capacity_observation")?;
    Ok(RouteSelectionContext {
        request_identity: dec_req_id(get(j, "request_identity")?)?,
        domain_bound: bound,
        environment_specification: EnvironmentSpecification {
            max_observation_age: jnat(env_j, "max_observation_age")?,
        },
        capacity_observation: CapacityObservation {
            observed: dec_budget(get(cap_j, "observed")?)?,
            observed_at: jnat(cap_j, "observed_at")?,
        },
        observed_at: jnat(j, "observed_at")?,
        footprint: dec_footprint(get(j, "footprint")?)?,
        permission: dec_permission(get(j, "permission")?)?,
        start_mode: dec_start_mode(jstr(j, "start_mode")?)?,
    })
}

fn dec_pair(j: &J) -> Result<(String, String), String> {
    match j {
        J::Arr(pair) if pair.len() == 2 => {
            let a = match pair.first() {
                Some(J::Str(s)) => s.clone(),
                _ => return Err("pair elements must be strings".to_owned()),
            };
            let b = match pair.get(1) {
                Some(J::Str(s)) => s.clone(),
                _ => return Err("pair elements must be strings".to_owned()),
            };
            Ok((a, b))
        }
        _ => Err("pair must be a two-element array".to_owned()),
    }
}

fn dec_candidate_step(j: &J) -> Result<CandidateStep, String> {
    let mut sources = Vec::new();
    for item in jarr(j, "input_sources")? {
        sources.push(dec_pair(item)?);
    }
    Ok(CandidateStep {
        registration_id: jstr(j, "registration_id")?.to_owned(),
        target_role: jopt_str(j, "target_role")?,
        input_sources: sources,
    })
}

fn dec_candidate_route(j: &J) -> Result<CandidateRoute, String> {
    let mut steps = Vec::new();
    for item in jarr(j, "steps")? {
        steps.push(dec_candidate_step(item)?);
    }
    let w_j = get(j, "reachability_witness")?;
    Ok(CandidateRoute {
        steps,
        reachability_witness: ReachabilityWitness {
            path: jstrs(w_j, "path")?,
            final_marking: dec_marking(get(w_j, "final_marking")?)?,
        },
    })
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn emit(j: &J, out: &mut String) {
    match j {
        J::Null => out.push_str("null"),
        J::Bool(true) => out.push_str("true"),
        J::Bool(false) => out.push_str("false"),
        J::Num(digits) => out.push_str(digits),
        J::Str(s) => out.push_str(&esc(s)),
        J::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                emit(item, out);
            }
            out.push(']');
        }
        J::Obj(fields) => {
            out.push('{');
            for (i, (k, v)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&esc(k));
                out.push(':');
                emit(v, out);
            }
            out.push('}');
        }
    }
}

fn s(text: &str) -> J {
    J::Str(text.to_owned())
}

fn nat_j(n: &Nat) -> J {
    J::Num(n.to_string())
}

fn enc_token(t: &ColoredToken) -> J {
    let kind = match t.kind {
        TokenKind::Input => "input",
        TokenKind::Output => "output",
        TokenKind::Failure => "failure",
        TokenKind::Effect => "effect",
        TokenKind::Observation => "observation",
        TokenKind::Accepted => "accepted",
    };
    J::Obj(vec![
        ("target".to_owned(), s(&t.target)),
        ("index".to_owned(), nat_j(&t.index)),
        ("revision".to_owned(), nat_j(&t.revision)),
        ("kind".to_owned(), s(kind)),
    ])
}

fn enc_marking(m: &Marking) -> J {
    J::Obj(vec![(
        "places".to_owned(),
        J::Arr(
            m.places
                .iter()
                .map(|(place, tokens)| {
                    J::Obj(vec![
                        ("place".to_owned(), s(place)),
                        (
                            "tokens".to_owned(),
                            J::Arr(tokens.iter().map(enc_token).collect()),
                        ),
                    ])
                })
                .collect(),
        ),
    )])
}

fn enc_invalid(r: &InvalidReason) -> J {
    match r {
        InvalidReason::UnknownPlace(p) => J::Obj(vec![
            ("kind".to_owned(), s("unknown_place")),
            ("place".to_owned(), s(p)),
        ]),
        InvalidReason::UnknownTransition(t) => J::Obj(vec![
            ("kind".to_owned(), s("unknown_transition")),
            ("transition_id".to_owned(), s(t)),
        ]),
        InvalidReason::UnknownInputPlace {
            transition_id,
            place,
        } => J::Obj(vec![
            ("kind".to_owned(), s("unknown_input_place")),
            ("transition_id".to_owned(), s(transition_id)),
            ("place".to_owned(), s(place)),
        ]),
        InvalidReason::MissingInputBinding {
            transition_id,
            place,
        } => J::Obj(vec![
            ("kind".to_owned(), s("missing_input_binding")),
            ("transition_id".to_owned(), s(transition_id)),
            ("place".to_owned(), s(place)),
        ]),
        InvalidReason::DuplicateTransitionIdentity(identity) => J::Obj(vec![
            ("kind".to_owned(), s("duplicate_transition_identity")),
            ("identity".to_owned(), s(identity)),
        ]),
        InvalidReason::TypeMismatch {
            place,
            expected,
            actual,
        } => J::Obj(vec![
            ("kind".to_owned(), s("type_mismatch")),
            ("place".to_owned(), s(place)),
            ("expected".to_owned(), s(expected)),
            ("actual".to_owned(), s(actual)),
        ]),
        InvalidReason::MultiplicityMismatch {
            transition_id,
            name,
            expected,
            actual,
        } => J::Obj(vec![
            ("kind".to_owned(), s("multiplicity_mismatch")),
            ("transition_id".to_owned(), s(transition_id)),
            ("name".to_owned(), s(name)),
            ("expected".to_owned(), nat_j(expected)),
            ("actual".to_owned(), nat_j(actual)),
        ]),
        InvalidReason::RevisionMismatch {
            transition_id,
            name,
            expected,
            actual,
        } => J::Obj(vec![
            ("kind".to_owned(), s("revision_mismatch")),
            ("transition_id".to_owned(), s(transition_id)),
            ("name".to_owned(), s(name)),
            ("expected".to_owned(), nat_j(expected)),
            ("actual".to_owned(), nat_j(actual)),
        ]),
        InvalidReason::IdentityMismatch {
            transition_id,
            name,
        } => J::Obj(vec![
            ("kind".to_owned(), s("identity_mismatch")),
            ("transition_id".to_owned(), s(transition_id)),
            ("name".to_owned(), s(name)),
        ]),
        InvalidReason::DependencyMismatch {
            transition_id,
            place,
        } => J::Obj(vec![
            ("kind".to_owned(), s("dependency_mismatch")),
            ("transition_id".to_owned(), s(transition_id)),
            ("place".to_owned(), s(place)),
        ]),
    }
}

fn enc_unknown(r: &UnknownReason) -> J {
    match r {
        UnknownReason::BindingBoundExhausted(n) => J::Obj(vec![
            ("kind".to_owned(), s("binding_bound_exhausted")),
            ("limit".to_owned(), nat_j(n)),
        ]),
        UnknownReason::SearchStepBoundExhausted(n) => J::Obj(vec![
            ("kind".to_owned(), s("search_step_bound_exhausted")),
            ("limit".to_owned(), nat_j(n)),
        ]),
    }
}

fn enc_closure_witness(w: &ClosureWitness) -> J {
    J::Obj(vec![
        (
            "explored_markings".to_owned(),
            J::Arr(w.explored_markings.iter().map(enc_marking).collect()),
        ),
        ("steps".to_owned(), nat_j(&w.steps)),
        (
            "frontier".to_owned(),
            J::Arr(w.frontier.iter().map(enc_marking).collect()),
        ),
    ])
}

fn enc_reachability(r: &ReachabilityResult) -> J {
    match r {
        ReachabilityResult::Invalid(reason) => J::Obj(vec![
            ("status".to_owned(), s("invalid")),
            ("reason".to_owned(), enc_invalid(reason)),
        ]),
        ReachabilityResult::Reachable(w) => J::Obj(vec![
            ("status".to_owned(), s("reachable")),
            (
                "path".to_owned(),
                J::Arr(w.path.iter().map(|p| s(p)).collect()),
            ),
            ("final_marking".to_owned(), enc_marking(&w.final_marking)),
        ]),
        ReachabilityResult::Unknown(reason) => J::Obj(vec![
            ("status".to_owned(), s("unknown")),
            ("reason".to_owned(), enc_unknown(reason)),
        ]),
        ReachabilityResult::Unreachable(w) => J::Obj(vec![
            ("status".to_owned(), s("unreachable")),
            ("closure_witness".to_owned(), enc_closure_witness(w)),
        ]),
    }
}

fn enc_candidate_step(st: &CandidateStep) -> J {
    J::Obj(vec![
        ("registration_id".to_owned(), s(&st.registration_id)),
        (
            "target_role".to_owned(),
            match &st.target_role {
                None => J::Null,
                Some(r) => s(r),
            },
        ),
        (
            "input_sources".to_owned(),
            J::Arr(
                st.input_sources
                    .iter()
                    .map(|(a, b)| J::Arr(vec![s(a), s(b)]))
                    .collect(),
            ),
        ),
    ])
}

fn enc_witness(w: &ReachabilityWitness) -> J {
    J::Obj(vec![
        (
            "path".to_owned(),
            J::Arr(w.path.iter().map(|p| s(p)).collect()),
        ),
        ("final_marking".to_owned(), enc_marking(&w.final_marking)),
    ])
}

fn enc_candidate_route(c: &CandidateRoute) -> J {
    J::Obj(vec![
        (
            "steps".to_owned(),
            J::Arr(c.steps.iter().map(enc_candidate_step).collect()),
        ),
        (
            "reachability_witness".to_owned(),
            enc_witness(&c.reachability_witness),
        ),
    ])
}

fn enc_inspection_status(st: &InspectionStatus) -> J {
    match st {
        InspectionStatus::CandidatesFound => {
            J::Obj(vec![("kind".to_owned(), s("candidates_found"))])
        }
        InspectionStatus::NoRegistrations => {
            J::Obj(vec![("kind".to_owned(), s("no_registrations"))])
        }
        InspectionStatus::DemandInvalid(r) => J::Obj(vec![
            ("kind".to_owned(), s("demand_invalid")),
            ("reason".to_owned(), s(r)),
        ]),
        InspectionStatus::NoEligibleProviders => {
            J::Obj(vec![("kind".to_owned(), s("no_eligible_providers"))])
        }
        InspectionStatus::Invalid(r) => J::Obj(vec![
            ("kind".to_owned(), s("invalid")),
            ("reason".to_owned(), enc_invalid(r)),
        ]),
        InspectionStatus::Unreachable(w) => J::Obj(vec![
            ("kind".to_owned(), s("unreachable")),
            ("closure".to_owned(), enc_closure_witness(w)),
        ]),
        InspectionStatus::BoundExhausted(r) => J::Obj(vec![
            ("kind".to_owned(), s("bound_exhausted")),
            ("reason".to_owned(), enc_unknown(r)),
        ]),
    }
}

fn enc_residual(r: &CandidateResidual) -> J {
    J::Obj(vec![(
        "canonical_key".to_owned(),
        s(&canonical_residual_key(r)),
    )])
}

fn enc_demand(d: &ResourceDemand) -> J {
    J::Obj(vec![
        ("pending".to_owned(), nat_j(&d.pending)),
        ("in_flight".to_owned(), nat_j(&d.in_flight)),
        ("concurrent".to_owned(), nat_j(&d.concurrent)),
    ])
}

fn enc_limit(l: &ConfiguredSafetyLimit) -> J {
    J::Obj(vec![
        ("resource".to_owned(), s(&l.resource)),
        ("maximum".to_owned(), nat_j(&l.maximum)),
    ])
}

fn enc_budget(b: &ResourceBudget) -> J {
    J::Obj(vec![
        ("pending_maximum".to_owned(), enc_limit(&b.pending_maximum)),
        (
            "in_flight_maximum".to_owned(),
            enc_limit(&b.in_flight_maximum),
        ),
        (
            "concurrent_maximum".to_owned(),
            enc_limit(&b.concurrent_maximum),
        ),
    ])
}

fn enc_evidence(e: &EvidenceVersion) -> J {
    J::Obj(vec![
        ("identifier".to_owned(), s(&e.identifier)),
        ("digest".to_owned(), s(&e.digest)),
        ("artifact_path".to_owned(), s(&e.artifact_path)),
    ])
}

fn enc_cost_input(c: &RouteCostInput) -> J {
    J::Obj(vec![
        ("evidence".to_owned(), enc_evidence(&c.evidence)),
        ("estimated_cost".to_owned(), nat_j(&c.estimated_cost)),
    ])
}

fn enc_req_id(id: &RequestIdentity) -> J {
    J::Obj(vec![
        ("kind".to_owned(), s(&id.kind)),
        ("provenance".to_owned(), s(&id.provenance)),
        ("revision".to_owned(), nat_j(&id.revision)),
    ])
}

fn enc_effect_class(c: RequestEffectClass) -> &'static str {
    match c {
        RequestEffectClass::Pure => "pure",
        RequestEffectClass::OrderedEffect => "ordered_effect",
    }
}

fn enc_footprint(f: &RequestFootprint) -> J {
    J::Obj(vec![
        (
            "reads".to_owned(),
            J::Arr(f.reads.iter().map(|x| s(x)).collect()),
        ),
        (
            "writes".to_owned(),
            J::Arr(f.writes.iter().map(|x| s(x)).collect()),
        ),
        (
            "effect_class".to_owned(),
            s(enc_effect_class(f.effect_class)),
        ),
    ])
}

fn enc_permission(p: &MeaningPermission) -> J {
    match p {
        MeaningPermission::Permitted(id, ev) => J::Obj(vec![
            ("kind".to_owned(), s("permitted")),
            ("request_identity".to_owned(), enc_req_id(id)),
            (
                "evidence".to_owned(),
                J::Arr(ev.iter().map(enc_evidence).collect()),
            ),
        ]),
        MeaningPermission::Ordered(id, ev) => J::Obj(vec![
            ("kind".to_owned(), s("ordered")),
            ("request_identity".to_owned(), enc_req_id(id)),
            (
                "evidence".to_owned(),
                J::Arr(ev.iter().map(enc_evidence).collect()),
            ),
        ]),
        MeaningPermission::Denied(id, PermissionDenial::Denial(reason)) => J::Obj(vec![
            ("kind".to_owned(), s("denied")),
            ("request_identity".to_owned(), enc_req_id(id)),
            ("reason".to_owned(), s(reason)),
        ]),
    }
}

fn enc_cost_selection(c: &CostSelection) -> J {
    match c {
        CostSelection::ExecuteNow(id, ev, cost) => J::Obj(vec![
            ("kind".to_owned(), s("execute_now")),
            ("request_identity".to_owned(), enc_req_id(id)),
            ("evidence".to_owned(), enc_evidence(ev)),
            ("estimated_cost".to_owned(), nat_j(cost)),
        ]),
        CostSelection::RemainPending(id, ev, cost) => J::Obj(vec![
            ("kind".to_owned(), s("remain_pending")),
            ("request_identity".to_owned(), enc_req_id(id)),
            ("evidence".to_owned(), enc_evidence(ev)),
            ("estimated_cost".to_owned(), nat_j(cost)),
        ]),
    }
}

fn enc_phase(p: RequestPhase) -> &'static str {
    match p {
        RequestPhase::Pending => "pending",
        RequestPhase::Preparing => "preparing",
        RequestPhase::Publishing => "publishing",
        RequestPhase::Published => "published",
        RequestPhase::Superseded => "superseded",
        RequestPhase::Cancelled => "cancelled",
        RequestPhase::Failed => "failed",
    }
}

fn enc_policy(p: RequestPolicy) -> &'static str {
    match p {
        RequestPolicy::Fifo => "fifo",
        RequestPolicy::LatestWins => "latest_wins",
        RequestPolicy::AllExecute => "all_execute",
    }
}

fn enc_request_entry(e: &RequestEntry) -> J {
    J::Obj(vec![
        ("identity".to_owned(), enc_req_id(&e.identity)),
        ("footprint".to_owned(), enc_footprint(&e.footprint)),
        ("demand".to_owned(), enc_demand(&e.demand)),
        ("phase".to_owned(), s(enc_phase(e.phase))),
        (
            "meaning_permission".to_owned(),
            enc_permission(&e.meaning_permission),
        ),
        (
            "cost_selection".to_owned(),
            match &e.cost_selection {
                None => J::Null,
                Some(c) => enc_cost_selection(c),
            },
        ),
        (
            "execution_handle".to_owned(),
            match &e.execution_handle {
                None => J::Null,
                Some(h) => s(&h.value),
            },
        ),
    ])
}

fn enc_state(st: &DynamicAdmissionState) -> J {
    let prog = admission_progression(st);
    let prov = admission_provenance(st);
    J::Obj(vec![
        (
            "progression".to_owned(),
            J::Obj(vec![
                ("policy".to_owned(), s(enc_policy(progression_policy(prog)))),
                ("budget".to_owned(), enc_budget(progression_budget(prog))),
                (
                    "current_identity".to_owned(),
                    match progression_current_identity(prog) {
                        None => J::Null,
                        Some(id) => enc_req_id(id),
                    },
                ),
                (
                    "entries".to_owned(),
                    J::Arr(
                        progression_entries(prog)
                            .iter()
                            .map(enc_request_entry)
                            .collect(),
                    ),
                ),
                ("revision".to_owned(), nat_j(progression_revision(prog))),
            ]),
        ),
        (
            "configured_safety_limit".to_owned(),
            enc_budget(admission_safety_limit(st)),
        ),
        (
            "future_uses".to_owned(),
            J::Arr(prov.future_uses.iter().map(enc_req_id).collect()),
        ),
        (
            "outstanding_signals_count".to_owned(),
            J::Num(prov.outstanding_signals.len().to_string()),
        ),
    ])
}

fn enc_adapter_command(cmd: &AdapterCommand) -> J {
    match cmd {
        AdapterCommand::StartCommand(id, fp) => J::Obj(vec![
            ("kind".to_owned(), s("start_command")),
            ("identity".to_owned(), enc_req_id(id)),
            ("footprint".to_owned(), enc_footprint(fp)),
        ]),
        AdapterCommand::CancelCommand(id, h) => J::Obj(vec![
            ("kind".to_owned(), s("cancel_command")),
            ("identity".to_owned(), enc_req_id(id)),
            ("handle".to_owned(), s(&h.value)),
        ]),
    }
}

fn enc_admission_decision(dec: &AdmissionDecision) -> J {
    match dec {
        AdmissionDecision::Submitted(acc) => J::Obj(vec![
            ("kind".to_owned(), s("submitted")),
            ("identity".to_owned(), enc_req_id(&acc.identity)),
        ]),
        AdmissionDecision::Executed(starting, cmd) => J::Obj(vec![
            ("kind".to_owned(), s("executed")),
            ("identity".to_owned(), enc_req_id(&starting.identity)),
            ("command".to_owned(), enc_adapter_command(cmd)),
        ]),
        AdmissionDecision::Deferred(acc) => J::Obj(vec![
            ("kind".to_owned(), s("deferred")),
            ("identity".to_owned(), enc_req_id(&acc.identity)),
        ]),
        AdmissionDecision::Coalesced(id) => J::Obj(vec![
            ("kind".to_owned(), s("coalesced")),
            ("identity".to_owned(), enc_req_id(id)),
        ]),
    }
}

fn enc_selected_step(step: &SelectedStep) -> J {
    let reg = step.registration();
    J::Obj(vec![
        ("step".to_owned(), enc_candidate_step(step.step())),
        ("registration_id".to_owned(), s(&reg.registration_id)),
        ("operation_identity".to_owned(), s(&reg.operation_identity)),
        ("provider_identity".to_owned(), s(&reg.provider_identity)),
        (
            "provider_revision".to_owned(),
            nat_j(&reg.provider_revision),
        ),
        (
            "owner_certificate_digest".to_owned(),
            s(&reg.certificate.owner_certificate_digest),
        ),
        (
            "resource_demand".to_owned(),
            enc_demand(step.resource_demand()),
        ),
        ("cost_input".to_owned(), enc_cost_input(step.cost_input())),
    ])
}

fn enc_route_residual_kind(k: &RouteResidualKind) -> J {
    match k {
        RouteResidualKind::NoRegistrations => {
            J::Obj(vec![("kind".to_owned(), s("no_registrations"))])
        }
        RouteResidualKind::DemandInvalid(r) => J::Obj(vec![
            ("kind".to_owned(), s("demand_invalid")),
            ("reason".to_owned(), s(r)),
        ]),
        RouteResidualKind::NoMatchingProviders => {
            J::Obj(vec![("kind".to_owned(), s("no_matching_providers"))])
        }
        RouteResidualKind::ProviderUnavailable => {
            J::Obj(vec![("kind".to_owned(), s("provider_unavailable"))])
        }
        RouteResidualKind::ApplicabilityOrGuaranteeUnsatisfied => J::Obj(vec![(
            "kind".to_owned(),
            s("applicability_or_guarantee_unsatisfied"),
        )]),
        RouteResidualKind::CertificateRejected => {
            J::Obj(vec![("kind".to_owned(), s("certificate_rejected"))])
        }
        RouteResidualKind::OutputRevisionMismatch => {
            J::Obj(vec![("kind".to_owned(), s("output_revision_mismatch"))])
        }
        RouteResidualKind::TypeOrRevisionInvalid(r) => J::Obj(vec![
            ("kind".to_owned(), s("type_or_revision_invalid")),
            ("reason".to_owned(), enc_invalid(r)),
        ]),
        RouteResidualKind::Unreachable(w) => J::Obj(vec![
            ("kind".to_owned(), s("unreachable")),
            ("closure".to_owned(), enc_closure_witness(w)),
        ]),
        RouteResidualKind::SearchBoundExhausted(r) => J::Obj(vec![
            ("kind".to_owned(), s("search_bound_exhausted")),
            ("reason".to_owned(), enc_unknown(r)),
        ]),
        RouteResidualKind::WitnessVerificationFailed => {
            J::Obj(vec![("kind".to_owned(), s("witness_verification_failed"))])
        }
        RouteResidualKind::CostInputRejected => {
            J::Obj(vec![("kind".to_owned(), s("cost_input_rejected"))])
        }
        RouteResidualKind::ResourceAdmissionRejected => {
            J::Obj(vec![("kind".to_owned(), s("resource_admission_rejected"))])
        }
    }
}

fn enc_outcome(outcome: &RouteSelectionOutcome) -> J {
    match outcome {
        RouteSelectionOutcome::Selected(route) => J::Obj(vec![
            ("kind".to_owned(), s("selected")),
            (
                "registration_path".to_owned(),
                J::Arr(route.registration_path().into_iter().map(J::Str).collect()),
            ),
            (
                "steps".to_owned(),
                J::Arr(route.steps().iter().map(enc_selected_step).collect()),
            ),
            (
                "reachability_witness".to_owned(),
                enc_witness(route.reachability_witness()),
            ),
            ("total_demand".to_owned(), enc_demand(&route.total_demand())),
            (
                "total_estimated_cost".to_owned(),
                nat_j(&route.total_estimated_cost()),
            ),
            (
                "effective_budget".to_owned(),
                enc_budget(route.effective_budget()),
            ),
            (
                "admission_decision".to_owned(),
                enc_admission_decision(&route.admission_result().admission_decision),
            ),
            (
                "residuals".to_owned(),
                J::Arr(route.residuals().iter().map(enc_residual).collect()),
            ),
        ]),
        RouteSelectionOutcome::Residual(res) => J::Obj(vec![
            ("kind".to_owned(), s("residual")),
            (
                "residual_kind".to_owned(),
                enc_route_residual_kind(&res.kind),
            ),
            (
                "candidate_residuals".to_owned(),
                J::Arr(res.candidate_residuals.iter().map(enc_residual).collect()),
            ),
        ]),
    }
}

fn eval_cert_check(j: &J) -> Result<J, String> {
    let label = jstr(j, "label")?;
    let reg = dec_registration(get(j, "registration")?)?;
    let exp = dec_expectation(get(j, "expectation")?)?;
    match admit_provider_certificate(&reg, &exp) {
        Ok(checked) => Ok(J::Obj(vec![
            ("label".to_owned(), s(label)),
            ("status".to_owned(), s("ok")),
            (
                "rule_revision".to_owned(),
                s(&checked.certificate().rule_revision),
            ),
            (
                "source_identity".to_owned(),
                s(&checked.certificate().source.identity),
            ),
            (
                "source_revision".to_owned(),
                s(&checked.certificate().source.revision),
            ),
            (
                "coordinate".to_owned(),
                s(&encode_coordinate(&checked.certificate().coordinate)),
            ),
        ])),
        Err(failure) => {
            let key = canonical_residual_key(&CandidateResidual::CertificateRejected {
                registration_id: reg.registration_id,
                failure,
            });
            Ok(J::Obj(vec![
                ("label".to_owned(), s(label)),
                ("status".to_owned(), s("err")),
                ("failure_key".to_owned(), s(&key)),
            ]))
        }
    }
}

fn run_case(c: &J) -> Result<J, String> {
    let name = jstr(c, "name")?;
    let mut regs = Vec::new();
    for item in jarr(c, "registrations")? {
        regs.push(dec_registration(item)?);
    }
    let mut avails = Vec::new();
    for item in jarr(c, "availabilities")? {
        avails.push(dec_availability_entry(item)?);
    }
    let demand = dec_route_demand(get(c, "demand")?)?;
    let mut exps = Vec::new();
    for item in jarr(c, "expectations")? {
        exps.push(dec_expectation(item)?);
    }
    let mut costs = Vec::new();
    for item in jarr(c, "cost_inputs")? {
        costs.push(dec_cost_entry(item)?);
    }
    let limits = dec_limits(get(c, "limits")?)?;
    let init_state = dec_initial_state(get(c, "initial_state")?)?;
    let ctx = dec_context(get(c, "context")?, limits.domain_bound.clone())?;
    let mut cert_checks = Vec::new();
    for item in jarr(c, "certificate_checks")? {
        cert_checks.push(eval_cert_check(item)?);
    }

    let digests: Vec<J> = regs
        .iter()
        .map(|r| {
            J::Obj(vec![
                ("registration_id".to_owned(), s(&r.registration_id)),
                ("digest".to_owned(), s(&registration_binding_digest(r))),
            ])
        })
        .collect();

    let inspection = inspect_candidates(&regs, &avails, &demand, &exps, &limits)
        .map_err(|f| format!("inspect_candidates failed in case {name}: {f:?}"))?;

    let restrict_check = match jopt_str(c, "restrict_exclude_registration_id")? {
        None => J::Null,
        Some(ex_reg_id) => {
            match build_candidate_solver_input(&regs, &avails, &demand, &exps, &limits) {
                CandidateBuildOutcome::Stopped { .. } => {
                    J::Obj(vec![("status".to_owned(), s("stopped"))])
                }
                CandidateBuildOutcome::Ready(build) => {
                    match build
                        .step_by_transition_id
                        .iter()
                        .find(|(_, step)| step.registration_id == ex_reg_id)
                    {
                        None => J::Obj(vec![("status".to_owned(), s("no_transition"))]),
                        Some((tid, _)) => match restrict_solver_input(
                            &demand,
                            &build.terminal_transition_ids,
                            &build.base,
                            std::slice::from_ref(tid),
                        ) {
                            None => J::Obj(vec![("status".to_owned(), s("none"))]),
                            Some(sub) => {
                                let res = check_reachability(&sub).map_err(|f| {
                                    format!("restrict check_reachability failed in {name}: {f:?}")
                                })?;
                                J::Obj(vec![
                                    ("status".to_owned(), s("checked")),
                                    ("reachability".to_owned(), enc_reachability(&res)),
                                ])
                            }
                        },
                    }
                }
            }
        }
    };

    let sel_inspection = match get(c, "override_candidates")? {
        J::Null => inspection.clone(),
        J::Arr(items) => {
            let mut cands = Vec::new();
            for item in items {
                cands.push(dec_candidate_route(item)?);
            }
            CandidateInspection {
                status: inspection.status.clone(),
                candidates: cands,
                residuals: inspection.residuals.clone(),
            }
        }
        _ => return Err("override_candidates must be null or array".to_owned()),
    };

    let (next_state, outcome) = select_admitted_route(
        &regs,
        &avails,
        &demand,
        &exps,
        &costs,
        &sel_inspection,
        init_state.clone(),
        &ctx,
    );

    Ok(J::Obj(vec![
        ("case".to_owned(), s(name)),
        ("registration_binding_digests".to_owned(), J::Arr(digests)),
        ("certificate_checks".to_owned(), J::Arr(cert_checks)),
        (
            "inspection".to_owned(),
            J::Obj(vec![
                (
                    "status".to_owned(),
                    enc_inspection_status(&inspection.status),
                ),
                (
                    "candidates".to_owned(),
                    J::Arr(
                        inspection
                            .candidates
                            .iter()
                            .map(enc_candidate_route)
                            .collect(),
                    ),
                ),
                (
                    "residuals".to_owned(),
                    J::Arr(inspection.residuals.iter().map(enc_residual).collect()),
                ),
            ]),
        ),
        ("restrict_check".to_owned(), restrict_check),
        (
            "selection".to_owned(),
            J::Obj(vec![
                ("outcome".to_owned(), enc_outcome(&outcome)),
                (
                    "next_state_unchanged".to_owned(),
                    J::Bool(next_state == init_state),
                ),
                ("next_state".to_owned(), enc_state(&next_state)),
            ]),
        ),
    ]))
}

fn witness_failure_keys() -> J {
    let src_neg = Arc::new(SourceRef {
        repository: "repo-a".to_owned(),
        revision: "rev-1".to_owned(),
        path: "defs/a.json".to_owned(),
        content_digest: "digest-a".to_owned(),
        document_id: "doc-a".to_owned(),
        declared_revision: Some((-1i64).into()),
    });
    let src_none = Arc::new(SourceRef {
        repository: "repo-b".to_owned(),
        revision: "rev-2".to_owned(),
        path: "defs/b.json".to_owned(),
        content_digest: "digest-b".to_owned(),
        document_id: "doc-b".to_owned(),
        declared_revision: None,
    });
    let prof = ProfileRef {
        identity: "prof-1".to_owned(),
        revision: "1".to_owned(),
        content_digest: "pdigest".to_owned(),
    };
    let tref_a = TypeRef::new(
        Arc::clone(&src_neg),
        "DefA",
        vec!["defs".to_owned(), "DefA".to_owned()],
    );
    let tref_b = TypeRef::new(src_none, "DefB", vec!["defs".to_owned(), "DefB".to_owned()]);
    let occ_a = OccurrenceRef {
        source: src_neg,
        pointer: Arc::from(vec!["root".to_owned(), "field".to_owned()]),
    };
    let vpath = vec![
        PathStep::Field("alpha".to_owned()),
        PathStep::Index(Nat::from(2u8)),
        PathStep::Variant("tag-v".to_owned()),
    ];
    let sem_ob = SemanticObligation {
        type_ref: tref_a.clone(),
        origin: occ_a,
        value_path: vpath.clone(),
        profile: prof,
        reason: SemanticReason::UnknownFormat("fmt-x".to_owned()),
    };
    let pair_tagged = TypePair {
        source: SlotContract {
            type_ref: tref_a.clone(),
            required: true,
            nullable: false,
        },
        destination: SlotContract {
            type_ref: tref_b.clone(),
            required: false,
            nullable: true,
        },
        source_tag: Some("src-tag".to_owned()),
    };
    let type_ob = TypeObligation {
        pair: pair_tagged,
        path: vpath.clone(),
        reason: TypeObligationReason::Meaning(vec![sem_ob.clone()]),
    };
    let vref_init = ValueRef {
        producer: ProducerRef::Initial(InputId("in-val".to_owned())),
        path: vpath.clone(),
    };
    let vref_inv = ValueRef {
        producer: ProducerRef::InvocationOutcome {
            site: SiteId("site-1".to_owned()),
            outcome: OutcomeId("out-1".to_owned()),
            port: PortId("port-1".to_owned()),
        },
        path: vec![PathStep::Field("beta".to_owned())],
    };
    let samples: Vec<(&str, WitnessFailure)> = vec![
        (
            "input_revision_mismatch",
            WitnessFailure::InputRevisionMismatch,
        ),
        (
            "initial_membership",
            WitnessFailure::InitialMembership(InputId("in0".to_owned())),
        ),
        (
            "producer_mismatch",
            WitnessFailure::ProducerMismatch(vref_inv.clone()),
        ),
        (
            "projection_mismatch_wrong_shape",
            WitnessFailure::ProjectionMismatch(ProjectionFailure::WrongShape {
                type_ref: tref_a,
                path: vpath,
            }),
        ),
        (
            "projection_mismatch_unresolved",
            WitnessFailure::ProjectionMismatch(ProjectionFailure::Unresolved(vec![sem_ob])),
        ),
        (
            "source_constraint_mismatch",
            WitnessFailure::SourceConstraintMismatch(vref_init.clone()),
        ),
        (
            "inclusion_unresolved",
            WitnessFailure::Inclusion(InclusionFailure::Unresolved(type_ob)),
        ),
        (
            "inclusion_pair_mismatch",
            WitnessFailure::Inclusion(InclusionFailure::PairMismatch(3)),
        ),
        (
            "supplied_value_mismatch",
            WitnessFailure::SuppliedValueMismatch(vref_init),
        ),
        (
            "construction_mismatch",
            WitnessFailure::ConstructionMismatch(tref_b),
        ),
        (
            "missing_binding",
            WitnessFailure::MissingBinding("b0".to_owned()),
        ),
        (
            "signature_mismatch",
            WitnessFailure::SignatureMismatch(SiteId("site0".to_owned())),
        ),
        (
            "guard_not_dominating",
            WitnessFailure::GuardNotDominating(vref_inv),
        ),
        (
            "incomplete_branch_coverage",
            WitnessFailure::IncompleteBranchCoverage("br0".to_owned()),
        ),
        (
            "failure_embedding_mismatch",
            WitnessFailure::FailureEmbeddingMismatch(FailureEmbeddingId("fe0".to_owned())),
        ),
        ("goal_mismatch", WitnessFailure::GoalMismatch),
        ("rank_violation", WitnessFailure::RankViolation),
        (
            "resource_lowering_mismatch",
            WitnessFailure::ResourceLoweringMismatch("low".to_owned()),
        ),
        (
            "resource_replay_mismatch",
            WitnessFailure::ResourceReplayMismatch("rep".to_owned()),
        ),
        (
            "forged_closure",
            WitnessFailure::ForgedClosure("cls".to_owned()),
        ),
        (
            "forged_acyclicity",
            WitnessFailure::ForgedAcyclicity("acy".to_owned()),
        ),
        (
            "missing_evidence",
            WitnessFailure::MissingEvidence("ev".to_owned()),
        ),
    ];
    J::Arr(
        samples
            .into_iter()
            .map(|(label, wf)| {
                let key = canonical_residual_key(&CandidateResidual::CandidateValidationRejected {
                    registration_path: vec!["r".to_owned()],
                    failure: CandidateValidationFailure::ReachabilityWitnessRejected(wf),
                });
                J::Obj(vec![
                    ("label".to_owned(), s(label)),
                    ("key".to_owned(), s(&key)),
                ])
            })
            .collect(),
    )
}

fn run() -> Result<String, String> {
    let path = env::args()
        .nth(1)
        .ok_or_else(|| "usage: provider_route_compare <cases.json>".to_owned())?;
    let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let mut reader = Reader::new(&text);
    let document = reader.value()?;
    let cases = jarr(&document, "cases")?;
    let mut results = Vec::new();
    for case in cases {
        results.push(run_case(case)?);
    }
    let out = J::Obj(vec![
        ("producer".to_owned(), s("rust")),
        ("witness_failure_keys".to_owned(), witness_failure_keys()),
        ("results".to_owned(), J::Arr(results)),
    ]);
    let mut rendered = String::new();
    emit(&out, &mut rendered);
    Ok(rendered)
}

fn main() -> Result<(), String> {
    let text = run().map_err(|message| format!("provider_route_compare: {message}"))?;
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .map_err(|e| e.to_string())?;
    stdout.write_all(b"\n").map_err(|e| e.to_string())
}
