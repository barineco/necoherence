// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use necoherence::semantic_exchange::encode_signature_generation;
use necoherence::semantic_types::*;
use necoherence::signature_admission::assemble_signature_generation;
use necoherence::type_signatures::*;
use necoherence_generator::renderer::{
    render_signature_exchange, JavaTarget, RenderFailure, RenderOptions, Target,
};
use necoherence_generator::skeleton::build_skeleton_table;
use std::collections::BTreeMap;

fn source_identity(name: &str) -> SourceIdentity {
    SourceIdentity {
        repository: "synthetic-quotient".into(),
        revision: "1".into(),
        path: name.into(),
        content_digest: "1".repeat(64),
    }
}

fn plain_string(default_value: Option<&str>) -> StringSpec {
    StringSpec {
        format: None,
        lengths: vec![],
        wrapper: None,
        const_value: None,
        enum_values: None,
        examples: vec![],
        default_value: default_value.map(str::to_owned),
    }
}

fn preset_a_profile() -> ValueSemanticProfile {
    let reference = ProfileRef {
        identity: "preset-a-semantics".into(),
        revision: "1".into(),
        content_digest: "a".repeat(64),
    };
    ValueSemanticProfile {
        reference: reference.clone(),
        source_refs: vec![],
        integer_domains: vec![
            IntegerDomainBinding {
                name: "small".into(),
                reference: reference.clone(),
                range: IntegerDomain::Inclusive {
                    minimum: (-1000).into(),
                    maximum: 1000.into(),
                },
                forms: vec![IntegerForm::Number],
            },
            IntegerDomainBinding {
                name: "boxed_str".into(),
                reference: reference.clone(),
                range: IntegerDomain::Inclusive {
                    minimum: 0.into(),
                    maximum: 500.into(),
                },
                forms: vec![IntegerForm::DecimalString],
            },
        ],
        default_integer_domain: "small".into(),
        numbers: NumberModel { decimals: true },
        grapheme_rules: None,
        format_bindings: vec![],
        wrappers: vec![Wrapper {
            name: "ref_wrap".into(),
            key: "$ref".into(),
            payload: WrapperPayload::Text { format: None },
        }],
        tag: Some(TagModel {
            key: "$kind".into(),
            format: None,
            sealed: vec![SealedForm {
                tag: "token".into(),
                fields: vec![
                    SealedField {
                        key: "code".into(),
                        required: true,
                        leaf: SealedLeaf::String(plain_string(None)),
                    },
                    SealedField {
                        key: "rank".into(),
                        required: false,
                        leaf: SealedLeaf::Integer(IntegerSpec {
                            domain: Some("small".into()),
                            minimum: None,
                            maximum: None,
                            const_value: None,
                            enum_values: None,
                            default_value: None,
                        }),
                    },
                ],
                extras: SealedExtras::Reject,
            }],
        }),
        bytes_policy: Some(BytesPolicy {
            reference,
            padding_optional: false,
            alphabet: BytesAlphabet::Standard,
            strict_pad_bits: true,
            wrapper: None,
        }),
    }
}

fn preset_b_profile() -> ValueSemanticProfile {
    let reference = ProfileRef {
        identity: "preset-b-semantics".into(),
        revision: "2".into(),
        content_digest: "b".repeat(64),
    };
    ValueSemanticProfile {
        reference: reference.clone(),
        source_refs: vec![],
        integer_domains: vec![IntegerDomainBinding {
            name: "wide".into(),
            reference: reference.clone(),
            range: IntegerDomain::Inclusive {
                minimum: (-10_000).into(),
                maximum: 10_000.into(),
            },
            forms: vec![IntegerForm::Number, IntegerForm::IntegralDecimal],
        }],
        default_integer_domain: "wide".into(),
        numbers: NumberModel { decimals: false },
        grapheme_rules: None,
        format_bindings: vec![],
        wrappers: vec![Wrapper {
            name: "bytes_box".into(),
            key: "$raw".into(),
            payload: WrapperPayload::Bytes,
        }],
        tag: Some(TagModel {
            key: "disc".into(),
            format: None,
            sealed: vec![SealedForm {
                tag: "ticket".into(),
                fields: vec![SealedField {
                    key: "label".into(),
                    required: true,
                    leaf: SealedLeaf::String(plain_string(None)),
                }],
                extras: SealedExtras::Any,
            }],
        }),
        bytes_policy: Some(BytesPolicy {
            reference,
            padding_optional: true,
            alphabet: BytesAlphabet::UrlSafe,
            strict_pad_bits: true,
            wrapper: Some("bytes_box".into()),
        }),
    }
}

