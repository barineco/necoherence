// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

mod composition;
mod syntax;

use super::{check_meaning, generated_header_lines, RenderFailure};
use necoherence::semantic_exchange::encode_type_signatures;
use necoherence::signature_admission::CheckedSignatureGeneration;
use serde_json::Value;
use std::collections::HashMap;
use syntax::{
    dict_literal, digest, field_attributes, identifier, qualified, text_literal, tuple_literal,
};

pub(super) type Result<T> = std::result::Result<T, RenderFailure>;

static NULL: Value = Value::Null;

pub(super) fn invalid(message: &str) -> RenderFailure {
    RenderFailure::InvalidCheckedPlan(message.into())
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

pub(super) fn payload(value: &Value) -> &Value {
    value
        .get("value")
        .or_else(|| value.get("fields"))
        .unwrap_or(&NULL)
}

pub(super) fn required(contract: &Value) -> Result<bool> {
    flag(contract, "required")
}

pub(super) fn nullable(contract: &Value) -> Result<bool> {
    flag(contract, "nullable")
}

pub(super) fn type_id(contract: &Value) -> Result<&str> {
    text(contract, "type_id")
}

fn render_generation_failure(
    failure: necoherence::semantic_exchange::GenerationFailure,
) -> RenderFailure {
    RenderFailure::Generation(Box::new(failure))
}

pub(super) struct StubEmitter<'a> {
    pub(super) library: &'a Value,
    pub(super) table: crate::skeleton::SkeletonTable,
    pub(super) scope: &'a crate::materialization::MaterializationScope,
    pub(super) names: HashMap<String, String>,
    pub(super) shapes: HashMap<String, &'a Value>,
    pub(super) sealed_forms: HashMap<String, &'a Value>,
    pub(super) public_order: Vec<String>,
    pub(super) lines: Vec<String>,
}

impl<'a> StubEmitter<'a> {
    fn new(
        library: &'a Value,
        table: crate::skeleton::SkeletonTable,
        scope: &'a crate::materialization::MaterializationScope,
    ) -> Result<Self> {
        let mut names = HashMap::new();
        let mut shapes = HashMap::new();
        let mut public_order = Vec::new();
        for node in list(library, "nodes")? {
            let id = text(node, "id")?.to_owned();
            names.insert(id.clone(), qualified(&id));
            shapes.insert(id.clone(), field(node, "shape")?);
            if table.surface.is_public(&id) {
                public_order.push(id);
            }
        }
        let profile = field(library, "profile")?;
        let mut sealed_forms = HashMap::new();
        if let Some(forms) = profile
            .get("tag")
            .and_then(|t| t.get("sealed"))
            .and_then(Value::as_array)
        {
            for form in forms {
                sealed_forms.insert(text(form, "tag")?.to_owned(), form);
            }
        }
        Ok(Self {
            library,
            table,
            scope,
            names,
            shapes,
            sealed_forms,
            public_order,
            lines: Vec::new(),
        })
    }

