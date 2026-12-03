// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: MIT

use necoherence::dynamic_admission::{
    admission_state_of, AdmissionProvenance, CapacityObservation, DynamicAdmissionFailure,
    EnvironmentSpecification,
};
use necoherence::provider_route::{
    admit_provider_certificate, build_provider_certificate_ref, build_route_solver_input,
    canonical_residual_key, expect_registration, input_target, normalize_residuals,
    select_admitted_route, sort_unique_places, step_transition_id, verify_candidate_route,
    AvailableInput, CandidateInspection, CandidateResidual, CandidateRoute, CandidateStep,
    CandidateValidationFailure, CertificateExpectation, ConditionEntry, InputSlot,
    InspectionStatus, ProviderAvailability, ProviderAvailabilityEntry, ProviderCostEntry,
    ProviderRegistration, RegistrationKind, RepresentationType, RouteCostInput, RouteDemand,
    RouteResidualKind, RouteSelectionContext, RouteSelectionOutcome, RouteStartMode,
};
use necoherence::request_progression::{
    empty, ConfiguredSafetyLimit, EvidenceVersion, MeaningPermission, PermissionDenial,
    RequestEffectClass, RequestFootprint, RequestIdentity, RequestPolicy, ResourceBudget,
    ResourceDemand,
};
use necoherence::typed_mapping::{path_replay, DomainBound, Marking, ReachabilityWitness};
use necoherence::Nat;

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
    residuals: Vec<String>,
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
        &residuals,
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

fn mk_cand(
    regs: &[ProviderRegistration],
    demand: &RouteDemand,
    bound: &DomainBound,
    steps: Vec<CandidateStep>,
) -> CandidateRoute {
    let path: Vec<String> = steps.iter().map(step_transition_id).collect();
    let draft = CandidateRoute {
        steps: steps.clone(),
        reachability_witness: ReachabilityWitness {
            path: path.clone(),
            final_marking: Marking { places: vec![] },
        },
    };
    let fm = build_route_solver_input(regs, demand, bound, &draft)
        .and_then(|ri| path_replay(&ri, &ri.marking, &path))
        .unwrap_or(Marking { places: vec![] });
    CandidateRoute {
        steps,
        reachability_witness: ReachabilityWitness {
            path,
            final_marking: fm,
        },
    }
}

fn default_bound() -> DomainBound {
    DomainBound {
        target_identity: "inv:provider-route".to_owned(),
        index: Nat::from(0u8),
        revision: Nat::from(1u8),
        max_bindings: Nat::from(32u8),
        max_search_steps: Nat::from(16u8),
    }
}

fn default_context(observed_at: u64, budget_cap: u64) -> RouteSelectionContext {
    let req_id = RequestIdentity {
        kind: "route".to_owned(),
        provenance: "inv".to_owned(),
        revision: Nat::from(1u8),
    };
    RouteSelectionContext {
        request_identity: req_id.clone(),
        domain_bound: default_bound(),
        environment_specification: EnvironmentSpecification {
            max_observation_age: Nat::from(5u8),
        },
        capacity_observation: CapacityObservation {
            observed: budget(budget_cap),
            observed_at: Nat::from(10u8),
        },
        observed_at: Nat::from(observed_at),
        footprint: RequestFootprint {
            reads: vec!["arg".to_owned()],
            writes: vec!["res".to_owned()],
            effect_class: RequestEffectClass::Pure,
        },
        permission: MeaningPermission::Permitted(req_id, vec![]),
        start_mode: RouteStartMode::ExecuteNow,
    }
}

fn initial_state(safety_limit: u64) -> necoherence::dynamic_admission::DynamicAdmissionState {
    admission_state_of(
        empty(RequestPolicy::Fifo, budget(safety_limit)),
        budget(safety_limit),
        AdmissionProvenance {
            future_uses: vec![],
            outstanding_signals: vec![],
        },
    )
}

