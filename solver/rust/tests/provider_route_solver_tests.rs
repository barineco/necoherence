// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use necoherence::dynamic_admission::{
    admission_state_of, AdmissionProvenance, CapacityObservation, EnvironmentSpecification,
};
use necoherence::provider_route::{
    build_provider_certificate_ref, expect_registration, select_admitted_route,
    verify_candidate_route, AvailableInput, CandidateResidual, CertificateExpectation,
    ConditionEntry, InputSlot, InspectionStatus, ProviderAvailability, ProviderAvailabilityEntry,
    ProviderCostEntry, ProviderRegistration, RegistrationKind, RepresentationType, RouteCostInput,
    RouteDemand, RouteResidualKind, RouteSelectionContext, RouteSelectionOutcome, RouteStartMode,
};
use necoherence::request_progression::{
    empty, ConfiguredSafetyLimit, EvidenceVersion, MeaningPermission, RequestEffectClass,
    RequestFootprint, RequestIdentity, RequestPolicy, ResourceBudget, ResourceDemand,
};
use necoherence::typed_mapping::{
    DomainBound, InvalidReason, ReachabilityResult, SolverFailure, UnknownReason,
};
use necoherence::Nat;
use necoherence_solver::provider_route_solver::{
    build_candidate_solver_input, inspect_candidates, restrict_solver_input, CandidateBuildOutcome,
    CandidateSearchLimits,
};
use necoherence_solver::typed_mapping_solver::check_reachability;

fn rep(id: &str, rev: u64) -> RepresentationType {
    RepresentationType {
        identity: id.to_owned(),
        revision: Nat::from(rev),
    }
}