fn make_library(
    identity: &str,
    profile: ValueSemanticProfile,
    nodes: Vec<TypeNodeInput>,
    definitions: Vec<DefinitionInput>,
) -> TypeSignatureLibrary {
    TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: identity.into(),
        revision: "1".into(),
        profile,
        sources: vec![source_identity(identity)],
        provenance: vec![],
        groups: vec![],
        annotations: vec![],
        nodes,
        definitions,
    }
}

fn rename_library(
    library: &TypeSignatureLibrary,
    node_map: &BTreeMap<String, String>,
    field_map: &BTreeMap<String, String>,
    tag_map: &BTreeMap<String, String>,
) -> TypeSignatureLibrary {
    let map_id = |id: &str| node_map.get(id).cloned().unwrap_or_else(|| id.to_owned());
    let map_field = |name: &str| {
        field_map
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_owned())
    };
    let map_tag = |tag: &str| tag_map.get(tag).cloned().unwrap_or_else(|| tag.to_owned());

    let mut cloned = library.clone();
    cloned.nodes = library
        .nodes
        .iter()
        .map(|node| {
            let shape = match &node.shape {
                Shape::Array(spec) => Shape::Array(SignatureArray {
                    item: SignatureElementContract {
                        type_id: map_id(&spec.item.type_id),
                        nullable: spec.item.nullable,
                    },
                    minimum: spec.minimum.clone(),
                    maximum: spec.maximum.clone(),
                }),
                Shape::Product(spec) => Shape::Product(SignatureProduct {
                    fields: spec
                        .fields
                        .iter()
                        .map(|field| SignatureField {
                            wire_name: map_field(&field.wire_name),
                            slot: SignatureSlot {
                                type_id: map_id(&field.slot.type_id),
                                required: field.slot.required,
                                nullable: field.slot.nullable,
                            },
                        })
                        .collect(),
                    extras: match &spec.extras {
                        SignatureExtraMembers::Reject => SignatureExtraMembers::Reject,
                        SignatureExtraMembers::Allow { key_format, value } => {
                            SignatureExtraMembers::Allow {
                                key_format: key_format.clone(),
                                value: SignatureElementContract {
                                    type_id: map_id(&value.type_id),
                                    nullable: value.nullable,
                                },
                            }
                        }
                    },
                }),
                Shape::TaggedUnion(spec) => Shape::TaggedUnion(SignatureUnion {
                    branches: spec
                        .branches
                        .iter()
                        .map(|branch| SignatureUnionBranch {
                            target: map_id(&branch.target),
                            wire_tag: map_tag(&branch.wire_tag),
                            selector: branch.selector.clone(),
                        })
                        .collect(),
                }),
                Shape::Alias { target } => Shape::Alias {
                    target: map_id(target),
                },
                other => other.clone(),
            };
            TypeNodeInput {
                id: map_id(&node.id),
                shape,
            }
        })
        .collect();
    cloned.definitions = library
        .definitions
        .iter()
        .map(|def| DefinitionInput {
            id: format!("renamed_{}", def.id),
            wire_identity: format!("Renamed_{}", def.wire_identity),
            shape: match &def.shape {
                SignatureDefinitionShape::Value(id) => SignatureDefinitionShape::Value(map_id(id)),
                SignatureDefinitionShape::Message(id) => {
                    SignatureDefinitionShape::Message(map_id(id))
                }
                other => other.clone(),
            },
        })
        .collect();
    cloned
}