#[test]
fn certificate_rejects_every_tampered_field() {
    let base = mk_reg(
        "reg-op",
        RegistrationKind::Operation {
            provided_guarantees: vec![cond("g", "strict")],
        },
        "op:compute",
        "prov-x",
        3,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("type:a", 1),
        }],
        rep("type:out", 2),
        vec![cond("env", "ready")],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
        vec!["res:0".to_owned()],
    );
    let exp = expect_registration(&base);
    assert!(admit_provider_certificate(&base, &exp).is_ok());

    let mutations: Vec<ProviderRegistration> = vec![
        {
            let mut r = base.clone();
            r.registration_id = "reg-other".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.kind = RegistrationKind::Operation {
                provided_guarantees: vec![cond("g", "weak")],
            };
            r
        },
        {
            let mut r = base.clone();
            r.operation_identity = "op:other".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.provider_identity = "prov-y".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.provider_revision = Nat::from(4u8);
            r
        },
        {
            let mut r = base.clone();
            r.input_slots = vec![InputSlot {
                role: "y".to_owned(),
                representation: rep("type:a", 1),
            }];
            r
        },
        {
            let mut r = base.clone();
            r.output_type = rep("type:out", 3);
            r
        },
        {
            let mut r = base.clone();
            r.required_conditions = vec![];
            r
        },
        {
            let mut r = base.clone();
            r.resource_demand.concurrent = Nat::from(2u8);
            r
        },
        {
            let mut r = base.clone();
            r.certificate.rule_revision = "other@1".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.certificate.source_identity = "src:other".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.certificate.source_revision = "v99".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.certificate.owner_rule_revision = "owner-rule@2".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.certificate.owner_certificate_digest = "forged".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.certificate.owner_artifact_ref = "artifact:forged".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.certificate.declared_digest = "0000".to_owned();
            r
        },
        {
            let mut r = base.clone();
            r.certificate.residuals = vec!["res:other".to_owned()];
            r
        },
    ];

    for mutated in mutations {
        assert!(admit_provider_certificate(&mutated, &exp).is_err());
    }
}

