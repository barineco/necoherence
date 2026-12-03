// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

mod collisions;
mod execution;
mod identifiers;
mod signatures;
mod types;
mod wire;

use super::{check_meaning, RenderFailure};
use identifiers::{quote, Names};
use necoherence::semantic_exchange::{encode_signature_basis, encode_type_signatures, Wire};
use necoherence::signature_admission::CheckedSignatureGeneration;
use serde_json::Value;
use std::collections::HashMap;
use wire::{field, invalid, list, text, Result};

fn parse(text: &str) -> Result<Value> {
    serde_json::from_str(text).map_err(|_| invalid("generated JSON"))
}

fn requirement(basis: &Value) -> Result<String> {
    let profile = field(basis, "profile")?;
    let problem = match field(basis, "problem_sha256")? {
        Value::Null => "None".to_owned(),
        value => format!("Some({})", quote(value.as_str().unwrap_or_default())),
    };
    let observations = match field(basis, "observations_sha256")? {
        Value::Null => "None".to_owned(),
        value => format!("Some({})", quote(value.as_str().unwrap_or_default())),
    };
    Ok(format!(
        "signatures.GenerationRequirement({}, {}, {}, types.ProfileRef({}, {}, {}), {}, {}, {}, {}, {}, {})",
        quote(text(basis, "signature_schema")?),
        quote(text(basis, "library_identity")?),
        quote(text(basis, "library_revision")?),
        quote(text(profile, "identity")?),
        quote(text(profile, "revision")?),
        quote(text(profile, "content_digest")?),
        quote(text(basis, "graph_sha256")?),
        quote(text(basis, "provenance_sha256")?),
        quote(text(basis, "metadata_sha256")?),
        problem,
        observations,
        quote(text(basis, "entrypoints_sha256")?),
    ))
}

fn context_header(
    basis_text: &str,
    basis: &Value,
    graph_asset_name: &str,
    graph_asset_sha256: &str,
) -> Result<Vec<String>> {
    Ok(vec![
        format!("pub const graph_asset_file = {}", quote(graph_asset_name)),
        format!("pub const graph_asset_sha256 = {}", quote(graph_asset_sha256)),
        format!("pub const embedded_basis = {}", quote(basis_text)),
        format!(
            "fn required_generation() -> signatures.GenerationRequirement {{ {} }}",
            requirement(basis)?
        ),
        "pub opaque type Context { Context(checked: signatures.CheckedGeneration, prepared: validation.PreparedGraph) }".to_owned(),
        "pub fn initialize(checked: signatures.CheckedGeneration) -> Result(Context, signatures.GenerationBasisMismatch) {".to_owned(),
        "  let held = signatures.generation_requirement(checked)".to_owned(),
        "  let required = required_generation()".to_owned(),
        "  use _ <- result.try(case held == required {".to_owned(),
        "    True -> Ok(Nil)".to_owned(),
        "    False -> Error(signatures.GenerationBasisMismatch(held, required))".to_owned(),
        "  })".to_owned(),
        "  Ok(Context(checked, signatures.checked_prepared(checked)))".to_owned(),
        "}".to_owned(),
        "pub fn initialize_from_bytes(compressed_bytes: BitArray) -> Result(Context, signatures.CompressedGraphFailure) {".to_owned(),
        "  initialize_from_bytes_with_limit(compressed_bytes, signatures.default_max_decompressed_bytes)".to_owned(),
        "}".to_owned(),
        "pub fn initialize_from_bytes_with_limit(compressed_bytes: BitArray, max_bytes: Int) -> Result(Context, signatures.CompressedGraphFailure) {".to_owned(),
        "  use checked <- result.try(signatures.admit_compressed_generation_with_limit(embedded_basis, graph_asset_sha256, compressed_bytes, max_bytes))".to_owned(),
        "  Ok(Context(checked, signatures.checked_prepared(checked)))".to_owned(),
        "}".to_owned(),
        "fn prepared(context: Context) -> validation.PreparedGraph { context.prepared }".to_owned(),
        "fn graph(context: Context) -> types.SemanticGraph { validation.prepared_graph(context.prepared) }".to_owned(),
        "fn context_library(context: Context) -> signatures.AdmittedLibrary { signatures.checked_library(context.checked) }".to_owned(),
        "fn context_validate_outcome(context: Context, definition: String, output: runtime.OutcomeValues) -> Result(Nil, signatures.Failure) { signatures.validate_outcome(signatures.checked_library(context.checked), definition, output) }".to_owned(),
        "fn context_encode_outcome(context: Context, definition: String, output: runtime.OutcomeValues) -> Result(String, signatures.Failure) { signatures.encode_outcome(signatures.checked_library(context.checked), definition, output) }".to_owned(),
        "fn context_decode_outcome(context: Context, definition: String, wire: String) -> Result(runtime.OutcomeValues, signatures.Failure) { signatures.decode_outcome(signatures.checked_library(context.checked), definition, wire) }".to_owned(),
        "pub fn annotations(context: Context, target: signatures.Target) -> List(signatures.Annotation) { signatures.annotations(signatures.checked_library(context.checked), target) }".to_owned(),
        "pub fn groups(context: Context) -> List(signatures.DefinitionGroup) { signatures.groups(signatures.checked_library(context.checked)) }".to_owned(),
        "pub fn checked_generation(context: Context) -> signatures.CheckedGeneration { context.checked }".to_owned(),
    ])
}

