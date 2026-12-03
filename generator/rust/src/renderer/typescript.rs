// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

mod composition;
mod surface;

use super::{check_meaning, generated_header, RenderFailure};
use necoherence::semantic_exchange::{encode_type_signatures, Wire};
use necoherence::signature_admission::CheckedSignatureGeneration;
use serde::Serialize;
use serde_json::Value;

pub(super) type Result<T> = std::result::Result<T, RenderFailure>;

pub(super) fn invalid(message: &str) -> RenderFailure {
    RenderFailure::InvalidCheckedPlan(message.into())
}

fn to_value<T: Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(|_| invalid("generated wire value"))
}

fn parse(text: &str) -> Result<Value> {
    serde_json::from_str(text).map_err(|_| invalid("generated JSON"))
}

pub(super) fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value> {
    value
        .get(key)
        .ok_or_else(|| invalid(&format!("generated field {key}")))
}

pub(super) fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    field(value, key)?
        .as_str()
        .ok_or_else(|| invalid("generated text"))
}

pub(super) fn list<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    field(value, key)?
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid("generated list"))
}

pub(super) fn flag(value: &Value, key: &str) -> Result<bool> {
    field(value, key)?
        .as_bool()
        .ok_or_else(|| invalid("generated flag"))
}

pub(super) fn tag(value: &Value) -> Result<&str> {
    text(value, "tag")
}