#[test]
fn structural_and_witness_verification_rejects_invalid_candidates() {
    let reg_direct = mk_reg(
        "reg-direct",
        RegistrationKind::Operation {
            provided_guarantees: vec![cond("g", "ok")],
        },
        "op:run",
        "prov-d",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![cond("env", "live")],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
        vec![],
    );
    let reg_proj = mk_reg(
        "reg-proj",
        RegistrationKind::Projection,
        "op:proj",
        "prov-p",
        1,
        vec![InputSlot {
            role: "in".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:b", 1),
        vec![cond("env", "live")],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(0u8),
            concurrent: Nat::from(0u8),
        },
        vec![],
    );
    let regs = vec![reg_direct, reg_proj];
    let avails: Vec<ProviderAvailabilityEntry> = regs
        .iter()
        .map(|r| ProviderAvailabilityEntry {
            registration_id: r.registration_id.clone(),
            availability: ProviderAvailability::Available,
        })
        .collect();
    let exps: Vec<CertificateExpectation> = regs.iter().map(expect_registration).collect();
    let demand = RouteDemand {
        operation_identity: "op:run".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![cond("env", "live")],
        required_guarantees: vec![cond("g", "ok")],
    };
    let bound = default_bound();

    let empty_cand = CandidateRoute {
        steps: vec![],
        reachability_witness: ReachabilityWitness {
            path: vec![],
            final_marking: Marking { places: vec![] },
        },
    };
    assert_eq!(
        verify_candidate_route(&regs, &avails, &demand, &exps, &bound, &empty_cand).err(),
        Some(CandidateValidationFailure::EmptySteps)
    );

    let step_proj = CandidateStep {
        registration_id: "reg-proj".to_owned(),
        target_role: Some("x".to_owned()),
        input_sources: vec![("in".to_owned(), input_target("x", "tok-0"))],
    };
    let step_direct = CandidateStep {
        registration_id: "reg-direct".to_owned(),
        target_role: None,
        input_sources: vec![("x".to_owned(), input_target("x", "tok-0"))],
    };
    let dead_cand = mk_cand(&regs, &demand, &bound, vec![step_proj, step_direct.clone()]);
    assert_eq!(
        verify_candidate_route(&regs, &avails, &demand, &exps, &bound, &dead_cand).err(),
        Some(CandidateValidationFailure::DeadProjectionStep(
            "reg-proj".to_owned()
        ))
    );

    let extra_wire_step = CandidateStep {
        registration_id: "reg-direct".to_owned(),
        target_role: None,
        input_sources: vec![
            ("x".to_owned(), input_target("x", "tok-0")),
            ("extra".to_owned(), input_target("x", "tok-0")),
        ],
    };
    let extra_wire_cand = CandidateRoute {
        steps: vec![extra_wire_step.clone()],
        reachability_witness: ReachabilityWitness {
            path: vec![step_transition_id(&extra_wire_step)],
            final_marking: Marking { places: vec![] },
        },
    };
    assert_eq!(
        verify_candidate_route(&regs, &avails, &demand, &exps, &bound, &extra_wire_cand).err(),
        Some(CandidateValidationFailure::InputSourcesMismatch(
            "reg-direct".to_owned()
        ))
    );

    let mut forged_cand = mk_cand(&regs, &demand, &bound, vec![step_direct.clone()]);
    forged_cand.reachability_witness.final_marking = Marking { places: vec![] };
    assert!(matches!(
        verify_candidate_route(&regs, &avails, &demand, &exps, &bound, &forged_cand),
        Err(CandidateValidationFailure::ReachabilityWitnessRejected(_))
    ));

    let valid_cand = mk_cand(&regs, &demand, &bound, vec![step_direct]);
    let unavailable = vec![
        ProviderAvailabilityEntry {
            registration_id: "reg-direct".to_owned(),
            availability: ProviderAvailability::Unavailable("maintenance".to_owned()),
        },
        ProviderAvailabilityEntry {
            registration_id: "reg-proj".to_owned(),
            availability: ProviderAvailability::Available,
        },
    ];
    assert!(matches!(
        verify_candidate_route(&regs, &unavailable, &demand, &exps, &bound, &valid_cand),
        Err(CandidateValidationFailure::ProviderUnavailable { .. })
    ));

    let mut unsatisfied_demand = demand.clone();
    unsatisfied_demand.environment_conditions.clear();
    assert!(matches!(
        verify_candidate_route(
            &regs,
            &avails,
            &unsatisfied_demand,
            &exps,
            &bound,
            &valid_cand
        ),
        Err(CandidateValidationFailure::ApplicabilityUnsatisfied { .. })
    ));
}

#[test]
fn state_preserved_on_stale_observation_and_safety_limit_rejection() {
    let reg = mk_reg(
        "reg-heavy",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:run",
        "prov-h",
        1,
        vec![InputSlot {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
        }],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(4u8),
            in_flight: Nat::from(4u8),
            concurrent: Nat::from(4u8),
        },
        vec![],
    );
    let regs = vec![reg];
    let avails = vec![ProviderAvailabilityEntry {
        registration_id: "reg-heavy".to_owned(),
        availability: ProviderAvailability::Available,
    }];
    let exps: Vec<CertificateExpectation> = regs.iter().map(expect_registration).collect();
    let costs = vec![ProviderCostEntry {
        registration_id: "reg-heavy".to_owned(),
        cost_input: RouteCostInput {
            evidence: EvidenceVersion {
                identifier: "cost-1".to_owned(),
                digest: "d".to_owned(),
                artifact_path: "a".to_owned(),
            },
            estimated_cost: Nat::from(10u8),
        },
    }];
    let demand = RouteDemand {
        operation_identity: "op:run".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let step = CandidateStep {
        registration_id: "reg-heavy".to_owned(),
        target_role: None,
        input_sources: vec![("x".to_owned(), input_target("x", "tok-0"))],
    };
    let cand = mk_cand(&regs, &demand, &default_bound(), vec![step]);
    let inspection = CandidateInspection {
        status: InspectionStatus::CandidatesFound,
        candidates: vec![cand],
        residuals: vec![],
    };

    let st0 = initial_state(10);
    let (st_stale, out_stale) = select_admitted_route(
        &regs,
        &avails,
        &demand,
        &exps,
        &costs,
        &inspection,
        st0.clone(),
        &default_context(99, 10),
    );
    assert_eq!(st_stale, st0);
    match out_stale {
        RouteSelectionOutcome::Residual(r) => {
            assert_eq!(r.kind, RouteResidualKind::ResourceAdmissionRejected);
        }
        RouteSelectionOutcome::Selected(_) => {
            assert_eq!("selected", "expected residual");
        }
    }

    let st_tight = initial_state(2);
    let (st_cap, out_cap) = select_admitted_route(
        &regs,
        &avails,
        &demand,
        &exps,
        &costs,
        &inspection,
        st_tight.clone(),
        &default_context(12, 2),
    );
    assert_eq!(st_cap, st_tight);
    match out_cap {
        RouteSelectionOutcome::Residual(r) => {
            assert_eq!(r.kind, RouteResidualKind::ResourceAdmissionRejected);
        }
        RouteSelectionOutcome::Selected(_) => {
            assert_eq!("selected", "expected residual");
        }
    }
}

#[test]
fn permutation_invariance_and_opaque_identifier_orthogonality() {
    let run_scenario = |prefix: &str,
                        in_role: &str,
                        proj_slot: &str,
                        cond_key: &str,
                        cond_val: &str,
                        tok_id: &str,
                        reverse_regs: bool,
                        reverse_cands: bool| {
        let op_id = format!("{prefix}:op");
        let rep_a = rep(&format!("{prefix}:a"), 1);
        let rep_b = rep(&format!("{prefix}:b"), 1);
        let rep_out = rep(&format!("{prefix}:out"), 2);
        let id_direct = format!("{prefix}-direct");
        let id_proj = format!("{prefix}-proj");
        let id_via_b = format!("{prefix}-via-b");
        let reg_direct = mk_reg(
            &id_direct,
            RegistrationKind::Operation {
                provided_guarantees: vec![cond(cond_key, cond_val)],
            },
            &op_id,
            &format!("{prefix}-pd"),
            1,
            vec![InputSlot {
                role: in_role.to_owned(),
                representation: rep_a.clone(),
            }],
            rep_out.clone(),
            vec![cond(&format!("env-{cond_key}"), &format!("val-{cond_val}"))],
            ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(1u8),
                concurrent: Nat::from(1u8),
            },
            vec![],
        );
        let reg_proj = mk_reg(
            &id_proj,
            RegistrationKind::Projection,
            &format!("{prefix}:proj"),
            &format!("{prefix}-pp"),
            1,
            vec![InputSlot {
                role: proj_slot.to_owned(),
                representation: rep_a.clone(),
            }],
            rep_b.clone(),
            vec![],
            ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(0u8),
                concurrent: Nat::from(0u8),
            },
            vec![],
        );
        let reg_via_b = mk_reg(
            &id_via_b,
            RegistrationKind::Operation {
                provided_guarantees: vec![cond(cond_key, cond_val)],
            },
            &op_id,
            &format!("{prefix}-pb"),
            1,
            vec![InputSlot {
                role: in_role.to_owned(),
                representation: rep_b,
            }],
            rep_out.clone(),
            vec![cond(&format!("env-{cond_key}"), &format!("val-{cond_val}"))],
            ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(1u8),
                concurrent: Nat::from(1u8),
            },
            vec![],
        );
        let mut regs = vec![reg_direct, reg_proj, reg_via_b];
        if reverse_regs {
            regs.reverse();
        }
        let avails: Vec<ProviderAvailabilityEntry> = regs
            .iter()
            .map(|r| ProviderAvailabilityEntry {
                registration_id: r.registration_id.clone(),
                availability: ProviderAvailability::Available,
            })
            .collect();
        let exps: Vec<CertificateExpectation> = regs.iter().map(expect_registration).collect();
        let costs = vec![
            ProviderCostEntry {
                registration_id: id_direct.clone(),
                cost_input: RouteCostInput {
                    evidence: EvidenceVersion {
                        identifier: "e1".to_owned(),
                        digest: "d1".to_owned(),
                        artifact_path: "a1".to_owned(),
                    },
                    estimated_cost: Nat::from(30u8),
                },
            },
            ProviderCostEntry {
                registration_id: id_proj.clone(),
                cost_input: RouteCostInput {
                    evidence: EvidenceVersion {
                        identifier: "e2".to_owned(),
                        digest: "d2".to_owned(),
                        artifact_path: "a2".to_owned(),
                    },
                    estimated_cost: Nat::from(4u8),
                },
            },
            ProviderCostEntry {
                registration_id: id_via_b.clone(),
                cost_input: RouteCostInput {
                    evidence: EvidenceVersion {
                        identifier: "e3".to_owned(),
                        digest: "d3".to_owned(),
                        artifact_path: "a3".to_owned(),
                    },
                    estimated_cost: Nat::from(6u8),
                },
            },
        ];
        let demand = RouteDemand {
            operation_identity: op_id,
            available_inputs: vec![AvailableInput {
                role: in_role.to_owned(),
                representation: rep_a,
                token_identity: tok_id.to_owned(),
            }],
            required_output: rep_out,
            environment_conditions: vec![cond(
                &format!("env-{cond_key}"),
                &format!("val-{cond_val}"),
            )],
            required_guarantees: vec![cond(cond_key, cond_val)],
        };
        let step_direct = CandidateStep {
            registration_id: id_direct,
            target_role: None,
            input_sources: vec![(in_role.to_owned(), input_target(in_role, tok_id))],
        };
        let step_proj = CandidateStep {
            registration_id: id_proj,
            target_role: Some(in_role.to_owned()),
            input_sources: vec![(proj_slot.to_owned(), input_target(in_role, tok_id))],
        };
        let step_via_b = CandidateStep {
            registration_id: id_via_b,
            target_role: None,
            input_sources: vec![(in_role.to_owned(), step_transition_id(&step_proj))],
        };
        let mut cands = vec![
            mk_cand(&regs, &demand, &default_bound(), vec![step_direct]),
            mk_cand(
                &regs,
                &demand,
                &default_bound(),
                vec![step_proj, step_via_b],
            ),
        ];
        if reverse_cands {
            cands.reverse();
        }
        let inspection = CandidateInspection {
            status: InspectionStatus::CandidatesFound,
            candidates: cands,
            residuals: vec![],
        };
        let (_st, out) = select_admitted_route(
            &regs,
            &avails,
            &demand,
            &exps,
            &costs,
            &inspection,
            initial_state(10),
            &default_context(12, 8),
        );
        match out {
            RouteSelectionOutcome::Selected(r) => (
                r.registration_path(),
                r.steps().len(),
                r.total_estimated_cost(),
                r.total_demand(),
            ),
            RouteSelectionOutcome::Residual(_) => (
                vec![],
                0,
                Nat::from(0u8),
                ResourceDemand {
                    pending: Nat::from(0u8),
                    in_flight: Nat::from(0u8),
                    concurrent: Nat::from(0u8),
                },
            ),
        }
    };

    let a_ff = run_scenario("alpha", "lhs", "src", "k", "v", "tok-0", false, false);
    let a_tf = run_scenario("alpha", "lhs", "src", "k", "v", "tok-0", true, false);
    let a_ft = run_scenario("alpha", "lhs", "src", "k", "v", "tok-0", false, true);
    let a_tt = run_scenario("alpha", "lhs", "src", "k", "v", "tok-0", true, true);
    assert_eq!(a_ff, a_tf);
    assert_eq!(a_ff, a_ft);
    assert_eq!(a_ff, a_tt);
    assert_eq!(a_ff.0, vec!["alpha-proj", "alpha-via-b"]);

    let b_ff = run_scenario(
        "opaque-beta",
        "renamed-arg",
        "renamed-slot",
        "tag-key",
        "tag-val",
        "tok-renamed",
        false,
        false,
    );
    assert_eq!(b_ff.0, vec!["opaque-beta-proj", "opaque-beta-via-b"]);
    assert_eq!(a_ff.1, b_ff.1);
    assert_eq!(a_ff.2, b_ff.2);
    assert_eq!(a_ff.3, b_ff.3);
}