fn skeleton_helpers(bytes_urlsafe: bool, needs_string: bool) -> Vec<String> {
    let bytes_encode_body = if bytes_urlsafe && needs_string {
        "result.map(result.map_error(native.encode_bytes(bytes), fn(_) { runtime.Representation(reference, \"byte outside 0..255\") }), fn(text) { string.replace(string.replace(text, \"+\", \"-\"), \"/\", \"_\") })"
    } else {
        "result.map_error(native.encode_bytes(bytes), fn(_) { runtime.Representation(reference, \"byte outside 0..255\") })"
    };
    vec![
        "pub opaque type PreservedBytes { PreservedBytes(value: List(Int), wire: Option(String)) }".to_owned(),
        "pub fn preserved_bytes(value: List(Int)) -> PreservedBytes { PreservedBytes(value, None) }".to_owned(),
        "pub fn preserved_bytes_value(value: PreservedBytes) -> List(Int) { value.value }".to_owned(),
        "pub opaque type PreservedProduct(a) { PreservedProduct(value: a, member_order: List(String)) }".to_owned(),
        "pub fn preserved_product(value: a) -> PreservedProduct(a) { PreservedProduct(value, []) }".to_owned(),
        "pub fn preserved_product_value(value: PreservedProduct(a)) -> a { value.value }".to_owned(),
        "fn shell_new(context: Context, reference: types.TypeRef, pack: fn(Context, a) -> Result(kdl.JsonValue, ValueFailure), wrapped: a) -> Result(a, ValueFailure) { use raw <- result.try(pack(context, wrapped)) use _ <- result.try(runtime.validate_value(prepared(context), reference, raw)) Ok(wrapped) }".to_owned(),
        "fn shell_from_value(context: Context, reference: types.TypeRef, unpack: fn(Context, kdl.JsonValue) -> Result(a, ValueFailure), value: kdl.JsonValue) -> Result(a, ValueFailure) { use _ <- result.try(runtime.validate_value(prepared(context), reference, value)) unpack(context, value) }".to_owned(),
        "fn shell_to_value(context: Context, reference: types.TypeRef, pack: fn(Context, a) -> Result(kdl.JsonValue, ValueFailure), value: a) -> Result(kdl.JsonValue, ValueFailure) { use raw <- result.try(pack(context, value)) use _ <- result.try(runtime.validate_value(prepared(context), reference, raw)) Ok(raw) }".to_owned(),
        "fn shell_decode(context: Context, reference: types.TypeRef, unpack: fn(Context, kdl.JsonValue) -> Result(a, ValueFailure), wire: String) -> Result(a, ValueFailure) { use raw <- result.try(result.map_error(values.parse_wire(wire), fn(failure) { runtime.Wire(reference, failure) })) shell_from_value(context, reference, unpack, raw) }".to_owned(),
        "fn shell_encode(context: Context, reference: types.TypeRef, pack: fn(Context, a) -> Result(kdl.JsonValue, ValueFailure), value: a) -> Result(String, ValueFailure) { use raw <- result.try(shell_to_value(context, reference, pack, value)) result.map_error(values.encode_wire(raw), fn(failure) { runtime.Wire(reference, failure) }) }".to_owned(),
        "fn shell_with_defaults(context: Context, reference: types.TypeRef, unpack: fn(Context, kdl.JsonValue) -> Result(a, ValueFailure), wire: String) -> Result(a, ValueFailure) { use raw <- result.try(result.map_error(values.parse_wire(wire), fn(failure) { runtime.Wire(reference, failure) })) use defaulted <- result.try(result.map_error(validation.materialize_defaults(prepared(context), reference, raw), runtime.Constraint)) unpack(context, validation.defaulted_value(defaulted)) }".to_owned(),
        "fn skel_unpack_bool(reference: types.TypeRef, value: kdl.JsonValue) -> Result(Bool, ValueFailure) { case value { kdl.JsonValueBool(v) -> Ok(v) _ -> representation(reference) } }".to_owned(),
        "fn skel_unpack_int(context: Context, reference: types.TypeRef, domain: Option(String), value: kdl.JsonValue) -> Result(Int, ValueFailure) { case validation.integer_value_for_domain(prepared(context), domain, value) { Some(v) -> Ok(v) None -> representation(reference) } }".to_owned(),
        "fn skel_unpack_dec(reference: types.TypeRef, value: kdl.JsonValue) -> Result(String, ValueFailure) { case value { kdl.JsonValueDec(v) -> Ok(v) _ -> representation(reference) } }".to_owned(),
        "fn skel_unpack_str(reference: types.TypeRef, value: kdl.JsonValue) -> Result(String, ValueFailure) { case value { kdl.JsonValueStr(v) -> Ok(v) _ -> representation(reference) } }".to_owned(),
        "fn skel_pack_str_wrap(context: Context, reference: types.TypeRef, wrapper_name: String, text: String) -> Result(kdl.JsonValue, ValueFailure) { result.map_error(result.map(runtime.named_wrapper(prepared(context), wrapper_name), fn(wrapper) { runtime.wrap_encode(wrapper, text) }), fn(_) { runtime.Representation(reference, \"wrapper encode\") }) }".to_owned(),
        "fn skel_unpack_str_wrap(context: Context, reference: types.TypeRef, wrapper_name: String, value: kdl.JsonValue) -> Result(String, ValueFailure) { result.map_error(result.try(runtime.named_wrapper(prepared(context), wrapper_name), fn(wrapper) { runtime.wrap_decode(wrapper, value) }), fn(_) { runtime.Representation(reference, \"wrapper decode\") }) }".to_owned(),
        format!("fn skel_pack_bytes(context: Context, reference: types.TypeRef, bytes: List(Int), wire: Option(String)) -> Result(kdl.JsonValue, ValueFailure) {{ use encoded <- result.try(case wire {{ Some(text) -> Ok(text) None -> {bytes_encode_body} }}) Ok(runtime.bytes_wire(prepared(context), encoded)) }}"),
        "fn skel_unpack_bytes(context: Context, reference: types.TypeRef, value: kdl.JsonValue) -> Result(#(List(Int), Option(String)), ValueFailure) { use payload <- result.try(case graph(context).profile.bytes_policy { Some(types.BytesPolicy(wrapper: Some(name), ..)) -> result.map(result.map_error(result.try(runtime.named_wrapper(prepared(context), name), fn(wrapper) { runtime.wrap_decode(wrapper, value) }), fn(_) { runtime.Representation(reference, \"wrapper decode\") }), kdl.JsonValueStr) _ -> Ok(value) }) case payload { kdl.JsonValueStr(text) -> { use bytes <- result.try(result.map_error(native.decode_bytes(text), fn(_) { runtime.Representation(reference, \"invalid base64\") })) Ok(#(bytes, Some(text))) } _ -> representation(reference) } }".to_owned(),
        "fn skel_unpack_unit(reference: types.TypeRef, value: kdl.JsonValue) -> Result(Nil, ValueFailure) { case value { kdl.JsonValueNull -> Ok(Nil) _ -> representation(reference) } }".to_owned(),
        "fn skel_pack_sealed(context: Context, reference: types.TypeRef, form_tag: String, value: kdl.JsonValue) -> Result(kdl.JsonValue, ValueFailure) { use model <- result.try(case graph(context).profile.tag { Some(model) -> Ok(model) None -> Error(runtime.Representation(reference, \"tag model\")) }) result.map_error(runtime.with_member(model.key, form_tag, value), fn(_) { runtime.Representation(reference, \"sealed encode\") }) }".to_owned(),
        "fn skel_pack_array(context: Context, items: List(a), pack_item: fn(Context, a) -> Result(kdl.JsonValue, ValueFailure)) -> Result(kdl.JsonValue, ValueFailure) { result.map(list.try_map(items, fn(item) { pack_item(context, item) }), kdl.JsonValueArr) }".to_owned(),
        "fn skel_unpack_array(context: Context, reference: types.TypeRef, value: kdl.JsonValue, unpack_item: fn(Context, kdl.JsonValue) -> Result(a, ValueFailure)) -> Result(List(a), ValueFailure) { case value { kdl.JsonValueArr(items) -> list.try_map(items, fn(item) { unpack_item(context, item) }) _ -> representation(reference) } }".to_owned(),
        "fn skel_pack_nullable_array(context: Context, items: List(Option(a)), pack_item: fn(Context, a) -> Result(kdl.JsonValue, ValueFailure)) -> Result(kdl.JsonValue, ValueFailure) { result.map(list.try_map(items, fn(item) { case item { None -> Ok(kdl.JsonValueNull) Some(v) -> pack_item(context, v) } }), kdl.JsonValueArr) }".to_owned(),
        "fn skel_unpack_nullable_array(context: Context, reference: types.TypeRef, value: kdl.JsonValue, unpack_item: fn(Context, kdl.JsonValue) -> Result(a, ValueFailure)) -> Result(List(Option(a)), ValueFailure) { case value { kdl.JsonValueArr(items) -> list.try_map(items, fn(item) { case item { kdl.JsonValueNull -> Ok(None) _ -> result.map(unpack_item(context, item), Some) } }) _ -> representation(reference) } }".to_owned(),
        "fn skel_pack_product(entries: List(List(#(String, kdl.JsonValue))), member_order: List(String)) -> Result(kdl.JsonValue, ValueFailure) { Ok(kdl.JsonValueObj(runtime.ordered_members(list.flatten(entries), member_order))) }".to_owned(),
    ]
}

