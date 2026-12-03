// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::VecDeque;

use necoherence::provider_route::{
    admit_provider_certificate, arg_place, build_declaration_graph, disjoin_route_goals,
    first_duplicate_input_role, first_duplicate_slot_role, initial_marking, input_target,
    lookup_unique_availability, lookup_unique_expectation, lookup_unique_registration, lower_step,
    missing_conditions, normalize_residuals, sort_available_inputs, sort_unique_places,
    step_transition_id, transition_edges, verify_candidate_route, CandidateInspection,
    CandidateResidual, CandidateRoute, CandidateStep, CertificateExpectation, InspectionStatus,
    ProviderAvailability, ProviderAvailabilityEntry, ProviderRegistration, RegistrationKind,
    RepresentationType, RouteDemand, UniqueLookupResult,
};
use necoherence::typed_mapping::{
    eval_goal, path_replay, validate, ColoredToken, DeclarationGraph, DomainBound, GoalPredicate,
    InputBinding, InvalidReason, Marking, ReachabilityResult, ReachabilityWitness, SolverFailure,
    SolverInput, TokenKind, TypedPlace, TypedTransition, UnknownReason,
};
use necoherence::Nat;

use crate::typed_mapping_solver::check_reachability;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateSearchLimits {
    pub domain_bound: DomainBound,
    pub max_candidates: Nat,
    pub max_worklist_iterations: Nat,
    pub max_projection_depth: Nat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CandidateGraphBuild {
    pub base: SolverInput,
    pub step_by_transition_id: Vec<(String, CandidateStep)>,
    pub terminal_transition_ids: Vec<String>,
    pub residuals: Vec<CandidateResidual>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CandidateBuildOutcome {
    Ready(Box<CandidateGraphBuild>),
    Stopped {
        status: InspectionStatus,
        residuals: Vec<CandidateResidual>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ActiveToken {
    role: String,
    representation: RepresentationType,
    target: String,
    used_projection_registrations: Vec<String>,
    depth: Nat,
}

struct PreFilterResult {
    eligible_projections: Vec<ProviderRegistration>,
    eligible_operations: Vec<ProviderRegistration>,
    residuals: Vec<CandidateResidual>,
}

fn pre_filter_registration(
    all_regs: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
    reg: &ProviderRegistration,
) -> Result<Option<ProviderRegistration>, CandidateResidual> {
    match lookup_unique_registration(all_regs, &reg.registration_id) {
        UniqueLookupResult::Duplicate | UniqueLookupResult::Missing => {
            return Err(CandidateResidual::DuplicateRegistrationId(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Unique(_) => {}
    }
    if let Some(role) = first_duplicate_slot_role(reg) {
        return Err(CandidateResidual::DuplicateInputSlotRole {
            registration_id: reg.registration_id.clone(),
            role,
        });
    }
    if let RegistrationKind::Projection = &reg.kind {
        match reg.input_slots.as_slice() {
            [slot0] => {
                if slot0.representation == reg.output_type {
                    return Err(CandidateResidual::InvalidProjection {
                        registration_id: reg.registration_id.clone(),
                        reason: "trivial projection".to_owned(),
                    });
                }
            }
            _ => {
                return Err(CandidateResidual::InvalidProjection {
                    registration_id: reg.registration_id.clone(),
                    reason: "projection must have exactly one input slot".to_owned(),
                });
            }
        }
    }
    match lookup_unique_availability(availabilities, &reg.registration_id) {
        UniqueLookupResult::Missing => {
            return Err(CandidateResidual::AvailabilityMissing(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Duplicate => {
            return Err(CandidateResidual::DuplicateAvailability(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Unique(entry) => match &entry.availability {
            ProviderAvailability::Available => {}
            ProviderAvailability::Unavailable(reason) => {
                return Err(CandidateResidual::ProviderUnavailable {
                    registration_id: reg.registration_id.clone(),
                    reason: reason.clone(),
                });
            }
        },
    }
    let missing_cond = missing_conditions(&reg.required_conditions, &demand.environment_conditions);
    if !missing_cond.is_empty() {
        return Err(CandidateResidual::ApplicabilityUnsatisfied {
            registration_id: reg.registration_id.clone(),
            missing: missing_cond,
        });
    }
    let exp = match lookup_unique_expectation(expectations, &reg.registration_id) {
        UniqueLookupResult::Missing => {
            return Err(CandidateResidual::CertificateExpectationMissing(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Duplicate => {
            return Err(CandidateResidual::DuplicateCertificateExpectation(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Unique(e) => e,
    };
    if let Err(failure) = admit_provider_certificate(reg, exp) {
        return Err(CandidateResidual::CertificateRejected {
            registration_id: reg.registration_id.clone(),
            failure,
        });
    }
    match &reg.kind {
        RegistrationKind::Projection => Ok(Some(reg.clone())),
        RegistrationKind::Operation {
            provided_guarantees,
        } => {
            if reg.operation_identity == demand.operation_identity
                && reg.output_type.identity == demand.required_output.identity
            {
                let missing_guar =
                    missing_conditions(&demand.required_guarantees, provided_guarantees);
                if !missing_guar.is_empty() {
                    return Err(CandidateResidual::GuaranteeUnsatisfied {
                        registration_id: reg.registration_id.clone(),
                        missing: missing_guar,
                    });
                }
                if reg.output_type.revision != demand.required_output.revision {
                    return Err(CandidateResidual::OutputRevisionMismatch {
                        registration_id: reg.registration_id.clone(),
                        expected: demand.required_output.revision.clone(),
                        actual: reg.output_type.revision.clone(),
                    });
                }
                Ok(Some(reg.clone()))
            } else {
                Ok(None)
            }
        }
    }
}

fn pre_filter_registrations(
    registrations: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
) -> PreFilterResult {
    let mut sorted = registrations.to_vec();
    sorted.sort_by(|a, b| a.registration_id.cmp(&b.registration_id));
    let mut eligible_projections = Vec::new();
    let mut eligible_operations = Vec::new();
    let mut residuals = Vec::new();
    for reg in &sorted {
        match pre_filter_registration(registrations, availabilities, demand, expectations, reg) {
            Err(r) => residuals.push(r),
            Ok(None) => {}
            Ok(Some(eligible)) => match eligible.kind {
                RegistrationKind::Projection => eligible_projections.push(eligible),
                RegistrationKind::Operation { .. } => eligible_operations.push(eligible),
            },
        }
    }
    PreFilterResult {
        eligible_projections,
        eligible_operations,
        residuals,
    }
}

fn probe_transition(
    step: &CandidateStep,
    reg: &ProviderRegistration,
    source_tokens: &[ActiveToken],
    domain_bound: &DomainBound,
) -> Option<InvalidReason> {
    let (step_places, tr, bindings) = lower_step(step, reg)?;
    let mut places: Vec<TypedPlace> = source_tokens
        .iter()
        .map(|tok| TypedPlace {
            identity: arg_place(&tok.role, &tok.representation.identity),
            token_type: tok.representation.identity.clone(),
            revision: Nat::from(0u8),
        })
        .collect();
    places.extend(step_places);
    let places = sort_unique_places(places);
    let probe_marking = Marking {
        places: source_tokens
            .iter()
            .map(|tok| {
                (
                    arg_place(&tok.role, &tok.representation.identity),
                    vec![ColoredToken {
                        target: tok.target.clone(),
                        index: Nat::from(0u8),
                        revision: tok.representation.revision.clone(),
                        kind: if tok.depth == Nat::from(0u8) {
                            TokenKind::Input
                        } else {
                            TokenKind::Output
                        },
                    }],
                )
            })
            .collect(),
    };
    let mut bound = domain_bound.clone();
    bound.max_bindings = Nat::from(bindings.len() + 1);
    let transitions = vec![tr];
    let graph = build_declaration_graph(&places, &transitions);
    let probe_input = SolverInput {
        places,
        transitions,
        bindings,
        goal: GoalPredicate::PlaceHasAtLeast {
            place: String::new(),
            count: Nat::from(0u8),
        },
        graph,
        marking: probe_marking,
        bound,
    };
    validate(&probe_input)
}

struct ExpansionAcc {
    places: Vec<TypedPlace>,
    transitions: Vec<TypedTransition>,
    bindings: Vec<InputBinding>,
    step_by_tid: Vec<(String, CandidateStep)>,
    terminal_tids: Vec<String>,
    seen_tids: Vec<String>,
    residuals: Vec<CandidateResidual>,
    bound_hit: bool,
}

fn add_candidate_transition(
    acc: &mut ExpansionAcc,
    cap: &Nat,
    step: CandidateStep,
    reg: &ProviderRegistration,
    source_tokens: &[ActiveToken],
    is_terminal: bool,
    domain_bound: &DomainBound,
) -> bool {
    let tid = step_transition_id(&step);
    if acc.seen_tids.iter().any(|existing| existing == &tid) {
        return false;
    }
    if let Some(reason) = probe_transition(&step, reg, source_tokens, domain_bound) {
        acc.residuals
            .push(CandidateResidual::TypeOrRevisionRejected {
                registration_id: reg.registration_id.clone(),
                reason,
            });
        return false;
    }
    if Nat::from(acc.bindings.len()) >= *cap || Nat::from(acc.transitions.len()) >= *cap {
        acc.bound_hit = true;
        return false;
    }
    let Some((step_places, tr, step_bindings)) = lower_step(&step, reg) else {
        return false;
    };
    acc.places.extend(step_places);
    acc.transitions.push(tr);
    acc.bindings.extend(step_bindings);
    acc.step_by_tid.push((tid.clone(), step));
    if is_terminal {
        acc.terminal_tids.push(tid.clone());
    }
    acc.seen_tids.push(tid);
    if Nat::from(acc.bindings.len()) >= *cap || Nat::from(acc.transitions.len()) >= *cap {
        acc.bound_hit = true;
    }
    true
}

fn enumerate_slot_combinations(
    active_tokens: &[ActiveToken],
    slots: &[necoherence::provider_route::InputSlot],
) -> Vec<Vec<ActiveToken>> {
    let Some((first, rest)) = slots.split_first() else {
        return vec![Vec::new()];
    };
    let matching: Vec<&ActiveToken> = active_tokens
        .iter()
        .filter(|tok| {
            tok.role == first.role && tok.representation.identity == first.representation.identity
        })
        .collect();
    let rest_combos = enumerate_slot_combinations(active_tokens, rest);
    let mut out = Vec::new();
    for tok in matching {
        for tail in &rest_combos {
            let mut combo = Vec::with_capacity(tail.len() + 1);
            combo.push(tok.clone());
            combo.extend(tail.iter().cloned());
            out.push(combo);
        }
    }
    out
}

fn expand_operations(
    eligible_ops: &[ProviderRegistration],
    active_tokens: &[ActiveToken],
    domain_bound: &DomainBound,
    cap: &Nat,
    acc: &mut ExpansionAcc,
) {
    for op in eligible_ops {
        if acc.bound_hit {
            break;
        }
        let combos = enumerate_slot_combinations(active_tokens, &op.input_slots);
        for chosen in combos {
            if acc.bound_hit {
                break;
            }
            let sources: Vec<(String, String)> = op
                .input_slots
                .iter()
                .zip(chosen.iter())
                .map(|(slot, tok)| (slot.role.clone(), tok.target.clone()))
                .collect();
            let step = CandidateStep {
                registration_id: op.registration_id.clone(),
                target_role: None,
                input_sources: sources,
            };
            add_candidate_transition(acc, cap, step, op, &chosen, true, domain_bound);
        }
    }
}

fn expand_projection_wave(
    eligible_projs: &[ProviderRegistration],
    frontier: &[ActiveToken],
    depth: &Nat,
    domain_bound: &DomainBound,
    cap: &Nat,
    acc: &mut ExpansionAcc,
) -> Vec<ActiveToken> {
    let mut new_tokens = Vec::new();
    for tok in frontier {
        if acc.bound_hit {
            break;
        }
        for proj in eligible_projs {
            if acc.bound_hit {
                break;
            }
            let [slot0] = proj.input_slots.as_slice() else {
                continue;
            };
            if tok.representation.identity != slot0.representation.identity
                || tok
                    .used_projection_registrations
                    .iter()
                    .any(|id| id == &proj.registration_id)
            {
                continue;
            }
            let step = CandidateStep {
                registration_id: proj.registration_id.clone(),
                target_role: Some(tok.role.clone()),
                input_sources: vec![(slot0.role.clone(), tok.target.clone())],
            };
            let tid = step_transition_id(&step);
            if add_candidate_transition(
                acc,
                cap,
                step,
                proj,
                std::slice::from_ref(tok),
                false,
                domain_bound,
            ) {
                let mut used = Vec::with_capacity(tok.used_projection_registrations.len() + 1);
                used.push(proj.registration_id.clone());
                used.extend(tok.used_projection_registrations.iter().cloned());
                new_tokens.push(ActiveToken {
                    role: tok.role.clone(),
                    representation: proj.output_type.clone(),
                    target: tid,
                    used_projection_registrations: used,
                    depth: depth.clone(),
                });
            }
        }
    }
    new_tokens
}

pub fn build_candidate_solver_input(
    registrations: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
    limits: &CandidateSearchLimits,
) -> CandidateBuildOutcome {
    if let Some(role) = first_duplicate_input_role(demand) {
        return CandidateBuildOutcome::Stopped {
            status: InspectionStatus::DemandInvalid(format!("duplicate input role: {role}")),
            residuals: Vec::new(),
        };
    }
    if registrations.is_empty() {
        return CandidateBuildOutcome::Stopped {
            status: InspectionStatus::NoRegistrations,
            residuals: Vec::new(),
        };
    }
    let pre = pre_filter_registrations(registrations, availabilities, demand, expectations);
    let sorted_inputs = sort_available_inputs(&demand.available_inputs);
    let initial_places: Vec<TypedPlace> = sorted_inputs
        .iter()
        .map(|inp| TypedPlace {
            identity: arg_place(&inp.role, &inp.representation.identity),
            token_type: inp.representation.identity.clone(),
            revision: Nat::from(0u8),
        })
        .collect();
    let initial_tokens: Vec<ActiveToken> = sorted_inputs
        .into_iter()
        .map(|inp| ActiveToken {
            role: inp.role.clone(),
            representation: inp.representation,
            target: input_target(&inp.role, &inp.token_identity),
            used_projection_registrations: Vec::new(),
            depth: Nat::from(0u8),
        })
        .collect();

    let cap = &limits.domain_bound.max_bindings + Nat::from(1u8);
    let mut acc = ExpansionAcc {
        places: initial_places,
        transitions: Vec::new(),
        bindings: Vec::new(),
        step_by_tid: Vec::new(),
        terminal_tids: Vec::new(),
        seen_tids: Vec::new(),
        residuals: pre.residuals,
        bound_hit: false,
    };

    expand_operations(
        &pre.eligible_operations,
        &initial_tokens,
        &limits.domain_bound,
        &cap,
        &mut acc,
    );

    let mut active_tokens = initial_tokens.clone();
    let mut frontier = initial_tokens;
    let mut depth = Nat::from(1u8);
    while depth <= limits.max_projection_depth {
        if acc.bound_hit || frontier.is_empty() {
            break;
        }
        let new_tokens = expand_projection_wave(
            &pre.eligible_projections,
            &frontier,
            &depth,
            &limits.domain_bound,
            &cap,
            &mut acc,
        );
        if new_tokens.is_empty() {
            break;
        }
        active_tokens.extend(new_tokens.iter().cloned());
        expand_operations(
            &pre.eligible_operations,
            &active_tokens,
            &limits.domain_bound,
            &cap,
            &mut acc,
        );
        frontier = new_tokens;
        depth += Nat::from(1u8);
    }

    let norm_res = normalize_residuals(acc.residuals);
    if Nat::from(acc.transitions.len()) >= cap
        && Nat::from(acc.bindings.len()) <= limits.domain_bound.max_bindings
    {
        return CandidateBuildOutcome::Stopped {
            status: InspectionStatus::BoundExhausted(UnknownReason::BindingBoundExhausted(
                limits.domain_bound.max_bindings.clone(),
            )),
            residuals: norm_res,
        };
    }
    if acc.terminal_tids.is_empty() {
        if Nat::from(acc.bindings.len()) > limits.domain_bound.max_bindings || acc.bound_hit {
            return CandidateBuildOutcome::Stopped {
                status: InspectionStatus::BoundExhausted(UnknownReason::BindingBoundExhausted(
                    limits.domain_bound.max_bindings.clone(),
                )),
                residuals: norm_res,
            };
        }
        if let Some(reason) = norm_res.iter().find_map(|r| match r {
            CandidateResidual::TypeOrRevisionRejected { reason, .. } => Some(reason.clone()),
            _ => None,
        }) {
            return CandidateBuildOutcome::Stopped {
                status: InspectionStatus::Invalid(reason),
                residuals: norm_res,
            };
        }
        return CandidateBuildOutcome::Stopped {
            status: InspectionStatus::NoEligibleProviders,
            residuals: norm_res,
        };
    }

    let places = sort_unique_places(acc.places);
    let graph = build_declaration_graph(&places, &acc.transitions);
    let base = SolverInput {
        places,
        transitions: acc.transitions,
        bindings: acc.bindings,
        goal: disjoin_route_goals(demand, &acc.terminal_tids),
        graph,
        marking: initial_marking(demand),
        bound: limits.domain_bound.clone(),
    };
    CandidateBuildOutcome::Ready(Box::new(CandidateGraphBuild {
        base,
        step_by_transition_id: acc.step_by_tid,
        terminal_transition_ids: acc.terminal_tids,
        residuals: norm_res,
    }))
}

pub fn restrict_solver_input(
    demand: &RouteDemand,
    terminal_ids: &[String],
    base: &SolverInput,
    excluded: &[String],
) -> Option<SolverInput> {
    let remaining_transitions: Vec<TypedTransition> = base
        .transitions
        .iter()
        .filter(|t| !excluded.iter().any(|ex| ex == &t.identity))
        .cloned()
        .collect();
    let remaining_terminal_ids: Vec<String> = terminal_ids
        .iter()
        .filter(|tid| !excluded.iter().any(|ex| ex == *tid))
        .cloned()
        .collect();
    if remaining_terminal_ids.is_empty() {
        return None;
    }
    let remaining_bindings: Vec<InputBinding> = base
        .bindings
        .iter()
        .filter(|b| !excluded.iter().any(|ex| ex == &b.transition_id))
        .cloned()
        .collect();
    let graph = DeclarationGraph {
        places: base.graph.places.clone(),
        transitions: remaining_transitions
            .iter()
            .map(|t| t.identity.clone())
            .collect(),
        edges: remaining_transitions
            .iter()
            .flat_map(transition_edges)
            .collect(),
        revision: base.graph.revision.clone(),
    };
    Some(SolverInput {
        places: base.places.clone(),
        transitions: remaining_transitions,
        bindings: remaining_bindings,
        goal: disjoin_route_goals(demand, &remaining_terminal_ids),
        graph,
        marking: base.marking.clone(),
        bound: base.bound.clone(),
    })
}

fn prune_to_terminal_ancestors(
    steps: &[CandidateStep],
    terminal_ids: &[String],
) -> Vec<CandidateStep> {
    let Some(term_step) = steps.iter().rev().find(|s| {
        let tid = step_transition_id(s);
        terminal_ids.iter().any(|t| t == &tid)
    }) else {
        return Vec::new();
    };
    let mut needed = vec![step_transition_id(term_step)];
    for step in steps.iter().rev() {
        let tid = step_transition_id(step);
        if needed.iter().any(|n| n == &tid) {
            for (_, src) in &step.input_sources {
                needed.push(src.clone());
            }
        }
    }
    steps
        .iter()
        .filter(|s| {
            let tid = step_transition_id(s);
            needed.iter().any(|n| n == &tid)
        })
        .cloned()
        .collect()
}

fn reconstruct_steps(
    step_map: &[(String, CandidateStep)],
    path: &[String],
) -> Option<Vec<CandidateStep>> {
    let mut out = Vec::with_capacity(path.len());
    for tid in path {
        let (_, step) = step_map.iter().find(|(k, _)| k == tid)?;
        out.push(step.clone());
    }
    Some(out)
}

fn try_accept_witness(
    registrations: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
    domain_bound: &DomainBound,
    build: &CandidateGraphBuild,
    witness: &ReachabilityWitness,
) -> Option<CandidateRoute> {
    let raw_steps = reconstruct_steps(&build.step_by_transition_id, &witness.path)?;
    let pruned_steps = prune_to_terminal_ancestors(&raw_steps, &build.terminal_transition_ids);
    let pruned_path: Vec<String> = pruned_steps.iter().map(step_transition_id).collect();
    let fm = path_replay(&build.base, &build.base.marking, &pruned_path)?;
    if !eval_goal(&fm, &build.base.goal) {
        return None;
    }
    let cand = CandidateRoute {
        steps: pruned_steps,
        reachability_witness: ReachabilityWitness {
            path: pruned_path,
            final_marking: fm,
        },
    };
    match verify_candidate_route(
        registrations,
        availabilities,
        demand,
        expectations,
        domain_bound,
        &cand,
    ) {
        Ok(_) => Some(cand),
        Err(_) => None,
    }
}

fn insert_sorted_unique(item: &str, xs: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(xs.len() + 1);
    let mut inserted = false;
    for existing in xs {
        if !inserted {
            if item == existing {
                inserted = true;
            } else if item < existing.as_str() {
                out.push(item.to_owned());
                inserted = true;
            }
        }
        out.push(existing.clone());
    }
    if !inserted {
        out.push(item.to_owned());
    }
    out
}

fn dedup_preserve_order<T: PartialEq>(items: Vec<T>) -> Vec<T> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

pub fn inspect_candidates(
    registrations: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
    limits: &CandidateSearchLimits,
) -> Result<CandidateInspection, SolverFailure> {
    if let Some(role) = first_duplicate_input_role(demand) {
        return Ok(CandidateInspection {
            status: InspectionStatus::DemandInvalid(format!("duplicate input role: {role}")),
            candidates: Vec::new(),
            residuals: Vec::new(),
        });
    }
    if registrations.is_empty() {
        return Ok(CandidateInspection {
            status: InspectionStatus::NoRegistrations,
            candidates: Vec::new(),
            residuals: Vec::new(),
        });
    }
    if limits.max_candidates == Nat::from(0u8) {
        return Ok(CandidateInspection {
            status: InspectionStatus::BoundExhausted(UnknownReason::SearchStepBoundExhausted(
                Nat::from(0u8),
            )),
            candidates: Vec::new(),
            residuals: Vec::new(),
        });
    }
    let build = match build_candidate_solver_input(
        registrations,
        availabilities,
        demand,
        expectations,
        limits,
    ) {
        CandidateBuildOutcome::Stopped { status, residuals } => {
            return Ok(CandidateInspection {
                status,
                candidates: Vec::new(),
                residuals,
            });
        }
        CandidateBuildOutcome::Ready(b) => b,
    };

    match check_reachability(&build.base)? {
        ReachabilityResult::Invalid(reason) => Ok(CandidateInspection {
            status: InspectionStatus::Invalid(reason),
            candidates: Vec::new(),
            residuals: build.residuals,
        }),
        ReachabilityResult::Unreachable(closure) => Ok(CandidateInspection {
            status: InspectionStatus::Unreachable(closure),
            candidates: Vec::new(),
            residuals: build.residuals,
        }),
        ReachabilityResult::Unknown(reason) => Ok(CandidateInspection {
            status: InspectionStatus::BoundExhausted(reason),
            candidates: Vec::new(),
            residuals: build.residuals,
        }),
        ReachabilityResult::Reachable(w0) => {
            let mut found = Vec::new();
            if let Some(c0) = try_accept_witness(
                registrations,
                availabilities,
                demand,
                expectations,
                &limits.domain_bound,
                &build,
                &w0,
            ) {
                found.push(c0);
            }
            let init_exclusions: Vec<Vec<String>> =
                dedup_preserve_order(w0.path.iter().map(|tid| vec![tid.clone()]).collect());
            let mut seen_excluded: Vec<Vec<String>> = Vec::with_capacity(init_exclusions.len() + 1);
            seen_excluded.push(Vec::new());
            seen_excluded.extend(init_exclusions.iter().cloned());
            let mut queue: VecDeque<Vec<String>> = init_exclusions.into();
            let mut residuals = build.residuals.clone();
            let mut iterations = Nat::from(0u8);

            while Nat::from(found.len()) < limits.max_candidates
                && iterations < limits.max_worklist_iterations
            {
                let Some(ex) = queue.pop_front() else {
                    break;
                };
                iterations += Nat::from(1u8);
                let Some(sub) =
                    restrict_solver_input(demand, &build.terminal_transition_ids, &build.base, &ex)
                else {
                    continue;
                };
                match check_reachability(&sub)? {
                    ReachabilityResult::Reachable(w) => {
                        if let Some(cand) = try_accept_witness(
                            registrations,
                            availabilities,
                            demand,
                            expectations,
                            &limits.domain_bound,
                            &build,
                            &w,
                        ) {
                            if !found.iter().any(|existing| {
                                existing.reachability_witness.path == cand.reachability_witness.path
                            }) {
                                found.push(cand);
                                for tid in &w.path {
                                    let next_ex = insert_sorted_unique(tid, &ex);
                                    if !seen_excluded.contains(&next_ex) {
                                        seen_excluded.push(next_ex.clone());
                                        queue.push_back(next_ex);
                                    }
                                }
                            }
                        }
                    }
                    ReachabilityResult::Unknown(reason) => {
                        residuals.push(CandidateResidual::SearchBoundTruncated(reason));
                    }
                    ReachabilityResult::Unreachable(_) | ReachabilityResult::Invalid(_) => {}
                }
            }

            if !queue.is_empty() {
                if Nat::from(found.len()) >= limits.max_candidates {
                    residuals.push(CandidateResidual::SearchBoundTruncated(
                        UnknownReason::SearchStepBoundExhausted(limits.max_candidates.clone()),
                    ));
                } else {
                    residuals.push(CandidateResidual::SearchBoundTruncated(
                        UnknownReason::SearchStepBoundExhausted(
                            limits.max_worklist_iterations.clone(),
                        ),
                    ));
                }
            }

            let status = if found.is_empty() {
                InspectionStatus::NoEligibleProviders
            } else {
                InspectionStatus::CandidatesFound
            };
            Ok(CandidateInspection {
                status,
                candidates: found,
                residuals: normalize_residuals(residuals),
            })
        }
    }
}
