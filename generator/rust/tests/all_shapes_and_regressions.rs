// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use necoherence::semantic_exchange::encode_signature_generation;
use necoherence::semantic_types::*;
use necoherence::signature_admission::assemble_signature_generation;
use necoherence::type_signatures::*;
use necoherence_generator::renderer::{
    render_signature_exchange, JavaTarget, RenderOptions, Target,
};

fn sample_source() -> SourceIdentity {
    SourceIdentity {
        repository: "regression".into(),
        revision: "1".into(),
        path: "shapes".into(),
        content_digest: "0".repeat(64),
    }
}

fn rich_profile() -> ValueSemanticProfile {
    let reference = ProfileRef {
        identity: "regression-profile".into(),
        revision: "1".into(),
        content_digest: "0".repeat(64),
    };
    ValueSemanticProfile {
        reference: reference.clone(),
        source_refs: vec![],
        integer_domains: vec![
            IntegerDomainBinding {
                name: "integer".into(),
                reference: reference.clone(),
                range: IntegerDomain::Inclusive {
                    minimum: (-1_000_000).into(),
                    maximum: 1_000_000.into(),
                },
                forms: vec![IntegerForm::Number, IntegerForm::DecimalString],
            },
            IntegerDomainBinding {
                name: "decimal_only".into(),
                reference: reference.clone(),
                range: IntegerDomain::Inclusive {
                    minimum: 0.into(),
                    maximum: 100.into(),
                },
                forms: vec![IntegerForm::IntegralDecimal],
            },
            IntegerDomainBinding {
                name: "string_only".into(),
                reference: reference.clone(),
                range: IntegerDomain::Inclusive {
                    minimum: 0.into(),
                    maximum: 100.into(),
                },
                forms: vec![IntegerForm::DecimalString],
            },
        ],
        default_integer_domain: "integer".into(),
        numbers: NumberModel { decimals: true },
        grapheme_rules: None,
        format_bindings: vec![],
        wrappers: vec![
            Wrapper {
                name: "bytes_wrap".into(),
                key: "$bytes".into(),
                payload: WrapperPayload::Bytes,
            },
            Wrapper {
                name: "link_wrap".into(),
                key: "$link".into(),
                payload: WrapperPayload::Text { format: None },
            },
        ],
        tag: Some(TagModel {
            key: "$type".into(),
            format: None,
            sealed: vec![SealedForm {
                tag: "blob".into(),
                fields: vec![
                    SealedField {
                        key: "ref".into(),
                        required: true,
                        leaf: SealedLeaf::String(StringSpec {
                            format: None,
                            lengths: vec![],
                            wrapper: Some("link_wrap".into()),
                            const_value: None,
                            enum_values: None,
                            examples: vec![],
                            default_value: None,
                        }),
                    },
                    SealedField {
                        key: "mimeType".into(),
                        required: true,
                        leaf: SealedLeaf::String(StringSpec {
                            format: None,
                            lengths: vec![],
                            wrapper: None,
                            const_value: None,
                            enum_values: None,
                            examples: vec![],
                            default_value: None,
                        }),
                    },
                    SealedField {
                        key: "size".into(),
                        required: false,
                        leaf: SealedLeaf::Integer(IntegerSpec {
                            domain: Some("integer".into()),
                            minimum: Some(0.into()),
                            maximum: None,
                            const_value: None,
                            enum_values: None,
                            default_value: None,
                        }),
                    },
                ],
                extras: SealedExtras::Any,
            }],
        }),
        bytes_policy: Some(BytesPolicy {
            reference,
            padding_optional: true,
            alphabet: BytesAlphabet::UrlSafe,
            strict_pad_bits: true,
            wrapper: Some("bytes_wrap".into()),
        }),
    }
}