fn header(
    bytes_urlsafe: bool,
    needs_string: bool,
    basis_text: &str,
    basis: &Value,
    graph_asset_name: &str,
    graph_asset_sha256: &str,
) -> Result<Vec<String>> {
    let mut lines: Vec<String> = [
        "import gleam/option.{type Option, None, Some}",
        "import gleam/result",
        "import gleam/list",
        "import necoherence/exact_json as kdl",
        "import necoherence/semantic_types as types",
        "import necoherence/composition_plan as composition",
        "import necoherence/semantic_signatures as signatures",
        "import necoherence/semantic_generation_runtime as runtime",
        "import necoherence/semantic_generation_values as values",
        "import necoherence/semantic_validation as validation",
        "import necoherence/typed_mapping as resource",
        "import necoherence/semantic_generation_decode as decode",
        "import necoherence/semantic_generation_native as native",
        "import necoherence/semantic_signature_http as http",
        "import necoherence/network_effect as network",
        "pub type ValueFailure = runtime.ValueFailure",
    ]
    .iter()
    .map(|line| (*line).to_owned())
    .collect();
    if needs_string {
        lines.insert(3, "import gleam/string".to_owned());
    }
    lines.splice(0..0, super::generated_header_lines("//"));
    lines.extend(context_header(
        basis_text,
        basis,
        graph_asset_name,
        graph_asset_sha256,
    )?);
    lines.push("fn representation(reference: types.TypeRef) -> Result(a, ValueFailure) { Error(runtime.Representation(reference, \"generated value representation\")) }".to_owned());
    lines.extend(skeleton_helpers(bytes_urlsafe, needs_string));
    Ok(lines)
}

