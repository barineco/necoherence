// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use necoherence::compressed_graph::{
    admit_compressed_signature_generation_with_limit, compressed_graph_sha256,
    CompressedGraphFailure,
};
use necoherence::semantic_exchange::encode_signature_generation;
use necoherence::semantic_types::*;
use necoherence::signature_admission::assemble_signature_generation;
use necoherence::type_signatures::*;
use necoherence_generator::materialization::MaterializationDemand;
use necoherence_generator::renderer::{
    render_signature_exchange, JavaTarget, RenderFailure, RenderOptions, Target,
};
use std::collections::BTreeSet;

fn profile() -> ValueSemanticProfile {
    let reference = ProfileRef {
        identity: "compressed-test-profile".into(),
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
                minimum: (-1_000_000).into(),
                maximum: 1_000_000.into(),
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

fn source_identity(path: &str) -> SourceIdentity {
    SourceIdentity {
        repository: "compressed-test".into(),
        revision: "1".into(),
        path: path.into(),
        content_digest: "b".repeat(64),
    }
}

fn build_n_type_library(
    count: usize,
    extra_annotation_payload: Option<&str>,
    sentinel_node_count: usize,
) -> (TypeSignatureLibrary, Vec<SignatureEntrypoint>) {
    let mut nodes = vec![TypeNodeInput {
        id: "shared_text".into(),
        shape: Shape::String(plain_string(Some("default"))),
    }];
    let mut definitions = Vec::new();
    let mut entrypoints = Vec::new();
    for index in 0..count {
        let id = format!("rec_{index:03}");
        let def_id = format!("def_{index:03}");
        nodes.push(TypeNodeInput {
            id: id.clone(),
            shape: Shape::Product(SignatureProduct {
                fields: vec![SignatureField {
                    wire_name: format!("field_{index:03}"),
                    slot: SignatureSlot {
                        type_id: "shared_text".into(),
                        required: true,
                        nullable: false,
                    },
                }],
                extras: SignatureExtraMembers::Reject,
            }),
        });
        definitions.push(DefinitionInput {
            id: def_id.clone(),
            wire_identity: format!("Rec{index:03}"),
            shape: SignatureDefinitionShape::Value(id),
        });
        entrypoints.push(SignatureEntrypoint {
            identity: format!("ep_{index:03}"),
            definition: def_id,
        });
    }
    let mut annotations = Vec::new();
    for extra in 0..sentinel_node_count {
        let sentinel_value = format!(
            "SENTINEL_UNMATERIALIZED_PAYLOAD_{extra}_{}",
            "x".repeat(128)
        );
        let node_id = format!("unmaterialized_node_{extra:03}");
        nodes.push(TypeNodeInput {
            id: node_id.clone(),
            shape: Shape::String(plain_string(Some(&sentinel_value))),
        });
        annotations.push(Annotation {
            target: AnnotationTarget::Library,
            key: format!("sentinel_note_{extra:03}"),
            value: JsonValue::Str(sentinel_value),
        });
    }
    if let Some(payload) = extra_annotation_payload {
        annotations.push(Annotation {
            target: AnnotationTarget::Library,
            key: "extra_payload".into(),
            value: JsonValue::Str(payload.to_owned()),
        });
    }
    let library = TypeSignatureLibrary {
        schema: "ncoh-type-signatures@1".into(),
        identity: "compressed.orthogonality".into(),
        revision: "1".into(),
        profile: profile(),
        sources: vec![source_identity("schema.kdl")],
        provenance: vec![],
        groups: vec![],
        annotations,
        nodes,
        definitions,
    };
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
            package_name: "example.compressed".into(),
            class_name: "GeneratedCompressed".into(),
        }),
        Target::Gleam,
    ]
}