fn build_sample_nodes(
    default_domain: &str,
    sealed_tag: &str,
    sealed_key: &str,
) -> Vec<TypeNodeInput> {
    vec![
        TypeNodeInput {
            id: "anon_text_a".into(),
            shape: Shape::String(plain_string(Some("alpha"))),
        },
        TypeNodeInput {
            id: "anon_text_b".into(),
            shape: Shape::String(StringSpec {
                lengths: vec![LengthBound {
                    unit: StringLengthUnit::UnicodeScalars,
                    minimum: Some(1u8.into()),
                    maximum: Some(32u8.into()),
                }],
                ..plain_string(None)
            }),
        },
        TypeNodeInput {
            id: "anon_int_a".into(),
            shape: Shape::Integer(IntegerSpec {
                domain: Some(default_domain.into()),
                minimum: Some(0.into()),
                maximum: Some(10.into()),
                const_value: None,
                enum_values: None,
                default_value: None,
            }),
        },
        TypeNodeInput {
            id: "anon_int_b".into(),
            shape: Shape::Integer(IntegerSpec {
                domain: Some(default_domain.into()),
                minimum: Some(100.into()),
                maximum: Some(200.into()),
                const_value: None,
                enum_values: None,
                default_value: None,
            }),
        },
        TypeNodeInput {
            id: "pub_rec_a".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![
                    SignatureField {
                        wire_name: "alpha".into(),
                        slot: SignatureSlot {
                            type_id: "anon_text_a".into(),
                            required: true,
                            nullable: false,
                        },
                    },
                    SignatureField {
                        wire_name: "count".into(),
                        slot: SignatureSlot {
                            type_id: "anon_int_a".into(),
                            required: false,
                            nullable: true,
                        },
                    },
                ],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "pub_rec_b".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![
                    SignatureField {
                        wire_name: "beta".into(),
                        slot: SignatureSlot {
                            type_id: "anon_text_b".into(),
                            required: true,
                            nullable: false,
                        },
                    },
                    SignatureField {
                        wire_name: "total".into(),
                        slot: SignatureSlot {
                            type_id: "anon_int_b".into(),
                            required: false,
                            nullable: true,
                        },
                    },
                ],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "pub_union_a".into(),
            shape: Shape::TaggedUnion(SignatureUnion {
                branches: vec![
                    SignatureUnionBranch {
                        target: "pub_rec_a".into(),
                        wire_tag: "branch.one".into(),
                        selector: BranchSelector::MemberShape(vec![(
                            "beta".into(),
                            MemberTest::Absent,
                        )]),
                    },
                    SignatureUnionBranch {
                        target: "pub_rec_b".into(),
                        wire_tag: "branch.two".into(),
                        selector: BranchSelector::Otherwise,
                    },
                ],
            }),
        },
        TypeNodeInput {
            id: "pub_sealed".into(),
            shape: Shape::Sealed {
                tag: sealed_tag.into(),
                refinements: vec![SealedRefinement {
                    key: sealed_key.into(),
                    leaf: SealedLeaf::String(plain_string(None)),
                }],
            },
        },
        TypeNodeInput {
            id: "pub_bytes".into(),
            shape: Shape::Bytes(LengthSpec {
                minimum: Some(1u8.into()),
                maximum: Some(64u8.into()),
            }),
        },
        TypeNodeInput {
            id: "pub_raw".into(),
            shape: Shape::RawBody {
                encoding: "application/octet-stream".into(),
            },
        },
    ]
}

