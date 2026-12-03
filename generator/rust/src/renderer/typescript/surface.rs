// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use super::{field, flag, generated_name, invalid, js, list, tag, text, Graph, Result};
use serde_json::Value;

fn anon_type_name(index: usize) -> String {
    format!("_Anon_{index}")
}

fn product_members(
    graph: &Graph,
    surface: &crate::skeleton::PublicSurface,
    shape: &Value,
    visiting: &mut std::collections::HashSet<String>,
) -> Result<(String, bool)> {
    let spec = field(shape, "value")?;
    let allow_extras = tag(field(spec, "extras")?)? == "Allow";
    let members = list(spec, "fields")?
        .iter()
        .map(|member| {
            let slot = field(member, "slot")?;
            Ok(format!(
                "readonly {}{}: {}{}",
                js(text(member, "wire_name")?),
                if flag(slot, "required")? { "" } else { "?" },
                native(graph, surface, field(slot, "type_ref")?, visiting)?,
                if flag(slot, "nullable")? {
                    " | null"
                } else {
                    ""
                }
            ))
        })
        .collect::<Result<Vec<_>>>()?
        .join("; ");
    Ok((members, allow_extras))
}

fn sealed_members(graph: &Graph, shape: &Value) -> Result<(String, bool)> {
    let form_tag = text(field(shape, "fields")?, "tag")?;
    let allow_extras = graph.sealed_allows_extras(form_tag);
    let members = graph
        .sealed_fields(form_tag)
        .iter()
        .map(|member| {
            let leaf = if tag(field(member, "leaf")?)? == "String" {
                "string"
            } else {
                "bigint"
            };
            Ok(format!(
                "readonly {}{}: {leaf}",
                js(text(member, "key")?),
                if flag(member, "required")? { "" } else { "?" }
            ))
        })
        .collect::<Result<Vec<_>>>()?
        .join("; ");
    Ok((members, allow_extras))
}

fn shape_type_expr(
    graph: &Graph,
    surface: &crate::skeleton::PublicSurface,
    shape: &Value,
    visiting: &mut std::collections::HashSet<String>,
) -> Result<String> {
    Ok(match tag(shape)? {
        "Never" | "Opaque" => "never".to_owned(),
        "Boolean" => "boolean".to_owned(),
        "Integer" => "bigint".to_owned(),
        "Decimal" => "V.DecimalValue".to_owned(),
        "String" => "string".to_owned(),
        "Unit" => "null".to_owned(),
        "Bytes" | "RawBody" => "Uint8Array".to_owned(),
        "Unknown" => "V.DynamicValue".to_owned(),
        "Alias" => native(
            graph,
            surface,
            field(field(shape, "fields")?, "target")?,
            visiting,
        )?,
        "Array" => {
            let item = field(field(shape, "value")?, "item")?;
            let suffix = if flag(item, "nullable")? {
                " | null"
            } else {
                ""
            };
            format!(
                "readonly ({}{suffix})[]",
                native(graph, surface, field(item, "type_ref")?, visiting)?
            )
        }
        "Product" => {
            let (members, allow_extras) = product_members(graph, surface, shape, visiting)?;
            if allow_extras {
                if members.is_empty() {
                    "{ readonly [key: string]: unknown }".to_owned()
                } else {
                    format!("{{ readonly [key: string]: unknown; {members} }}")
                }
            } else if members.is_empty() {
                "Record<string, never>".to_owned()
            } else {
                format!("{{ {members} }}")
            }
        }
        "Sealed" => {
            let (members, allow_extras) = sealed_members(graph, shape)?;
            if allow_extras {
                if members.is_empty() {
                    "{ readonly [key: string]: unknown }".to_owned()
                } else {
                    format!("{{ readonly [key: string]: unknown; {members} }}")
                }
            } else if members.is_empty() {
                "Record<string, never>".to_owned()
            } else {
                format!("{{ {members} }}")
            }
        }
        "TaggedUnion" => {
            let branches = list(field(shape, "value")?, "branches")?
                .iter()
                .map(|branch| {
                    Ok(format!(
                        "{{ readonly branch: {}; readonly value: {} }}",
                        js(text(branch, "wire_tag")?),
                        native(graph, surface, field(branch, "target")?, visiting)?
                    ))
                })
                .collect::<Result<Vec<_>>>()?
                .join(" | ");
            if branches.is_empty() {
                "never".to_owned()
            } else {
                branches
            }
        }
        _ => "V.ExactJson".to_owned(),
    })
}

fn native(
    graph: &Graph,
    surface: &crate::skeleton::PublicSurface,
    reference: &Value,
    visiting: &mut std::collections::HashSet<String>,
) -> Result<String> {
    let def_name = text(reference, "definition_name")?;
    let resolved = surface.resolve_alias(def_name);
    let shape = graph
        .shape(reference)
        .ok_or_else(|| invalid("resolved declaration"))?;
    if surface.is_public(def_name) {
        return graph
            .name(reference)
            .ok_or_else(|| invalid("resolved declaration"));
    }
    if surface.is_public(resolved) {
        return graph.name_of_id(resolved);
    }
    if surface.is_shared_or_cyclic_anon(resolved) {
        let idx = graph.index_of_id(resolved)?;
        return Ok(anon_type_name(idx));
    }
    if !visiting.insert(def_name.to_owned()) {
        let idx = graph.index_of_id(resolved)?;
        return Ok(anon_type_name(idx));
    }
    let expr = shape_type_expr(graph, surface, shape, visiting)?;
    visiting.remove(def_name);
    Ok(expr)
}