#[test]
fn compressed_asset_has_deterministic_rfc1952_header_and_rejects_empty_asset_name() {
    let (library, entrypoints) = build_n_type_library(4, None, 0);
    let input = assemble_signature_generation(library, None, entrypoints).unwrap();
    let expected = ExpectedSignatureBasis::of_input(&input);
    let exchange = encode_signature_generation(&input).unwrap();

    let empty_opts = RenderOptions {
        demand: None,
        graph_asset_name: String::new(),
    };
    assert!(matches!(
        render_signature_exchange(&Target::Rust, &expected, &exchange, &empty_opts),
        Err(RenderFailure::InvalidAssetName)
    ));

    let opts = RenderOptions {
        demand: None,
        graph_asset_name: "shared.graph.json.gz".into(),
    };
    let first = render_signature_exchange(&Target::Rust, &expected, &exchange, &opts).unwrap();
    let second = render_signature_exchange(&Target::Rust, &expected, &exchange, &opts).unwrap();
    assert_eq!(first, second);
    assert!(first.compressed_graph.len() >= 18);
    assert_eq!(
        first.compressed_graph.get(0..10),
        Some([0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff].as_slice())
    );
    assert_eq!(
        compressed_graph_sha256(&first.compressed_graph),
        first.compressed_graph_sha256
    );

    let admitted = admit_compressed_signature_generation_with_limit(
        &expected,
        &first.compressed_graph_sha256,
        &first.compressed_graph,
        exchange.len(),
    )
    .expect("exact max_bytes limit must succeed");
    assert_eq!(admitted.input().basis, input.basis);

    let too_small = admit_compressed_signature_generation_with_limit(
        &expected,
        &first.compressed_graph_sha256,
        &first.compressed_graph,
        exchange.len() - 1,
    )
    .expect_err("limit smaller than decompressed exchange must fail");
    assert!(matches!(
        too_small,
        CompressedGraphFailure::SizeLimitExceeded { .. }
    ));

    let wrong_digest = admit_compressed_signature_generation_with_limit(
        &expected,
        &"0".repeat(64),
        &first.compressed_graph,
        exchange.len() + 64,
    )
    .expect_err("digest mismatch must fail");
    assert!(matches!(
        wrong_digest,
        CompressedGraphFailure::AssetDigestMismatch { .. }
    ));

    let mut trailing = first.compressed_graph.clone();
    trailing.push(0x00);
    let trailing_sha = compressed_graph_sha256(&trailing);
    let trailing_err = admit_compressed_signature_generation_with_limit(
        &expected,
        &trailing_sha,
        &trailing,
        exchange.len() + 64,
    )
    .expect_err("trailing byte must fail");
    assert!(matches!(
        trailing_err,
        CompressedGraphFailure::Decompression(_)
    ));

    let mut multi = first.compressed_graph.clone();
    multi.extend_from_slice(&first.compressed_graph);
    let multi_sha = compressed_graph_sha256(&multi);
    let multi_err = admit_compressed_signature_generation_with_limit(
        &expected,
        &multi_sha,
        &multi,
        exchange.len() * 2 + 64,
    )
    .expect_err("multi-member gzip must fail");
    assert!(matches!(
        multi_err,
        CompressedGraphFailure::Decompression(_)
    ));

    let tampered_exchange =
        exchange.replacen("compressed.orthogonality", "tampered.orthogonality", 1);
    let (tampered_gz, tampered_sha) =
        necoherence_generator::compressed_asset::compress_graph_asset(&tampered_exchange);
    let tampered_err = admit_compressed_signature_generation_with_limit(
        &expected,
        &tampered_sha,
        &tampered_gz,
        tampered_exchange.len() + 64,
    )
    .expect_err("tampered recompressed graph must fail layer 2 admission");
    assert!(matches!(
        tampered_err,
        CompressedGraphFailure::Generation(
            necoherence::semantic_exchange::GenerationFailure::Admission(_)
        )
    ));
}

