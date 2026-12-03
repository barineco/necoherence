// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use necoherence::semantic_composition::{
    CompositionEffect, CompositionInput, FunctionForm, FunctionRef, FunctionSignature, GoalPort,
    GoalPortId, GoalSpec, InitialInput, InitialSource, InputId, InputPort, InvocationDomain,
    OutcomeContract, OutcomeForm as CompOutcomeForm, OutcomeId, OutputPort, PortId, SearchBounds,
    SemanticBasis, SourceConstraint,
};
use necoherence::semantic_exchange::encode_signature_generation;
use necoherence::semantic_types::*;
use necoherence::signature_admission::assemble_signature_generation;
use necoherence::type_signatures::*;
use necoherence_generator::boundary_failure::generator_failure_value;
use necoherence_generator::materialization::{
    build_materialization_scope, DemandFailureKind, MaterializationDemand,
};
use necoherence_generator::renderer::{
    render_signature_exchange, JavaTarget, RenderFailure, RenderOptions, Target,
};
use necoherence_generator::skeleton::build_skeleton_table_for_public_roots;
use std::collections::BTreeSet;
use std::sync::Arc;

fn set_of(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn source_identity(name: &str) -> SourceIdentity {
    SourceIdentity {
        repository: "synthetic-demand".into(),
        revision: "1".into(),
        path: name.into(),
        content_digest: "1".repeat(64),
    }
}

fn plain_string() -> StringSpec {
    StringSpec {
        format: None,
        lengths: vec![],
        wrapper: None,
        const_value: None,
        enum_values: None,
        examples: vec![],
        default_value: None,
    }
}

fn plain_profile() -> ValueSemanticProfile {
    let reference = ProfileRef {
        identity: "demand-semantics".into(),
        revision: "1".into(),
        content_digest: "a".repeat(64),
    };
    ValueSemanticProfile {
        reference: reference.clone(),
        source_refs: vec![],
        integer_domains: vec![IntegerDomainBinding {
            name: "integer".into(),
            reference: reference.clone(),
            range: IntegerDomain::Inclusive {
                minimum: (-1000).into(),
                maximum: 1000.into(),
            },
            forms: vec![IntegerForm::Number],
        }],
        default_integer_domain: "integer".into(),
        numbers: NumberModel { decimals: true },
        grapheme_rules: None,
        format_bindings: vec![],
        wrappers: vec![],
        tag: None,
        bytes_policy: Some(BytesPolicy {
            reference,
            padding_optional: false,
            alphabet: BytesAlphabet::Standard,
            strict_pad_bits: true,
            wrapper: None,
        }),
    }
}

fn origin(path: &str) -> Origin {
    Origin {
        source: source_identity(path),
        locator: vec!["root".into()],
    }
}

fn sample_library() -> (TypeSignatureLibrary, Vec<SignatureEntrypoint>) {
    let profile = plain_profile();
    let nodes = vec![
        TypeNodeInput {
            id: "anon_label".into(),
            shape: Shape::String(plain_string()),
        },
        TypeNodeInput {
            id: "anon_nested".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "note".into(),
                    slot: SignatureSlot {
                        type_id: "anon_label".into(),
                        required: true,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "pub_alpha".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "inner".into(),
                    slot: SignatureSlot {
                        type_id: "anon_nested".into(),
                        required: true,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "pub_beta".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "count".into(),
                    slot: SignatureSlot {
                        type_id: "anon_count".into(),
                        required: true,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "anon_count".into(),
            shape: Shape::Integer(IntegerSpec {
                domain: Some("integer".into()),
                minimum: Some(0.into()),
                maximum: Some(100.into()),
                const_value: None,
                enum_values: None,
                default_value: None,
            }),
        },
        TypeNodeInput {
            id: "pub_gamma".into(),
            shape: Shape::String(plain_string()),
        },
        TypeNodeInput {
            id: "orphan_node".into(),
            shape: Shape::Boolean(BooleanSpec {
                const_value: None,
                default_value: None,
            }),
        },
        TypeNodeInput {
            id: "cycle_a".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "next".into(),
                    slot: SignatureSlot {
                        type_id: "cycle_b".into(),
                        required: false,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "cycle_b".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "back".into(),
                    slot: SignatureSlot {
                        type_id: "cycle_a".into(),
                        required: false,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
    ];
    let definitions = vec![
        DefinitionInput {
            id: "def_alpha".into(),
            wire_identity: "AlphaRecord".into(),
            shape: SignatureDefinitionShape::Value("pub_alpha".into()),
        },
        DefinitionInput {
            id: "def_beta".into(),
            wire_identity: "BetaRecord".into(),
            shape: SignatureDefinitionShape::Value("pub_beta".into()),
        },
        DefinitionInput {
            id: "def_cycle".into(),
            wire_identity: "CycleRecord".into(),
            shape: SignatureDefinitionShape::Value("cycle_a".into()),
        },
        DefinitionInput {
            id: "def_op_http".into(),
            wire_identity: "FetchGamma".into(),
            shape: SignatureDefinitionShape::Operation(OperationContract {
                effect: EffectPoint::HttpRequestResponse,
                inputs: vec![SignaturePort {
                    id: "req".into(),
                    contract: SignatureSlot {
                        type_id: "pub_alpha".into(),
                        required: true,
                        nullable: false,
                    },
                }],
                outcomes: vec![SignatureOutcome {
                    id: "ok".into(),
                    form: OutcomeForm::Success,
                    cause: OutcomeCause::ValueContract {
                        origin: origin("spec.kdl"),
                    },
                    value_ports: vec![SignaturePort {
                        id: "body".into(),
                        contract: SignatureSlot {
                            type_id: "pub_gamma".into(),
                            required: true,
                            nullable: false,
                        },
                    }],
                    produced_resources: vec![],
                }],
            }),
        },
        DefinitionInput {
            id: "def_symbol".into(),
            wire_identity: "TagSym".into(),
            shape: SignatureDefinitionShape::Symbol("v1".into()),
        },
    ];
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "synthetic.demand".into(),
        revision: "1".into(),
        profile,
        sources: vec![source_identity("spec.kdl")],
        provenance: vec![],
        groups: vec![DefinitionGroup {
            id: "all".into(),
            members: vec![
                "def_alpha".into(),
                "def_beta".into(),
                "def_cycle".into(),
                "def_op_http".into(),
                "def_symbol".into(),
            ],
        }],
        annotations: vec![],
        nodes,
        definitions,
    };
    let entrypoints = vec![
        SignatureEntrypoint {
            identity: "ep_alpha".into(),
            definition: "def_alpha".into(),
        },
        SignatureEntrypoint {
            identity: "ep_beta".into(),
            definition: "def_beta".into(),
        },
        SignatureEntrypoint {
            identity: "ep_op".into(),
            definition: "def_op_http".into(),
        },
    ];
    (library, entrypoints)
}

fn all_targets() -> Vec<Target> {
    vec![
        Target::Rust,
        Target::Python,
        Target::TypeScript {
            runtime_module: "necoherence".into(),
        },
        Target::Java(JavaTarget {
            package_name: "example.demand".into(),
            class_name: "GeneratedDemand".into(),
        }),
        Target::Gleam,
    ]
}

fn assemble_exchange(
    library: TypeSignatureLibrary,
    entrypoints: Vec<SignatureEntrypoint>,
) -> (SignatureGenerationInput, ExpectedSignatureBasis, String) {
    let input = assemble_signature_generation(library, None, entrypoints)
        .expect("signature generation assembles");
    let expected = ExpectedSignatureBasis::of_input(&input);
    let text = encode_signature_generation(&input).expect("exchange encodes");
    (input, expected, text)
}

fn synthetic_source_ref() -> Arc<SourceRef> {
    Arc::new(SourceRef {
        repository: "ncoh-type-signatures".into(),
        revision: "1".into(),
        path: String::new(),
        content_digest: String::new(),
        document_id: String::new(),
        declared_revision: None,
    })
}

fn type_ref_of(name: &str) -> TypeRef {
    TypeRef {
        source: synthetic_source_ref(),
        definition_name: Arc::from(name),
        pointer: Vec::new().into(),
    }
}

fn synthetic_http_composition(library: &TypeSignatureLibrary) -> CompositionInput {
    CompositionInput {
        identity: "goal_http".into(),
        revision: "1".into(),
        basis: SemanticBasis {
            profile: VersionedSemanticProfile {
                reference: library.profile.reference.clone(),
                source_refs: vec![],
                integer_domains: library.profile.integer_domains.clone(),
                default_integer_domain: library.profile.default_integer_domain.clone(),
                numbers: library.profile.numbers,
                grapheme_rules: None,
                format_bindings: library.profile.format_bindings.clone(),
                bytes_policy: library.profile.bytes_policy.clone(),
                wrappers: library.profile.wrappers.clone(),
                tag: library.profile.tag.clone(),
            },
            sources: vec![],
        },
        signatures: vec![FunctionSignature {
            reference: FunctionRef {
                identity: "provider_http_alias".into(),
                revision: "1".into(),
                content_digest: "c".repeat(64),
            },
            form: FunctionForm::Operation(DefinitionRef {
                source: synthetic_source_ref(),
                name: Arc::from("def_op_http"),
            }),
            assumption_ref: "assumption".into(),
            handles_failure: None,
            effect: CompositionEffect::HttpRequestResponse,
            inputs: vec![InputPort {
                id: PortId("req".into()),
                contract: SlotContract {
                    type_ref: type_ref_of("pub_alpha"),
                    required: true,
                    nullable: false,
                },
                source_constraint: SourceConstraint::AnyCompatible,
                resource_requirement: None,
            }],
            resource_inputs: vec![],
            outcomes: vec![OutcomeContract {
                id: OutcomeId("ok".into()),
                form: CompOutcomeForm::Success,
                value_ports: vec![OutputPort {
                    id: PortId("body".into()),
                    contract: SlotContract {
                        type_ref: type_ref_of("pub_gamma"),
                        required: true,
                        nullable: false,
                    },
                    resource_production: None,
                }],
                produced_resources: vec![],
            }],
        }],
        initial_inputs: vec![InitialInput {
            id: InputId("in_req".into()),
            contract: SlotContract {
                type_ref: type_ref_of("pub_alpha"),
                required: true,
                nullable: false,
            },
            source: InitialSource::Argument,
            resource: None,
        }],
        initial_resources: vec![],
        goal: GoalSpec {
            outputs: vec![GoalPort {
                id: GoalPortId("out_body".into()),
                contract: SlotContract {
                    type_ref: type_ref_of("pub_gamma"),
                    required: true,
                    nullable: false,
                },
                source_constraint: SourceConstraint::AnyCompatible,
            }],
            failures: vec![],
            final_resources: vec![],
        },
        invocation_domain: InvocationDomain {
            identity: "domain_http".into(),
            revision: "1".into(),
            sites: vec![],
            permitted_projections: vec![],
            permitted_constructions: vec![],
            permitted_transforms: vec![],
            guards: vec![],
        },
        allowed_effects: vec![CompositionEffect::HttpRequestResponse],
        explicit_order: vec![],
        selection_policy: None,
        bounds: SearchBounds {
            max_expanded_states: 8u32.into(),
            max_binding_candidates: 8u32.into(),
            max_type_obligations: 8u32.into(),
            max_branch_nodes: 8u32.into(),
            resource_bounds: None,
            max_sample_length: 8u32.into(),
        },
    }
}

#[test]
fn permutation_and_duplicate_demands_yield_identical_scope_and_five_target_outputs() {
    let (library, entrypoints) = sample_library();
    let (input, expected, exchange) = assemble_exchange(library, entrypoints);

    let d1 = MaterializationDemand::decode_json(
        r#"{"types":["pub_alpha","pub_beta"],"definitions":["def_symbol","def_alpha"],"goals":["ep_beta","ep_alpha"]}"#,
    )
    .unwrap();
    let d2 = MaterializationDemand::decode_json(
        r#"{"types":["pub_beta","pub_alpha","pub_beta"],"definitions":["def_alpha","def_symbol","def_alpha","def_symbol"],"goals":["ep_alpha","ep_beta","ep_alpha"]}"#,
    )
    .unwrap();

    let s1 = build_materialization_scope(&input.signatures, &input.entrypoints, None, Some(&d1))
        .expect("d1 scope builds");
    let s2 = build_materialization_scope(&input.signatures, &input.entrypoints, None, Some(&d2))
        .expect("d2 scope builds");
    assert_eq!(s1, s2);

    for target in all_targets() {
        let out1 = render_signature_exchange(
            &target,
            &expected,
            &exchange,
            &RenderOptions {
                demand: Some(d1.clone()),
                graph_asset_name: "demand.graph.json.gz".into(),
            },
        )
        .expect("d1 renders");
        let out2 = render_signature_exchange(
            &target,
            &expected,
            &exchange,
            &RenderOptions {
                demand: Some(d2.clone()),
                graph_asset_name: "demand.graph.json.gz".into(),
            },
        )
        .expect("d2 renders");
        assert_eq!(
            out1, out2,
            "target {target:?} must be permutation-invariant"
        );
    }
}

#[test]
fn invalid_demands_are_rejected_with_structured_boundary_json_including_http_operation_alias() {
    let (library, entrypoints) = sample_library();
    let (_, expected, exchange) = assemble_exchange(library.clone(), entrypoints.clone());

    let cases = [
        (
            MaterializationDemand {
                types: set_of(&["no_such_type"]),
                ..Default::default()
            },
            DemandFailureKind::UnknownType,
            "unknown_type",
            "no_such_type",
        ),
        (
            MaterializationDemand {
                types: set_of(&["anon_nested"]),
                ..Default::default()
            },
            DemandFailureKind::NonPublicType,
            "non_public_type",
            "anon_nested",
        ),
        (
            MaterializationDemand {
                types: set_of(&["orphan_node"]),
                ..Default::default()
            },
            DemandFailureKind::NonPublicType,
            "non_public_type",
            "orphan_node",
        ),
        (
            MaterializationDemand {
                definitions: set_of(&["no_such_def"]),
                ..Default::default()
            },
            DemandFailureKind::UnknownDefinition,
            "unknown_definition",
            "no_such_def",
        ),
        (
            MaterializationDemand {
                goals: set_of(&["no_such_goal"]),
                ..Default::default()
            },
            DemandFailureKind::UnknownGoal,
            "unknown_goal",
            "no_such_goal",
        ),
    ];

    for (demand, expected_kind, expected_reason, expected_target) in cases {
        let failure = render_signature_exchange(
            &Target::Rust,
            &expected,
            &exchange,
            &RenderOptions {
                demand: Some(demand),
                graph_asset_name: "demand.graph.json.gz".into(),
            },
        )
        .expect_err("invalid demand must fail");
        assert!(matches!(
            &failure,
            RenderFailure::InvalidDemand { kind, id }
                if *kind == expected_kind && id == expected_target
        ));
        let payload = generator_failure_value(&failure);
        assert_eq!(
            payload.get("kind").and_then(|v| v.as_str()),
            Some("invalid_demand")
        );
        assert_eq!(
            payload.get("reason").and_then(|v| v.as_str()),
            Some(expected_reason)
        );
        assert_eq!(
            payload.get("target").and_then(|v| v.as_str()),
            Some(expected_target)
        );
    }

    let composition = synthetic_http_composition(&library);

    let wrong_alias = MaterializationDemand {
        definitions: set_of(&["provider_http_alias"]),
        ..Default::default()
    };
    let wrong_alias_failure = build_materialization_scope(
        &library,
        &entrypoints,
        Some(&composition),
        Some(&wrong_alias),
    )
    .expect_err("provider reference identity is not a library definition id");
    assert!(matches!(
        &wrong_alias_failure,
        RenderFailure::InvalidDemand {
            kind: DemandFailureKind::UnknownDefinition,
            id,
        } if id == "provider_http_alias"
    ));

    let missing_port_type = MaterializationDemand {
        types: set_of(&["pub_alpha"]),
        ..Default::default()
    };
    let port_type_failure = build_materialization_scope(
        &library,
        &entrypoints,
        Some(&composition),
        Some(&missing_port_type),
    )
    .expect_err("omitting composition port type must fail");
    assert!(matches!(
        &port_type_failure,
        RenderFailure::InvalidDemand {
            kind: DemandFailureKind::CompositionScopeIncomplete,
            id,
        } if id == "pub_gamma"
    ));

    let missing_op_def = MaterializationDemand {
        types: set_of(&["pub_alpha", "pub_gamma"]),
        ..Default::default()
    };
    let comp_failure = build_materialization_scope(
        &library,
        &entrypoints,
        Some(&composition),
        Some(&missing_op_def),
    )
    .expect_err("omitting composition operation definition must fail");
    assert!(matches!(
        &comp_failure,
        RenderFailure::InvalidDemand {
            kind: DemandFailureKind::CompositionScopeIncomplete,
            id,
        } if id == "def_op_http"
    ));
    let comp_json = generator_failure_value(&comp_failure);
    assert_eq!(
        comp_json.get("reason").and_then(|v| v.as_str()),
        Some("composition_scope_incomplete")
    );
    assert_eq!(
        comp_json.get("target").and_then(|v| v.as_str()),
        Some("def_op_http")
    );

    let with_op_def = MaterializationDemand {
        definitions: set_of(&["def_op_http"]),
        ..Default::default()
    };
    let ok_by_def = build_materialization_scope(
        &library,
        &entrypoints,
        Some(&composition),
        Some(&with_op_def),
    )
    .expect("including actual form operation definition succeeds");
    assert!(ok_by_def.is_definition_materialized("def_op_http"));
    assert!(ok_by_def.is_type_materialized("pub_alpha"));
    assert!(ok_by_def.is_type_materialized("pub_gamma"));

    let with_goal = MaterializationDemand {
        goals: set_of(&["ep_op"]),
        ..Default::default()
    };
    let ok_by_goal =
        build_materialization_scope(&library, &entrypoints, Some(&composition), Some(&with_goal))
            .expect("requesting entrypoint goal closes over form operation definition");
    assert!(ok_by_goal.is_entrypoint_materialized("ep_op"));
    assert!(ok_by_goal.is_definition_materialized("def_op_http"));
    assert!(ok_by_goal.is_type_materialized("pub_alpha"));
    assert!(ok_by_goal.is_type_materialized("pub_gamma"));

    let unknown_comp_id = MaterializationDemand {
        goals: set_of(&["goal_http"]),
        ..Default::default()
    };
    let unknown_goal_err = build_materialization_scope(
        &library,
        &entrypoints,
        Some(&composition),
        Some(&unknown_comp_id),
    )
    .expect_err("composition identity is outside entrypoints namespace");
    assert!(matches!(
        &unknown_goal_err,
        RenderFailure::InvalidDemand {
            kind: DemandFailureKind::UnknownGoal,
            id,
        } if id == "goal_http"
    ));
}

#[test]
fn monotonic_chain_cyclic_closure_and_none_matches_maximal_excluding_orphans() {
    let (library, entrypoints) = sample_library();

    let empty = MaterializationDemand::default();
    let s1 = MaterializationDemand {
        definitions: set_of(&["def_alpha"]),
        ..Default::default()
    };
    let s2 = MaterializationDemand {
        definitions: set_of(&["def_alpha", "def_beta"]),
        goals: set_of(&["ep_alpha"]),
        ..Default::default()
    };
    let maximal = MaterializationDemand {
        types: set_of(&["pub_alpha", "pub_beta", "pub_gamma", "cycle_a"]),
        definitions: set_of(&[
            "def_alpha",
            "def_beta",
            "def_cycle",
            "def_op_http",
            "def_symbol",
        ]),
        goals: set_of(&["ep_alpha", "ep_beta", "ep_op"]),
    };

    let scope_empty =
        build_materialization_scope(&library, &entrypoints, None, Some(&empty)).unwrap();
    let scope_s1 = build_materialization_scope(&library, &entrypoints, None, Some(&s1)).unwrap();
    let scope_s2 = build_materialization_scope(&library, &entrypoints, None, Some(&s2)).unwrap();
    let scope_max =
        build_materialization_scope(&library, &entrypoints, None, Some(&maximal)).unwrap();
    let scope_none = build_materialization_scope(&library, &entrypoints, None, None).unwrap();

    assert!(scope_empty.materialized_types.is_empty());
    assert!(scope_empty.materialized_public_types.is_empty());
    assert!(scope_empty.materialized_definitions.is_empty());
    assert!(scope_empty.materialized_entrypoints.is_empty());

    for (small, large) in [
        (&scope_empty, &scope_s1),
        (&scope_s1, &scope_s2),
        (&scope_s2, &scope_max),
    ] {
        assert!(small
            .materialized_entrypoints
            .is_subset(&large.materialized_entrypoints));
        assert!(small
            .materialized_definitions
            .is_subset(&large.materialized_definitions));
        assert!(small
            .materialized_public_types
            .is_subset(&large.materialized_public_types));
        assert!(small
            .materialized_types
            .is_subset(&large.materialized_types));
        assert_ne!(small.scope_digest, large.scope_digest);
    }

    assert_eq!(scope_none, scope_max);
    assert!(!scope_none.materialized_types.contains("orphan_node"));
    assert!(!scope_none.materialized_public_types.contains("orphan_node"));

    let cycle_demand = MaterializationDemand {
        definitions: set_of(&["def_cycle"]),
        ..Default::default()
    };
    let scope_cycle =
        build_materialization_scope(&library, &entrypoints, None, Some(&cycle_demand)).unwrap();
    assert!(scope_cycle.materialized_public_types.contains("cycle_a"));
    assert!(scope_cycle.materialized_types.contains("cycle_a"));
    assert!(scope_cycle.materialized_types.contains("cycle_b"));
    assert!(!scope_cycle.materialized_types.contains("pub_alpha"));
    assert!(!scope_cycle.materialized_types.contains("pub_beta"));
}

#[test]
fn subset_preserves_graph_sha256_changes_scope_digest_and_excludes_unmaterialized_wrappers() {
    let (library, entrypoints) = sample_library();
    let (input, expected, exchange) = assemble_exchange(library.clone(), entrypoints.clone());

    let s1 = MaterializationDemand {
        goals: set_of(&["ep_alpha"]),
        ..Default::default()
    };
    let s2 = MaterializationDemand {
        goals: set_of(&["ep_alpha", "ep_beta"]),
        ..Default::default()
    };

    let scope_s1 = build_materialization_scope(&library, &entrypoints, None, Some(&s1)).unwrap();
    let scope_s2 = build_materialization_scope(&library, &entrypoints, None, Some(&s2)).unwrap();

    assert_ne!(scope_s1.scope_digest, scope_s2.scope_digest);
    assert!(scope_s1.is_type_materialized("pub_alpha"));
    assert!(!scope_s1.is_type_materialized("pub_beta"));
    assert!(!scope_s1.materialized_types.contains("pub_beta"));
    assert!(!scope_s1.materialized_types.contains("anon_count"));

    let table_s1 =
        build_skeleton_table_for_public_roots(&library, scope_s1.materialized_public_types.clone())
            .unwrap();
    assert!(table_s1.surface.is_public("pub_alpha"));
    assert!(!table_s1.surface.is_public("pub_beta"));
    assert!(!table_s1.surface.is_referenced_anon_composite("pub_beta"));

    let opts_s1 = RenderOptions {
        demand: Some(s1.clone()),
        graph_asset_name: "demand.graph.json.gz".into(),
    };
    let opts_full = RenderOptions {
        demand: None,
        graph_asset_name: "demand.graph.json.gz".into(),
    };

    let rust_s1 = render_signature_exchange(&Target::Rust, &expected, &exchange, &opts_s1)
        .unwrap()
        .primary_source;
    let rust_full = render_signature_exchange(&Target::Rust, &expected, &exchange, &opts_full)
        .unwrap()
        .primary_source;
    assert!(rust_s1.contains(&input.basis.graph_sha256));
    assert!(rust_full.contains(&input.basis.graph_sha256));
    assert!(rust_s1.contains(&scope_s1.scope_digest));
    assert!(rust_s1.contains("pub struct pub_alpha"));
    assert!(!rust_s1.contains("pub struct pub_beta"));
    assert!(rust_full.contains("pub struct pub_beta"));

    let py_s1 = render_signature_exchange(&Target::Python, &expected, &exchange, &opts_s1).unwrap();
    assert!(py_s1.primary_source.contains(&scope_s1.scope_digest));
    let py_stub = py_s1.type_stub.as_deref().unwrap();
    assert!(py_stub.contains("class T_pub_alpha_"));
    assert!(!py_stub.contains("class T_pub_beta_"));

    let ts_s1 = render_signature_exchange(
        &Target::TypeScript {
            runtime_module: "necoherence".into(),
        },
        &expected,
        &exchange,
        &opts_s1,
    )
    .unwrap();
    assert!(ts_s1.primary_source.contains(&scope_s1.scope_digest));
    let ts_stub = ts_s1.type_stub.as_deref().unwrap();
    assert!(ts_stub.contains("export interface Type_pub_alpha_"));
    assert!(!ts_stub.contains("Type_pub_beta_"));

    let java_target = Target::Java(JavaTarget {
        package_name: "example.demand".into(),
        class_name: "GeneratedDemand".into(),
    });
    let java_s1 = render_signature_exchange(&java_target, &expected, &exchange, &opts_s1)
        .unwrap()
        .primary_source;
    assert!(java_s1.contains(&scope_s1.scope_digest));
    assert!(java_s1.contains("class TypePubAlpha"));
    assert!(!java_s1.contains("class TypePubBeta"));

    let gleam_s1 = render_signature_exchange(&Target::Gleam, &expected, &exchange, &opts_s1)
        .unwrap()
        .primary_source;
    assert!(gleam_s1.contains(&scope_s1.scope_digest));
    assert!(gleam_s1.contains("pub type PubAlpha"));
    assert!(!gleam_s1.contains("pub type PubBeta"));
}

#[test]
fn demand_json_decoder_rejects_unknown_keys_and_non_string_arrays() {
    assert!(MaterializationDemand::decode_json(r#"{"types":["a"],"extra":[]}"#).is_err());
    assert!(MaterializationDemand::decode_json(r#"{"types":[1]}"#).is_err());
    assert!(MaterializationDemand::decode_json(r#"[]"#).is_err());
    let parsed = MaterializationDemand::decode_json(r#"{"types":["a"],"goals":["g"]}"#).unwrap();
    assert_eq!(parsed.types, set_of(&["a"]));
    assert_eq!(parsed.goals, set_of(&["g"]));
    assert!(parsed.definitions.is_empty());
}

#[test]
fn rust_lookup_type_metadata_matches_emitted_type_name_when_unmaterialized_node_collides() {
    let profile = plain_profile();
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "synthetic.collision".into(),
        revision: "1".into(),
        profile,
        sources: vec![source_identity("collision.kdl")],
        provenance: vec![],
        groups: vec![DefinitionGroup {
            id: "all".into(),
            members: vec!["def_ab".into()],
        }],
        annotations: vec![],
        nodes: vec![
            TypeNodeInput {
                id: "a-b".into(),
                shape: Shape::String(plain_string()),
            },
            TypeNodeInput {
                id: "a_b".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![SignatureField {
                        wire_name: "v".into(),
                        slot: SignatureSlot {
                            type_id: "a-b".into(),
                            required: true,
                            nullable: false,
                        },
                    }],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
        ],
        definitions: vec![DefinitionInput {
            id: "def_ab".into(),
            wire_identity: "AbRecord".into(),
            shape: SignatureDefinitionShape::Value("a_b".into()),
        }],
    };
    let entrypoints = vec![SignatureEntrypoint {
        identity: "ep_ab".into(),
        definition: "def_ab".into(),
    }];
    let (_, expected, exchange) = assemble_exchange(library, entrypoints);
    let demand = MaterializationDemand {
        types: set_of(&["a_b"]),
        ..Default::default()
    };
    let rendered = render_signature_exchange(
        &Target::Rust,
        &expected,
        &exchange,
        &RenderOptions {
            demand: Some(demand),
            graph_asset_name: "collision.graph.json.gz".into(),
        },
    )
    .unwrap()
    .primary_source;
    assert!(rendered.contains("pub struct a_b {"));
    assert!(!rendered.contains("pub struct a_b_2"));
    assert!(rendered.contains("Some(\"a_b\")"));
    assert!(!rendered.contains("Some(\"a_b_2\")"));
}

#[test]
fn empty_demand_renders_all_five_targets_and_gleam_avoids_linear_scans() {
    let (library, entrypoints) = sample_library();
    let (_, expected, exchange) = assemble_exchange(library, entrypoints);
    let empty = MaterializationDemand::default();
    let empty_opts = RenderOptions {
        demand: Some(empty),
        graph_asset_name: "empty.graph.json.gz".into(),
    };
    for target in all_targets() {
        let rendered = render_signature_exchange(&target, &expected, &exchange, &empty_opts)
            .expect("empty demand renders")
            .primary_source;
        assert!(!rendered.is_empty());
        if matches!(target, Target::Gleam) {
            assert!(!rendered.contains("list.find(graph(context).nodes"));
            assert!(!rendered.contains("list.any(graph(context).nodes"));
            assert!(!rendered.contains("types.SourceRef(\"ncoh-type-signatures\""));
        }
    }
    let s1 = MaterializationDemand {
        goals: set_of(&["ep_alpha"]),
        ..Default::default()
    };
    let gleam_s1 = render_signature_exchange(
        &Target::Gleam,
        &expected,
        &exchange,
        &RenderOptions {
            demand: Some(s1),
            graph_asset_name: "empty.graph.json.gz".into(),
        },
    )
    .unwrap()
    .primary_source;
    assert!(!gleam_s1.contains("list.find(graph(context).nodes"));
    assert!(!gleam_s1.contains("list.any(graph(context).nodes"));
    assert!(
        gleam_s1.contains("signatures.validate_value(context_library(context), target_id, raw)")
    );
}