pub(super) fn render_generation(
    checked: &CheckedSignatureGeneration,
    expected: &necoherence::type_signatures::ExpectedSignatureBasis,
    exchange_text: &str,
    scope: &crate::materialization::MaterializationScope,
    graph_asset_name: &str,
    graph_asset_sha256: &str,
) -> std::result::Result<String, RenderFailure> {
    let input = checked.input();
    let composition = checked.composition().is_some();
    if !composition {
        check_meaning(checked.graph())?;
    }
    let basis_text = encode_signature_basis(&input.basis)
        .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?;
    let basis = parse(&basis_text)?;
    let expected_text = necoherence::semantic_exchange::encode_expected_signature_basis(expected)
        .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?;
    let graph =
        serde_json::to_value(Wire(checked.graph())).map_err(|_| invalid("generated graph"))?;
    let nodes = list(&graph, "nodes")?;
    let names = Names::new(nodes)?;
    let mut node_by_id: HashMap<&str, &Value> = HashMap::with_capacity(nodes.len());
    for node in nodes {
        let id = text(field(node, "reference")?, "definition_name")?;
        node_by_id.insert(id, node);
    }
    let mut sorted = nodes
        .iter()
        .map(|node| Ok((text(field(node, "reference")?, "definition_name")?, node)))
        .collect::<Result<Vec<_>>>()?;
    sorted.sort_by(|left, right| left.0.cmp(right.0));
    let profile = field(&graph, "profile")?;
    let library = parse(
        &encode_type_signatures(&input.signatures)
            .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?,
    )?;
    let exchange = parse(exchange_text)?;
    let composition_value = exchange.get("composition").filter(|value| !value.is_null());
    let table = crate::skeleton::build_skeleton_table_for_public_roots(
        &input.signatures,
        scope.materialized_public_types.clone(),
    )?;
    let surface = &table.surface;
    let public_named: Vec<(&Value, String)> = sorted
        .iter()
        .filter(|(id, _)| surface.is_public(id))
        .map(|(_, node)| Ok((*node, identifiers::type_name_of(field(node, "reference")?)?)))
        .collect::<Result<Vec<_>>>()?;
    let anon_composites: Vec<(&Value, String)> = sorted
        .iter()
        .filter(|(id, _)| surface.is_non_alias_anon_composite(id))
        .map(|(_, node)| Ok((*node, identifiers::type_name_of(field(node, "reference")?)?)))
        .collect::<Result<Vec<_>>>()?;
    let overrides = match composition_value {
        Some(composition) => outcome_overrides(field(composition, "problem")?)?,
        None => Vec::new(),
    };
    let all_definitions = signatures::definitions(&library, &overrides)?;
    let definitions: Vec<Value> = all_definitions
        .iter()
        .filter(|definition| {
            definition
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| scope.is_definition_materialized(id))
        })
        .cloned()
        .collect();
    let mut identifiers =
        collisions::concrete(&public_named, &anon_composites, &node_by_id, &table)?;
    identifiers.extend(collisions::reserved());
    if let Some(composition) = composition_value {
        identifiers.extend(collisions::execution(field(composition, "problem")?)?);
    }
    identifiers.extend(collisions::signatures(&definitions, &names)?);
    collisions::check(&identifiers)?;
    let bytes_urlsafe = profile
        .get("bytes_policy")
        .and_then(|policy| policy.get("alphabet"))
        .and_then(|alphabet| alphabet.get("tag"))
        .and_then(Value::as_str)
        == Some("UrlSafe");
    let has_bytes = bytes_urlsafe
        && nodes.iter().any(|node| {
            node.get("shape")
                .and_then(|shape| shape.get("tag"))
                .and_then(Value::as_str)
                .is_some_and(|kind| matches!(kind, "Bytes" | "RawBody"))
        });
    let mut lines = header(
        bytes_urlsafe,
        has_bytes,
        &expected_text,
        &basis,
        graph_asset_name,
        graph_asset_sha256,
    )?;
    let mut skeletons = types::GleamSkeletons::default();
    let mut type_lines = Vec::new();
    for (node, type_name) in &anon_composites {
        type_lines.extend(types::render_anon_composite(
            node,
            type_name,
            &names,
            &node_by_id,
            &table,
            &mut skeletons,
            profile,
        )?);
    }
    for (node, type_name) in &public_named {
        type_lines.extend(types::render_public_type(
            node,
            type_name,
            &names,
            &node_by_id,
            &table,
            &mut skeletons,
            profile,
        )?);
    }
    lines.extend(skeletons.lines);
    lines.extend(type_lines);
    lines.extend(signatures::render_definitions(&definitions, &names)?);
    lines.extend(materialization_surface(
        scope,
        &public_named,
        &all_definitions,
    )?);
    if let Some(composition) = composition_value {
        lines.extend(execution::render(field(composition, "problem")?, &names)?);
    }
    Ok(lines.join("\n") + "\n")
}

