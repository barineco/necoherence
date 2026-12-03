// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use super::identifiers::{
    boolean, lower, product_field_identifier, quote, ref_name, reference_literal, upper_identifier,
    Names,
};
use super::wire::{field, flag, invalid, list, scalar_text, tag, text, Result};
use crate::renderer::RenderFailure;
use crate::skeleton::{PublicSurface, SkeletonId, SkeletonShape, SkeletonTable};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct GleamSkeletons {
    emitted_products: HashSet<usize>,
    emitted_unions: HashSet<usize>,
    pub(super) lines: Vec<String>,
}

impl GleamSkeletons {
    fn ensure_product(&mut self, skel_id: usize, arity: usize) {
        if !self.emitted_products.insert(skel_id) {
            return;
        }
        if arity == 0 {
            self.lines.push(format!(
                "fn skel_pack_product_{skel_id}(extras: List(#(String, kdl.JsonValue)), order: List(String)) -> Result(kdl.JsonValue, ValueFailure) {{ skel_pack_product([extras], order) }}"
            ));
            self.lines.push(format!(
                "fn skel_unpack_product_{skel_id}(reference: types.TypeRef, value: kdl.JsonValue, build: fn(List(#(String, kdl.JsonValue)), List(String)) -> r) -> Result(r, ValueFailure) {{ case value {{ kdl.JsonValueObj(members) -> Ok(build(members, list.map(members, fn(member) {{ member.0 }}))) _ -> representation(reference) }} }}"
            ));
            return;
        }
        let mut pack_params = Vec::with_capacity(arity * 3 + 2);
        let mut pack_body = Vec::with_capacity(arity + 1);
        let mut member_exprs = Vec::with_capacity(arity + 1);
        let mut unpack_params = Vec::with_capacity(arity * 2 + 3);
        let mut unpack_body = Vec::with_capacity(arity + 2);
        let mut key_names = Vec::with_capacity(arity);
        let mut build_arg_types = Vec::with_capacity(arity + 2);
        let mut build_args = Vec::with_capacity(arity + 2);
        unpack_params.push("reference: types.TypeRef".to_owned());
        unpack_params.push("value: kdl.JsonValue".to_owned());
        for i in 0..arity {
            pack_params.push(format!("k{i}: String"));
            pack_params.push(format!("s{i}: types.SlotValue(a{i})"));
            pack_params.push(format!(
                "p{i}: fn(a{i}) -> Result(kdl.JsonValue, ValueFailure)"
            ));
            pack_body.push(format!(
                "  use m{i} <- result.try(runtime.map_slot(s{i}, p{i}))"
            ));
            member_exprs.push(format!("runtime.slot_members(k{i}, m{i})"));
            unpack_params.push(format!("k{i}: String"));
            unpack_params.push(format!(
                "u{i}: fn(kdl.JsonValue) -> Result(a{i}, ValueFailure)"
            ));
            unpack_body.push(format!(
                "      use m{i} <- result.try(runtime.map_slot(runtime.member_slot(members, k{i}), u{i}))"
            ));
            key_names.push(format!("k{i}"));
            build_arg_types.push(format!("types.SlotValue(a{i})"));
            build_args.push(format!("m{i}"));
        }
        pack_params.push("extras: List(#(String, kdl.JsonValue))".to_owned());
        pack_params.push("order: List(String)".to_owned());
        member_exprs.push("extras".to_owned());
        pack_body.push(format!(
            "  skel_pack_product([{}], order)",
            member_exprs.join(", ")
        ));
        self.lines.push(format!(
            "fn skel_pack_product_{skel_id}({}) -> Result(kdl.JsonValue, ValueFailure) {{",
            pack_params.join(", ")
        ));
        self.lines.extend(pack_body);
        self.lines.push("}".to_owned());

        build_arg_types.push("List(#(String, kdl.JsonValue))".to_owned());
        build_arg_types.push("List(String)".to_owned());
        build_args.push("extras".to_owned());
        build_args.push("list.map(members, fn(member) { member.0 })".to_owned());
        unpack_params.push(format!("build: fn({}) -> r", build_arg_types.join(", ")));
        unpack_body.push(format!(
            "      let extras = list.filter(members, fn(member) {{ !list.contains([{}], member.0) }})",
            key_names.join(", ")
        ));
        unpack_body.push(format!("      Ok(build({}))", build_args.join(", ")));
        self.lines.push(format!(
            "fn skel_unpack_product_{skel_id}({}) -> Result(r, ValueFailure) {{",
            unpack_params.join(", ")
        ));
        self.lines.push("  case value {".to_owned());
        self.lines
            .push("    kdl.JsonValueObj(members) -> {".to_owned());
        self.lines.extend(unpack_body);
        self.lines.push("    }".to_owned());
        self.lines
            .push("    _ -> representation(reference)".to_owned());
        self.lines.push("  }".to_owned());
        self.lines.push("}".to_owned());
    }

    fn ensure_union(&mut self, skel_id: usize, internal_flags: &[bool]) {
        if !self.emitted_unions.insert(skel_id) {
            return;
        }
        let internal_indices: Vec<String> = internal_flags
            .iter()
            .enumerate()
            .filter(|&(_, flag)| *flag)
            .map(|(idx, _)| idx.to_string())
            .collect();
        let pack_body = if internal_indices.is_empty() {
            "Ok(payload)".to_owned()
        } else {
            format!(
                "case branch_index {{ {} -> runtime.tag_object(graph(context).profile, reference, payload, wire_tag) _ -> Ok(payload) }}",
                internal_indices.join(" | ")
            )
        };
        let ctx_param = if internal_indices.is_empty() {
            "_context"
        } else {
            "context"
        };
        let ref_param = if internal_indices.is_empty() {
            "_reference"
        } else {
            "reference"
        };
        let idx_param = if internal_indices.is_empty() {
            "_branch_index"
        } else {
            "branch_index"
        };
        let tag_param = if internal_indices.is_empty() {
            "_wire_tag"
        } else {
            "wire_tag"
        };
        self.lines.push(format!(
            "fn skel_pack_union_{skel_id}({ctx_param}: Context, {ref_param}: types.TypeRef, {idx_param}: Int, {tag_param}: String, payload: kdl.JsonValue) -> Result(kdl.JsonValue, ValueFailure) {{ {pack_body} }}"
        ));
        self.lines.push(format!(
            "fn skel_unpack_union_{skel_id}(context: Context, reference: types.TypeRef, value: kdl.JsonValue, selectors: List(#(String, types.BranchSelector)), on_branch: fn(Int) -> Result(r, ValueFailure)) -> Result(r, ValueFailure) {{ case runtime.select_branch(prepared(context), selectors, value) {{ Ok(index) -> on_branch(index) _ -> representation(reference) }} }}"
        ));
    }
}