fn plain_string_spec(default_value: Option<&str>) -> StringSpec {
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

fn port(id: &str, ty: &str, required: bool, nullable: bool) -> SignaturePort {
    SignaturePort {
        id: id.into(),
        contract: SignatureSlot {
            type_id: ty.into(),
            required,
            nullable,
        },
    }
}

fn rich_all_shapes_library() -> (TypeSignatureLibrary, Vec<SignatureEntrypoint>) {
    let source = sample_source();
    let origin = Origin {
        source: source.clone(),
        locator: vec!["op".into()],
    };
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "regression.all.shapes".into(),
        revision: "1".into(),
        profile: rich_profile(),
        sources: vec![source],
        provenance: vec![],
        groups: vec![],
        annotations: vec![],
        nodes: vec![
            TypeNodeInput {
                id: "unit_val".into(),
                shape: Shape::Unit,
            },
            TypeNodeInput {
                id: "never_val".into(),
                shape: Shape::Never,
            },
            TypeNodeInput {
                id: "unknown_val".into(),
                shape: Shape::Unknown(UnknownKind::Any),
            },
            TypeNodeInput {
                id: "bool_val".into(),
                shape: Shape::Boolean(BooleanSpec {
                    const_value: None,
                    default_value: Some(true),
                }),
            },
            TypeNodeInput {
                id: "int_std".into(),
                shape: Shape::Integer(IntegerSpec {
                    domain: Some("integer".into()),
                    minimum: None,
                    maximum: None,
                    const_value: None,
                    enum_values: None,
                    default_value: Some(7.into()),
                }),
            },
            TypeNodeInput {
                id: "int_dec".into(),
                shape: Shape::Integer(IntegerSpec {
                    domain: Some("decimal_only".into()),
                    minimum: None,
                    maximum: None,
                    const_value: None,
                    enum_values: None,
                    default_value: None,
                }),
            },
            TypeNodeInput {
                id: "int_str".into(),
                shape: Shape::Integer(IntegerSpec {
                    domain: Some("string_only".into()),
                    minimum: None,
                    maximum: None,
                    const_value: None,
                    enum_values: None,
                    default_value: None,
                }),
            },
            TypeNodeInput {
                id: "dec_val".into(),
                shape: Shape::Decimal(DecimalSpec {
                    minimum: None,
                    maximum: None,
                }),
            },
            TypeNodeInput {
                id: "str_plain".into(),
                shape: Shape::String(plain_string_spec(Some("hi"))),
            },
            TypeNodeInput {
                id: "str_wrapped".into(),
                shape: Shape::String(StringSpec {
                    wrapper: Some("link_wrap".into()),
                    ..plain_string_spec(None)
                }),
            },
            TypeNodeInput {
                id: "bytes_val".into(),
                shape: Shape::Bytes(LengthSpec {
                    minimum: None,
                    maximum: None,
                }),
            },
            TypeNodeInput {
                id: "raw_body_val".into(),
                shape: Shape::RawBody {
                    encoding: "application/octet-stream".into(),
                },
            },
            TypeNodeInput {
                id: "sealed_blob".into(),
                shape: Shape::Sealed {
                    tag: "blob".into(),
                    refinements: vec![],
                },
            },
            TypeNodeInput {
                id: "alias_bytes".into(),
                shape: Shape::Alias {
                    target: "bytes_val".into(),
                },
            },
            TypeNodeInput {
                id: "alias_product".into(),
                shape: Shape::Alias {
                    target: "product_reject".into(),
                },
            },
            TypeNodeInput {
                id: "arr_nonnull".into(),
                shape: Shape::Array(SignatureArray {
                    item: SignatureElementContract {
                        type_id: "product_reject".into(),
                        nullable: false,
                    },
                    minimum: None,
                    maximum: None,
                }),
            },
            TypeNodeInput {
                id: "arr_nullable".into(),
                shape: Shape::Array(SignatureArray {
                    item: SignatureElementContract {
                        type_id: "str_plain".into(),
                        nullable: true,
                    },
                    minimum: None,
                    maximum: None,
                }),
            },
            TypeNodeInput {
                id: "product_reject".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![
                        SignatureField {
                            wire_name: "$type".into(),
                            slot: SignatureSlot {
                                type_id: "str_plain".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "text".into(),
                            slot: SignatureSlot {
                                type_id: "str_plain".into(),
                                required: true,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "raw".into(),
                            slot: SignatureSlot {
                                type_id: "raw_body_val".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "link".into(),
                            slot: SignatureSlot {
                                type_id: "str_wrapped".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "count".into(),
                            slot: SignatureSlot {
                                type_id: "int_str".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "blob".into(),
                            slot: SignatureSlot {
                                type_id: "sealed_blob".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "tags".into(),
                            slot: SignatureSlot {
                                type_id: "arr_nullable".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "extras".into(),
                            slot: SignatureSlot {
                                type_id: "str_plain".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                    ],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "product_reject_plain".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![SignatureField {
                        wire_name: "label".into(),
                        slot: SignatureSlot {
                            type_id: "str_plain".into(),
                            required: true,
                            nullable: false,
                        },
                    }],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "product_allow".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![
                        SignatureField {
                            wire_name: "name".into(),
                            slot: SignatureSlot {
                                type_id: "str_plain".into(),
                                required: true,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "extras".into(),
                            slot: SignatureSlot {
                                type_id: "str_plain".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                    ],
                    extras: SignatureExtraMembers::Allow {
                        key_format: None,
                        value: SignatureElementContract {
                            type_id: "bytes_val".into(),
                            nullable: true,
                        },
                    },
                }),
            },
            TypeNodeInput {
                id: "union_internal".into(),
                shape: Shape::TaggedUnion(SignatureUnion {
                    branches: vec![
                        SignatureUnionBranch {
                            target: "product_reject".into(),
                            wire_tag: "example.item.a".into(),
                            selector: BranchSelector::InternalTag,
                        },
                        SignatureUnionBranch {
                            target: "sealed_blob".into(),
                            wire_tag: "blob".into(),
                            selector: BranchSelector::InternalTag,
                        },
                    ],
                }),
            },
            TypeNodeInput {
                id: "union_nonobj".into(),
                shape: Shape::TaggedUnion(SignatureUnion {
                    branches: vec![
                        SignatureUnionBranch {
                            target: "str_plain".into(),
                            wire_tag: "str".into(),
                            selector: BranchSelector::Kind(ValueKind::String),
                        },
                        SignatureUnionBranch {
                            target: "int_std".into(),
                            wire_tag: "num".into(),
                            selector: BranchSelector::Kind(ValueKind::Number),
                        },
                        SignatureUnionBranch {
                            target: "bool_val".into(),
                            wire_tag: "other".into(),
                            selector: BranchSelector::Otherwise,
                        },
                    ],
                }),
            },
            TypeNodeInput {
                id: "union_empty".into(),
                shape: Shape::TaggedUnion(SignatureUnion { branches: vec![] }),
            },
        ],
        definitions: vec![
            DefinitionInput {
                id: "def_product".into(),
                wire_identity: "ProductDef".into(),
                shape: SignatureDefinitionShape::Value("product_reject".into()),
            },
            DefinitionInput {
                id: "def_allow".into(),
                wire_identity: "AllowDef".into(),
                shape: SignatureDefinitionShape::Value("product_allow".into()),
            },
            DefinitionInput {
                id: "def_union".into(),
                wire_identity: "UnionDef".into(),
                shape: SignatureDefinitionShape::Value("union_internal".into()),
            },
            DefinitionInput {
                id: "def_nonobj".into(),
                wire_identity: "NonObjUnionDef".into(),
                shape: SignatureDefinitionShape::Value("union_nonobj".into()),
            },
            DefinitionInput {
                id: "def_int_std".into(),
                wire_identity: "IntStdDef".into(),
                shape: SignatureDefinitionShape::Value("int_std".into()),
            },
            DefinitionInput {
                id: "def_empty".into(),
                wire_identity: "EmptyUnionDef".into(),
                shape: SignatureDefinitionShape::Value("union_empty".into()),
            },
            DefinitionInput {
                id: "def_symbol".into(),
                wire_identity: "MarkerSymbol".into(),
                shape: SignatureDefinitionShape::Symbol("regression.marker".into()),
            },
            DefinitionInput {
                id: "def_data_op".into(),
                wire_identity: "DataOperation".into(),
                shape: SignatureDefinitionShape::Operation(OperationContract {
                    effect: EffectPoint::DataOnly,
                    inputs: vec![
                        port("context", "product_reject", true, false),
                        port("input", "unit_val", true, false),
                    ],
                    outcomes: vec![SignatureOutcome {
                        id: "ok".into(),
                        form: OutcomeForm::Success,
                        cause: OutcomeCause::ValueContract {
                            origin: origin.clone(),
                        },
                        value_ports: vec![port("output", "union_internal", true, false)],
                        produced_resources: vec![],
                    }],
                }),
            },
            DefinitionInput {
                id: "def_http_op".into(),
                wire_identity: "HttpOperation".into(),
                shape: SignatureDefinitionShape::Operation(OperationContract {
                    effect: EffectPoint::HttpRequestResponse,
                    inputs: vec![port("context", "product_reject", true, false)],
                    outcomes: vec![
                        SignatureOutcome {
                            id: "ok".into(),
                            form: OutcomeForm::Success,
                            cause: OutcomeCause::ValueContract {
                                origin: origin.clone(),
                            },
                            value_ports: vec![port("output", "raw_body_val", true, false)],
                            produced_resources: vec![],
                        },
                        SignatureOutcome {
                            id: "refused".into(),
                            form: OutcomeForm::DeclaredFailure,
                            cause: OutcomeCause::ExternalCondition {
                                specification: origin,
                            },
                            value_ports: vec![port("reason", "unit_val", true, false)],
                            produced_resources: vec![],
                        },
                    ],
                }),
            },
        ],
    };
    let entrypoints = vec![
        SignatureEntrypoint {
            identity: "product".into(),
            definition: "def_product".into(),
        },
        SignatureEntrypoint {
            identity: "product_duplicate".into(),
            definition: "def_product".into(),
        },
        SignatureEntrypoint {
            identity: "allow".into(),
            definition: "def_allow".into(),
        },
        SignatureEntrypoint {
            identity: "union".into(),
            definition: "def_union".into(),
        },
        SignatureEntrypoint {
            identity: "nonobj_union".into(),
            definition: "def_nonobj".into(),
        },
        SignatureEntrypoint {
            identity: "empty_union".into(),
            definition: "def_empty".into(),
        },
        SignatureEntrypoint {
            identity: "symbol".into(),
            definition: "def_symbol".into(),
        },
        SignatureEntrypoint {
            identity: "data_op".into(),
            definition: "def_data_op".into(),
        },
        SignatureEntrypoint {
            identity: "http_op".into(),
            definition: "def_http_op".into(),
        },
    ];
    (library, entrypoints)
}

fn adversarial_identifiers_library() -> (TypeSignatureLibrary, Vec<SignatureEntrypoint>) {
    let source = sample_source();
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "regression.adversarial".into(),
        revision: "1".into(),
        profile: rich_profile(),
        sources: vec![source],
        provenance: vec![],
        groups: vec![],
        annotations: vec![],
        nodes: vec![
            TypeNodeInput {
                id: "type".into(),
                shape: Shape::String(plain_string_spec(None)),
            },
            TypeNodeInput {
                id: "Initialized".into(),
                shape: Shape::String(plain_string_spec(None)),
            },
            TypeNodeInput {
                id: "Codec".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![
                        "$type", "result", "fields", "KNOWN", "toString", "getClass", "hashCode",
                        "notify", "wait", "extras", "a-b", "a_b", "valueOf",
                    ]
                    .into_iter()
                    .map(|wire_name| SignatureField {
                        wire_name: wire_name.into(),
                        slot: SignatureSlot {
                            type_id: "type".into(),
                            required: false,
                            nullable: false,
                        },
                    })
                    .collect(),
                    extras: SignatureExtraMembers::Allow {
                        key_format: None,
                        value: SignatureElementContract {
                            type_id: "Initialized".into(),
                            nullable: false,
                        },
                    },
                }),
            },
            TypeNodeInput {
                id: "CollidingUnion".into(),
                shape: Shape::TaggedUnion(SignatureUnion {
                    branches: vec![
                        SignatureUnionBranch {
                            target: "Codec".into(),
                            wire_tag: "a-b".into(),
                            selector: BranchSelector::InternalTag,
                        },
                        SignatureUnionBranch {
                            target: "Codec".into(),
                            wire_tag: "a_b".into(),
                            selector: BranchSelector::InternalTag,
                        },
                    ],
                }),
            },
        ],
        definitions: vec![
            DefinitionInput {
                id: "codec_def".into(),
                wire_identity: "Decoder".into(),
                shape: SignatureDefinitionShape::Value("CollidingUnion".into()),
            },
            DefinitionInput {
                id: "type_def".into(),
                wire_identity: "TypeDef".into(),
                shape: SignatureDefinitionShape::Value("type".into()),
            },
            DefinitionInput {
                id: "init_def".into(),
                wire_identity: "InitDef".into(),
                shape: SignatureDefinitionShape::Value("Initialized".into()),
            },
        ],
    };
    let entrypoints = vec![SignatureEntrypoint {
        identity: "entry".into(),
        definition: "codec_def".into(),
    }];
    (library, entrypoints)
}

#[test]
fn all_five_targets_render_all_shapes_and_edge_cases() {
    let (library, entrypoints) = rich_all_shapes_library();
    let input = assemble_signature_generation(library, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();

    for target in [
        Target::Rust,
        Target::Python,
        Target::TypeScript {
            runtime_module: "necoherence".into(),
        },
        Target::Java(JavaTarget {
            package_name: "regression".into(),
            class_name: "AllShapes".into(),
        }),
        Target::Gleam,
    ] {
        let options = RenderOptions {
            demand: None,
            graph_asset_name: "all-shapes.graph.json.gz".into(),
        };
        let artifacts = render_signature_exchange(&target, &expected, &exchange, &options)
            .unwrap_or_else(|failure| {
                panic!("{target:?} failed to render all shapes: {failure:?}")
            });
        let rendered = &artifacts.primary_source;
        assert!(!rendered.is_empty(), "{target:?} rendered empty source");
        assert!(!artifacts.compressed_graph.is_empty());

        match target {
            Target::Rust => {
                assert!(artifacts.type_stub.is_none());
                assert!(
                    rendered.contains("fn read_index()->Option<usize>{Some("),
                    "Rust renderer must emit read_index() on non-alias shapes"
                );
                assert!(
                    rendered.contains("members.retain(|member|member.0!=tag);")
                        && rendered.contains("Some(\"$type\")"),
                    "Rust Product Reject must tolerate profile.tag.key"
                );
                assert!(
                    rendered.contains("pub field_extras:"),
                    "Rust Product with Allow extras must escape wire field named extras"
                );
                assert!(
                    rendered.contains("pub text:String,")
                        && rendered.contains("pub raw:Option<raw_body_val>,")
                        && rendered.contains("pub count:Option<rt::BigInt>,")
                        && rendered.contains("pub tags:Option<Vec<rt::Nullable<String>>>,"),
                    "Rust Product must project typed fields instead of Option<rt::JsonValue>"
                );
                assert!(
                    rendered.contains("example_item_a(product_reject),"),
                    "Rust TaggedUnion must project typed branch payloads"
                );
                assert!(
                    rendered.contains("str(String),num(int_std),other(bool),"),
                    "Rust non-object TaggedUnion must project inline and public branch types"
                );
                assert!(
                    rendered
                        .contains("pub context:super::product_reject,pub input:super::unit_val,"),
                    "Rust Operation ports must project super::-qualified typed slots"
                );
            }
            Target::Java(_) => {
                assert!(artifacts.type_stub.is_none());
                assert!(
                    !rendered.contains("new RawBody("),
                    "Java renderer must not emit nonexistent RawBody constructor"
                );
                assert!(
                    !rendered.contains("permits  {"),
                    "Java renderer must not emit invalid empty permits list"
                );
                assert!(
                    rendered.contains("List<Nullable<"),
                    "Java renderer must wrap nullable array elements in Nullable<T>"
                );
            }
            Target::Python => {
                let stub = artifacts
                    .type_stub
                    .as_deref()
                    .expect("Python target must emit .pyi stub");
                assert!(rendered.contains("initialize_from_bytes"));
                assert!(
                    !stub.contains("def prepare_operation(")
                        || !stub.contains("\"def_data_op\""),
                    "Python stub must not emit HTTP prepare_operation overload for DataOnly operation"
                );
                assert!(
                    stub.contains("_values.Uninhabited"),
                    "Python stub must emit valid Uninhabited alias for empty TaggedUnion"
                );
            }
            Target::TypeScript { .. } => {
                let stub = artifacts
                    .type_stub
                    .as_deref()
                    .expect("TypeScript target must emit .d.ts stub");
                assert!(rendered.contains("createGeneratedRuntime"));
                assert!(
                    stub.contains("readonly [key: string]: unknown;"),
                    "TypeScript stub must emit readonly index signature for extras: Allow"
                );
                assert!(
                    stub.contains("export type Type_union_empty_"),
                    "TypeScript stub must emit empty TaggedUnion alias"
                );
            }
            Target::Gleam => {
                assert!(artifacts.type_stub.is_none());
                assert!(
                    rendered.contains("import gleam/string"),
                    "Gleam renderer must import gleam/string when UrlSafe bytes are rendered"
                );
                assert!(
                    rendered.contains("List(Option("),
                    "Gleam renderer must emit List(Option(T)) for nullable array items"
                );
                assert!(
                    rendered.contains("field_extras: types.SlotValue("),
                    "Gleam Product must escape wire field named extras"
                );
                assert!(
                    rendered.contains("use port_context <-"),
                    "Gleam Operation ports must not shadow context/input/output"
                );
            }
        }
    }
}

#[test]
fn adversarial_identifiers_render_cleanly_on_non_collision_rejecting_targets() {
    let (library, entrypoints) = adversarial_identifiers_library();
    let input = assemble_signature_generation(library, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();

    for target in [
        Target::Rust,
        Target::Python,
        Target::TypeScript {
            runtime_module: "necoherence".into(),
        },
        Target::Java(JavaTarget {
            package_name: "regression".into(),
            class_name: "Adversarial".into(),
        }),
    ] {
        let options = RenderOptions {
            demand: None,
            graph_asset_name: "adversarial.graph.json.gz".into(),
        };
        let artifacts = render_signature_exchange(&target, &expected, &exchange, &options)
            .unwrap_or_else(|failure| panic!("{target:?} failed adversarial render: {failure:?}"));
        let rendered = &artifacts.primary_source;
        assert!(!rendered.is_empty());
        if matches!(target, Target::Rust) {
            assert!(
                rendered.contains("pub struct Type_type("),
                "Rust renderer must escape Rust keyword type names"
            );
        }
        if matches!(target, Target::Java(_)) {
            assert!(
                !rendered.contains("public final class Initialized "),
                "Java renderer must avoid colliding with reserved Initialized class"
            );
            assert!(
                !rendered.contains("public static final Set<String> KNOWN"),
                "Java Product KNOWN set must stay internal (private)"
            );
        }
    }
}

#[test]
fn java_empty_open_product_emits_valid_zero_arg_of_overload() {
    let source = sample_source();
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "regression.empty_open".into(),
        revision: "1".into(),
        profile: rich_profile(),
        sources: vec![source],
        provenance: vec![],
        groups: vec![],
        annotations: vec![],
        nodes: vec![
            TypeNodeInput {
                id: "str_plain".into(),
                shape: Shape::String(plain_string_spec(None)),
            },
            TypeNodeInput {
                id: "empty_open".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![],
                    extras: SignatureExtraMembers::Allow {
                        key_format: None,
                        value: SignatureElementContract {
                            type_id: "str_plain".into(),
                            nullable: true,
                        },
                    },
                }),
            },
        ],
        definitions: vec![DefinitionInput {
            id: "empty_open_def".into(),
            wire_identity: "EmptyOpen".into(),
            shape: SignatureDefinitionShape::Value("empty_open".into()),
        }],
    };
    let entrypoints = vec![SignatureEntrypoint {
        identity: "empty_open".into(),
        definition: "empty_open_def".into(),
    }];
    let input = assemble_signature_generation(library, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();
    let target = Target::Java(JavaTarget {
        package_name: "regression".into(),
        class_name: "EmptyOpen".into(),
    });
    let options = RenderOptions {
        demand: None,
        graph_asset_name: "empty_open.graph.json.gz".into(),
    };
    let artifacts = render_signature_exchange(&target, &expected, &exchange, &options)
        .expect("empty open product should render for Java");
    assert!(
        !artifacts.primary_source.contains("of(_rtMap.of())"),
        "Java empty open product must separate _rt and Map.of() with a comma"
    );
    assert!(
        artifacts
            .primary_source
            .contains("of(Runtime _rt) throws ValueRejection { return of(_rt,Map.of()); }"),
        "Java empty open product must emit valid zero-field of(Runtime _rt) overload"
    );
}

#[test]
fn python_stub_qualifies_builtins_against_field_name_shadowing() {
    let source = sample_source();
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "regression.py_shadow".into(),
        revision: "1".into(),
        profile: rich_profile(),
        sources: vec![source],
        provenance: vec![],
        groups: vec![],
        annotations: vec![],
        nodes: vec![
            TypeNodeInput {
                id: "str_plain".into(),
                shape: Shape::String(plain_string_spec(None)),
            },
            TypeNodeInput {
                id: "str_list".into(),
                shape: Shape::Array(SignatureArray {
                    item: SignatureElementContract {
                        type_id: "str_plain".into(),
                        nullable: false,
                    },
                    minimum: None,
                    maximum: None,
                }),
            },
            TypeNodeInput {
                id: "shadow_product".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![
                        SignatureField {
                            wire_name: "list".into(),
                            slot: SignatureSlot {
                                type_id: "str_plain".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "items".into(),
                            slot: SignatureSlot {
                                type_id: "str_list".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                    ],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
        ],
        definitions: vec![DefinitionInput {
            id: "shadow_def".into(),
            wire_identity: "Shadow".into(),
            shape: SignatureDefinitionShape::Value("shadow_product".into()),
        }],
    };
    let entrypoints = vec![SignatureEntrypoint {
        identity: "shadow".into(),
        definition: "shadow_def".into(),
    }];
    let input = assemble_signature_generation(library, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();
    let options = RenderOptions {
        demand: None,
        graph_asset_name: "shadow.graph.json.gz".into(),
    };
    let artifacts = render_signature_exchange(&Target::Python, &expected, &exchange, &options)
        .expect("shadow product should render for Python");
    let stub = artifacts.type_stub.as_deref().expect("Python stub");
    assert!(stub.contains("import builtins as _b"));
    assert!(stub.contains("def list(self) -> _b.str | None: ..."));
    assert!(stub.contains("def items(self) -> _b.list[_b.str] | None: ..."));
}

#[test]
fn rust_projects_all_four_slot_modes_and_typed_arrays_without_json_value_collapse() {
    let source = sample_source();
    let origin = Origin {
        source: source.clone(),
        locator: vec!["op".into()],
    };
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "regression.rust_slots".into(),
        revision: "1".into(),
        profile: rich_profile(),
        sources: vec![source],
        provenance: vec![],
        groups: vec![],
        annotations: vec![],
        nodes: vec![
            TypeNodeInput {
                id: "item_str".into(),
                shape: Shape::String(plain_string_spec(None)),
            },
            TypeNodeInput {
                id: "anon_flag".into(),
                shape: Shape::Boolean(BooleanSpec {
                    const_value: None,
                    default_value: None,
                }),
            },
            TypeNodeInput {
                id: "pub_arr_nullable".into(),
                shape: Shape::Array(SignatureArray {
                    item: SignatureElementContract {
                        type_id: "item_str".into(),
                        nullable: true,
                    },
                    minimum: None,
                    maximum: None,
                }),
            },
            TypeNodeInput {
                id: "slot_matrix".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![
                        SignatureField {
                            wire_name: "req_nonnull".into(),
                            slot: SignatureSlot {
                                type_id: "item_str".into(),
                                required: true,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "req_nullable".into(),
                            slot: SignatureSlot {
                                type_id: "item_str".into(),
                                required: true,
                                nullable: true,
                            },
                        },
                        SignatureField {
                            wire_name: "opt_nonnull".into(),
                            slot: SignatureSlot {
                                type_id: "anon_flag".into(),
                                required: false,
                                nullable: false,
                            },
                        },
                        SignatureField {
                            wire_name: "opt_nullable".into(),
                            slot: SignatureSlot {
                                type_id: "anon_flag".into(),
                                required: false,
                                nullable: true,
                            },
                        },
                    ],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
        ],
        definitions: vec![
            DefinitionInput {
                id: "def_item".into(),
                wire_identity: "ItemStr".into(),
                shape: SignatureDefinitionShape::Value("item_str".into()),
            },
            DefinitionInput {
                id: "def_arr".into(),
                wire_identity: "PubArrNullable".into(),
                shape: SignatureDefinitionShape::Value("pub_arr_nullable".into()),
            },
            DefinitionInput {
                id: "def_matrix".into(),
                wire_identity: "SlotMatrix".into(),
                shape: SignatureDefinitionShape::Value("slot_matrix".into()),
            },
            DefinitionInput {
                id: "def_op".into(),
                wire_identity: "SlotOp".into(),
                shape: SignatureDefinitionShape::Operation(OperationContract {
                    effect: EffectPoint::DataOnly,
                    inputs: vec![
                        port("a", "item_str", true, false),
                        port("b", "item_str", true, true),
                        port("c", "item_str", false, false),
                        port("d", "item_str", false, true),
                    ],
                    outcomes: vec![SignatureOutcome {
                        id: "ok".into(),
                        form: OutcomeForm::Success,
                        cause: OutcomeCause::ValueContract { origin },
                        value_ports: vec![port("out", "slot_matrix", true, false)],
                        produced_resources: vec![],
                    }],
                }),
            },
        ],
    };
    let entrypoints = vec![
        SignatureEntrypoint {
            identity: "arr".into(),
            definition: "def_arr".into(),
        },
        SignatureEntrypoint {
            identity: "matrix".into(),
            definition: "def_matrix".into(),
        },
        SignatureEntrypoint {
            identity: "op".into(),
            definition: "def_op".into(),
        },
    ];
    let input = assemble_signature_generation(library, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();
    let options = RenderOptions {
        demand: None,
        graph_asset_name: "rust-slots.graph.json.gz".into(),
    };
    let rendered = render_signature_exchange(&Target::Rust, &expected, &exchange, &options)
        .expect("Rust slot matrix should render")
        .primary_source;
    assert!(rendered.contains("pub struct pub_arr_nullable(pub Vec<rt::Nullable<item_str>>);"));
    assert!(rendered.contains("pub req_nonnull:item_str,"));
    assert!(rendered.contains("pub req_nullable:rt::Nullable<item_str>,"));
    assert!(rendered.contains("pub opt_nonnull:Option<bool>,"));
    assert!(rendered.contains("pub opt_nullable:Option<rt::Nullable<bool>>,"));
    assert!(rendered.contains(
        "pub struct SlotOpInput {pub a:super::item_str,pub b:rt::Nullable<super::item_str>,pub c:Option<super::item_str>,pub d:Option<rt::Nullable<super::item_str>>,}"
    ));
    for line in rendered.lines() {
        if line.starts_with("#[derive(Debug,Clone,PartialEq)] pub struct ")
            || line.starts_with("#[derive(Debug,Clone,PartialEq)] pub enum ")
        {
            let decl = line.split(" impl ").next().unwrap_or(line);
            assert!(
                !decl.contains("rt::JsonValue"),
                "generated struct/enum must not collapse typed fields to rt::JsonValue: {decl}"
            );
        }
    }
}