#[test]
fn non_materialized_payload_growth_and_demand_variation_are_orthogonal_across_five_targets() {
    let sentinel = "SENTINEL_UNMATERIALIZED_PAYLOAD_";
    let (lib_1x, eps_1x) = build_n_type_library(4, Some(&"Z".repeat(512)), 2);
    let (lib_10x, eps_10x) = build_n_type_library(4, Some(&"Z".repeat(5120)), 20);
    let in_1x = assemble_signature_generation(lib_1x, None, eps_1x).unwrap();
    let exp_1x = ExpectedSignatureBasis::of_input(&in_1x);
    let ex_1x = encode_signature_generation(&in_1x).unwrap();
    let in_10x = assemble_signature_generation(lib_10x, None, eps_10x).unwrap();
    let exp_10x = ExpectedSignatureBasis::of_input(&in_10x);
    let ex_10x = encode_signature_generation(&in_10x).unwrap();
    assert!(ex_10x.len() > ex_1x.len() * 2);

    let fixed_demand = MaterializationDemand {
        goals: BTreeSet::from(["ep_000".to_owned()]),
        ..Default::default()
    };
    let subset_opts = RenderOptions {
        demand: Some(fixed_demand.clone()),
        graph_asset_name: "shared.graph.json.gz".into(),
    };
    let full_opts = RenderOptions {
        demand: None,
        graph_asset_name: "shared.graph.json.gz".into(),
    };
    let empty_opts = RenderOptions {
        demand: Some(MaterializationDemand::default()),
        graph_asset_name: "shared.graph.json.gz".into(),
    };

    let mut reference_asset: Option<(Vec<u8>, String)> = None;
    for target in all_targets() {
        let art_1x = render_signature_exchange(&target, &exp_1x, &ex_1x, &subset_opts).unwrap();
        let art_10x = render_signature_exchange(&target, &exp_10x, &ex_10x, &subset_opts).unwrap();
        assert!(
            !art_1x.primary_source.contains(sentinel),
            "{target:?} primary source must not embed sentinel"
        );
        assert!(
            !art_10x.primary_source.contains(sentinel),
            "{target:?} primary source must not embed sentinel"
        );
        if let Some(ref stub) = art_10x.type_stub {
            assert!(
                !stub.contains(sentinel),
                "{target:?} type stub must not embed sentinel"
            );
        }
        assert_eq!(
            art_1x.primary_source.len(),
            art_10x.primary_source.len(),
            "{target:?} primary source length must stay invariant under 10x non-materialized payload growth"
        );

        let art_full = render_signature_exchange(&target, &exp_1x, &ex_1x, &full_opts).unwrap();
        let art_empty = render_signature_exchange(&target, &exp_1x, &ex_1x, &empty_opts).unwrap();
        assert_eq!(art_1x.compressed_graph, art_full.compressed_graph);
        assert_eq!(art_1x.compressed_graph, art_empty.compressed_graph);
        assert_eq!(
            art_1x.compressed_graph_sha256,
            art_full.compressed_graph_sha256
        );
        match &reference_asset {
            None => {
                reference_asset = Some((
                    art_1x.compressed_graph.clone(),
                    art_1x.compressed_graph_sha256.clone(),
                ));
            }
            Some((bytes, sha)) => {
                assert_eq!(&art_1x.compressed_graph, bytes);
                assert_eq!(&art_1x.compressed_graph_sha256, sha);
            }
        }
    }
}

#[test]
fn python_py_and_typescript_js_top_level_definitions_are_invariant_from_10_to_100_types() {
    let (lib_10, eps_10) = build_n_type_library(10, None, 0);
    let (lib_100, eps_100) = build_n_type_library(100, None, 0);
    let in_10 = assemble_signature_generation(lib_10, None, eps_10).unwrap();
    let exp_10 = ExpectedSignatureBasis::of_input(&in_10);
    let ex_10 = encode_signature_generation(&in_10).unwrap();
    let in_100 = assemble_signature_generation(lib_100, None, eps_100).unwrap();
    let exp_100 = ExpectedSignatureBasis::of_input(&in_100);
    let ex_100 = encode_signature_generation(&in_100).unwrap();

    let opts = RenderOptions {
        demand: None,
        graph_asset_name: "scale.graph.json.gz".into(),
    };

    let py_10 = render_signature_exchange(&Target::Python, &exp_10, &ex_10, &opts).unwrap();
    let py_100 = render_signature_exchange(&Target::Python, &exp_100, &ex_100, &opts).unwrap();
    let py_top_count = |src: &str| {
        src.lines()
            .filter(|line| line.starts_with("def ") || line.starts_with("class "))
            .count()
    };
    let py_class_count = |src: &str| {
        src.lines()
            .filter(|line| line.starts_with("class "))
            .count()
    };
    assert_eq!(py_class_count(&py_10.primary_source), 0);
    assert_eq!(py_class_count(&py_100.primary_source), 0);
    assert_eq!(
        py_top_count(&py_10.primary_source),
        py_top_count(&py_100.primary_source)
    );

    let ts_target = Target::TypeScript {
        runtime_module: "necoherence".into(),
    };
    let ts_10 = render_signature_exchange(&ts_target, &exp_10, &ex_10, &opts).unwrap();
    let ts_100 = render_signature_exchange(&ts_target, &exp_100, &ex_100, &opts).unwrap();
    let ts_top_count = |src: &str| {
        src.lines()
            .filter(|line| {
                line.starts_with("export ")
                    || line.starts_with("function ")
                    || line.starts_with("class ")
                    || line.starts_with("const ")
            })
            .count()
    };
    assert_eq!(
        ts_top_count(&ts_10.primary_source),
        ts_top_count(&ts_100.primary_source)
    );
}