struct Parts {
    payload: String,
    declarations: Vec<String>,
    functions: Vec<String>,
    wire_field: &'static str,
    wire_argument: &'static str,
}

fn child_type_expr(
    ref_value: &Value,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    surface: &PublicSurface,
) -> Result<String> {
    let id = text(ref_value, "definition_name")?;
    if surface.is_public(id) {
        return Ok(names.by_id(id)?.to_owned());
    }
    let resolved = surface.resolve_alias(id);
    if surface.is_public(resolved) {
        return Ok(names.by_id(resolved)?.to_owned());
    }
    let node = node_by_id
        .get(resolved)
        .copied()
        .ok_or_else(|| RenderFailure::UndefinedType(resolved.to_owned()))?;
    let shape = field(node, "shape")?;
    Ok(match tag(shape)? {
        "Boolean" => "Bool".to_owned(),
        "Integer" => "Int".to_owned(),
        "Decimal" | "String" => "String".to_owned(),
        "Bytes" | "RawBody" => "PreservedBytes".to_owned(),
        "Unit" => "Nil".to_owned(),
        "Unknown" | "Sealed" => "kdl.JsonValue".to_owned(),
        "Array" => {
            if surface.is_cyclic_anon(resolved) {
                format!("{}Payload", names.by_id(resolved)?)
            } else {
                let item = field(field(shape, "value")?, "item")?;
                let inner = child_type_expr(field(item, "type_ref")?, names, node_by_id, surface)?;
                if flag(item, "nullable")? {
                    format!("List(Option({inner}))")
                } else {
                    format!("List({inner})")
                }
            }
        }
        "Product" => format!("PreservedProduct({}Payload)", names.by_id(resolved)?),
        "TaggedUnion" | "Never" => format!("{}Payload", names.by_id(resolved)?),
        "Opaque" => return Err(RenderFailure::UndefinedType(resolved.to_owned())),
        _ => "kdl.JsonValue".to_owned(),
    })
}

fn integer_pack_expr(profile: &Value, domain: Option<&str>, var: &str) -> Result<String> {
    let name = match domain {
        Some(name) => name,
        None => text(profile, "default_integer_domain")?,
    };
    let binding = list(profile, "integer_domains")?
        .iter()
        .find(|binding| binding.get("name").and_then(Value::as_str) == Some(name))
        .ok_or_else(|| invalid("integer encoding"))?;
    let forms: Vec<&str> = list(binding, "forms")?
        .iter()
        .filter_map(|form| form.get("tag").and_then(Value::as_str))
        .collect();
    if forms.contains(&"Number") {
        Ok(format!("Ok(kdl.JsonValueNum({var}))"))
    } else if forms.contains(&"IntegralDecimal") {
        Ok(format!("Ok(values.integral_decimal_value({var}))"))
    } else if forms.contains(&"DecimalString") {
        Ok(format!("Ok(values.decimal_string_value({var}))"))
    } else {
        Err(invalid("integer encoding"))
    }
}