pub(super) fn js(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

fn hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn generated_name(id: &str) -> String {
    format!("N_{}", hex(id))
}

pub(super) fn safe(value: &str) -> String {
    let name: String = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if name
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
    {
        name
    } else {
        format!("T_{name}")
    }
}

pub(super) struct Graph {
    pub(super) value: Value,
    pub(super) nodes: Vec<Value>,
}

impl Graph {
    fn new(value: Value) -> Result<Self> {
        let nodes = list(&value, "nodes")?.to_vec();
        Ok(Self { value, nodes })
    }

    fn position(&self, reference: &Value) -> Option<usize> {
        self.nodes
            .iter()
            .position(|node| node.get("reference") == Some(reference))
    }

    pub(super) fn name(&self, reference: &Value) -> Option<String> {
        let index = self.position(reference)?;
        let definition = self
            .nodes
            .get(index)?
            .get("reference")?
            .get("definition_name")?
            .as_str()?;
        Some(format!("Type_{}_{index}", safe(definition)))
    }

    pub(super) fn shape(&self, reference: &Value) -> Option<&Value> {
        let index = self.position(reference)?;
        self.nodes.get(index)?.get("shape")
    }

    pub(super) fn index_of_id(&self, id: &str) -> Result<usize> {
        let mut matches = self.nodes.iter().enumerate().filter(|(_, node)| {
            node.get("reference")
                .and_then(|reference| reference.get("definition_name"))
                .and_then(Value::as_str)
                == Some(id)
        });
        let (index, _) = matches
            .next()
            .ok_or_else(|| invalid("generated composition type"))?;
        if matches.next().is_some() {
            return Err(invalid("generated composition type identity"));
        }
        Ok(index)
    }

    pub(super) fn name_of_id(&self, id: &str) -> Result<String> {
        Ok(format!("Type_{}_{}", safe(id), self.index_of_id(id)?))
    }

    pub(super) fn sealed_fields(&self, form_tag: &str) -> Vec<Value> {
        let sealed = self
            .value
            .get("profile")
            .and_then(|profile| profile.get("tag"))
            .and_then(|tag| tag.get("sealed"))
            .and_then(Value::as_array);
        sealed
            .and_then(|forms| {
                forms
                    .iter()
                    .find(|form| form.get("tag").and_then(Value::as_str) == Some(form_tag))
            })
            .and_then(|form| form.get("fields"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    }

    pub(super) fn sealed_allows_extras(&self, form_tag: &str) -> bool {
        let sealed = self
            .value
            .get("profile")
            .and_then(|profile| profile.get("tag"))
            .and_then(|tag| tag.get("sealed"))
            .and_then(Value::as_array);
        sealed
            .and_then(|forms| {
                forms
                    .iter()
                    .find(|form| form.get("tag").and_then(Value::as_str) == Some(form_tag))
            })
            .and_then(|form| form.get("extras"))
            .and_then(|extras| extras.get("tag"))
            .and_then(Value::as_str)
            == Some("Any")
    }
}

fn frozen_string_array(items: &std::collections::BTreeSet<String>) -> String {
    let entries: Vec<String> = items.iter().map(|s| js(s)).collect();
    format!("Object.freeze([{}])", entries.join(", "))
}

pub(super) fn render_generation(
    checked: &CheckedSignatureGeneration,
    expected: &necoherence::type_signatures::ExpectedSignatureBasis,
    exchange_text: &str,
    runtime_module: &str,
    scope: &crate::materialization::MaterializationScope,
    graph_asset_name: &str,
    graph_asset_sha256: &str,
) -> Result<(String, String)> {
    let input = checked.input();
    if checked.composition().is_none() {
        check_meaning(checked.graph())?;
    }
    let library = parse(
        &encode_type_signatures(&input.signatures)
            .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?,
    )?;
    let expected_basis_json =
        necoherence::semantic_exchange::encode_expected_signature_basis(expected)
            .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?;
    let graph = Graph::new(to_value(Wire(checked.graph()))?)?;
    let exchange = parse(exchange_text)?;
    let problem = exchange
        .get("composition")
        .filter(|value| !value.is_null())
        .map(|value| field(value, "problem"))
        .transpose()?;
    let table = crate::skeleton::build_skeleton_table_for_public_roots(
        &input.signatures,
        scope.materialized_public_types.clone(),
    )?;
    let surface = &table.surface;
    let runtime = js(runtime_module);

    let mut js_out = generated_header("//");
    js_out.push_str(&format!(
        "import {{ semanticSignatures as S, generatedRuntime as GR }} from {runtime};\n\
         export const generationBasis = Object.freeze({expected_basis_json});\n\
         export const graphAssetFile = {asset_file};\n\
         export const graphAssetSha256 = {asset_sha};\n\
         export const materializedScopeDigest = {scope_digest};\n\
         export const materializationManifest = Object.freeze({{ definitions: {defs}, entrypoints: {entries}, public_types: {pub_types}, types: {types} }});\n\
         export const materializationRequirement = Object.freeze({{ basis: generationBasis.basis, materialized_scope_digest: materializedScopeDigest }});\n",
        asset_file = js(graph_asset_name),
        asset_sha = js(graph_asset_sha256),
        scope_digest = js(&scope.scope_digest),
        defs = frozen_string_array(&scope.materialized_definitions),
        entries = frozen_string_array(&scope.materialized_entrypoints),
        pub_types = frozen_string_array(&scope.materialized_public_types),
        types = frozen_string_array(&scope.materialized_types),
    ));

    let mut mat_defs = Vec::new();
    let mut unmat_defs = Vec::new();
    let mut symbol_js = Vec::new();
    let mut symbol_dts = Vec::new();
    for definition in list(&library, "definitions")? {
        let id = text(definition, "id")?;
        let wire_id = text(definition, "wire_identity")?;
        let shape = field(definition, "shape")?;
        let kind = tag(shape)?;
        if scope.is_definition_materialized(id) {
            mat_defs.push(format!(
                "[{}, Object.freeze({{ definition_id: {}, wire_identity: {}, kind: {} }})]",
                js(id),
                js(id),
                js(wire_id),
                js(kind)
            ));
            if kind == "Symbol" {
                let sym_val = text(shape, "value")?;
                let name = generated_name(id);
                symbol_js.push(format!("export const {name} = {};\n", js(sym_val)));
                symbol_dts.push(format!("export declare const {name}: {};\n", js(sym_val)));
            }
        } else {
            unmat_defs.push(js(id));
        }
    }
    js_out.push_str(&format!(
        "const _materializedDefinitions = new Map([{}]);\n\
         const _unmaterializedDefinitions = new Set([{}]);\n\
         export function lookupDefinition(targetId) {{\n\
           const found = _materializedDefinitions.get(targetId);\n\
           if (found !== undefined) return {{ tag: \"Materialized\", value: found }};\n\
           if (_unmaterializedDefinitions.has(targetId)) return {{ tag: \"NotMaterialized\", target_ref: targetId, materialized_scope_digest: materializedScopeDigest }};\n\
           return {{ tag: \"UnknownTarget\", target_ref: targetId }};\n\
         }}\n",
        mat_defs.join(", "),
        unmat_defs.join(", "),
    ));
    for line in &symbol_js {
        js_out.push_str(line);
    }
    js_out.push_str(
        "export function initialize(checked) {\n\
           const mismatch = S.verifyGenerationBasis(checked, generationBasis);\n\
           if (mismatch !== null) return { tag: \"Failed\", failure: mismatch };\n\
           return { tag: \"Initialized\", runtime: GR.createGeneratedRuntime(checked, { manifest: materializationManifest, materializedScopeDigest }) };\n\
         }\n\
         export function initializeFromBytes(compressedBytes, maxBytes) {\n\
           const admitted = S.admitCompressedSignatureGeneration(generationBasis, graphAssetSha256, compressedBytes, maxBytes);\n\
           if (admitted.tag === \"Failed\") return admitted;\n\
           return { tag: \"Initialized\", runtime: GR.createGeneratedRuntime(admitted.checked, { manifest: materializationManifest, materializedScopeDigest }) };\n\
         }\n\
         export function initializeWithRequirement(checked, expected) {\n\
           return S.admitMaterializationRequirement(checked, materializationRequirement, materializationManifest, expected);\n\
         }\n",
    );

    let mut dts_out = generated_header("//");
    dts_out.push_str(&format!(
        "import type {{ semanticSignatures as S, semanticValues as V, semanticExecution as E, networkEffect as N, generatedRuntime as GR }} from {runtime};\n\
         export type Option<T> = GR.Option<T>;\n\
         export type Presence<T> = GR.Presence<T>;\n"
    ));

    surface::render_dts_types(&mut dts_out, &graph, surface)?;
    surface::render_dts_operations(&mut dts_out, &graph, &library, scope)?;
    if let Some(problem_value) = problem {
        composition::render_dts(&mut dts_out, &graph, problem_value)?;
    }

    dts_out.push_str(
        "export interface Runtime {\n\
           readonly checked: S.CheckedSignatureGeneration;\n\
           readonly signatureGraph: V.ValueGraph;\n\
           readonly annotations: readonly S.Annotation[];\n\
           annotationsFor(target: S.AnnotationTarget): readonly S.Annotation[];\n\
           validateValue(targetId: string, value: V.ExactJson): V.ValidatedValue;\n\
           lookupType(targetId: string): S.MaterializationLookup<S.SignatureCodec<V.ExactJson>>;\n\
           codec<K extends keyof TypeMap>(typeId: K): GR.CarrierCodec<TypeMap[K]>;\n\
           decode<K extends keyof TypeMap>(typeId: K, value: V.ExactJson): TypeMap[K];\n\
           decodeWithDefaults<K extends keyof TypeMap>(typeId: K, text: string): TypeMap[K];\n\
           encode<K extends keyof TypeMap>(typeId: K, value: TypeMap[K]): V.ExactJson;\n\
           operation(defId: string): S.OperationContract;\n\
           prepareCall<A, B>(defId: string, binding: S.NetworkBinding<A, B>, input: A): E.Result<S.PrepareResult<N.AttemptInput, B>>;\n",
    );
    if problem.is_some() {
        dts_out.push_str(
            "  run(providers: Providers, args: Arguments, network: N.NetworkState): RunResult;\n\
               resume(execution: E.Execution, observation: E.ExecutionObservation): RunResult;\n",
        );
    }
    dts_out.push_str(
        "}\n\
         export type InitializeFromBytesResult =\n\
           | { readonly tag: \"Initialized\"; readonly runtime: Runtime }\n\
           | { readonly tag: \"Failed\"; readonly failure: S.CompressedGraphFailure };\n\
         export type InitializeResult =\n\
           | { readonly tag: \"Initialized\"; readonly runtime: Runtime }\n\
           | { readonly tag: \"Failed\"; readonly failure: S.GenerationBasisMismatch };\n\
         export declare const generationBasis: S.ExpectedSignatureBasis;\n\
         export declare const graphAssetFile: string;\n\
         export declare const graphAssetSha256: string;\n\
         export declare const materializedScopeDigest: string;\n\
         export declare const materializationManifest: S.MaterializationManifest;\n\
         export declare const materializationRequirement: S.MaterializationRequirement;\n\
         export declare function lookupDefinition(targetId: string): S.MaterializationLookup<S.MaterializedDefinition>;\n",
    );
    for line in &symbol_dts {
        dts_out.push_str(line);
    }
    dts_out.push_str(
        "export declare function initializeFromBytes(compressedBytes: Uint8Array, maxBytes?: number): InitializeFromBytesResult;\n\
         export declare function initialize(checked: S.CheckedSignatureGeneration): InitializeResult;\n\
         export declare function initializeWithRequirement(checked: S.CheckedSignatureGeneration, expected: S.MaterializationRequirement): S.MaterializationAdmissionResult;\n",
    );

    Ok((js_out, dts_out))
}