#[test]
fn skeleton_partition_is_invariant_under_bijective_renaming_across_two_profiles() {
    let cases = [
        ("preset.a", preset_a_profile(), "small", "token", "code"),
        ("preset.b", preset_b_profile(), "wide", "ticket", "label"),
    ];
    for (identity, profile, domain, sealed_tag, sealed_key) in cases {
        let nodes = build_sample_nodes(domain, sealed_tag, sealed_key);
        let defs = vec![
            DefinitionInput {
                id: "d_rec_a".into(),
                wire_identity: "RecA".into(),
                shape: SignatureDefinitionShape::Value("pub_rec_a".into()),
            },
            DefinitionInput {
                id: "d_rec_b".into(),
                wire_identity: "RecB".into(),
                shape: SignatureDefinitionShape::Value("pub_rec_b".into()),
            },
            DefinitionInput {
                id: "d_union".into(),
                wire_identity: "UnionA".into(),
                shape: SignatureDefinitionShape::Value("pub_union_a".into()),
            },
            DefinitionInput {
                id: "d_sealed".into(),
                wire_identity: "SealedA".into(),
                shape: SignatureDefinitionShape::Value("pub_sealed".into()),
            },
            DefinitionInput {
                id: "d_bytes".into(),
                wire_identity: "BytesA".into(),
                shape: SignatureDefinitionShape::Value("pub_bytes".into()),
            },
            DefinitionInput {
                id: "d_raw".into(),
                wire_identity: "RawA".into(),
                shape: SignatureDefinitionShape::Value("pub_raw".into()),
            },
        ];
        let base_lib = make_library(identity, profile, nodes, defs);
        let base_table = build_skeleton_table(&base_lib, &[]).unwrap();

        assert_eq!(
            base_table.node_skeleton("pub_rec_a"),
            base_table.node_skeleton("pub_rec_b"),
            "{identity}: structurally congruent products must share skeleton"
        );
        assert_eq!(
            base_table.node_skeleton("anon_text_a"),
            base_table.node_skeleton("anon_text_b"),
            "{identity}: strings with same wrapper must share skeleton"
        );
        assert_eq!(
            base_table.node_skeleton("anon_int_a"),
            base_table.node_skeleton("anon_int_b"),
            "{identity}: integers with same domain must share skeleton"
        );
        assert_eq!(
            base_table.node_skeleton("pub_bytes"),
            base_table.node_skeleton("pub_raw"),
            "{identity}: Bytes and RawBody must share Bytes skeleton"
        );

        let mut node_map = BTreeMap::new();
        for (idx, node) in base_lib.nodes.iter().enumerate() {
            node_map.insert(node.id.clone(), format!("n_perm_{}", 99 - idx));
        }
        let field_map: BTreeMap<String, String> = [
            ("alpha", "f_x"),
            ("count", "f_y"),
            ("beta", "f_p"),
            ("total", "f_q"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let tag_map: BTreeMap<String, String> =
            [("branch.one", "tag.z1"), ("branch.two", "tag.z2")]
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect();

        let renamed_lib = rename_library(&base_lib, &node_map, &field_map, &tag_map);
        let renamed_table = build_skeleton_table(&renamed_lib, &[]).unwrap();

        assert_eq!(
            base_table.closed_skeleton_count(),
            renamed_table.closed_skeleton_count(),
            "{identity}: closed skeleton count must be invariant under bijective renaming"
        );
        for u in &base_lib.nodes {
            for v in &base_lib.nodes {
                let lhs = base_table.node_skeleton(&u.id) == base_table.node_skeleton(&v.id);
                let rhs = renamed_table.node_skeleton(node_map.get(&u.id).unwrap())
                    == renamed_table.node_skeleton(node_map.get(&v.id).unwrap());
                assert_eq!(
                    lhs, rhs,
                    "{identity}: partition mismatch for ({}, {})",
                    u.id, v.id
                );
            }
        }
    }
}

#[test]
fn adding_same_skeleton_public_and_anonymous_nodes_keeps_skeleton_counts_constant() {
    let base_nodes = build_sample_nodes("small", "token", "code");
    let base_defs = vec![
        DefinitionInput {
            id: "d_rec_a".into(),
            wire_identity: "RecA".into(),
            shape: SignatureDefinitionShape::Value("pub_rec_a".into()),
        },
        DefinitionInput {
            id: "d_union".into(),
            wire_identity: "UnionA".into(),
            shape: SignatureDefinitionShape::Value("pub_union_a".into()),
        },
        DefinitionInput {
            id: "d_bytes".into(),
            wire_identity: "BytesA".into(),
            shape: SignatureDefinitionShape::Value("pub_bytes".into()),
        },
    ];
    let base_lib = make_library("scale.base", preset_a_profile(), base_nodes, base_defs);
    let base_table = build_skeleton_table(&base_lib, &[]).unwrap();

    let mut expanded_lib = base_lib.clone();
    for idx in 0..25 {
        let anon_str = format!("extra_anon_str_{idx}");
        let anon_int = format!("extra_anon_int_{idx}");
        let pub_rec = format!("extra_pub_rec_{idx}");
        expanded_lib.nodes.push(TypeNodeInput {
            id: anon_str.clone(),
            shape: Shape::String(plain_string(None)),
        });
        expanded_lib.nodes.push(TypeNodeInput {
            id: anon_int.clone(),
            shape: Shape::Integer(IntegerSpec {
                domain: Some("small".into()),
                minimum: Some((idx as i64).into()),
                maximum: Some((idx as i64 + 50).into()),
                const_value: None,
                enum_values: None,
                default_value: None,
            }),
        });
        expanded_lib.nodes.push(TypeNodeInput {
            id: pub_rec.clone(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![
                    SignatureField {
                        wire_name: format!("k_text_{idx}"),
                        slot: SignatureSlot {
                            type_id: anon_str,
                            required: true,
                            nullable: false,
                        },
                    },
                    SignatureField {
                        wire_name: format!("k_num_{idx}"),
                        slot: SignatureSlot {
                            type_id: anon_int,
                            required: false,
                            nullable: true,
                        },
                    },
                ],
                extras: SignatureExtraMembers::Reject,
            }),
        });
        expanded_lib.definitions.push(DefinitionInput {
            id: format!("d_extra_{idx}"),
            wire_identity: format!("ExtraRec{idx}"),
            shape: SignatureDefinitionShape::Value(pub_rec),
        });
    }
    let expanded_table = build_skeleton_table(&expanded_lib, &[]).unwrap();

    assert_eq!(
        expanded_table.closed_skeleton_count() - base_table.closed_skeleton_count(),
        0,
        "adding same-skeleton public and anonymous nodes must not increase closed skeleton count"
    );
    assert_eq!(
        expanded_table.public_skeleton_count() - base_table.public_skeleton_count(),
        0,
        "adding same-skeleton public nodes must not increase public skeleton count"
    );
    for idx in 0..25 {
        assert!(!expanded_table
            .surface
            .is_public(&format!("extra_anon_str_{idx}")));
        assert!(!expanded_table
            .surface
            .is_public(&format!("extra_anon_int_{idx}")));
        assert!(expanded_table
            .surface
            .is_public(&format!("extra_pub_rec_{idx}")));
    }

    let base_entries = vec![SignatureEntrypoint {
        identity: "rec".into(),
        definition: "d_rec_a".into(),
    }];
    let base_input = assemble_signature_generation(base_lib, None, base_entries.clone()).unwrap();
    let base_expected = ExpectedSignatureBasis::of_input(&base_input);
    let base_exchange = encode_signature_generation(&base_input).unwrap();
    let exp_input = assemble_signature_generation(expanded_lib, None, base_entries).unwrap();
    let exp_expected = ExpectedSignatureBasis::of_input(&exp_input);
    let exp_exchange = encode_signature_generation(&exp_input).unwrap();

    let java_target = Target::Java(JavaTarget {
        package_name: "scale".into(),
        class_name: "ScaleCheck".into(),
    });
    let opts = RenderOptions {
        demand: None,
        graph_asset_name: "scale.graph.json.gz".into(),
    };
    let base_java = render_signature_exchange(&java_target, &base_expected, &base_exchange, &opts)
        .unwrap()
        .primary_source;
    let exp_java = render_signature_exchange(&java_target, &exp_expected, &exp_exchange, &opts)
        .unwrap()
        .primary_source;
    let base_java_skels = base_java.matches("readSkelProduct_").count()
        - base_java
            .matches("return _Runtime.readSkelProduct_")
            .count();
    let exp_java_skels = exp_java.matches("readSkelProduct_").count()
        - exp_java.matches("return _Runtime.readSkelProduct_").count();
    assert_eq!(
        base_java_skels, exp_java_skels,
        "Java shared product skeleton helper count must remain constant when adding same-skeleton public products"
    );

    let base_java_union_skels = base_java.matches("readSkelUnion_").count()
        - base_java.matches("return _Runtime.readSkelUnion_").count();
    let exp_java_union_skels = exp_java.matches("readSkelUnion_").count()
        - exp_java.matches("return _Runtime.readSkelUnion_").count();
    assert_eq!(
        base_java_union_skels, exp_java_union_skels,
        "Java shared union skeleton helper count must remain constant"
    );

    let base_gleam =
        render_signature_exchange(&Target::Gleam, &base_expected, &base_exchange, &opts)
            .unwrap()
            .primary_source;
    let exp_gleam = render_signature_exchange(&Target::Gleam, &exp_expected, &exp_exchange, &opts)
        .unwrap()
        .primary_source;
    assert_eq!(
        base_gleam.matches("fn skel_pack_product_").count(),
        exp_gleam.matches("fn skel_pack_product_").count(),
        "Gleam shared product skeleton helper count must remain constant when adding same-skeleton public products"
    );
    assert_eq!(
        base_gleam.matches("fn skel_pack_union_").count(),
        exp_gleam.matches("fn skel_pack_union_").count(),
        "Gleam shared union skeleton helper count must remain constant"
    );
}

#[test]
fn diamond_dag_30_levels_completes_linearly_without_exponential_blowup() {
    let mut nodes = vec![TypeNodeInput {
        id: "leaf".into(),
        shape: Shape::String(plain_string(None)),
    }];
    for level in 1..=30 {
        let prev = if level == 1 {
            "leaf".to_owned()
        } else {
            format!("lvl_{}", level - 1)
        };
        nodes.push(TypeNodeInput {
            id: format!("lvl_{level}"),
            shape: Shape::Product(SignatureProduct {
                fields: vec![
                    SignatureField {
                        wire_name: "left".into(),
                        slot: SignatureSlot {
                            type_id: prev.clone(),
                            required: true,
                            nullable: false,
                        },
                    },
                    SignatureField {
                        wire_name: "right".into(),
                        slot: SignatureSlot {
                            type_id: prev,
                            required: true,
                            nullable: false,
                        },
                    },
                ],
                extras: SignatureExtraMembers::Reject,
            }),
        });
    }
    let defs = vec![DefinitionInput {
        id: "d_top".into(),
        wire_identity: "TopDiamond".into(),
        shape: SignatureDefinitionShape::Value("lvl_30".into()),
    }];
    let lib = make_library("diamond.dag", preset_a_profile(), nodes, defs);
    let table = build_skeleton_table(&lib, &[]).unwrap();
    assert_eq!(table.node_skeletons.len(), 31);
    assert!(
        table.shapes.len() <= 32,
        "30-level diamond DAG must intern linearly, got {} shapes",
        table.shapes.len()
    );
    let entrypoints = vec![SignatureEntrypoint {
        identity: "top".into(),
        definition: "d_top".into(),
    }];
    let input = assemble_signature_generation(lib, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();
    let opts = RenderOptions {
        demand: None,
        graph_asset_name: "diamond.graph.json.gz".into(),
    };
    for target in [
        Target::Rust,
        Target::Python,
        Target::TypeScript {
            runtime_module: "necoherence".into(),
        },
        Target::Java(JavaTarget {
            package_name: "diamond".into(),
            class_name: "DiamondDag".into(),
        }),
        Target::Gleam,
    ] {
        let rendered = render_signature_exchange(&target, &expected, &exchange, &opts)
            .unwrap_or_else(|failure| {
                panic!("{target:?} failed on 30-level diamond DAG: {failure:?}")
            })
            .primary_source;
        assert!(
            rendered.len() < 500_000,
            "{target:?} 30-level diamond DAG blew up to {} bytes",
            rendered.len()
        );
    }
}

#[test]
fn self_cyclic_anonymous_array_renders_cleanly_across_all_five_targets() {
    let nodes = vec![
        TypeNodeInput {
            id: "anon_rec_arr".into(),
            shape: Shape::Array(SignatureArray {
                item: SignatureElementContract {
                    type_id: "anon_rec_arr".into(),
                    nullable: false,
                },
                minimum: None,
                maximum: None,
            }),
        },
        TypeNodeInput {
            id: "pub_holder".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "items".into(),
                    slot: SignatureSlot {
                        type_id: "anon_rec_arr".into(),
                        required: true,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
    ];
    let defs = vec![DefinitionInput {
        id: "d_holder".into(),
        wire_identity: "Holder".into(),
        shape: SignatureDefinitionShape::Value("pub_holder".into()),
    }];
    let lib = make_library("cyclic.anon.array", preset_a_profile(), nodes, defs);
    let entrypoints = vec![SignatureEntrypoint {
        identity: "holder".into(),
        definition: "d_holder".into(),
    }];
    let input = assemble_signature_generation(lib, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();
    let opts = RenderOptions {
        demand: None,
        graph_asset_name: "cyclic.graph.json.gz".into(),
    };
    for target in [
        Target::Rust,
        Target::Python,
        Target::TypeScript {
            runtime_module: "necoherence".into(),
        },
        Target::Java(JavaTarget {
            package_name: "cyclic".into(),
            class_name: "CyclicArray".into(),
        }),
        Target::Gleam,
    ] {
        let rendered = render_signature_exchange(&target, &expected, &exchange, &opts)
            .unwrap_or_else(|failure| panic!("{target:?} failed on cyclic anon array: {failure:?}"))
            .primary_source;
        assert!(!rendered.is_empty());
    }
}

#[test]
fn heterogeneous_mutual_recursion_and_public_alias_to_anon_render_across_all_five_targets() {
    let nodes = vec![
        TypeNodeInput {
            id: "anon_label".into(),
            shape: Shape::String(plain_string(None)),
        },
        TypeNodeInput {
            id: "anon_items".into(),
            shape: Shape::Array(SignatureArray {
                item: SignatureElementContract {
                    type_id: "anon_label".into(),
                    nullable: false,
                },
                minimum: None,
                maximum: None,
            }),
        },
        TypeNodeInput {
            id: "pub_alias_to_anon_array".into(),
            shape: Shape::Alias {
                target: "anon_items".into(),
            },
        },
        TypeNodeInput {
            id: "self_rec".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![
                    SignatureField {
                        wire_name: "label".into(),
                        slot: SignatureSlot {
                            type_id: "anon_label".into(),
                            required: true,
                            nullable: false,
                        },
                    },
                    SignatureField {
                        wire_name: "next".into(),
                        slot: SignatureSlot {
                            type_id: "self_rec".into(),
                            required: false,
                            nullable: false,
                        },
                    },
                ],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "t1_outer".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "inner".into(),
                    slot: SignatureSlot {
                        type_id: "t1_inner".into(),
                        required: false,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "t1_inner".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "back".into(),
                    slot: SignatureSlot {
                        type_id: "t1_outer".into(),
                        required: false,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "t2_outer".into(),
            shape: Shape::Array(SignatureArray {
                item: SignatureElementContract {
                    type_id: "t2_inner".into(),
                    nullable: false,
                },
                minimum: None,
                maximum: None,
            }),
        },
        TypeNodeInput {
            id: "t2_inner".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "back".into(),
                    slot: SignatureSlot {
                        type_id: "t2_outer".into(),
                        required: false,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
    ];
    let defs = vec![
        DefinitionInput {
            id: "d_alias".into(),
            wire_identity: "PublicAlias".into(),
            shape: SignatureDefinitionShape::Value("pub_alias_to_anon_array".into()),
        },
        DefinitionInput {
            id: "d_self".into(),
            wire_identity: "SelfRec".into(),
            shape: SignatureDefinitionShape::Value("self_rec".into()),
        },
        DefinitionInput {
            id: "d_t1".into(),
            wire_identity: "T1Outer".into(),
            shape: SignatureDefinitionShape::Value("t1_outer".into()),
        },
        DefinitionInput {
            id: "d_t2".into(),
            wire_identity: "T2Outer".into(),
            shape: SignatureDefinitionShape::Value("t2_outer".into()),
        },
    ];
    let lib = make_library("recursion.hetero", preset_a_profile(), nodes, defs);
    let table = build_skeleton_table(&lib, &[]).unwrap();

    assert_ne!(
        table.node_skeleton("t1_outer"),
        table.node_skeleton("t2_outer"),
        "Product <-> Product outer must not share skeleton with Array <-> Product outer"
    );
    assert_ne!(
        table.node_skeleton("t1_inner"),
        table.node_skeleton("t2_inner"),
        "heterogeneous inner cycle members must have distinct closed skeletons"
    );
    assert_eq!(
        table.surface.resolve_alias("pub_alias_to_anon_array"),
        "anon_items"
    );
    assert!(!table.surface.is_public("anon_label"));
    assert!(!table.surface.is_public("anon_items"));
    assert!(table.surface.is_referenced_anon_composite("t1_inner"));
    assert!(table.surface.is_referenced_anon_composite("t2_inner"));

    let entrypoints = vec![
        SignatureEntrypoint {
            identity: "alias".into(),
            definition: "d_alias".into(),
        },
        SignatureEntrypoint {
            identity: "self".into(),
            definition: "d_self".into(),
        },
        SignatureEntrypoint {
            identity: "t1".into(),
            definition: "d_t1".into(),
        },
        SignatureEntrypoint {
            identity: "t2".into(),
            definition: "d_t2".into(),
        },
    ];
    let input = assemble_signature_generation(lib, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();

    let opts = RenderOptions {
        demand: None,
        graph_asset_name: "hetero.graph.json.gz".into(),
    };
    for target in [
        Target::Rust,
        Target::Python,
        Target::TypeScript {
            runtime_module: "necoherence".into(),
        },
        Target::Java(JavaTarget {
            package_name: "quotient".into(),
            class_name: "HeteroRec".into(),
        }),
        Target::Gleam,
    ] {
        let artifacts = render_signature_exchange(&target, &expected, &exchange, &opts)
            .unwrap_or_else(|failure| panic!("{target:?} failed: {failure:?}"));
        let rendered = &artifacts.primary_source;
        assert!(!rendered.is_empty(), "{target:?} produced empty output");
        match target {
            Target::Rust => {
                assert!(!rendered.contains("pub struct anon_label("));
                assert!(!rendered.contains("pub struct anon_items("));
                assert!(rendered.contains("pub struct pub_alias_to_anon_array(pub Vec<String>);"));
                assert!(rendered.contains("pub label:String,pub next:Option<Box<self_rec>>,"));
                assert!(rendered.contains("pub inner:Option<Box<t1_inner>>,"));
                assert!(rendered.contains("pub back:Option<Box<t1_outer>>,"));
                assert!(rendered.contains("pub struct t2_outer(pub Vec<t2_inner>);"));
                assert!(rendered.contains("pub back:Option<t2_outer>,"));
                assert!(!rendered.contains("impl WireValue for t1_inner"));
                assert!(!rendered.contains("impl WireValue for t2_inner"));
                assert!(rendered
                    .contains("impl t1_inner { #[allow(dead_code)] fn _write_wire_internal"));
                assert!(rendered
                    .contains("impl t2_inner { #[allow(dead_code)] fn _write_wire_internal"));
            }
            Target::Python => {
                let stub = artifacts.type_stub.as_deref().unwrap();
                assert!(!stub.contains("T_anon_label_"));
                assert!(!stub.contains("T_anon_items_"));
                assert!(stub.contains("T_pub_alias_to_anon_array_"));
            }
            Target::TypeScript { .. } => {
                let stub = artifacts.type_stub.as_deref().unwrap();
                assert!(!stub.contains("export type Type_anon_label"));
                assert!(!stub.contains("export type Type_anon_items"));
                assert!(!stub.contains("export type Type_t1_inner"));
                assert!(stub.contains("export type Type_pub_alias_to_anon_array"));
            }
            Target::Java(_) => {
                assert!(!rendered.contains("class TypeAnonLabel"));
                assert!(!rendered.contains("class TypeAnonItems"));
                assert!(rendered.contains("class TypePubAliasToAnonArray"));
                assert!(!rendered.contains("public static TypeT1Inner of("));
                assert!(!rendered.contains("public static TypeT1Inner decode("));
            }
            Target::Gleam => {
                assert!(!rendered.contains("pub fn decode_anonlabel"));
                assert!(!rendered.contains("pub fn decode_anonitems"));
                assert!(!rendered.contains("pub fn decode_t1inner"));
                assert!(rendered.contains("pub fn decode_pubaliastoanonarray"));
            }
        }
    }
}

#[test]
fn invalid_cyclic_alias_and_opaque_nodes_are_rejected() {
    let cyclic_lib = make_library(
        "invalid.cycle",
        preset_a_profile(),
        vec![
            TypeNodeInput {
                id: "loop_a".into(),
                shape: Shape::Alias {
                    target: "loop_b".into(),
                },
            },
            TypeNodeInput {
                id: "loop_b".into(),
                shape: Shape::Alias {
                    target: "loop_a".into(),
                },
            },
        ],
        vec![DefinitionInput {
            id: "d_loop".into(),
            wire_identity: "Loop".into(),
            shape: SignatureDefinitionShape::Value("loop_a".into()),
        }],
    );
    assert!(
        matches!(
            build_skeleton_table(&cyclic_lib, &[]),
            Err(RenderFailure::InvalidCheckedPlan(_))
        ),
        "cyclic alias must fail with InvalidCheckedPlan"
    );

    let opaque_lib = make_library(
        "invalid.opaque",
        preset_a_profile(),
        vec![TypeNodeInput {
            id: "secret".into(),
            shape: Shape::Opaque {
                type_name: "external".into(),
            },
        }],
        vec![DefinitionInput {
            id: "d_secret".into(),
            wire_identity: "Secret".into(),
            shape: SignatureDefinitionShape::Value("secret".into()),
        }],
    );
    assert!(
        matches!(
            build_skeleton_table(&opaque_lib, &[]),
            Err(RenderFailure::UndefinedType(ref name)) if name == "secret"
        ),
        "Opaque node must fail with UndefinedType"
    );
}

#[test]
fn rust_boxes_public_and_private_alias_mediated_cycles_and_keeps_anon_composites_internal() {
    let nodes = vec![
        TypeNodeInput {
            id: "pub_alias_rec".into(),
            shape: Shape::Alias {
                target: "anon_alias_only_rec".into(),
            },
        },
        TypeNodeInput {
            id: "anon_alias_only_rec".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "back".into(),
                    slot: SignatureSlot {
                        type_id: "pub_alias_rec".into(),
                        required: false,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "priv_alias_parent".into(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: "back".into(),
                    slot: SignatureSlot {
                        type_id: "priv_alias_to_parent".into(),
                        required: false,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        },
        TypeNodeInput {
            id: "priv_alias_to_parent".into(),
            shape: Shape::Alias {
                target: "priv_alias_parent".into(),
            },
        },
    ];
    let defs = vec![
        DefinitionInput {
            id: "d_pub_alias".into(),
            wire_identity: "PubAliasRec".into(),
            shape: SignatureDefinitionShape::Value("pub_alias_rec".into()),
        },
        DefinitionInput {
            id: "d_priv_alias".into(),
            wire_identity: "PrivAliasParent".into(),
            shape: SignatureDefinitionShape::Value("priv_alias_parent".into()),
        },
    ];
    let lib = make_library("alias.cycles", preset_a_profile(), nodes, defs);
    let entrypoints = vec![
        SignatureEntrypoint {
            identity: "pub_alias".into(),
            definition: "d_pub_alias".into(),
        },
        SignatureEntrypoint {
            identity: "priv_alias".into(),
            definition: "d_priv_alias".into(),
        },
    ];
    let input = assemble_signature_generation(lib, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();
    let opts = RenderOptions {
        demand: None,
        graph_asset_name: "alias-cycles.graph.json.gz".into(),
    };
    let rendered = render_signature_exchange(&Target::Rust, &expected, &exchange, &opts)
        .unwrap()
        .primary_source;
    assert!(rendered.contains("pub struct pub_alias_rec {pub back:Option<Box<pub_alias_rec>>,}"));
    assert!(rendered
        .contains("pub struct priv_alias_parent {pub back:Option<Box<priv_alias_parent>>,}"));
    assert!(!rendered.contains("impl WireValue for anon_alias_only_rec"));
    assert!(!rendered.contains("pub struct priv_alias_to_parent"));
}