fn domain_option(domain: Option<&str>) -> String {
    match domain {
        Some(name) => format!("Some({})", quote(name)),
        None => "None".to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn pack_child_fn(
    ref_value: &Value,
    parent_ref_expr: &str,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
) -> Result<String> {
    let surface = &table.surface;
    let id = text(ref_value, "definition_name")?;
    if surface.is_public(id) {
        return Ok(format!(
            "fn(item) {{ pack_{}(context, item) }}",
            lower(names.by_id(id)?)
        ));
    }
    let resolved = surface.resolve_alias(id);
    if surface.is_public(resolved) {
        return Ok(format!(
            "fn(item) {{ pack_{}(context, item) }}",
            lower(names.by_id(resolved)?)
        ));
    }
    let node = node_by_id
        .get(resolved)
        .copied()
        .ok_or_else(|| RenderFailure::UndefinedType(resolved.to_owned()))?;
    let shape = field(node, "shape")?;
    let kind = tag(shape)?;
    let spec = shape.get("value");
    Ok(match kind {
        "Boolean" => "fn(item) { Ok(kdl.JsonValueBool(item)) }".to_owned(),
        "Integer" => {
            let domain = spec.and_then(|s| s.get("domain")).and_then(Value::as_str);
            let expr = integer_pack_expr(profile, domain, "item")?;
            format!("fn(item) {{ {expr} }}")
        }
        "Decimal" => "fn(item) { Ok(kdl.JsonValueDec(item)) }".to_owned(),
        "String" => match spec.and_then(|s| s.get("wrapper")).and_then(Value::as_str) {
            None => "fn(item) { Ok(kdl.JsonValueStr(item)) }".to_owned(),
            Some(wrapper) => format!(
                "fn(item) {{ skel_pack_str_wrap(context, {parent_ref_expr}, {}, item) }}",
                quote(wrapper)
            ),
        },
        "Bytes" | "RawBody" => format!(
            "fn(item: PreservedBytes) {{ skel_pack_bytes(context, {parent_ref_expr}, item.value, item.wire) }}"
        ),
        "Unit" => "fn(_) { Ok(kdl.JsonValueNull) }".to_owned(),
        "Unknown" => "fn(item) { Ok(item) }".to_owned(),
        "Sealed" => format!(
            "fn(item) {{ skel_pack_sealed(context, {parent_ref_expr}, {}, item) }}",
            quote(text(field(shape, "fields")?, "tag")?)
        ),
        "Array" => {
            if surface.is_cyclic_anon(resolved) {
                format!(
                    "fn(item) {{ anon_knot_pack_{}(context, item) }}",
                    lower(names.by_id(resolved)?)
                )
            } else {
                let item = field(field(shape, "value")?, "item")?;
                let nullable = flag(item, "nullable")?;
                let inner = pack_child_fn(
                    field(item, "type_ref")?,
                    parent_ref_expr,
                    names,
                    node_by_id,
                    table,
                    skeletons,
                    profile,
                )?;
                let helper = if nullable {
                    "skel_pack_nullable_array"
                } else {
                    "skel_pack_array"
                };
                format!(
                    "fn(items) {{ {helper}(context, items, fn(_c, sub) {{ {{ {inner} }}(sub) }}) }}"
                )
            }
        }
        "Never" => format!(
            "fn(_item) {{ Error(runtime.Representation({parent_ref_expr}, \"Uninhabited\")) }}"
        ),
        "Product" => {
            if surface.is_shared_or_cyclic_anon(resolved) {
                format!(
                    "fn(item) {{ anon_knot_pack_{}(context, item) }}",
                    lower(names.by_id(resolved)?)
                )
            } else {
                let child_name = names.by_id(resolved)?;
                let call = product_pack_expr(
                    resolved,
                    parent_ref_expr,
                    field(shape, "value")?,
                    "item",
                    names,
                    node_by_id,
                    table,
                    skeletons,
                    profile,
                )?;
                format!("fn(item: PreservedProduct({child_name}Payload)) {{ {call} }}")
            }
        }
        "TaggedUnion" => {
            if surface.is_shared_or_cyclic_anon(resolved) {
                format!(
                    "fn(item) {{ anon_knot_pack_{}(context, item) }}",
                    lower(names.by_id(resolved)?)
                )
            } else {
                let child_name = names.by_id(resolved)?;
                let call = union_pack_expr(
                    resolved,
                    child_name,
                    parent_ref_expr,
                    field(shape, "value")?,
                    "item",
                    names,
                    node_by_id,
                    table,
                    skeletons,
                    profile,
                )?;
                format!("fn(item: {child_name}Payload) {{ {call} }}")
            }
        }
        "Opaque" => return Err(RenderFailure::UndefinedType(resolved.to_owned())),
        _ => return Err(invalid("generated child pack")),
    })
}

#[allow(clippy::too_many_arguments)]
fn unpack_child_fn(
    ref_value: &Value,
    parent_ref_expr: &str,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
) -> Result<String> {
    let surface = &table.surface;
    let id = text(ref_value, "definition_name")?;
    if surface.is_public(id) {
        return Ok(format!(
            "fn(item) {{ unpack_{}(context, item) }}",
            lower(names.by_id(id)?)
        ));
    }
    let resolved = surface.resolve_alias(id);
    if surface.is_public(resolved) {
        return Ok(format!(
            "fn(item) {{ unpack_{}(context, item) }}",
            lower(names.by_id(resolved)?)
        ));
    }
    let node = node_by_id
        .get(resolved)
        .copied()
        .ok_or_else(|| RenderFailure::UndefinedType(resolved.to_owned()))?;
    let shape = field(node, "shape")?;
    let kind = tag(shape)?;
    let spec = shape.get("value");
    Ok(match kind {
        "Boolean" => format!("fn(item) {{ skel_unpack_bool({parent_ref_expr}, item) }}"),
        "Integer" => {
            let domain = spec.and_then(|s| s.get("domain")).and_then(Value::as_str);
            format!(
                "fn(item) {{ skel_unpack_int(context, {parent_ref_expr}, {}, item) }}",
                domain_option(domain)
            )
        }
        "Decimal" => format!("fn(item) {{ skel_unpack_dec({parent_ref_expr}, item) }}"),
        "String" => match spec.and_then(|s| s.get("wrapper")).and_then(Value::as_str) {
            None => format!("fn(item) {{ skel_unpack_str({parent_ref_expr}, item) }}"),
            Some(wrapper) => format!(
                "fn(item) {{ skel_unpack_str_wrap(context, {parent_ref_expr}, {}, item) }}",
                quote(wrapper)
            ),
        },
        "Bytes" | "RawBody" => format!(
            "fn(item) {{ result.map(skel_unpack_bytes(context, {parent_ref_expr}, item), fn(pair) {{ PreservedBytes(pair.0, pair.1) }}) }}"
        ),
        "Unit" => format!("fn(item) {{ skel_unpack_unit({parent_ref_expr}, item) }}"),
        "Unknown" | "Sealed" => "fn(item) { Ok(item) }".to_owned(),
        "Array" => {
            if surface.is_cyclic_anon(resolved) {
                format!(
                    "fn(item) {{ anon_knot_unpack_{}(context, item) }}",
                    lower(names.by_id(resolved)?)
                )
            } else {
                let item = field(field(shape, "value")?, "item")?;
                let nullable = flag(item, "nullable")?;
                let inner = unpack_child_fn(
                    field(item, "type_ref")?,
                    parent_ref_expr,
                    names,
                    node_by_id,
                    table,
                    skeletons,
                )?;
                let helper = if nullable {
                    "skel_unpack_nullable_array"
                } else {
                    "skel_unpack_array"
                };
                format!(
                    "fn(items) {{ {helper}(context, {parent_ref_expr}, items, fn(_c, sub) {{ {{ {inner} }}(sub) }}) }}"
                )
            }
        }
        "Never" => format!(
            "fn(_item) {{ Error(runtime.Representation({parent_ref_expr}, \"Uninhabited\")) }}"
        ),
        "Product" => {
            if surface.is_shared_or_cyclic_anon(resolved) {
                format!(
                    "fn(item) {{ anon_knot_unpack_{}(context, item) }}",
                    lower(names.by_id(resolved)?)
                )
            } else {
                let child_name = names.by_id(resolved)?;
                let call = product_unpack_expr(
                    resolved,
                    child_name,
                    parent_ref_expr,
                    field(shape, "value")?,
                    "item",
                    true,
                    names,
                    node_by_id,
                    table,
                    skeletons,
                )?;
                format!("fn(item) {{ {call} }}")
            }
        }
        "TaggedUnion" => {
            if surface.is_shared_or_cyclic_anon(resolved) {
                format!(
                    "fn(item) {{ anon_knot_unpack_{}(context, item) }}",
                    lower(names.by_id(resolved)?)
                )
            } else {
                let child_name = names.by_id(resolved)?;
                let call = union_unpack_expr(
                    resolved,
                    child_name,
                    parent_ref_expr,
                    field(shape, "value")?,
                    "item",
                    true,
                    names,
                    node_by_id,
                    table,
                    skeletons,
                )?;
                format!("fn(item) {{ {call} }}")
            }
        }
        "Opaque" => return Err(RenderFailure::UndefinedType(resolved.to_owned())),
        _ => return Err(invalid("generated child unpack")),
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_anon_composite(
    node: &Value,
    type_name: &str,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
) -> Result<Vec<String>> {
    let surface = &table.surface;
    let reference = field(node, "reference")?;
    let id = text(reference, "definition_name")?;
    let ref_lit = reference_literal(reference)?;
    let shape = field(node, "shape")?;
    let kind = tag(shape)?;
    let function_name = lower(type_name);
    let emit_knot = surface.is_shared_or_cyclic_anon(id);
    let mut lines = vec![String::new()];
    match kind {
        "Product" => {
            let parts = product_parts(
                id,
                type_name,
                &format!("anon_knot_pack_{function_name}"),
                &format!("anon_knot_unpack_{function_name}"),
                &ref_lit,
                field(shape, "value")?,
                names,
                node_by_id,
                table,
                skeletons,
                profile,
                true,
                emit_knot,
            )?;
            lines.extend(parts.declarations);
            lines.extend(parts.functions);
        }
        "TaggedUnion" => {
            let parts = union_parts(
                id,
                type_name,
                &format!("anon_knot_pack_{function_name}"),
                &format!("anon_knot_unpack_{function_name}"),
                &ref_lit,
                field(shape, "value")?,
                names,
                node_by_id,
                table,
                skeletons,
                profile,
                true,
                emit_knot,
            )?;
            lines.extend(parts.declarations);
            lines.extend(parts.functions);
        }
        "Array" => {
            let item = field(field(shape, "value")?, "item")?;
            let nullable = flag(item, "nullable")?;
            let item_ref = field(item, "type_ref")?;
            let inner_ty = child_type_expr(item_ref, names, node_by_id, surface)?;
            let list_ty = if nullable {
                format!("List(Option({inner_ty}))")
            } else {
                format!("List({inner_ty})")
            };
            let payload = format!("{type_name}Payload");
            lines.push(format!(
                "pub type {payload} {{ {payload}(items: {list_ty}) }}"
            ));
            if emit_knot {
                let pack_fn = pack_child_fn(
                    item_ref, &ref_lit, names, node_by_id, table, skeletons, profile,
                )?;
                let unpack_fn =
                    unpack_child_fn(item_ref, &ref_lit, names, node_by_id, table, skeletons)?;
                let pack_helper = if nullable {
                    "skel_pack_nullable_array"
                } else {
                    "skel_pack_array"
                };
                let unpack_helper = if nullable {
                    "skel_unpack_nullable_array"
                } else {
                    "skel_unpack_array"
                };
                lines.push(format!(
                    "fn anon_knot_pack_{function_name}(context: Context, value: {payload}) -> Result(kdl.JsonValue, ValueFailure) {{ {pack_helper}(context, value.items, fn(_c, item) {{ {{ {pack_fn} }}(item) }}) }}"
                ));
                lines.push(format!(
                    "fn anon_knot_unpack_{function_name}(context: Context, value: kdl.JsonValue) -> Result({payload}, ValueFailure) {{ result.map({unpack_helper}(context, {ref_lit}, value, fn(_c, item) {{ {{ {unpack_fn} }}(item) }}), {payload}) }}"
                ));
            }
        }
        "Never" => {
            let payload = format!("{type_name}Payload");
            lines.push(format!("pub type {payload} {{}}"));
        }
        _ => {}
    }
    lines.push(String::new());
    Ok(lines)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_public_type(
    node: &Value,
    type_name: &str,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
) -> Result<Vec<String>> {
    let surface = &table.surface;
    let reference = field(node, "reference")?;
    let id = text(reference, "definition_name")?;
    let raw_shape = field(node, "shape")?;
    let function_name = lower(type_name);
    let reference_name = ref_name(type_name);
    let effective_id = surface.resolve_alias(id);
    let effective_shape = if tag(raw_shape)? == "Alias" {
        if surface.is_public(effective_id) && effective_id != id {
            let child = names.by_id(effective_id)?;
            let child_fn = lower(child);
            let mut lines = vec![String::new()];
            lines.extend(common(type_name, &function_name, child, "", "", reference)?);
            lines.push(format!(
                "fn pack_{function_name}(context: Context, value: {type_name}) -> Result(kdl.JsonValue, ValueFailure) {{ pack_{child_fn}(context, value.value) }}"
            ));
            lines.push(format!(
                "fn unpack_{function_name}(context: Context, value: kdl.JsonValue) -> Result({type_name}, ValueFailure) {{ result.map(unpack_{child_fn}(context, value), {type_name}) }}"
            ));
            lines.push(String::new());
            return Ok(lines);
        }
        let target_node = node_by_id
            .get(effective_id)
            .copied()
            .ok_or_else(|| RenderFailure::UndefinedType(effective_id.to_owned()))?;
        field(target_node, "shape")?
    } else {
        raw_shape
    };
    let kind = tag(effective_shape)?;
    let parts = match kind {
        "Product" => product_parts(
            effective_id,
            type_name,
            &format!("pack_{function_name}"),
            &format!("unpack_{function_name}"),
            &reference_name,
            field(effective_shape, "value")?,
            names,
            node_by_id,
            table,
            skeletons,
            profile,
            false,
            true,
        )?,
        "Array" => array_parts(
            type_name,
            &function_name,
            &reference_name,
            field(effective_shape, "value")?,
            names,
            node_by_id,
            table,
            skeletons,
            profile,
        )?,
        "TaggedUnion" => union_parts(
            effective_id,
            type_name,
            &format!("pack_{function_name}"),
            &format!("unpack_{function_name}"),
            &reference_name,
            field(effective_shape, "value")?,
            names,
            node_by_id,
            table,
            skeletons,
            profile,
            false,
            true,
        )?,
        "Never" => never_parts(type_name, &function_name, &reference_name),
        "Sealed" => sealed_parts(
            type_name,
            &function_name,
            &reference_name,
            text(field(effective_shape, "fields")?, "tag")?,
        ),
        "Opaque" => return Err(RenderFailure::UndefinedType(id.to_owned())),
        _ => scalar_parts(
            type_name,
            &function_name,
            &reference_name,
            effective_shape,
            profile,
        )?,
    };
    let mut lines = vec![String::new()];
    lines.extend(parts.declarations);
    lines.extend(common(
        type_name,
        &function_name,
        &parts.payload,
        parts.wire_field,
        parts.wire_argument,
        reference,
    )?);
    lines.extend(parts.functions);
    if let Some(literal) = default_literal(effective_shape)? {
        lines.push(format!(
            "pub fn default_{function_name}(context: Context) -> Result({type_name}, ValueFailure) {{ new_{function_name}(context, {literal}) }}"
        ));
    }
    lines.push(String::new());
    Ok(lines)
}

fn common(
    type_name: &str,
    function_name: &str,
    payload: &str,
    wire_field: &str,
    wire_argument: &str,
    reference: &Value,
) -> Result<Vec<String>> {
    let reference_name = ref_name(type_name);
    Ok(vec![
        format!(
            "pub const {reference_name}: types.TypeRef = {}",
            reference_literal(reference)?
        ),
        format!(
            "pub opaque type {type_name} {{ {type_name}(value: {payload}{wire_field}) }}"
        ),
        format!(
            "pub fn value_{function_name}(value: {type_name}) -> {payload} {{ value.value }}"
        ),
        format!(
            "pub fn new_{function_name}(context: Context, value: {payload}) -> Result({type_name}, ValueFailure) {{ shell_new(context, {reference_name}, pack_{function_name}, {type_name}(value{wire_argument})) }}"
        ),
        format!(
            "pub fn from_value_{function_name}(context: Context, value: kdl.JsonValue) -> Result({type_name}, ValueFailure) {{ shell_from_value(context, {reference_name}, unpack_{function_name}, value) }}"
        ),
        format!(
            "pub fn to_value_{function_name}(context: Context, value: {type_name}) -> Result(kdl.JsonValue, ValueFailure) {{ shell_to_value(context, {reference_name}, pack_{function_name}, value) }}"
        ),
        format!(
            "pub fn decode_{function_name}(context: Context, wire: String) -> Result({type_name}, ValueFailure) {{ shell_decode(context, {reference_name}, unpack_{function_name}, wire) }}"
        ),
        format!(
            "pub fn encode_{function_name}(context: Context, value: {type_name}) -> Result(String, ValueFailure) {{ shell_encode(context, {reference_name}, pack_{function_name}, value) }}"
        ),
        format!(
            "pub fn with_defaults_{function_name}(context: Context, wire: String) -> Result({type_name}, ValueFailure) {{ shell_with_defaults(context, {reference_name}, unpack_{function_name}, wire) }}"
        ),
    ])
}

pub(super) fn default_literal(shape: &Value) -> Result<Option<String>> {
    let kind = tag(shape)?;
    if !matches!(kind, "Boolean" | "Integer" | "String") {
        return Ok(None);
    }
    let default = shape
        .get("value")
        .and_then(|spec| spec.get("default_value"))
        .filter(|value| !value.is_null());
    Ok(match (kind, default) {
        ("Boolean", Some(Value::Bool(value))) => Some(boolean(*value).to_owned()),
        ("Integer", Some(value)) => Some(scalar_text(value)?),
        ("String", Some(Value::String(value))) => Some(quote(value)),
        _ => None,
    })
}

fn scalar_parts(
    type_name: &str,
    function_name: &str,
    reference: &str,
    shape: &Value,
    profile: &Value,
) -> Result<Parts> {
    let kind = tag(shape)?;
    let spec = shape.get("value");
    let domain = spec
        .and_then(|spec| spec.get("domain"))
        .and_then(Value::as_str);
    let wrapper = spec
        .and_then(|spec| spec.get("wrapper"))
        .and_then(Value::as_str);
    let (payload, encoded, decoded, wire_field, wire_argument) = match kind {
        "Boolean" => (
            "Bool",
            "Ok(kdl.JsonValueBool(value.value))".to_owned(),
            format!("result.map(skel_unpack_bool({reference}, value), {type_name})"),
            "",
            "",
        ),
        "Integer" => (
            "Int",
            integer_pack_expr(profile, domain, "value.value")?,
            format!(
                "result.map(skel_unpack_int(context, {reference}, {}, value), {type_name})",
                domain_option(domain)
            ),
            "",
            "",
        ),
        "Decimal" => (
            "String",
            "Ok(kdl.JsonValueDec(value.value))".to_owned(),
            format!("result.map(skel_unpack_dec({reference}, value), {type_name})"),
            "",
            "",
        ),
        "String" => match wrapper {
            None => (
                "String",
                "Ok(kdl.JsonValueStr(value.value))".to_owned(),
                format!("result.map(skel_unpack_str({reference}, value), {type_name})"),
                "",
                "",
            ),
            Some(wrapper) => (
                "String",
                format!(
                    "skel_pack_str_wrap(context, {reference}, {}, value.value)",
                    quote(wrapper)
                ),
                format!(
                    "result.map(skel_unpack_str_wrap(context, {reference}, {}, value), {type_name})",
                    quote(wrapper)
                ),
                "",
                "",
            ),
        },
        "Bytes" | "RawBody" => (
            "List(Int)",
            format!("skel_pack_bytes(context, {reference}, value.value, value.wire)"),
            format!(
                "result.map(skel_unpack_bytes(context, {reference}, value), fn(pair) {{ {type_name}(pair.0, pair.1) }})"
            ),
            ", wire: Option(String)",
            ", None",
        ),
        "Unit" => (
            "Nil",
            "Ok(kdl.JsonValueNull)".to_owned(),
            format!("result.map(skel_unpack_unit({reference}, value), {type_name})"),
            "",
            "",
        ),
        "Unknown" => (
            "kdl.JsonValue",
            "Ok(value.value)".to_owned(),
            format!("Ok({type_name}(value))"),
            "",
            "",
        ),
        _ => return Err(invalid("generated scalar shape")),
    };
    Ok(Parts {
        payload: payload.to_owned(),
        declarations: Vec::new(),
        functions: vec![
            format!(
                "fn pack_{function_name}(context: Context, value: {type_name}) -> Result(kdl.JsonValue, ValueFailure) {{ {encoded} }}"
            ),
            format!(
                "fn unpack_{function_name}(context: Context, value: kdl.JsonValue) -> Result({type_name}, ValueFailure) {{ {decoded} }}"
            ),
        ],
        wire_field,
        wire_argument,
    })
}

fn never_parts(type_name: &str, function_name: &str, reference: &str) -> Parts {
    let payload = format!("{type_name}Payload");
    Parts {
        payload: payload.clone(),
        declarations: vec![format!("pub type {payload} {{}}")],
        functions: vec![
            format!(
                "fn pack_{function_name}(_context: Context, _value: {type_name}) -> Result(kdl.JsonValue, ValueFailure) {{ Error(runtime.Representation({reference}, \"Uninhabited\")) }}"
            ),
            format!(
                "fn unpack_{function_name}(_context: Context, _value: kdl.JsonValue) -> Result({type_name}, ValueFailure) {{ Error(runtime.Representation({reference}, \"Uninhabited\")) }}"
            ),
        ],
        wire_field: "",
        wire_argument: "",
    }
}

fn sealed_parts(type_name: &str, function_name: &str, reference: &str, form_tag: &str) -> Parts {
    Parts {
        payload: "kdl.JsonValue".to_owned(),
        declarations: Vec::new(),
        functions: vec![
            format!(
                "fn pack_{function_name}(context: Context, value: {type_name}) -> Result(kdl.JsonValue, ValueFailure) {{ skel_pack_sealed(context, {reference}, {}, value.value) }}",
                quote(form_tag)
            ),
            format!(
                "fn unpack_{function_name}(_context: Context, value: kdl.JsonValue) -> Result({type_name}, ValueFailure) {{ Ok({type_name}(value)) }}"
            ),
        ],
        wire_field: "",
        wire_argument: "",
    }
}

#[allow(clippy::too_many_arguments)]
fn product_pack_expr(
    node_id: &str,
    reference: &str,
    spec: &Value,
    value_var: &str,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
) -> Result<String> {
    let skel_id = table
        .node_skeleton(node_id)
        .ok_or_else(|| invalid("missing product skeleton"))?
        .0;
    let fields = list(spec, "fields")?;
    skeletons.ensure_product(skel_id, fields.len());
    let mut args = Vec::with_capacity(fields.len() * 3 + 2);
    for member in fields {
        let wire = text(member, "wire_name")?;
        let variable = product_field_identifier(wire);
        let child_ref = field(field(member, "slot")?, "type_ref")?;
        let pack_fn = pack_child_fn(
            child_ref, reference, names, node_by_id, table, skeletons, profile,
        )?;
        args.push(quote(wire));
        args.push(format!("{value_var}.value.{variable}"));
        args.push(pack_fn);
    }
    args.push(format!("{value_var}.value.extras"));
    args.push(format!("{value_var}.member_order"));
    Ok(format!("skel_pack_product_{skel_id}({})", args.join(", ")))
}

#[allow(clippy::too_many_arguments)]
fn product_unpack_expr(
    node_id: &str,
    type_name: &str,
    reference: &str,
    spec: &Value,
    value_var: &str,
    anonymous: bool,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
) -> Result<String> {
    let skel_id = table
        .node_skeleton(node_id)
        .ok_or_else(|| invalid("missing product skeleton"))?
        .0;
    let fields = list(spec, "fields")?;
    skeletons.ensure_product(skel_id, fields.len());
    let payload = format!("{type_name}Payload");
    let wrapper_ctor = if anonymous {
        "PreservedProduct"
    } else {
        type_name
    };
    let mut args = Vec::with_capacity(fields.len() * 2 + 3);
    args.push(reference.to_owned());
    args.push(value_var.to_owned());
    let mut lambda_params = Vec::with_capacity(fields.len() + 2);
    let mut ctor_args = Vec::with_capacity(fields.len() + 1);
    for (idx, member) in fields.iter().enumerate() {
        let wire = text(member, "wire_name")?;
        let child_ref = field(field(member, "slot")?, "type_ref")?;
        let unpack_fn = unpack_child_fn(child_ref, reference, names, node_by_id, table, skeletons)?;
        args.push(quote(wire));
        args.push(unpack_fn);
        lambda_params.push(format!("f{idx}"));
        ctor_args.push(format!("f{idx}"));
    }
    lambda_params.push("extras".to_owned());
    lambda_params.push("order".to_owned());
    ctor_args.push("extras".to_owned());
    args.push(format!(
        "fn({}) {{ {wrapper_ctor}({payload}({}), order) }}",
        lambda_params.join(", "),
        ctor_args.join(", ")
    ));
    Ok(format!(
        "skel_unpack_product_{skel_id}({})",
        args.join(", ")
    ))
}

#[allow(clippy::too_many_arguments)]
fn product_parts(
    node_id: &str,
    type_name: &str,
    pack_fn_name: &str,
    unpack_fn_name: &str,
    reference: &str,
    spec: &Value,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
    anonymous: bool,
    emit_functions: bool,
) -> Result<Parts> {
    let surface = &table.surface;
    let fields = list(spec, "fields")?
        .iter()
        .map(|member| {
            let slot = field(member, "slot")?;
            let child_ref = field(slot, "type_ref")?;
            let child_ty = child_type_expr(child_ref, names, node_by_id, surface)?;
            Ok((
                product_field_identifier(text(member, "wire_name")?),
                child_ty,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let payload = format!("{type_name}Payload");
    let wrapper_type = if anonymous {
        format!("PreservedProduct({payload})")
    } else {
        type_name.to_owned()
    };
    let mut slots: Vec<String> = fields
        .iter()
        .map(|(variable, child_ty)| format!("{variable}: types.SlotValue({child_ty})"))
        .collect();
    slots.push("extras: List(#(String, kdl.JsonValue))".to_owned());
    let declaration = vec![
        format!("pub type {payload} {{"),
        format!("  {payload}({})", slots.join(", ")),
        "}".to_owned(),
    ];
    let functions = if emit_functions {
        let pack_expr = product_pack_expr(
            node_id, reference, spec, "value", names, node_by_id, table, skeletons, profile,
        )?;
        let unpack_expr = product_unpack_expr(
            node_id, type_name, reference, spec, "value", anonymous, names, node_by_id, table,
            skeletons,
        )?;
        vec![
            format!(
                "fn {pack_fn_name}(context: Context, value: {wrapper_type}) -> Result(kdl.JsonValue, ValueFailure) {{ {pack_expr} }}"
            ),
            format!(
                "fn {unpack_fn_name}(context: Context, value: kdl.JsonValue) -> Result({wrapper_type}, ValueFailure) {{ {unpack_expr} }}"
            ),
        ]
    } else {
        Vec::new()
    };
    Ok(Parts {
        payload,
        declarations: declaration,
        functions,
        wire_field: ", member_order: List(String)",
        wire_argument: ", []",
    })
}

#[allow(clippy::too_many_arguments)]
fn array_parts(
    type_name: &str,
    function_name: &str,
    reference: &str,
    spec: &Value,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
) -> Result<Parts> {
    let item = field(spec, "item")?;
    let item_ref = field(item, "type_ref")?;
    let child_ty = child_type_expr(item_ref, names, node_by_id, &table.surface)?;
    let nullable = flag(item, "nullable")?;
    let pack_fn = pack_child_fn(
        item_ref, reference, names, node_by_id, table, skeletons, profile,
    )?;
    let unpack_fn = unpack_child_fn(item_ref, reference, names, node_by_id, table, skeletons)?;
    let (payload, pack_helper, unpack_helper) = if nullable {
        (
            format!("List(Option({child_ty}))"),
            "skel_pack_nullable_array",
            "skel_unpack_nullable_array",
        )
    } else {
        (
            format!("List({child_ty})"),
            "skel_pack_array",
            "skel_unpack_array",
        )
    };
    Ok(Parts {
        payload,
        declarations: Vec::new(),
        functions: vec![
            format!(
                "fn pack_{function_name}(context: Context, value: {type_name}) -> Result(kdl.JsonValue, ValueFailure) {{ {pack_helper}(context, value.value, fn(_c, item) {{ {{ {pack_fn} }}(item) }}) }}"
            ),
            format!(
                "fn unpack_{function_name}(context: Context, value: kdl.JsonValue) -> Result({type_name}, ValueFailure) {{ result.map({unpack_helper}(context, {reference}, value, fn(_c, item) {{ {{ {unpack_fn} }}(item) }}), {type_name}) }}"
            ),
        ],
        wire_field: "",
        wire_argument: "",
    })
}

fn value_kind_literal(kind: &str) -> Result<&'static str> {
    Ok(match kind {
        "Null" => "types.NullKind",
        "Boolean" => "types.BooleanKind",
        "Number" => "types.NumberKind",
        "String" => "types.StringKind",
        "Array" => "types.ArrayKind",
        "Object" => "types.ObjectKind",
        _ => return Err(invalid("generated value kind")),
    })
}

fn kind_name(value: &Value) -> Result<&str> {
    match value {
        Value::String(name) => Ok(name),
        _ => tag(value),
    }
}

fn selector_literal(selector: &Value) -> Result<String> {
    Ok(match tag(selector)? {
        "InternalTag" => "types.InternalTag".to_owned(),
        "Otherwise" => "types.Otherwise".to_owned(),
        "Kind" => format!(
            "types.Kind({})",
            value_kind_literal(kind_name(field(selector, "value")?)?)?
        ),
        "MemberShape" => {
            let entries = list(selector, "value")?
                .iter()
                .map(|check| {
                    let test = field(check, "test")?;
                    let test_literal = match tag(test)? {
                        "Absent" => "types.AbsentMember".to_owned(),
                        "Format" => format!("types.FormatMember({})", quote(text(test, "value")?)),
                        _ => return Err(invalid("generated member test")),
                    };
                    Ok(format!("#({}, {test_literal})", quote(text(check, "key")?)))
                })
                .collect::<Result<Vec<_>>>()?;
            format!("types.MemberShape([{}])", entries.join(", "))
        }
        _ => return Err(invalid("generated branch selector")),
    })
}

#[allow(clippy::too_many_arguments)]
fn union_pack_expr(
    node_id: &str,
    type_name: &str,
    reference: &str,
    spec: &Value,
    target_expr: &str,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
) -> Result<String> {
    let skel_id = table
        .node_skeleton(node_id)
        .ok_or_else(|| invalid("missing union skeleton"))?
        .0;
    let branches = list(spec, "branches")?;
    if branches.is_empty() {
        return Ok(format!(
            "Error(runtime.Representation({reference}, \"Uninhabited\"))"
        ));
    }
    let internal_flags: Vec<bool> = match table.shape(SkeletonId(skel_id)) {
        Some(SkeletonShape::TaggedUnion {
            branches: skel_branches,
        }) => skel_branches.iter().map(|b| b.internal_tag).collect(),
        _ => return Err(invalid("union skeleton mismatch")),
    };
    skeletons.ensure_union(skel_id, &internal_flags);
    let mut arms = Vec::with_capacity(branches.len());
    for (index, branch) in branches.iter().enumerate() {
        let target = field(branch, "target")?;
        let variant = upper_identifier(text(branch, "wire_tag")?, "Variant");
        let pack_fn = pack_child_fn(
            target, reference, names, node_by_id, table, skeletons, profile,
        )?;
        arms.push(format!(
            "{type_name}{variant}(item) -> {{ use payload <- result.try({{ {pack_fn} }}(item)) skel_pack_union_{skel_id}(context, {reference}, {index}, {}, payload) }}",
            quote(text(branch, "wire_tag")?)
        ));
    }
    Ok(format!("case {target_expr} {{ {} }}", arms.join(" ")))
}

#[allow(clippy::too_many_arguments)]
fn union_unpack_expr(
    node_id: &str,
    type_name: &str,
    reference: &str,
    spec: &Value,
    value_var: &str,
    anonymous: bool,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
) -> Result<String> {
    let skel_id = table
        .node_skeleton(node_id)
        .ok_or_else(|| invalid("missing union skeleton"))?
        .0;
    let branches = list(spec, "branches")?;
    if branches.is_empty() {
        return Ok(format!(
            "Error(runtime.Representation({reference}, \"Uninhabited\"))"
        ));
    }
    let internal_flags: Vec<bool> = match table.shape(SkeletonId(skel_id)) {
        Some(SkeletonShape::TaggedUnion {
            branches: skel_branches,
        }) => skel_branches.iter().map(|b| b.internal_tag).collect(),
        _ => return Err(invalid("union skeleton mismatch")),
    };
    skeletons.ensure_union(skel_id, &internal_flags);
    let selectors = branches
        .iter()
        .map(|branch| {
            Ok(format!(
                "#({}, {})",
                quote(text(branch, "wire_tag")?),
                selector_literal(field(branch, "selector")?)?
            ))
        })
        .collect::<Result<Vec<_>>>()?
        .join(", ");
    let mut arms = Vec::with_capacity(branches.len() + 1);
    for (index, branch) in branches.iter().enumerate() {
        let target = field(branch, "target")?;
        let variant = upper_identifier(text(branch, "wire_tag")?, "Variant");
        let unpack_fn = unpack_child_fn(target, reference, names, node_by_id, table, skeletons)?;
        let wrapped = if anonymous {
            format!("{type_name}{variant}(child)")
        } else {
            format!("{type_name}({type_name}{variant}(child))")
        };
        arms.push(format!(
            "{index} -> result.map({{ {unpack_fn} }}({value_var}), fn(child) {{ {wrapped} }})"
        ));
    }
    arms.push(format!("_ -> representation({reference})"));
    Ok(format!(
        "skel_unpack_union_{skel_id}(context, {reference}, {value_var}, [{selectors}], fn(index) {{ case index {{ {} }} }})",
        arms.join(" ")
    ))
}

#[allow(clippy::too_many_arguments)]
fn union_parts(
    node_id: &str,
    type_name: &str,
    pack_fn_name: &str,
    unpack_fn_name: &str,
    reference: &str,
    spec: &Value,
    names: &Names,
    node_by_id: &HashMap<&str, &Value>,
    table: &SkeletonTable,
    skeletons: &mut GleamSkeletons,
    profile: &Value,
    anonymous: bool,
    emit_functions: bool,
) -> Result<Parts> {
    let surface = &table.surface;
    let branches = list(spec, "branches")?
        .iter()
        .map(|branch| {
            let target = field(branch, "target")?;
            let child_ty = child_type_expr(target, names, node_by_id, surface)?;
            Ok((
                upper_identifier(text(branch, "wire_tag")?, "Variant"),
                child_ty,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let payload = format!("{type_name}Payload");
    let wrapper_type = if anonymous {
        payload.clone()
    } else {
        type_name.to_owned()
    };
    if branches.is_empty() {
        let functions = if emit_functions {
            vec![
                format!(
                    "fn {pack_fn_name}(_context: Context, _value: {wrapper_type}) -> Result(kdl.JsonValue, ValueFailure) {{ Error(runtime.Representation({reference}, \"Uninhabited\")) }}"
                ),
                format!(
                    "fn {unpack_fn_name}(_context: Context, _value: kdl.JsonValue) -> Result({wrapper_type}, ValueFailure) {{ Error(runtime.Representation({reference}, \"Uninhabited\")) }}"
                ),
            ]
        } else {
            Vec::new()
        };
        return Ok(Parts {
            payload: payload.clone(),
            declarations: vec![format!("pub type {payload} {{}}")],
            functions,
            wire_field: "",
            wire_argument: "",
        });
    }
    let mut declaration = vec![format!("pub type {payload} {{")];
    for (variant, child_ty) in &branches {
        declaration.push(format!("  {type_name}{variant}(value: {child_ty})"));
    }
    declaration.push("}".to_owned());
    let functions = if emit_functions {
        let match_target = if anonymous { "value" } else { "value.value" };
        let pack_expr = union_pack_expr(
            node_id,
            type_name,
            reference,
            spec,
            match_target,
            names,
            node_by_id,
            table,
            skeletons,
            profile,
        )?;
        let unpack_expr = union_unpack_expr(
            node_id, type_name, reference, spec, "value", anonymous, names, node_by_id, table,
            skeletons,
        )?;
        vec![
            format!(
                "fn {pack_fn_name}(context: Context, value: {wrapper_type}) -> Result(kdl.JsonValue, ValueFailure) {{ {pack_expr} }}"
            ),
            format!(
                "fn {unpack_fn_name}(context: Context, value: kdl.JsonValue) -> Result({wrapper_type}, ValueFailure) {{ {unpack_expr} }}"
            ),
        ]
    } else {
        Vec::new()
    };
    Ok(Parts {
        payload,
        declarations: declaration,
        functions,
        wire_field: "",
        wire_argument: "",
    })
}