    pub(super) fn push(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    pub(super) fn name(&self, id: &str) -> Result<&str> {
        self.names
            .get(id)
            .map(String::as_str)
            .ok_or_else(|| invalid("generated type name"))
    }

    pub(super) fn should_emit_type(&self, id: &str, kind: &str) -> bool {
        if self.table.surface.is_public(id) {
            return true;
        }
        match kind {
            "Product" | "TaggedUnion" | "Never" => {
                self.table.surface.is_referenced_anon_composite(id)
            }
            "Sealed" => self.table.surface.is_referenced_anon_sealed(id),
            "Array" => self.table.surface.is_shared_or_cyclic_anon(id),
            _ => false,
        }
    }

    pub(super) fn type_expr(&self, id: &str) -> Result<String> {
        let resolved = self.table.surface.resolve_alias(id);
        let shape = self
            .shapes
            .get(resolved)
            .copied()
            .ok_or_else(|| RenderFailure::UndefinedType(resolved.to_owned()))?;
        let kind = tag(shape)?;
        if self.should_emit_type(resolved, kind) {
            return Ok(self.name(resolved)?.to_owned());
        }
        let spec = payload(shape);
        Ok(match kind {
            "Boolean" => "_b.bool".to_owned(),
            "Integer" => "_b.int".to_owned(),
            "Decimal" => "_values.DecimalLiteral".to_owned(),
            "String" => "_b.str".to_owned(),
            "Bytes" | "RawBody" => "_b.bytes".to_owned(),
            "Unit" => "None".to_owned(),
            "Never" => "_values.Uninhabited".to_owned(),
            "Unknown" => "Any".to_owned(),
            "Array" => {
                let item = field(spec, "item")?;
                let inner = self.type_expr(type_id(item)?)?;
                if nullable(item)? {
                    format!("_b.list[{inner} | None]")
                } else {
                    format!("_b.list[{inner}]")
                }
            }
            _ => "Any".to_owned(),
        })
    }

    pub(super) fn slot_type(&self, contract: &Value) -> Result<String> {
        let base = self.type_expr(type_id(contract)?)?;
        let with_null = if nullable(contract)? {
            format!("{base} | None")
        } else {
            base
        };
        if required(contract)? {
            Ok(with_null)
        } else {
            Ok(format!("{with_null} | _values.Absent"))
        }
    }

    fn emit_types(&mut self) -> Result<()> {
        let nodes: Vec<(String, &Value)> = list(self.library, "nodes")?
            .iter()
            .map(|n| Ok((text(n, "id")?.to_owned(), field(n, "shape")?)))
            .collect::<Result<Vec<_>>>()?;

        for (id, shape) in &nodes {
            let kind = tag(shape)?;
            if !self.should_emit_type(id, kind) {
                continue;
            }
            let type_name = self.name(id)?.to_owned();
            let spec = payload(shape);
            match kind {
                "Product" => {
                    let raw_fields = list(spec, "fields")?;
                    let wire_names: Vec<&str> = raw_fields
                        .iter()
                        .map(|f| text(f, "wire_name"))
                        .collect::<Result<Vec<_>>>()?;
                    let mapped = field_attributes(&wire_names);
                    self.push(format!("class {type_name}(Protocol):"));
                    self.push("    @property");
                    self.push("    def type_id(self) -> _b.str: ...");
                    self.push("    @property");
                    self.push("    def order(self) -> _b.tuple[_b.str, ...]: ...");
                    for (i, (_, attr)) in mapped.iter().enumerate() {
                        let slot = field(
                            raw_fields.get(i).ok_or_else(|| invalid("product field"))?,
                            "slot",
                        )?;
                        let base = self.type_expr(type_id(slot)?)?;
                        let ty = if required(slot)? && !nullable(slot)? {
                            base
                        } else {
                            format!("{base} | None")
                        };
                        self.push("    @property");
                        self.push(format!("    def {attr}(self) -> {ty}: ..."));
                    }
                    let extras = field(spec, "extras")?;
                    if tag(extras)? == "Allow" {
                        let extra_val = field(payload(extras), "value")?;
                        let extra_ty = self.type_expr(type_id(extra_val)?)?;
                        let full = if nullable(extra_val)? {
                            format!("{extra_ty} | None")
                        } else {
                            extra_ty
                        };
                        self.push("    @property");
                        self.push(format!(
                            "    def extras(self) -> _b.tuple[_b.tuple[_b.str, {full}], ...]: ..."
                        ));
                    }
                    self.push("");
                }
                "Sealed" => {
                    let form_tag = text(spec, "tag")?;
                    let form = self
                        .sealed_forms
                        .get(form_tag)
                        .copied()
                        .ok_or_else(|| invalid("sealed form"))?;
                    let raw_fields = list(form, "fields")?;
                    let wire_names: Vec<&str> = raw_fields
                        .iter()
                        .map(|f| text(f, "key"))
                        .collect::<Result<Vec<_>>>()?;
                    let mapped = field_attributes(&wire_names);
                    self.push(format!("class {type_name}(Protocol):"));
                    self.push("    @property");
                    self.push("    def type_id(self) -> _b.str: ...");
                    self.push("    @property");
                    self.push("    def order(self) -> _b.tuple[_b.str, ...]: ...");
                    for (i, (_, attr)) in mapped.iter().enumerate() {
                        let f = raw_fields.get(i).ok_or_else(|| invalid("sealed field"))?;
                        let leaf = tag(field(f, "leaf")?)?;
                        let base = if leaf == "Integer" {
                            "_b.int"
                        } else {
                            "_b.str"
                        };
                        let ty = if flag(f, "required")? {
                            base.to_owned()
                        } else {
                            format!("{base} | None")
                        };
                        self.push("    @property");
                        self.push(format!("    def {attr}(self) -> {ty}: ..."));
                    }
                    if tag(field(form, "extras")?)? == "Any" {
                        self.push("    @property");
                        self.push(
                            "    def extras(self) -> _b.tuple[_b.tuple[_b.str, Any], ...]: ...",
                        );
                    }
                    self.push("");
                }
                "TaggedUnion" => {
                    let branches = list(spec, "branches")?;
                    if branches.is_empty() {
                        self.push(format!("{type_name}: TypeAlias = _values.Uninhabited"));
                    } else {
                        let mut variants = Vec::with_capacity(branches.len());
                        for (k, branch) in branches.iter().enumerate() {
                            let vname = format!("{type_name}Variant{k}");
                            let wtag = text(branch, "wire_tag")?;
                            let bty = self.type_expr(text(branch, "target")?)?;
                            self.push(format!("class {vname}(Protocol):"));
                            self.push("    @property");
                            self.push("    def type_id(self) -> str: ...");
                            self.push("    @property");
                            self.push(format!(
                                "    def branch(self) -> Literal[{}]: ...",
                                text_literal(wtag)
                            ));
                            self.push("    @property");
                            self.push(format!("    def value(self) -> {bty}: ..."));
                            self.push("");
                            variants.push(vname);
                        }
                        self.push(format!("{type_name}: TypeAlias = {}", variants.join(" | ")));
                    }
                    self.push("");
                }
                "Alias" => {
                    let target = text(spec, "target")?;
                    let resolved = self.table.surface.resolve_alias(target);
                    let expr = if resolved == id {
                        "Any".to_owned()
                    } else {
                        self.type_expr(resolved)?
                    };
                    self.push(format!("{type_name}: TypeAlias = {expr}"));
                    self.push("");
                }
                "Boolean" => {
                    self.push(format!("{type_name}: TypeAlias = bool"));
                    self.push("");
                }
                "Integer" => {
                    self.push(format!("{type_name}: TypeAlias = int"));
                    self.push("");
                }
                "Decimal" => {
                    self.push(format!("{type_name}: TypeAlias = _values.DecimalLiteral"));
                    self.push("");
                }
                "String" => {
                    self.push(format!("{type_name}: TypeAlias = str"));
                    self.push("");
                }
                "Bytes" | "RawBody" => {
                    self.push(format!("{type_name}: TypeAlias = bytes"));
                    self.push("");
                }
                "Unit" => {
                    self.push(format!("{type_name}: TypeAlias = None"));
                    self.push("");
                }
                "Never" => {
                    self.push(format!("{type_name}: TypeAlias = _values.Uninhabited"));
                    self.push("");
                }
                "Array" => {
                    let item = field(spec, "item")?;
                    let inner = self.type_expr(type_id(item)?)?;
                    let ty = if nullable(item)? {
                        format!("list[{inner} | None]")
                    } else {
                        format!("list[{inner}]")
                    };
                    self.push(format!("{type_name}: TypeAlias = {ty}"));
                    self.push("");
                }
                _ => {
                    self.push(format!("{type_name}: TypeAlias = Any"));
                    self.push("");
                }
            }
        }
        Ok(())
    }

    fn emit_operations(&mut self) -> Result<()> {
        for defn in list(self.library, "definitions")? {
            let id = text(defn, "id")?;
            if !self.scope.is_definition_materialized(id) {
                continue;
            }
            let shape = field(defn, "shape")?;
            if tag(shape)? != "Operation" {
                continue;
            }
            let spec = payload(shape);
            let name = format!("D_{}_{}", identifier(id), digest(id, 12));
            self.emit_port_protocol(&format!("{name}Input"), list(spec, "inputs")?, None)?;
            let mut outcome_names = Vec::new();
            for outcome in list(spec, "outcomes")? {
                let oid = text(outcome, "id")?;
                let oname = format!("{name}Outcome_{}_{}", identifier(oid), digest(oid, 8));
                self.emit_port_protocol(&oname, list(outcome, "value_ports")?, Some(oid))?;
                outcome_names.push(oname);
            }
            let union = if outcome_names.is_empty() {
                "_values.Uninhabited".to_owned()
            } else {
                outcome_names.join(" | ")
            };
            self.push(format!("{name}Outcome: TypeAlias = {union}"));
            self.push("");
        }
        Ok(())
    }

    pub(super) fn emit_port_protocol(
        &mut self,
        proto_name: &str,
        ports: &[Value],
        outcome_id: Option<&str>,
    ) -> Result<Vec<(String, String)>> {
        let port_ids: Vec<&str> = ports
            .iter()
            .map(|p| text(p, "id"))
            .collect::<Result<Vec<_>>>()?;
        let mapped = field_attributes(&port_ids);
        self.push(format!("class {proto_name}(Protocol):"));
        if let Some(oid) = outcome_id {
            self.push("    @property");
            self.push(format!(
                "    def outcome_id(self) -> Literal[{}]: ...",
                text_literal(oid)
            ));
        }
        if mapped.is_empty() && outcome_id.is_none() {
            self.push("    @property");
            self.push("    def type_id(self) -> str: ...");
        }
        for (i, (_, attr)) in mapped.iter().enumerate() {
            let port = ports.get(i).ok_or_else(|| invalid("port"))?;
            let ty = self.slot_type(field(port, "contract")?)?;
            self.push("    @property");
            self.push(format!("    def {attr}(self) -> {ty}: ..."));
        }
        self.push("");
        Ok(mapped)
    }

    fn emit_runtime_protocol(&mut self, comp: Option<&Value>) -> Result<()> {
        self.push("class Runtime(Protocol):");
        self.push("    @property");
        self.push("    def checked(self) -> _ts.CheckedSignatureGeneration: ...");
        self.push("    @property");
        self.push("    def CODECS(self) -> dict[str, tuple[Callable[[Any], Any], Callable[[Any], Any]]]: ...");
        self.push("    @property");
        self.push("    def codecs(self) -> dict[str, tuple[Callable[[Any], Any], Callable[[Any], Any]]]: ...");
        self.push("    @property");
        self.push("    def annotations(self) -> tuple[dict[str, Any], ...]: ...");
        self.push("    @property");
        self.push("    def groups(self) -> tuple[dict[str, Any], ...]: ...");
        self.push("    @property");
        self.push("    def declarations(self) -> dict[str, Any]: ...");
        self.push("    @property");
        self.push("    def entrypoints(self) -> dict[str, Any]: ...");
        self.push("    @property");
        self.push("    def entrypoint_shapes(self) -> dict[str, Any]: ...");

        let public_ids = self.public_order.clone();
        let multi_pub = public_ids.len() >= 2;
        let pub_pairs: Vec<(String, String)> = public_ids
            .iter()
            .map(|id| Ok((text_literal(id), self.name(id)?.to_owned())))
            .collect::<Result<Vec<_>>>()?;
        for (id_lit, tname) in &pub_pairs {
            if multi_pub {
                self.push("    @overload");
            }
            self.push(format!(
                "    def decode(__self, __type_id: Literal[{id_lit}], __raw: Any, /) -> {tname}: ..."
            ));
        }
        for (id_lit, tname) in &pub_pairs {
            if multi_pub {
                self.push("    @overload");
            }
            self.push(format!(
                "    def decode_exact(__self, __type_id: Literal[{id_lit}], __raw: Any, /) -> {tname}: ..."
            ));
        }
        for (id_lit, tname) in &pub_pairs {
            if multi_pub {
                self.push("    @overload");
            }
            self.push(format!(
                "    def decode_with_defaults(__self, __type_id: Literal[{id_lit}], __text: str, /) -> {tname}: ..."
            ));
        }
        for (id_lit, tname) in &pub_pairs {
            if multi_pub {
                self.push("    @overload");
            }
            self.push(format!(
                "    def encode(__self, __type_id: Literal[{id_lit}], __value: {tname}, /) -> Any: ..."
            ));
        }
        for (id_lit, tname) in &pub_pairs {
            if multi_pub {
                self.push("    @overload");
            }
            self.push(format!(
                "    def codec(__self, __type_id: Literal[{id_lit}], /) -> tuple[Callable[[Any], {tname}], Callable[[{tname}], Any]]: ..."
            ));
        }

        let mut record_sigs: Vec<String> = Vec::new();
        let mut variant_sigs: Vec<String> = Vec::new();
        for id in &public_ids {
            let resolved = self.table.surface.resolve_alias(id);
            let shape = self
                .shapes
                .get(resolved)
                .copied()
                .ok_or_else(|| RenderFailure::UndefinedType(resolved.to_owned()))?;
            let tname = self.name(id)?.to_owned();
            let id_lit = text_literal(id);
            let spec = payload(shape);
            match tag(shape)? {
                "Product" => {
                    let raw_fields = list(spec, "fields")?;
                    let wire_names: Vec<&str> = raw_fields
                        .iter()
                        .map(|f| text(f, "wire_name"))
                        .collect::<Result<Vec<_>>>()?;
                    let mapped = field_attributes(&wire_names);
                    let mut params = Vec::new();
                    for (i, (_, attr)) in mapped.iter().enumerate() {
                        let slot = field(
                            raw_fields.get(i).ok_or_else(|| invalid("product field"))?,
                            "slot",
                        )?;
                        let base = self.type_expr(type_id(slot)?)?;
                        let is_nullable = nullable(slot)?;
                        let is_required = required(slot)?;
                        if is_required {
                            let ty = if is_nullable {
                                format!("{base} | None")
                            } else {
                                base
                            };
                            params.push(format!("{attr}: {ty}"));
                        } else {
                            params.push(format!("{attr}: {base} | None = ..."));
                        }
                    }
                    let extras = field(spec, "extras")?;
                    if tag(extras)? == "Allow" {
                        let extra_val = field(payload(extras), "value")?;
                        let extra_ty = self.type_expr(type_id(extra_val)?)?;
                        let full = if nullable(extra_val)? {
                            format!("{extra_ty} | None")
                        } else {
                            extra_ty
                        };
                        params.push(format!(
                            "extras: Mapping[str, {full}] | Sequence[tuple[str, {full}]] = ..."
                        ));
                    }
                    let kw = if params.is_empty() {
                        String::new()
                    } else {
                        format!(", *, {}", params.join(", "))
                    };
                    record_sigs.push(format!(
                        "    def record(__self, __type_id: Literal[{id_lit}], /{kw}) -> {tname}: ..."
                    ));
                }
                "Sealed" => {
                    let form_tag = text(spec, "tag")?;
                    let form = self
                        .sealed_forms
                        .get(form_tag)
                        .copied()
                        .ok_or_else(|| invalid("sealed form"))?;
                    let raw_fields = list(form, "fields")?;
                    let wire_names: Vec<&str> = raw_fields
                        .iter()
                        .map(|f| text(f, "key"))
                        .collect::<Result<Vec<_>>>()?;
                    let mapped = field_attributes(&wire_names);
                    let mut params = Vec::new();
                    for (i, (_, attr)) in mapped.iter().enumerate() {
                        let f = raw_fields.get(i).ok_or_else(|| invalid("sealed field"))?;
                        let base = if tag(field(f, "leaf")?)? == "Integer" {
                            "int"
                        } else {
                            "str"
                        };
                        if flag(f, "required")? {
                            params.push(format!("{attr}: {base}"));
                        } else {
                            params.push(format!("{attr}: {base} | None = ..."));
                        }
                    }
                    if tag(field(form, "extras")?)? == "Any" {
                        params.push(
                            "extras: Mapping[str, Any] | Sequence[tuple[str, Any]] = ..."
                                .to_owned(),
                        );
                    }
                    let kw = if params.is_empty() {
                        String::new()
                    } else {
                        format!(", *, {}", params.join(", "))
                    };
                    record_sigs.push(format!(
                        "    def record(__self, __type_id: Literal[{id_lit}], /{kw}) -> {tname}: ..."
                    ));
                }
                "TaggedUnion" => {
                    let resolved_tname = self.name(resolved)?.to_owned();
                    for (k, branch) in list(spec, "branches")?.iter().enumerate() {
                        let wtag = text_literal(text(branch, "wire_tag")?);
                        let bty = self.type_expr(text(branch, "target")?)?;
                        variant_sigs.push(format!(
                            "    def variant(__self, __type_id: Literal[{id_lit}], __branch: Literal[{wtag}], __value: {bty}, /) -> {resolved_tname}Variant{k}: ..."
                        ));
                    }
                }
                _ => {}
            }
        }
        let multi_rec = record_sigs.len() >= 2;
        for sig in record_sigs {
            if multi_rec {
                self.push("    @overload");
            }
            self.push(sig);
        }
        let multi_var = variant_sigs.len() >= 2;
        for sig in variant_sigs {
            if multi_var {
                self.push("    @overload");
            }
            self.push(sig);
        }

        self.push("    def validate_value(__self, __type_id: str, __raw: Any, /) -> None: ...");
        self.push("    def lookup_type(__self, __target_id: str, /) -> _ts.MaterializationLookup[tuple[Callable[[Any], Any], Callable[[Any], Any]]]: ...");
        self.push("    def lookup_definition(__self, __target_id: str, /) -> _ts.MaterializationLookup[_ts.MaterializedDefinition]: ...");
        self.push("    def examples(__self, __reference: str, /) -> tuple[Any, ...]: ...");
        self.push("    def prepare_operation(__self, __def_id: str, __binding: _execution.NetworkBinding[Any, Any], __input_value: Any, /) -> Any: ...");
        if let Some(composition) = comp {
            self.emit_composition_runtime_methods(composition)?;
        }
        self.push("");
        Ok(())
    }
}

pub(super) fn render_generation(
    checked: &CheckedSignatureGeneration,
    expected: &necoherence::type_signatures::ExpectedSignatureBasis,
    exchange_text: &str,
    scope: &crate::materialization::MaterializationScope,
    graph_asset_name: &str,
    graph_asset_sha256: &str,
) -> Result<(String, String)> {
    let input = checked.input();
    if checked.composition().is_none() {
        check_meaning(checked.graph())?;
    }
    let library =
        parse(&encode_type_signatures(&input.signatures).map_err(render_generation_failure)?)?;
    for node in list(&library, "nodes")? {
        if tag(field(node, "shape")?)? == "Opaque" {
            return Err(RenderFailure::UndefinedType(text(node, "id")?.to_owned()));
        }
    }
    let expected_basis_json =
        necoherence::semantic_exchange::encode_expected_signature_basis(expected)
            .map_err(render_generation_failure)?;
    let exchange = parse(exchange_text)?;
    let composition_value = exchange.get("composition").filter(|value| !value.is_null());
    let table = crate::skeleton::build_skeleton_table_for_public_roots(
        &input.signatures,
        scope.materialized_public_types.clone(),
    )?;

    let defs_tuple = tuple_literal(
        &scope
            .materialized_definitions
            .iter()
            .map(|s| text_literal(s))
            .collect::<Vec<_>>(),
    );
    let entries_tuple = tuple_literal(
        &scope
            .materialized_entrypoints
            .iter()
            .map(|s| text_literal(s))
            .collect::<Vec<_>>(),
    );
    let pub_types_tuple = tuple_literal(
        &scope
            .materialized_public_types
            .iter()
            .map(|s| text_literal(s))
            .collect::<Vec<_>>(),
    );
    let types_tuple = tuple_literal(
        &scope
            .materialized_types
            .iter()
            .map(|s| text_literal(s))
            .collect::<Vec<_>>(),
    );

    let mut type_name_entries = Vec::new();
    for node in list(&library, "nodes")? {
        let id = text(node, "id")?;
        if table.surface.is_public(id) {
            type_name_entries.push((text_literal(id), text_literal(&qualified(id))));
        }
    }

    let mut mat_def_entries = Vec::new();
    let mut unmat_defs = Vec::new();
    let mut symbol_entries = Vec::new();
    let mut symbol_consts_py = Vec::new();
    let mut symbol_consts_pyi = Vec::new();
    for defn in list(&library, "definitions")? {
        let id = text(defn, "id")?;
        let wire_id = text(defn, "wire_identity")?;
        let shape = field(defn, "shape")?;
        let kind = tag(shape)?;
        if scope.is_definition_materialized(id) {
            mat_def_entries.push((
                text_literal(id),
                format!(
                    "_ts.MaterializedDefinition({}, {}, {})",
                    text_literal(id),
                    text_literal(wire_id),
                    text_literal(kind)
                ),
            ));
            if kind == "Symbol" {
                let sym_val = text(shape, "value")?;
                let sym_name = format!("D_{}_{}", identifier(id), digest(id, 12));
                symbol_entries.push((text_literal(id), text_literal(sym_val)));
                symbol_consts_py.push(format!("{sym_name} = {}", text_literal(sym_val)));
                symbol_consts_pyi.push(format!("{sym_name}: Literal[{}]", text_literal(sym_val)));
            }
        } else {
            unmat_defs.push(text_literal(id));
        }
    }

    let runtime_cls = if composition_value.is_some() {
        "_gr.GeneratedCompositionRuntime"
    } else {
        "_gr.GeneratedRuntime"
    };

    let mut py_lines: Vec<String> = generated_header_lines("#").into_iter().collect();
    py_lines.extend([
        "from __future__ import annotations".to_owned(),
        "import necoherence.generated_runtime as _gr".to_owned(),
        "import necoherence.type_signatures as _ts".to_owned(),
        String::new(),
        format!("GRAPH_ASSET_FILE = {}", text_literal(graph_asset_name)),
        format!("GRAPH_ASSET_SHA256 = {}", text_literal(graph_asset_sha256)),
        format!(
            "SIGNATURE_GENERATION_BASIS_JSON = {}",
            text_literal(&expected_basis_json)
        ),
        "SIGNATURE_GENERATION_BASIS = _ts.decode_expected_signature_basis(SIGNATURE_GENERATION_BASIS_JSON)".to_owned(),
        format!(
            "MATERIALIZED_SCOPE_DIGEST = {}",
            text_literal(&scope.scope_digest)
        ),
        format!(
            "MATERIALIZATION_MANIFEST = _ts.MaterializationManifest(definitions={defs_tuple}, entrypoints={entries_tuple}, public_types={pub_types_tuple}, types={types_tuple})"
        ),
        format!("TYPE_NAMES = {}", dict_literal(&type_name_entries)),
        format!(
            "_MATERIALIZED_DEFINITIONS = {}",
            dict_literal(&mat_def_entries)
        ),
        format!(
            "_UNMATERIALIZED_DEFINITIONS = frozenset({})",
            tuple_literal(&unmat_defs)
        ),
        format!("_SYMBOL_VALUES = {}", dict_literal(&symbol_entries)),
    ]);
    py_lines.extend(symbol_consts_py);
    py_lines.extend([
        String::new(),
        "def materialization_requirement():".to_owned(),
        "    return _ts.MaterializationRequirement(SIGNATURE_GENERATION_BASIS.basis, MATERIALIZED_SCOPE_DIGEST)".to_owned(),
        String::new(),
        "def lookup_definition(target_id):".to_owned(),
        "    found = _MATERIALIZED_DEFINITIONS.get(target_id)".to_owned(),
        "    if found is not None:".to_owned(),
        "        return _ts.Materialized(found)".to_owned(),
        "    if target_id in _UNMATERIALIZED_DEFINITIONS:".to_owned(),
        "        return _ts.NotMaterialized(target_id, MATERIALIZED_SCOPE_DIGEST)".to_owned(),
        "    return _ts.UnknownTarget(target_id)".to_owned(),
        String::new(),
        "def _build_runtime(checked):".to_owned(),
        format!(
            "    return {runtime_cls}(checked, MATERIALIZATION_MANIFEST, MATERIALIZED_SCOPE_DIGEST, TYPE_NAMES, _SYMBOL_VALUES)"
        ),
        String::new(),
        "def initialize(checked):".to_owned(),
        "    if not isinstance(checked, _ts.CheckedSignatureGeneration):".to_owned(),
        "        raise TypeError('CheckedSignatureGeneration required')".to_owned(),
        "    if checked.input['basis'] != SIGNATURE_GENERATION_BASIS.basis:".to_owned(),
        "        raise _ts.GenerationBasisMismatch(checked.input['basis'], SIGNATURE_GENERATION_BASIS.basis)".to_owned(),
        "    return _build_runtime(checked)".to_owned(),
        String::new(),
        "def initialize_from_bytes(compressed_bytes, *, max_bytes=_gr.DEFAULT_MAX_DECOMPRESSED_BYTES):".to_owned(),
        "    checked = _gr.admit_compressed_signature_generation(SIGNATURE_GENERATION_BASIS, GRAPH_ASSET_SHA256, compressed_bytes, max_bytes=max_bytes)".to_owned(),
        "    return _build_runtime(checked)".to_owned(),
        String::new(),
        "def initialize_with_requirement(checked, expected):".to_owned(),
        "    return _ts.admit_materialization_requirement(checked, materialization_requirement(), MATERIALIZATION_MANIFEST, expected)".to_owned(),
    ]);

    let mut stub = StubEmitter::new(&library, table, scope)?;
    for line in generated_header_lines("#") {
        stub.push(line);
    }
    stub.push("from __future__ import annotations");
    stub.push("import builtins as _b");
    stub.push("from collections.abc import Callable, Mapping, Sequence");
    stub.push("from typing import Any, Literal, Protocol, TypeAlias, overload");
    stub.push("import necoherence.generated_runtime as _gr");
    stub.push("import necoherence.network_effect as _network");
    stub.push("import necoherence.semantic_execution as _execution");
    stub.push("import necoherence.signature_values as _values");
    stub.push("import necoherence.type_signatures as _ts");
    stub.push("");
    stub.emit_types()?;
    stub.emit_operations()?;
    if let Some(comp) = composition_value {
        stub.emit_composition_types(comp)?;
    }
    stub.emit_runtime_protocol(composition_value)?;
    stub.push("GRAPH_ASSET_FILE: str");
    stub.push("GRAPH_ASSET_SHA256: str");
    stub.push("SIGNATURE_GENERATION_BASIS_JSON: str");
    stub.push("SIGNATURE_GENERATION_BASIS: _ts.ExpectedSignatureBasis");
    stub.push("MATERIALIZED_SCOPE_DIGEST: str");
    stub.push("MATERIALIZATION_MANIFEST: _ts.MaterializationManifest");
    stub.push("TYPE_NAMES: dict[str, str]");
    for sym_line in symbol_consts_pyi {
        stub.push(sym_line);
    }
    stub.push("def materialization_requirement() -> _ts.MaterializationRequirement: ...");
    stub.push(
        "def lookup_definition(target_id: str) -> _ts.MaterializationLookup[_ts.MaterializedDefinition]: ...",
    );
    stub.push("def initialize(checked: _ts.CheckedSignatureGeneration) -> Runtime: ...");
    stub.push("def initialize_from_bytes(compressed_bytes: bytes, *, max_bytes: int = ...) -> Runtime: ...");
    stub.push("def initialize_with_requirement(checked: _ts.CheckedSignatureGeneration, expected: _ts.MaterializationRequirement) -> _ts.CheckedMaterializationScope: ...");

    Ok((py_lines.join("\n") + "\n", stub.lines.join("\n") + "\n"))
}