fn gleam_string_list(items: &std::collections::BTreeSet<String>) -> String {
    let entries: Vec<String> = items.iter().map(|item| quote(item)).collect();
    format!("[{}]", entries.join(", "))
}

fn materialization_surface(
    scope: &crate::materialization::MaterializationScope,
    public_named: &[(&Value, String)],
    all_definitions: &[Value],
) -> Result<Vec<String>> {
    let mut lines = vec![
        format!(
            "pub const materialized_scope_digest = {}",
            quote(&scope.scope_digest)
        ),
        format!(
            "pub fn materialization_manifest() -> signatures.MaterializationManifest {{ signatures.MaterializationManifest(definitions: {}, entrypoints: {}, public_types: {}, types: {}) }}",
            gleam_string_list(&scope.materialized_definitions),
            gleam_string_list(&scope.materialized_entrypoints),
            gleam_string_list(&scope.materialized_public_types),
            gleam_string_list(&scope.materialized_types),
        ),
        "pub fn materialization_requirement() -> signatures.MaterializationRequirement { signatures.MaterializationRequirement(basis: required_generation(), materialized_scope_digest: materialized_scope_digest) }".to_owned(),
        "pub fn initialize_with_requirement(checked: signatures.CheckedGeneration, expected: signatures.MaterializationRequirement) -> Result(Context, signatures.MaterializationRequirementMismatch) { use _ <- result.try(signatures.admit_materialization_requirement(checked, materialization_requirement(), materialization_manifest(), expected)) Ok(Context(checked, signatures.checked_prepared(checked))) }".to_owned(),
        "pub fn validate_value(context: Context, target_id: String, raw: kdl.JsonValue) -> Result(Nil, ValueFailure) { signatures.validate_value(context_library(context), target_id, raw) }".to_owned(),
    ];
    lines.push("pub fn lookup_type(context: Context, target_id: String) -> signatures.MaterializationLookup(signatures.MaterializedType) {".to_owned());
    lines.push("  case target_id {".to_owned());
    for (node, type_name) in public_named {
        let id = text(field(node, "reference")?, "definition_name")?;
        lines.push(format!(
            "    {} -> signatures.Materialized(signatures.MaterializedType(type_id: {}, type_name: {}, type_ref: {}))",
            quote(id),
            quote(id),
            quote(type_name),
            identifiers::ref_name(type_name),
        ));
    }
    lines.push("    _ -> case signatures.has_type(context_library(context), target_id) { True -> signatures.NotMaterialized(target_ref: target_id, materialized_scope_digest: materialized_scope_digest) False -> signatures.UnknownTarget(target_ref: target_id) }".to_owned());
    lines.push("  }".to_owned());
    lines.push("}".to_owned());
    lines.push("pub fn lookup_definition(target_id: String) -> signatures.MaterializationLookup(signatures.MaterializedDefinition) {".to_owned());
    lines.push("  case target_id {".to_owned());
    for definition in all_definitions {
        let id = text(definition, "id")?;
        if scope.is_definition_materialized(id) {
            let wire = text(definition, "wire_identity")?;
            let kind = match wire::tag(field(definition, "shape")?)? {
                "Value" => "signatures.ValueDefinition",
                "Message" => "signatures.MessageDefinition",
                "Operation" => "signatures.OperationDefinition",
                "Symbol" => "signatures.SymbolDefinition",
                _ => return Err(invalid("generated definition shape")),
            };
            lines.push(format!(
                "    {} -> signatures.Materialized(signatures.MaterializedDefinition(definition_id: {}, wire_identity: {}, kind: {kind}))",
                quote(id),
                quote(id),
                quote(wire),
            ));
        } else {
            lines.push(format!(
                "    {} -> signatures.NotMaterialized(target_ref: {}, materialized_scope_digest: materialized_scope_digest)",
                quote(id),
                quote(id),
            ));
        }
    }
    lines.push("    _ -> signatures.UnknownTarget(target_ref: target_id)".to_owned());
    lines.push("  }".to_owned());
    lines.push("}".to_owned());
    Ok(lines)
}

fn outcome_overrides(problem: &Value) -> Result<Vec<(String, Value)>> {
    list(problem, "signatures")?
        .iter()
        .filter(|signature| {
            field(signature, "form")
                .ok()
                .and_then(|form| form.get("tag"))
                .and_then(Value::as_str)
                == Some("Operation")
        })
        .map(|signature| {
            let form = field(signature, "form")?;
            Ok((
                text(form, "value")?.to_owned(),
                field(signature, "outcomes")?.clone(),
            ))
        })
        .collect()
}