fn emit_named_declaration(
    out: &mut String,
    export_prefix: &str,
    type_name: &str,
    graph: &Graph,
    surface: &crate::skeleton::PublicSurface,
    shape: &Value,
) -> Result<()> {
    let mut visiting = std::collections::HashSet::new();
    match tag(shape)? {
        "Product" => {
            let (members, allow_extras) = product_members(graph, surface, shape, &mut visiting)?;
            if allow_extras {
                if members.is_empty() {
                    out.push_str(&format!(
                        "{export_prefix}interface {type_name} {{ readonly [key: string]: unknown }}\n"
                    ));
                } else {
                    out.push_str(&format!(
                        "{export_prefix}interface {type_name} {{ readonly [key: string]: unknown; {members} }}\n"
                    ));
                }
            } else if members.is_empty() {
                out.push_str(&format!(
                    "{export_prefix}type {type_name} = Record<string, never>;\n"
                ));
            } else {
                out.push_str(&format!(
                    "{export_prefix}interface {type_name} {{ {members} }}\n"
                ));
            }
        }
        "Sealed" => {
            let (members, allow_extras) = sealed_members(graph, shape)?;
            if allow_extras {
                if members.is_empty() {
                    out.push_str(&format!(
                        "{export_prefix}interface {type_name} {{ readonly [key: string]: unknown }}\n"
                    ));
                } else {
                    out.push_str(&format!(
                        "{export_prefix}interface {type_name} {{ readonly [key: string]: unknown; {members} }}\n"
                    ));
                }
            } else if members.is_empty() {
                out.push_str(&format!(
                    "{export_prefix}type {type_name} = Record<string, never>;\n"
                ));
            } else {
                out.push_str(&format!(
                    "{export_prefix}interface {type_name} {{ {members} }}\n"
                ));
            }
        }
        _ => {
            let expr = shape_type_expr(graph, surface, shape, &mut visiting)?;
            out.push_str(&format!("{export_prefix}type {type_name} = {expr};\n"));
        }
    }
    Ok(())
}

pub(super) fn render_dts_types(
    out: &mut String,
    graph: &Graph,
    surface: &crate::skeleton::PublicSurface,
) -> Result<()> {
    for (index, node) in graph.nodes.iter().enumerate() {
        let def_name = text(field(node, "reference")?, "definition_name")?;
        if surface.is_public(def_name) || !surface.is_shared_or_cyclic_anon(def_name) {
            continue;
        }
        emit_named_declaration(
            out,
            "",
            &anon_type_name(index),
            graph,
            surface,
            field(node, "shape")?,
        )?;
    }

    let mut type_map_entries = Vec::new();
    for node in &graph.nodes {
        let reference = field(node, "reference")?;
        let def_name = text(reference, "definition_name")?;
        if !surface.is_public(def_name) {
            continue;
        }
        let type_name = graph
            .name(reference)
            .ok_or_else(|| invalid("generated type"))?;
        emit_named_declaration(
            out,
            "export ",
            &type_name,
            graph,
            surface,
            field(node, "shape")?,
        )?;
        type_map_entries.push(format!("  readonly {}: {type_name};", js(def_name)));
    }

    out.push_str("export interface TypeMap {\n");
    for entry in type_map_entries {
        out.push_str(&entry);
        out.push('\n');
    }
    out.push_str("}\n");
    Ok(())
}

fn slot_type(graph: &Graph, slot: &Value) -> Result<String> {
    let name = graph.name_of_id(text(slot, "type_id")?)?;
    Ok(match (flag(slot, "required")?, flag(slot, "nullable")?) {
        (true, false) => name,
        (false, true) => format!("Presence<{name}>"),
        _ => format!("Option<{name}>"),
    })
}

fn port_record(graph: &Graph, ports: &[Value]) -> Result<String> {
    let entries = ports
        .iter()
        .map(|port| {
            Ok(format!(
                "readonly {}: {}",
                js(text(port, "id")?),
                slot_type(graph, field(port, "contract")?)?
            ))
        })
        .collect::<Result<Vec<_>>>()?
        .join("; ");
    Ok(format!("{{ {entries} }}"))
}

pub(super) fn render_dts_operations(
    out: &mut String,
    graph: &Graph,
    library: &Value,
    scope: &crate::materialization::MaterializationScope,
) -> Result<()> {
    for definition in list(library, "definitions")? {
        let id = text(definition, "id")?;
        if !scope.is_definition_materialized(id) {
            continue;
        }
        let shape = field(definition, "shape")?;
        if tag(shape)? != "Operation" {
            continue;
        }
        let operation = field(shape, "value")?;
        let name = generated_name(id);
        let input_type = port_record(graph, list(operation, "inputs")?)?;
        let mut outcome_variants = Vec::new();
        let mut external_variants = Vec::new();
        for outcome in list(operation, "outcomes")? {
            let outcome_id = text(outcome, "id")?;
            let variant = format!(
                "{{ readonly outcome: {}; readonly values: {} }}",
                js(outcome_id),
                port_record(graph, list(outcome, "value_ports")?)?
            );
            if tag(field(outcome, "cause")?)? == "ExternalCondition"
                && tag(field(outcome, "form")?)? == "DeclaredFailure"
            {
                external_variants.push(variant.clone());
            }
            outcome_variants.push(variant);
        }
        let outcome_union = if outcome_variants.is_empty() {
            "never".to_owned()
        } else {
            outcome_variants.join(" | ")
        };
        let external_union = if external_variants.is_empty() {
            "never".to_owned()
        } else {
            external_variants.join(" | ")
        };
        out.push_str(&format!(
            "export type {name}Input = {input_type};\n\
             export type {name}Outcome = {outcome_union};\n\
             export type {name}ExternalOutcome = {external_union};\n\
             export type {name}Binding = S.NetworkBinding<{name}Input, {name}Outcome>;\n"
        ));
    }
    Ok(())
}