#[test]
fn expectation_availability_slot_role_duplicates_and_cyclic_projection_rejected() {
    let reg_op = mk_reg(
        "reg-op",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:run",
        "p-op",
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
        vec![],
    );
    let demand = RouteDemand {
        operation_identity: "op:run".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let step_op = CandidateStep {
        registration_id: "reg-op".to_owned(),
        target_role: None,
        input_sources: vec![("x".to_owned(), input_target("x", "tok-0"))],
    };
    let cand = mk_cand(
        std::slice::from_ref(&reg_op),
        &demand,
        &default_bound(),
        vec![step_op],
    );
    let avail_entry = ProviderAvailabilityEntry {
        registration_id: "reg-op".to_owned(),
        availability: ProviderAvailability::Available,
    };
    let avail = vec![avail_entry.clone()];
    let exp = expect_registration(&reg_op);

    assert_eq!(
        verify_candidate_route(
            std::slice::from_ref(&reg_op),
            &avail,
            &demand,
            &[],
            &default_bound(),
            &cand,
        )
        .err(),
        Some(CandidateValidationFailure::CertificateExpectationMissing(
            "reg-op".to_owned()
        ))
    );

    assert_eq!(
        verify_candidate_route(
            std::slice::from_ref(&reg_op),
            &avail,
            &demand,
            &[exp.clone(), exp.clone()],
            &default_bound(),
            &cand,
        )
        .err(),
        Some(CandidateValidationFailure::DuplicateCertificateExpectation(
            "reg-op".to_owned()
        ))
    );

    assert_eq!(
        verify_candidate_route(
            std::slice::from_ref(&reg_op),
            &[avail_entry.clone(), avail_entry],
            &demand,
            std::slice::from_ref(&exp),
            &default_bound(),
            &cand,
        )
        .err(),
        Some(CandidateValidationFailure::DuplicateAvailability(
            "reg-op".to_owned()
        ))
    );

    let reg_dup_slot = mk_reg(
        "reg-dup-slot",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:run",
        "p-dup",
        1,
        vec![
            InputSlot {
                role: "x".to_owned(),
                representation: rep("t:a", 1),
            },
            InputSlot {
                role: "x".to_owned(),
                representation: rep("t:a", 1),
            },
        ],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
        vec![],
    );
    let dup_step = CandidateStep {
        registration_id: "reg-dup-slot".to_owned(),
        target_role: None,
        input_sources: vec![("x".to_owned(), input_target("x", "tok-0"))],
    };
    let dup_cand = CandidateRoute {
        steps: vec![dup_step.clone()],
        reachability_witness: ReachabilityWitness {
            path: vec![step_transition_id(&dup_step)],
            final_marking: Marking { places: vec![] },
        },
    };
    assert_eq!(
        verify_candidate_route(
            std::slice::from_ref(&reg_dup_slot),
            &[ProviderAvailabilityEntry {
                registration_id: "reg-dup-slot".to_owned(),
                availability: ProviderAvailability::Available,
            }],
            &demand,
            &[expect_registration(&reg_dup_slot)],
            &default_bound(),
            &dup_cand,
        )
        .err(),
        Some(CandidateValidationFailure::DuplicateInputSlotRole {
            registration_id: "reg-dup-slot".to_owned(),
            role: "x".to_owned(),
        })
    );

    let reg_ab = mk_reg(
        "reg-ab",
        RegistrationKind::Projection,
        "op:p",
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
        vec![],
    );
    let reg_ba = mk_reg(
        "reg-ba",
        RegistrationKind::Projection,
        "op:p",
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
        vec![],
    );
    let reg_op_b = mk_reg(
        "reg-op-b",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:run",
        "p-op-b",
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
        vec![],
    );
    let cyc_regs = vec![reg_ab, reg_ba, reg_op_b];
    let s1 = CandidateStep {
        registration_id: "reg-ab".to_owned(),
        target_role: Some("x".to_owned()),
        input_sources: vec![("in".to_owned(), input_target("x", "tok-0"))],
    };
    let s2 = CandidateStep {
        registration_id: "reg-ba".to_owned(),
        target_role: Some("x".to_owned()),
        input_sources: vec![("in".to_owned(), step_transition_id(&s1))],
    };
    let s3 = CandidateStep {
        registration_id: "reg-ab".to_owned(),
        target_role: Some("x".to_owned()),
        input_sources: vec![("in".to_owned(), step_transition_id(&s2))],
    };
    let s4 = CandidateStep {
        registration_id: "reg-op-b".to_owned(),
        target_role: None,
        input_sources: vec![("x".to_owned(), step_transition_id(&s3))],
    };
    let cyc_steps = vec![s1, s2, s3, s4];
    let cyc_cand = mk_cand(&cyc_regs, &demand, &default_bound(), cyc_steps);
    let cyc_avails: Vec<ProviderAvailabilityEntry> = cyc_regs
        .iter()
        .map(|r| ProviderAvailabilityEntry {
            registration_id: r.registration_id.clone(),
            availability: ProviderAvailability::Available,
        })
        .collect();
    let cyc_exps: Vec<CertificateExpectation> = cyc_regs.iter().map(expect_registration).collect();
    assert_eq!(
        verify_candidate_route(
            &cyc_regs,
            &cyc_avails,
            &demand,
            &cyc_exps,
            &default_bound(),
            &cyc_cand,
        )
        .err(),
        Some(CandidateValidationFailure::CyclicProjectionChain {
            registration_id: "reg-ab".to_owned(),
            role: "x".to_owned(),
        })
    );
}

#[test]
fn same_type_two_argument_role_swap_and_duplicate_token_rejected() {
    let reg_bin = mk_reg(
        "reg-bin",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:pair",
        "p-bin",
        1,
        vec![
            InputSlot {
                role: "lhs".to_owned(),
                representation: rep("t:x", 1),
            },
            InputSlot {
                role: "rhs".to_owned(),
                representation: rep("t:x", 1),
            },
        ],
        rep("t:out", 1),
        vec![],
        ResourceDemand {
            pending: Nat::from(1u8),
            in_flight: Nat::from(1u8),
            concurrent: Nat::from(1u8),
        },
        vec![],
    );
    let demand = RouteDemand {
        operation_identity: "op:pair".to_owned(),
        available_inputs: vec![
            AvailableInput {
                role: "lhs".to_owned(),
                representation: rep("t:x", 1),
                token_identity: "tok-l".to_owned(),
            },
            AvailableInput {
                role: "rhs".to_owned(),
                representation: rep("t:x", 1),
                token_identity: "tok-r".to_owned(),
            },
        ],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let avails = vec![ProviderAvailabilityEntry {
        registration_id: "reg-bin".to_owned(),
        availability: ProviderAvailability::Available,
    }];
    let exps = vec![expect_registration(&reg_bin)];

    let valid_step = CandidateStep {
        registration_id: "reg-bin".to_owned(),
        target_role: None,
        input_sources: vec![
            ("lhs".to_owned(), input_target("lhs", "tok-l")),
            ("rhs".to_owned(), input_target("rhs", "tok-r")),
        ],
    };
    let valid_cand = mk_cand(
        std::slice::from_ref(&reg_bin),
        &demand,
        &default_bound(),
        vec![valid_step],
    );
    assert!(verify_candidate_route(
        std::slice::from_ref(&reg_bin),
        &avails,
        &demand,
        &exps,
        &default_bound(),
        &valid_cand,
    )
    .is_ok());

    let swapped_step = CandidateStep {
        registration_id: "reg-bin".to_owned(),
        target_role: None,
        input_sources: vec![
            ("lhs".to_owned(), input_target("rhs", "tok-r")),
            ("rhs".to_owned(), input_target("lhs", "tok-l")),
        ],
    };
    let swapped_cand = CandidateRoute {
        steps: vec![swapped_step.clone()],
        reachability_witness: ReachabilityWitness {
            path: vec![step_transition_id(&swapped_step)],
            final_marking: valid_cand.reachability_witness.final_marking.clone(),
        },
    };
    assert!(matches!(
        verify_candidate_route(
            std::slice::from_ref(&reg_bin),
            &avails,
            &demand,
            &exps,
            &default_bound(),
            &swapped_cand,
        ),
        Err(CandidateValidationFailure::ReachabilityWitnessRejected(_))
    ));

    let dup_tok_step = CandidateStep {
        registration_id: "reg-bin".to_owned(),
        target_role: None,
        input_sources: vec![
            ("lhs".to_owned(), input_target("lhs", "tok-l")),
            ("rhs".to_owned(), input_target("lhs", "tok-l")),
        ],
    };
    let dup_tok_cand = CandidateRoute {
        steps: vec![dup_tok_step.clone()],
        reachability_witness: ReachabilityWitness {
            path: vec![step_transition_id(&dup_tok_step)],
            final_marking: valid_cand.reachability_witness.final_marking,
        },
    };
    assert!(matches!(
        verify_candidate_route(
            std::slice::from_ref(&reg_bin),
            &avails,
            &demand,
            &exps,
            &default_bound(),
            &dup_tok_cand,
        ),
        Err(CandidateValidationFailure::ReachabilityWitnessRejected(_))
    ));
}

#[test]
fn resource_coordinate_mismatch_and_meaning_denied_preserve_state() {
    let reg = mk_reg(
        "reg-op",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:run",
        "p-op",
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
        vec![],
    );
    let demand = RouteDemand {
        operation_identity: "op:run".to_owned(),
        available_inputs: vec![AvailableInput {
            role: "x".to_owned(),
            representation: rep("t:a", 1),
            token_identity: "tok-0".to_owned(),
        }],
        required_output: rep("t:out", 1),
        environment_conditions: vec![],
        required_guarantees: vec![],
    };
    let step = CandidateStep {
        registration_id: "reg-op".to_owned(),
        target_role: None,
        input_sources: vec![("x".to_owned(), input_target("x", "tok-0"))],
    };
    let cand = mk_cand(
        std::slice::from_ref(&reg),
        &demand,
        &default_bound(),
        vec![step],
    );
    let avails = vec![ProviderAvailabilityEntry {
        registration_id: "reg-op".to_owned(),
        availability: ProviderAvailability::Available,
    }];
    let exps = vec![expect_registration(&reg)];
    let costs = vec![ProviderCostEntry {
        registration_id: "reg-op".to_owned(),
        cost_input: RouteCostInput {
            evidence: EvidenceVersion {
                identifier: "e1".to_owned(),
                digest: "d1".to_owned(),
                artifact_path: "a1".to_owned(),
            },
            estimated_cost: Nat::from(5u8),
        },
    }];
    let inspection = CandidateInspection {
        status: InspectionStatus::CandidatesFound,
        candidates: vec![cand],
        residuals: vec![],
    };

    let init = initial_state(10);
    let mut mismatch_ctx = default_context(12, 10);
    mismatch_ctx
        .capacity_observation
        .observed
        .pending_maximum
        .resource = "wrong-coord".to_owned();
    let (st_coord, out_coord) = select_admitted_route(
        std::slice::from_ref(&reg),
        &avails,
        &demand,
        &exps,
        &costs,
        &inspection,
        init.clone(),
        &mismatch_ctx,
    );
    assert_eq!(st_coord, init);
    match out_coord {
        RouteSelectionOutcome::Residual(r) => {
            assert_eq!(r.kind, RouteResidualKind::ResourceAdmissionRejected);
            assert!(r.candidate_residuals.iter().any(|cr| matches!(
                cr,
                CandidateResidual::ResourceRejected {
                    failure: DynamicAdmissionFailure::ResourceCoordinateMismatch(_, _),
                    ..
                }
            )));
        }
        RouteSelectionOutcome::Selected(_) => {
            assert_eq!("selected", "expected resource coordinate mismatch residual");
        }
    }

    let mut denied_ctx = default_context(12, 10);
    denied_ctx.permission = MeaningPermission::Denied(
        denied_ctx.request_identity.clone(),
        PermissionDenial::Denial("policy-denied".to_owned()),
    );
    let (st_denied, out_denied) = select_admitted_route(
        std::slice::from_ref(&reg),
        &avails,
        &demand,
        &exps,
        &costs,
        &inspection,
        init.clone(),
        &denied_ctx,
    );
    assert_eq!(st_denied, init);
    match out_denied {
        RouteSelectionOutcome::Residual(r) => {
            assert_eq!(r.kind, RouteResidualKind::ResourceAdmissionRejected);
            assert!(r.candidate_residuals.iter().any(|cr| matches!(
                cr,
                CandidateResidual::ResourceRejected {
                    failure: DynamicAdmissionFailure::MeaningDenied(_, _),
                    ..
                }
            )));
        }
        RouteSelectionOutcome::Selected(_) => {
            assert_eq!("selected", "expected meaning denied residual");
        }
    }
}

#[test]
fn certificate_residual_encoding_is_injective_and_dedup_keeps_first_occurrence() {
    let reg_comma = mk_reg(
        "reg-res",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:run",
        "p-res",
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
        vec!["a, b".to_owned()],
    );
    let mut exp_sep = expect_registration(&reg_comma);
    exp_sep.expected_residuals = vec!["a".to_owned(), "b".to_owned()];
    let f_comma = admit_provider_certificate(&reg_comma, &exp_sep);
    assert!(f_comma.is_err());

    let reg_other = mk_reg(
        "reg-res",
        RegistrationKind::Operation {
            provided_guarantees: vec![],
        },
        "op:run",
        "p-res",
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
        vec!["a".to_owned(), "b".to_owned()],
    );
    let mut exp_comma = expect_registration(&reg_other);
    exp_comma.expected_residuals = vec!["a, b".to_owned()];
    let f_other = admit_provider_certificate(&reg_other, &exp_comma);
    assert!(f_other.is_err());

    if let (Err(e1), Err(e2)) = (f_comma, f_other) {
        let k1 = canonical_residual_key(&CandidateResidual::CertificateRejected {
            registration_id: "reg-res".to_owned(),
            failure: e1,
        });
        let k2 = canonical_residual_key(&CandidateResidual::CertificateRejected {
            registration_id: "reg-res".to_owned(),
            failure: e2,
        });
        assert_ne!(k1, k2);
    }

    let places = sort_unique_places(vec![
        necoherence::typed_mapping::TypedPlace {
            identity: "p".to_owned(),
            token_type: "t1".to_owned(),
            revision: Nat::from(0u8),
        },
        necoherence::typed_mapping::TypedPlace {
            identity: "p".to_owned(),
            token_type: "t2".to_owned(),
            revision: Nat::from(0u8),
        },
    ]);
    assert_eq!(places.len(), 1);
    assert_eq!(places.first().map(|p| p.token_type.as_str()), Some("t1"));

    let res_norm = normalize_residuals(vec![
        CandidateResidual::ApplicabilityUnsatisfied {
            registration_id: "r".to_owned(),
            missing: vec![cond("a", "1"), cond("b", "2")],
        },
        CandidateResidual::ApplicabilityUnsatisfied {
            registration_id: "r".to_owned(),
            missing: vec![cond("b", "2"), cond("a", "1")],
        },
    ]);
    assert_eq!(res_norm.len(), 1);
    if let Some(CandidateResidual::ApplicabilityUnsatisfied { missing, .. }) = res_norm.first() {
        assert_eq!(missing.first().map(|c| c.key.as_str()), Some("a"));
    }
}