fn cond(key: &str, value: &str) -> ConditionEntry {
    ConditionEntry {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

fn budget(limit: u64) -> ResourceBudget {
    ResourceBudget {
        pending_maximum: ConfiguredSafetyLimit {
            resource: "pending".to_owned(),
            maximum: Nat::from(limit),
        },
        in_flight_maximum: ConfiguredSafetyLimit {
            resource: "in_flight".to_owned(),
            maximum: Nat::from(limit),
        },
        concurrent_maximum: ConfiguredSafetyLimit {
            resource: "concurrent".to_owned(),
            maximum: Nat::from(limit),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn mk_reg(
    reg_id: &str,
    kind: RegistrationKind,
    op_id: &str,
    prov_id: &str,
    prov_rev: u64,
    slots: Vec<InputSlot>,
    out_type: RepresentationType,
    conds: Vec<ConditionEntry>,
    demand: ResourceDemand,
) -> ProviderRegistration {
    let cert = build_provider_certificate_ref(
        reg_id,
        &kind,
        op_id,
        prov_id,
        &Nat::from(prov_rev),
        &format!("src:{prov_id}"),
        &format!("v{prov_rev}"),
        "owner-rule@1",
        &format!("owner-digest:{reg_id}"),
        &format!("artifact:{reg_id}"),
        &slots,
        &out_type,
        &conds,
        &demand,
        &[],
    );
    ProviderRegistration {
        registration_id: reg_id.to_owned(),
        kind,
        operation_identity: op_id.to_owned(),
        provider_identity: prov_id.to_owned(),
        provider_revision: Nat::from(prov_rev),
        input_slots: slots,
        output_type: out_type,
        certificate: cert,
        required_conditions: conds,
        resource_demand: demand,
    }
}

fn avails_for(regs: &[ProviderRegistration]) -> Vec<ProviderAvailabilityEntry> {
    regs.iter()
        .map(|r| ProviderAvailabilityEntry {
            registration_id: r.registration_id.clone(),
            availability: ProviderAvailability::Available,
        })
        .collect()
}

fn exps_for(regs: &[ProviderRegistration]) -> Vec<CertificateExpectation> {
    regs.iter().map(expect_registration).collect()
}

fn cost_entry(reg_id: &str, cost: u64) -> ProviderCostEntry {
    ProviderCostEntry {
        registration_id: reg_id.to_owned(),
        cost_input: RouteCostInput {
            evidence: EvidenceVersion {
                identifier: format!("cost:{reg_id}"),
                digest: format!("digest:{reg_id}"),
                artifact_path: format!("cost/{reg_id}.json"),
            },
            estimated_cost: Nat::from(cost),
        },
    }
}

fn default_limits() -> CandidateSearchLimits {
    CandidateSearchLimits {
        domain_bound: DomainBound {
            target_identity: "solver:test".to_owned(),
            index: Nat::from(0u8),
            revision: Nat::from(1u8),
            max_bindings: Nat::from(64u8),
            max_search_steps: Nat::from(64u8),
        },
        max_candidates: Nat::from(16u8),
        max_worklist_iterations: Nat::from(32u8),
        max_projection_depth: Nat::from(3u8),
    }
}

fn default_context(bound: DomainBound) -> RouteSelectionContext {
    let req_id = RequestIdentity {
        kind: "route".to_owned(),
        provenance: "solver-test".to_owned(),
        revision: Nat::from(1u8),
    };
    RouteSelectionContext {
        request_identity: req_id.clone(),
        domain_bound: bound,
        environment_specification: EnvironmentSpecification {
            max_observation_age: Nat::from(5u8),
        },
        capacity_observation: CapacityObservation {
            observed: budget(10),
            observed_at: Nat::from(10u8),
        },
        observed_at: Nat::from(12u8),
        footprint: RequestFootprint {
            reads: vec!["in".to_owned()],
            writes: vec!["out".to_owned()],
            effect_class: RequestEffectClass::Pure,
        },
        permission: MeaningPermission::Permitted(req_id, vec![]),
        start_mode: RouteStartMode::ExecuteNow,
    }
}

fn initial_state() -> necoherence::dynamic_admission::DynamicAdmissionState {
    admission_state_of(
        empty(RequestPolicy::Fifo, budget(10)),
        budget(10),
        AdmissionProvenance {
            future_uses: vec![],
            outstanding_signals: vec![],
        },
    )
}

#[test]
fn two_stage_selects_cheaper_two_hop_over_expensive_direct() -> Result<(), SolverFailure> {
    let reg_direct = mk_reg(
        "reg-direct",
        RegistrationKind::Operation {
            provided_guarantees: vec![cond("g", "exact")],
        },
        "op:solve",
        "prov-direct",
        1,
        vec![InputSlot {
            role: "lhs".to_owned(),
            representation: rep("rep:a", 1),
        }],
        rep("rep:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let reg_proj = mk_reg(
        "reg-proj",
        RegistrationKind::Projection,
        "op:proj",
        "prov-proj",
        1,
        vec![InputSlot {
            role: "src".to_owned(),
            representation: rep("rep:a", 1),
        }],
        rep("rep:b", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_via_b = mk_reg(
        "reg-via-b",
        RegistrationKind::Operation {
            provided_guarantees: vec![cond("g", "exact")],
        },
        "op:solve",
        "prov-b",
        2,
        vec![InputSlot {
            role: "lhs".to_owned(),
            representation: rep("rep:b", 1),
        }],
        rep("rep:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let regs = vec![reg_direct, reg_proj, reg_via_b];
    let avails = avails_for(&regs);
    let exps = exps_for(&regs);
    let demand = RouteDemand {
        operation_identity: "op:solve".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "lhs".to_owned(),
            representation: rep("rep:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("rep:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![cond("g", "exact")],
    };
    let limits = default_limits();
    let inspection = inspect_candidates(&regs, &avails, &demand, &exps, &limits)?;
    assert_eq!(inspection.status, InspectionStatus::CandidatesFound);
    assert_eq!(inspection.candidates.len(), 2);
    for cand in &inspection.candidates {
        assert!(
            verify_candidate_route(&regs, &avails, &demand, &exps, &limits.domain_bound, cand)
                .is_ok()
        );
    }

    let costs = vec![
        cost_entry("reg-direct", 80),
        cost_entry("reg-proj", 10),
        cost_entry("reg-via-b", 15),
    ];
    let (_next, outcome) = select_admitted_route(
        &regs,
        &avails,
        &demand,
        &exps,
        &costs,
        &inspection,
        initial_state(),
        &default_context(limits.domain_bound),
    );
    match outcome {
        RouteSelectionOutcome::Selected(route) => {
            assert_eq!(route.registration_path(), vec!["reg-proj", "reg-via-b"]);
            assert_eq!(route.total_estimated_cost(), Nat::from(25u8));
            assert!(route
                .residuals()
                .iter()
                .any(|r| matches!(r, CandidateResidual::OutrankedByCost { .. })));
        }
        RouteSelectionOutcome::Residual(r) => {
            assert_eq!(format!("{r:?}"), "expected selected route");
        }
    }
    Ok(())
}

#[test]
fn same_type_two_argument_roles_stay_separated_and_unrelated_ops_excluded(
) -> Result<(), SolverFailure> {
    let reg_bin = mk_reg(
        "reg-bin",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:combine",
        "prov-bin",
        1,
        vec![
            InputSlot {
                role: "lhs".to_owned(),
                representation: rep("rep:x", 1),
            },
            InputSlot {
                role: "rhs".to_owned(),
                representation: rep("rep:y", 1),
            },
        ],
        rep("rep:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let reg_proj = mk_reg(
        "reg-proj-xy",
        RegistrationKind::Projection,
        "op:proj",
        "prov-p",
        1,
        vec![InputSlot {
            role: "arg".to_owned(),
            representation: rep("rep:x", 1),
        }],
        rep("rep:y", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_unrelated = mk_reg(
        "reg-unrelated",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:other",
        "prov-other",
        1,
        vec![InputSlot {
            role: "lhs".to_owned(),
            representation: rep("rep:x", 1),
        }],
        rep("rep:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let regs = vec![reg_bin, reg_proj, reg_unrelated];
    let demand = RouteDemand {
        operation_identity: "op:combine".to_owned(),
        available_inputs: vec![
            AvailableInput {
                role: "lhs".to_owned(),
                representation: rep("rep:x", 1),
                token_identity: "tok-l".to_owned(),
            },
            AvailableInput {
                role: "rhs".to_owned(),
                representation: rep("rep:x", 1),
                token_identity: "tok-r".to_owned(),
            },
        ],
        required_output: rep("rep:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let limits = default_limits();
    let inspection = inspect_candidates(
        &regs,
        &avails_for(&regs),
        &demand,
        &exps_for(&regs),
        &limits,
    )?;
    assert_eq!(inspection.status, InspectionStatus::CandidatesFound);
    assert_eq!(inspection.candidates.len(), 1);
    if let Some(cand) = inspection.candidates.first() {
        assert_eq!(cand.steps.len(), 2);
        if let Some(first_step) = cand.steps.first() {
            assert_eq!(first_step.target_role.as_deref(), Some("rhs"));
        }
    }
    Ok(())
}

#[test]
fn diamond_routes_and_cyclic_projection_chain_blocking() -> Result<(), SolverFailure> {
    let reg_ab = mk_reg(
        "reg-proj-ab",
        RegistrationKind::Projection,
        "op:proj",
        "p-ab",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:b", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_ac = mk_reg(
        "reg-proj-ac",
        RegistrationKind::Projection,
        "op:proj",
        "p-ac",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:c", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_bd = mk_reg(
        "reg-proj-bd",
        RegistrationKind::Projection,
        "op:proj",
        "p-bd",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:b", 1),
        }],
        rep("t:d", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_cd = mk_reg(
        "reg-proj-cd",
        RegistrationKind::Projection,
        "op:proj",
        "p-cd",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:c", 1),
        }],
        rep("t:d", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_ba = mk_reg(
        "reg-proj-ba",
        RegistrationKind::Projection,
        "op:proj",
        "p-ba",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:b", 1),
        }],
        rep("t:a", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_op_d = mk_reg(
        "reg-op-d",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:final",
        "p-op",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:d", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let regs = vec![reg_ab, reg_ac, reg_bd, reg_cd, reg_ba, reg_op_d];
    let demand = RouteDemand {
        operation_identity: "op:final".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let limits = CandidateSearchLimits {
        max_projection_depth: Nat::from(4u8),
        ..default_limits()
    };
    let inspection = inspect_candidates(
        &regs,
        &avails_for(&regs),
        &demand,
        &exps_for(&regs),
        &limits,
    )?;
    assert_eq!(inspection.status, InspectionStatus::CandidatesFound);
    assert!(inspection.candidates.len() >= 2);
    for cand in &inspection.candidates {
        let ab_count = cand
            .steps
            .iter()
            .filter(|s| s.registration_id == "reg-proj-ab")
            .count();
        assert!(ab_count <= 1);
    }
    Ok(())
}

#[test]
fn revision_mismatches_output_revision_duplicates_and_bounds() -> Result<(), SolverFailure> {
    let demand = RouteDemand {
        operation_identity: "op:eval".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };

    let reg_stale0 = mk_reg(
        "reg-stale0",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p0",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 2),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let r0 = inspect_candidates(
        std::slice::from_ref(&reg_stale0),
        &avails_for(std::slice::from_ref(&reg_stale0)),
        &demand,
        &exps_for(std::slice::from_ref(&reg_stale0)),
        &default_limits(),
    )?;
    assert!(matches!(
        r0.status,
        InspectionStatus::Invalid(InvalidReason::RevisionMismatch { .. })
    ));

    let reg_proj = mk_reg(
        "reg-proj",
        RegistrationKind::Projection,
        "op:proj",
        "pp",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:b", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_stale1 = mk_reg(
        "reg-stale1",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p1",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:b", 2),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let regs_d1 = vec![reg_proj, reg_stale1];
    let r1 = inspect_candidates(
        &regs_d1,
        &avails_for(&regs_d1),
        &demand,
        &exps_for(&regs_d1),
        &default_limits(),
    )?;
    assert!(matches!(
        r1.status,
        InspectionStatus::Invalid(InvalidReason::RevisionMismatch { .. })
    ));

    let reg_out_rev = mk_reg(
        "reg-out-rev",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p2",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 2),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let r_out = inspect_candidates(
        std::slice::from_ref(&reg_out_rev),
        &avails_for(std::slice::from_ref(&reg_out_rev)),
        &demand,
        &exps_for(std::slice::from_ref(&reg_out_rev)),
        &default_limits(),
    )?;
    assert_eq!(r_out.status, InspectionStatus::NoEligibleProviders);
    let (_st, sel_out) = select_admitted_route(
        std::slice::from_ref(&reg_out_rev),
        &avails_for(std::slice::from_ref(&reg_out_rev)),
        &demand,
        &exps_for(std::slice::from_ref(&reg_out_rev)),
        &[cost_entry("reg-out-rev", 1)],
        &r_out,
        initial_state(),
        &default_context(default_limits().domain_bound),
    );
    assert!(matches!(
        sel_out,
        RouteSelectionOutcome::Residual(r) if r.kind == RouteResidualKind::OutputRevisionMismatch
    ));

    let reg_fresh = mk_reg(
        "reg-fresh",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "pf",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let reg_triv = mk_reg(
        "reg-triv",
        RegistrationKind::Projection,
        "op:proj",
        "pt",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:a", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let dup_regs = vec![reg_fresh.clone(), reg_fresh.clone(), reg_triv];
    let r_dup = inspect_candidates(
        &dup_regs,
        &avails_for(&dup_regs),
        &demand,
        &exps_for(&dup_regs),
        &default_limits(),
    )?;
    assert_eq!(r_dup.status, InspectionStatus::NoEligibleProviders);
    assert!(r_dup
        .residuals
        .iter()
        .any(|r| matches!(r, CandidateResidual::DuplicateRegistrationId(id) if id == "reg-fresh")));
    assert!(r_dup
        .residuals
        .iter()
        .any(|r| matches!(r, CandidateResidual::InvalidProjection { registration_id, .. } if registration_id == "reg-triv")));

    let zero_cands = CandidateSearchLimits {
        max_candidates: Nat::from(0u8),
        ..default_limits()
    };
    let r_zero = inspect_candidates(
        std::slice::from_ref(&reg_fresh),
        &avails_for(std::slice::from_ref(&reg_fresh)),
        &demand,
        &exps_for(std::slice::from_ref(&reg_fresh)),
        &zero_cands,
    )?;
    assert_eq!(
        r_zero.status,
        InspectionStatus::BoundExhausted(UnknownReason::SearchStepBoundExhausted(Nat::from(0u8)))
    );

    let zero_iter = CandidateSearchLimits {
        max_worklist_iterations: Nat::from(0u8),
        ..default_limits()
    };
    let r_iter0 = inspect_candidates(
        std::slice::from_ref(&reg_fresh),
        &avails_for(std::slice::from_ref(&reg_fresh)),
        &demand,
        &exps_for(std::slice::from_ref(&reg_fresh)),
        &zero_iter,
    )?;
    assert_eq!(r_iter0.status, InspectionStatus::CandidatesFound);
    assert_eq!(r_iter0.candidates.len(), 1);
    assert!(r_iter0.residuals.iter().any(|r| matches!(
        r,
        CandidateResidual::SearchBoundTruncated(UnknownReason::SearchStepBoundExhausted(n))
            if *n == Nat::from(0u8)
    )));
    Ok(())
}

#[test]
fn unreachable_closure_and_registration_permutation_invariance() -> Result<(), SolverFailure> {
    let reg_unreach = mk_reg(
        "reg-unreach",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "pu",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let demand_missing_role = RouteDemand {
        operation_identity: "op:eval".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "other".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let r_none = inspect_candidates(
        std::slice::from_ref(&reg_unreach),
        &avails_for(std::slice::from_ref(&reg_unreach)),
        &demand_missing_role,
        &exps_for(std::slice::from_ref(&reg_unreach)),
        &default_limits(),
    )?;
    assert_eq!(r_none.status, InspectionStatus::NoEligibleProviders);

    let reg_a = mk_reg(
        "reg-a",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "pa",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let reg_b = mk_reg(
        "reg-b",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "pb",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let demand = RouteDemand {
        operation_identity: "op:eval".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let regs1 = vec![reg_a.clone(), reg_b.clone()];
    let regs2 = vec![reg_b, reg_a];
    let i1 = inspect_candidates(
        &regs1,
        &avails_for(&regs1),
        &demand,
        &exps_for(&regs1),
        &default_limits(),
    )?;
    let i2 = inspect_candidates(
        &regs2,
        &avails_for(&regs2),
        &demand,
        &exps_for(&regs2),
        &default_limits(),
    )?;
    assert_eq!(i1, i2);

    let reg_proj = mk_reg(
        "reg-proj",
        RegistrationKind::Projection,
        "op:proj",
        "pp",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:b", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
    );
    let reg_op_b = mk_reg(
        "reg-op-b",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "pb2",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:b", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let chain_regs = vec![reg_proj, reg_op_b];
    if let CandidateBuildOutcome::Ready(build) = build_candidate_solver_input(
        &chain_regs,
        &avails_for(&chain_regs),
        &demand,
        &exps_for(&chain_regs),
        &default_limits(),
    ) {
        let proj_tid = build
            .step_by_transition_id
            .iter()
            .find(|(_, s)| s.registration_id == "reg-proj")
            .map(|(tid, _)| tid.clone());
        assert!(proj_tid.is_some());
        if let Some(tid) = proj_tid {
            let sub =
                restrict_solver_input(&demand, &build.terminal_transition_ids, &build.base, &[tid]);
            assert!(sub.is_some());
            if let Some(sub_input) = sub {
                assert!(matches!(
                    check_reachability(&sub_input),
                    Ok(ReachabilityResult::Unreachable(_))
                ));
            }
        }
    } else {
        assert_eq!("stopped", "expected ready build");
    }
    Ok(())
}

#[test]
fn coexisting_stale_fresh_search_bounds_and_arbitrary_precision_limits() -> Result<(), SolverFailure>
{
    let demand = RouteDemand {
        operation_identity: "op:eval".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let reg_stale = mk_reg(
        "reg-a-stale",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p-stale",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 2),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let reg_fresh = mk_reg(
        "reg-b-fresh",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p-fresh",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let regs_coexist = vec![reg_stale, reg_fresh.clone()];
    let mut lim_bind1 = default_limits();
    lim_bind1.domain_bound.max_bindings = Nat::from(1u8);
    lim_bind1.max_projection_depth = Nat::from(0u8);
    let r_coexist = inspect_candidates(
        &regs_coexist,
        &avails_for(&regs_coexist),
        &demand,
        &exps_for(&regs_coexist),
        &lim_bind1,
    )?;
    assert_eq!(r_coexist.status, InspectionStatus::CandidatesFound);
    assert_eq!(r_coexist.candidates.len(), 1);
    assert!(r_coexist.residuals.iter().any(|r| matches!(
        r,
        CandidateResidual::TypeOrRevisionRejected {
            registration_id,
            reason: InvalidReason::RevisionMismatch { .. }
        } if registration_id == "reg-a-stale"
    )));

    let reg_fresh2 = mk_reg(
        "reg-c-fresh",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p-fresh2",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let two_fresh = vec![reg_fresh.clone(), reg_fresh2];
    let r_bind_exhausted = inspect_candidates(
        &two_fresh,
        &avails_for(&two_fresh),
        &demand,
        &exps_for(&two_fresh),
        &lim_bind1,
    )?;
    assert_eq!(
        r_bind_exhausted.status,
        InspectionStatus::BoundExhausted(UnknownReason::BindingBoundExhausted(Nat::from(1u8)))
    );

    let mut lim_step0 = default_limits();
    lim_step0.domain_bound.max_search_steps = Nat::from(0u8);
    let r_step0 = inspect_candidates(
        std::slice::from_ref(&reg_fresh),
        &avails_for(std::slice::from_ref(&reg_fresh)),
        &demand,
        &exps_for(std::slice::from_ref(&reg_fresh)),
        &lim_step0,
    )?;
    assert_eq!(
        r_step0.status,
        InspectionStatus::BoundExhausted(UnknownReason::SearchStepBoundExhausted(Nat::from(0u8)))
    );

    let huge = Nat::from(u128::from(u64::MAX) + 1u128);
    let lim_huge = CandidateSearchLimits {
        domain_bound: default_limits().domain_bound,
        max_candidates: huge.clone(),
        max_worklist_iterations: huge.clone(),
        max_projection_depth: Nat::from(2u8),
    };
    let r_huge = inspect_candidates(
        std::slice::from_ref(&reg_fresh),
        &avails_for(std::slice::from_ref(&reg_fresh)),
        &demand,
        &exps_for(std::slice::from_ref(&reg_fresh)),
        &lim_huge,
    )?;
    assert_eq!(r_huge.status, InspectionStatus::CandidatesFound);
    assert_eq!(r_huge.candidates.len(), 1);
    Ok(())
}

#[test]
fn cross_stage_duplicate_declarations_and_solver_orthogonality() -> Result<(), SolverFailure> {
    let demand = RouteDemand {
        operation_identity: "op:eval".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let reg_dup = mk_reg(
        "reg-dup",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p-dup",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );
    let reg_ok = mk_reg(
        "reg-ok",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:eval",
        "p-ok",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
    );

    let regs_with_dup = vec![reg_dup.clone(), reg_dup.clone(), reg_ok.clone()];
    let avails_ok = vec![
        ProviderAvailabilityEntry {
            registration_id: "reg-dup".to_owned(),
            availability: ProviderAvailability::Available,
        },
        ProviderAvailabilityEntry {
            registration_id: "reg-ok".to_owned(),
            availability: ProviderAvailability::Available,
        },
    ];
    let exps_ok = vec![expect_registration(&reg_dup), expect_registration(&reg_ok)];
    let costs_ok = vec![cost_entry("reg-dup", 1), cost_entry("reg-ok", 5)];
    let insp_dup_reg = inspect_candidates(
        &regs_with_dup,
        &avails_ok,
        &demand,
        &exps_ok,
        &default_limits(),
    )?;
    assert_eq!(insp_dup_reg.status, InspectionStatus::CandidatesFound);
    assert_eq!(insp_dup_reg.candidates.len(), 1);
    assert!(insp_dup_reg
        .residuals
        .iter()
        .any(|r| matches!(r, CandidateResidual::DuplicateRegistrationId(id) if id == "reg-dup")));
    let (_st, out_dup_reg) = select_admitted_route(
        &regs_with_dup,
        &avails_ok,
        &demand,
        &exps_ok,
        &costs_ok,
        &insp_dup_reg,
        initial_state(),
        &default_context(default_limits().domain_bound),
    );
    assert!(matches!(
        out_dup_reg,
        RouteSelectionOutcome::Selected(r) if r.registration_path() == vec!["reg-ok"]
    ));

    let regs_pair = vec![reg_dup.clone(), reg_ok.clone()];
    let avails_dup = vec![
        ProviderAvailabilityEntry {
            registration_id: "reg-dup".to_owned(),
            availability: ProviderAvailability::Available,
        },
        ProviderAvailabilityEntry {
            registration_id: "reg-dup".to_owned(),
            availability: ProviderAvailability::Available,
        },
        ProviderAvailabilityEntry {
            registration_id: "reg-ok".to_owned(),
            availability: ProviderAvailability::Available,
        },
    ];
    let insp_dup_avail = inspect_candidates(
        &regs_pair,
        &avails_dup,
        &demand,
        &exps_ok,
        &default_limits(),
    )?;
    assert_eq!(insp_dup_avail.status, InspectionStatus::CandidatesFound);
    assert!(insp_dup_avail
        .residuals
        .iter()
        .any(|r| matches!(r, CandidateResidual::DuplicateAvailability(id) if id == "reg-dup")));
    let (_st, out_dup_avail) = select_admitted_route(
        &regs_pair,
        &avails_dup,
        &demand,
        &exps_ok,
        &costs_ok,
        &insp_dup_avail,
        initial_state(),
        &default_context(default_limits().domain_bound),
    );
    assert!(matches!(
        out_dup_avail,
        RouteSelectionOutcome::Selected(r) if r.registration_path() == vec!["reg-ok"]
    ));

    let exps_dup = vec![
        expect_registration(&reg_dup),
        expect_registration(&reg_dup),
        expect_registration(&reg_ok),
    ];
    let insp_dup_exp = inspect_candidates(
        &regs_pair,
        &avails_ok,
        &demand,
        &exps_dup,
        &default_limits(),
    )?;
    assert_eq!(insp_dup_exp.status, InspectionStatus::CandidatesFound);
    assert!(insp_dup_exp.residuals.iter().any(
        |r| matches!(r, CandidateResidual::DuplicateCertificateExpectation(id) if id == "reg-dup")
    ));
    let (_st, out_dup_exp) = select_admitted_route(
        &regs_pair,
        &avails_ok,
        &demand,
        &exps_dup,
        &costs_ok,
        &insp_dup_exp,
        initial_state(),
        &default_context(default_limits().domain_bound),
    );
    assert!(matches!(
        out_dup_exp,
        RouteSelectionOutcome::Selected(r) if r.registration_path() == vec!["reg-ok"]
    ));

    let dup_demand = RouteDemand {
        operation_identity: "op:eval".to_owned(),
        available_inputs: vec![
            AvailableInput {
                role: "x".to_owned(),
                representation: rep("t:a", 1),
                token_identity: "tok-0".to_owned(),
            },
            AvailableInput {
                role: "x".to_owned(),
                representation: rep("t:a", 1),
                token_identity: "tok-1".to_owned(),
            },
        ],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let insp_dup_demand = inspect_candidates(
        &regs_pair,
        &avails_ok,
        &dup_demand,
        &exps_ok,
        &default_limits(),
    )?;
    assert!(matches!(
        insp_dup_demand.status,
        InspectionStatus::DemandInvalid(_)
    ));
    let (_st, out_dup_demand) = select_admitted_route(
        &regs_pair,
        &avails_ok,
        &dup_demand,
        &exps_ok,
        &costs_ok,
        &insp_dup_demand,
        initial_state(),
        &default_context(default_limits().domain_bound),
    );
    assert!(matches!(
        out_dup_demand,
        RouteSelectionOutcome::Residual(r) if matches!(r.kind, RouteResidualKind::DemandInvalid(_))
    ));

    let run_orth = |op: &str,
                    role: &str,
                    slot_p: &str,
                    rep_a: &str,
                    rep_b: &str,
                    rep_out: &str,
                    ck: &str,
                    cv: &str,
                    tok: &str|
     -> Result<(usize, Nat, usize), SolverFailure> {
        let r1 = mk_reg(
            "r1",
            RegistrationKind::Operation {
                provided_guarantees: vec![cond(ck, cv)],
            },
            op,
            "p1",
            1,
            vec![InputSlot {
                role: role.to_owned(),
                representation: rep(rep_a, 1),
            }],
            rep(rep_out, 1),
            vec![cond(ck, cv)],
            ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(1u8),
                concurrent: Nat::from(1u8),
            },
        );
        let r2 = mk_reg(
            "r2",
            RegistrationKind::Projection,
            "proj",
            "p2",
            1,
            vec![InputSlot {
                role: slot_p.to_owned(),
                representation: rep(rep_a, 1),
            }],
            rep(rep_b, 1),
            vec![],
            ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(0u8),
                concurrent: Nat::from(0u8),
            },
        );
        let r3 = mk_reg(
            "r3",
            RegistrationKind::Operation {
                provided_guarantees: vec![cond(ck, cv)],
            },
            op,
            "p3",
            1,
            vec![InputSlot {
                role: role.to_owned(),
                representation: rep(rep_b, 1),
            }],
            rep(rep_out, 1),
            vec![cond(ck, cv)],
            ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(1u8),
                concurrent: Nat::from(1u8),
            },
        );
        let regs = vec![r1, r2, r3];
        let dem = RouteDemand {
            operation_identity: op.to_owned(),
            available_inputs: vec![AvailableInput {
                role: role.to_owned(),
                representation: rep(rep_a, 1),
                token_identity: tok.to_owned(),
            }],
            required_output: rep(rep_out, 1),
            environment_conditions: vec![cond(ck, cv)],
            required_guarantees: vec![cond(ck, cv)],
        };
        let insp = inspect_candidates(
            &regs,
            &avails_for(&regs),
            &dem,
            &exps_for(&regs),
            &default_limits(),
        )?;
        let costs = vec![
            cost_entry("r1", 50),
            cost_entry("r2", 5),
            cost_entry("r3", 7),
        ];
        let (_st, out) = select_admitted_route(
            &regs,
            &avails_for(&regs),
            &dem,
            &exps_for(&regs),
            &costs,
            &insp,
            initial_state(),
            &default_context(default_limits().domain_bound),
        );
        match out {
            RouteSelectionOutcome::Selected(route) => Ok((
                insp.candidates.len(),
                route.total_estimated_cost(),
                route.residuals().len(),
            )),
            RouteSelectionOutcome::Residual(_) => Ok((insp.candidates.len(), Nat::from(0u8), 0)),
        }
    };
    let o1 = run_orth(
        "op:a", "lhs", "src", "rep:a", "rep:b", "rep:out", "ck1", "cv1", "tok1",
    )?;
    let o2 = run_orth(
        "op:z", "arg0", "pin0", "typ:u", "typ:v", "typ:w", "tag9", "val9", "id99",
    )?;
    assert_eq!(o1, (2, Nat::from(12u8), 1));
    assert_eq!(o1, o2);
    Ok(())
}
