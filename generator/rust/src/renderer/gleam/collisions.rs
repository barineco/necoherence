// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use super::identifiers::{
    lower, lower_identifier, product_field_identifier, ref_name, upper_identifier, Names,
};
use super::types::default_literal;
use super::wire::{field, list, tag, text, Result};
use crate::renderer::RenderFailure;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash)]
enum Namespace {
    Type,
    Constructor,
    Value,
    Label(String),
}

impl Namespace {
    fn describe(&self) -> String {
        match self {
            Self::Type => "type".to_owned(),
            Self::Constructor => "constructor".to_owned(),
            Self::Value => "value".to_owned(),
            Self::Label(owner) => format!("label of {owner}"),
        }
    }
}

pub(super) struct Identifier {
    namespace: Namespace,
    name: String,
    origin: String,
}

fn push(out: &mut Vec<Identifier>, namespace: Namespace, name: impl Into<String>, origin: &str) {
    out.push(Identifier {
        namespace,
        name: name.into(),
        origin: origin.to_owned(),
    });
}

fn is_http(contract: &Value) -> Result<bool> {
    Ok(tag(field(contract, "effect")?)? == "HttpRequestResponse")
}

fn push_composite_identifiers(
    out: &mut Vec<Identifier>,
    type_name: &str,
    shape: &Value,
    origin: &str,
) -> Result<()> {
    let payload = format!("{type_name}Payload");
    match tag(shape)? {
        "Product" => {
            let spec = field(shape, "value")?;
            push(out, Namespace::Type, payload.clone(), origin);
            push(out, Namespace::Constructor, payload.clone(), origin);
            push(out, Namespace::Label(payload.clone()), "extras", origin);
            for member in list(spec, "fields")? {
                push(
                    out,
                    Namespace::Label(payload.clone()),
                    product_field_identifier(text(member, "wire_name")?),
                    origin,
                );
            }
        }
        "TaggedUnion" => {
            let spec = field(shape, "value")?;
            push(out, Namespace::Type, payload.clone(), origin);
            for branch in list(spec, "branches")? {
                let identifier = format!(
                    "{type_name}{}",
                    upper_identifier(text(branch, "wire_tag")?, "Variant")
                );
                push(out, Namespace::Constructor, identifier.clone(), origin);
                push(out, Namespace::Label(identifier), "value", origin);
            }
        }
        "Array" => {
            push(out, Namespace::Type, payload.clone(), origin);
            push(out, Namespace::Constructor, payload.clone(), origin);
            push(out, Namespace::Label(payload), "items", origin);
        }
        "Never" => {
            push(out, Namespace::Type, payload, origin);
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn concrete(
    public_named: &[(&Value, String)],
    anon_composites: &[(&Value, String)],
    node_by_id: &HashMap<&str, &Value>,
    table: &crate::skeleton::SkeletonTable,
) -> Result<Vec<Identifier>> {
    let surface = &table.surface;
    let mut out = Vec::new();
    let mut seen_product_skels = HashSet::new();
    let mut seen_union_skels = HashSet::new();
    for skel_id in table.node_skeletons.values() {
        match table.shape(*skel_id) {
            Some(crate::skeleton::SkeletonShape::Product { .. })
                if seen_product_skels.insert(skel_id.0) =>
            {
                let origin = format!("product skeleton {}", skel_id.0);
                push(
                    &mut out,
                    Namespace::Value,
                    format!("skel_pack_product_{}", skel_id.0),
                    &origin,
                );
                push(
                    &mut out,
                    Namespace::Value,
                    format!("skel_unpack_product_{}", skel_id.0),
                    &origin,
                );
            }
            Some(crate::skeleton::SkeletonShape::TaggedUnion { .. })
                if seen_union_skels.insert(skel_id.0) =>
            {
                let origin = format!("union skeleton {}", skel_id.0);
                push(
                    &mut out,
                    Namespace::Value,
                    format!("skel_pack_union_{}", skel_id.0),
                    &origin,
                );
                push(
                    &mut out,
                    Namespace::Value,
                    format!("skel_unpack_union_{}", skel_id.0),
                    &origin,
                );
            }
            _ => {}
        }
    }
    for (node, type_name) in anon_composites {
        let id = text(field(node, "reference")?, "definition_name")?;
        let shape = field(node, "shape")?;
        let origin = format!("anonymous composite {type_name}");
        let base = lower(type_name);
        push_composite_identifiers(&mut out, type_name, shape, &origin)?;
        if surface.is_shared_or_cyclic_anon(id)
            && matches!(tag(shape)?, "Product" | "TaggedUnion" | "Array")
        {
            push(
                &mut out,
                Namespace::Value,
                format!("anon_knot_pack_{base}"),
                &origin,
            );
            push(
                &mut out,
                Namespace::Value,
                format!("anon_knot_unpack_{base}"),
                &origin,
            );
        }
    }
    for (node, type_name) in public_named {
        let id = text(field(node, "reference")?, "definition_name")?;
        let raw_shape = field(node, "shape")?;
        let effective_shape = if tag(raw_shape)? == "Alias" {
            let resolved_id = surface.resolve_alias(id);
            if surface.is_public(resolved_id) && resolved_id != id {
                raw_shape
            } else if let Some(target_node) = node_by_id.get(resolved_id).copied() {
                field(target_node, "shape")?
            } else {
                raw_shape
            }
        } else {
            raw_shape
        };
        let origin = format!("type {type_name}");
        let origin = origin.as_str();
        let base = lower(type_name);
        let mut values = vec![
            ref_name(type_name),
            format!("value_{base}"),
            format!("new_{base}"),
            format!("from_value_{base}"),
            format!("to_value_{base}"),
            format!("decode_{base}"),
            format!("encode_{base}"),
            format!("with_defaults_{base}"),
            format!("pack_{base}"),
            format!("unpack_{base}"),
        ];
        if default_literal(effective_shape)?.is_some() {
            values.push(format!("default_{base}"));
        }
        push_composite_identifiers(&mut out, type_name, effective_shape, origin)?;
        push(&mut out, Namespace::Type, type_name.clone(), origin);
        push(&mut out, Namespace::Constructor, type_name.clone(), origin);
        push(
            &mut out,
            Namespace::Label(type_name.clone()),
            "value",
            origin,
        );
        if matches!(tag(effective_shape)?, "Bytes" | "RawBody") {
            push(
                &mut out,
                Namespace::Label(type_name.clone()),
                "wire",
                origin,
            );
        }
        for value in values {
            push(&mut out, Namespace::Value, value, origin);
        }
    }
    Ok(out)
}

pub(super) fn reserved() -> Vec<Identifier> {
    let mut out = Vec::new();
    let origin = "reserved";
    for name in [
        "Option",
        "Result",
        "List",
        "String",
        "Int",
        "Bool",
        "Nil",
        "ValueFailure",
        "Context",
        "PreservedBytes",
        "PreservedProduct",
    ] {
        push(&mut out, Namespace::Type, name, origin);
    }
    for name in [
        "None",
        "Some",
        "Ok",
        "Error",
        "True",
        "False",
        "Context",
        "PreservedBytes",
        "PreservedProduct",
    ] {
        push(&mut out, Namespace::Constructor, name, origin);
    }
    for name in [
        "preserved_bytes",
        "preserved_bytes_value",
        "preserved_product",
        "preserved_product_value",
        "shell_new",
        "shell_from_value",
        "shell_to_value",
        "shell_decode",
        "shell_encode",
        "shell_with_defaults",
        "skel_unpack_bool",
        "skel_unpack_int",
        "skel_unpack_dec",
        "skel_unpack_str",
        "skel_pack_str_wrap",
        "skel_unpack_str_wrap",
        "skel_pack_bytes",
        "skel_unpack_bytes",
        "skel_unpack_unit",
        "skel_pack_sealed",
        "skel_pack_array",
        "skel_unpack_array",
        "skel_pack_nullable_array",
        "skel_unpack_nullable_array",
        "skel_pack_product",
        "required_generation",
        "graph_asset_file",
        "graph_asset_sha256",
        "embedded_basis",
        "initialize",
        "initialize_from_bytes",
        "initialize_from_bytes_with_limit",
        "graph",
        "prepared",
        "context_library",
        "context_validate_outcome",
        "context_encode_outcome",
        "context_decode_outcome",
        "checked_execution",
        "representation",
        "annotations",
        "groups",
        "checked_generation",
        "materialized_scope_digest",
        "materialization_manifest",
        "materialization_requirement",
        "initialize_with_requirement",
        "validate_value",
        "lookup_type",
        "lookup_definition",
        "start",
        "resume",
    ] {
        push(&mut out, Namespace::Value, name, origin);
    }
    push(
        &mut out,
        Namespace::Label("Context".to_owned()),
        "checked",
        origin,
    );
    push(
        &mut out,
        Namespace::Label("Context".to_owned()),
        "prepared",
        origin,
    );
    out
}

pub(super) fn execution(problem: &Value) -> Result<Vec<Identifier>> {
    let origin = "execution";
    let mut out = Vec::new();
    let mut providers = Vec::new();
    for (index, signature) in list(problem, "signatures")?.iter().enumerate() {
        let http = is_http(signature)?;
        let outcomes = list(signature, "outcomes")?.len();
        let mut types = vec![
            format!("Provider{index}Arguments"),
            format!("Provider{index}Outcome"),
        ];
        let mut constructors = vec![format!("Provider{index}Arguments")];
        constructors
            .extend((0..outcomes).map(|outcome| format!("Provider{index}Outcome{outcome}")));
        let mut values = vec![
            format!("provider{index}_arguments"),
            format!("provider{index}_outcome"),
        ];
        if http {
            types.push(format!("Provider{index}Http"));
            types.push(format!("Provider{index}HttpAttempt"));
            constructors.extend([
                format!("Provider{index}Http"),
                format!("Provider{index}HttpAttemptReady"),
                format!("Provider{index}HttpAttemptCompleted"),
            ]);
            values.push(format!("provider{index}_outcome_contracts"));
        }
        providers.push((types, constructors, values));
    }
    for name in [
        "Providers",
        "Arguments",
        "CompositionResult",
        "RunProgress",
        "StartFailure",
    ] {
        push(&mut out, Namespace::Type, name, origin);
    }
    for name in [
        "Providers",
        "Arguments",
        "Success",
        "Completed",
        "Pending",
        "Execution",
        "CompositionAbsent",
    ] {
        push(&mut out, Namespace::Constructor, name, origin);
    }
    for name in [
        "embedded_causes",
        "provider_list",
        "argument_list",
        "decode_result",
        "map_progress",
        "run",
    ] {
        push(&mut out, Namespace::Value, name, origin);
    }
    for (types, constructors, values) in providers {
        for name in types {
            push(&mut out, Namespace::Type, name, origin);
        }
        for name in constructors {
            push(&mut out, Namespace::Constructor, name, origin);
        }
        for name in values {
            push(&mut out, Namespace::Value, name, origin);
        }
    }
    for index in 0..list(field(problem, "goal")?, "failures")?.len() {
        push(
            &mut out,
            Namespace::Constructor,
            format!("Failure{index}"),
            origin,
        );
    }
    Ok(out)
}

pub(super) fn signatures(definitions: &[Value], names: &Names) -> Result<Vec<Identifier>> {
    let mut out = Vec::new();
    for definition in definitions {
        let id = text(definition, "id")?;
        let wire = text(definition, "wire_identity")?;
        let origin = format!("signature {id}");
        let origin = origin.as_str();
        let upper = upper_identifier(wire, "Signature");
        let name = lower_identifier(wire, "signature");
        let shape = field(definition, "shape")?;
        match tag(shape)? {
            "Value" | "Message" => {
                let child = names.by_id(text(shape, "value")?)?;
                push(
                    &mut out,
                    Namespace::Value,
                    format!("{name}_identity"),
                    origin,
                );
                if upper != child {
                    push(&mut out, Namespace::Type, upper.clone(), origin);
                }
                if name != lower(child) {
                    push(&mut out, Namespace::Value, format!("decode_{name}"), origin);
                    push(&mut out, Namespace::Value, format!("encode_{name}"), origin);
                }
            }
            "Symbol" => push(&mut out, Namespace::Value, name.clone(), origin),
            "Operation" => {
                let contract = field(shape, "value")?;
                let input_type = format!("{upper}Input");
                let outcome_type = format!("{upper}Outcome");
                push(&mut out, Namespace::Type, input_type.clone(), origin);
                push(&mut out, Namespace::Type, outcome_type.clone(), origin);
                push(&mut out, Namespace::Constructor, input_type.clone(), origin);
                let http = is_http(contract)?;
                if http {
                    push(&mut out, Namespace::Type, format!("{upper}Binding"), origin);
                }
                for port in list(contract, "inputs")? {
                    push(
                        &mut out,
                        Namespace::Label(input_type.clone()),
                        lower_identifier(text(port, "id")?, "port"),
                        origin,
                    );
                }
                for outcome in list(contract, "outcomes")? {
                    let constructor = format!(
                        "{outcome_type}{}",
                        upper_identifier(text(outcome, "id")?, "Variant")
                    );
                    push(
                        &mut out,
                        Namespace::Constructor,
                        constructor.clone(),
                        origin,
                    );
                    for port in list(outcome, "value_ports")? {
                        push(
                            &mut out,
                            Namespace::Label(constructor.clone()),
                            lower_identifier(text(port, "id")?, "port"),
                            origin,
                        );
                    }
                }
                let mut values = vec![
                    format!("{name}_identity"),
                    format!("{name}_outcome_id"),
                    format!("validate_{name}_input"),
                    format!("validate_{name}_outcome"),
                    format!("to_outcome_{name}"),
                    format!("from_outcome_{name}"),
                    format!("unpack_outcome_{name}"),
                    format!("encode_{name}_outcome"),
                    format!("decode_{name}_outcome"),
                ];
                if http {
                    values.push(format!("prepare_{name}"));
                }
                for value in values {
                    push(&mut out, Namespace::Value, value, origin);
                }
            }
            _ => return Err(super::wire::invalid("generated definition shape")),
        }
    }
    Ok(out)
}

pub(super) fn check(identifiers: &[Identifier]) -> std::result::Result<(), RenderFailure> {
    let mut seen: HashMap<(&Namespace, &str), &str> = HashMap::new();
    for identifier in identifiers {
        let key = (&identifier.namespace, identifier.name.as_str());
        if let Some(first) = seen.get(&key) {
            return Err(RenderFailure::IdentifierCollision {
                namespace: identifier.namespace.describe(),
                name: identifier.name.clone(),
                first: (*first).to_owned(),
                second: identifier.origin.clone(),
            });
        }
        seen.insert(key, identifier.origin.as_str());
    }
    Ok(())
}
