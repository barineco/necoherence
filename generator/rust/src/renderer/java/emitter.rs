// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use super::text::{
    chunks, collection, emission, field, field_identifier, flag, line, list, prefix, quote, tag,
    text, utf16_length, wire_text, Result,
};
use serde_json::Value;
use std::collections::HashSet;

const RESERVED: &[&str] = &[
    "Arguments",
    "Goals",
    "Providers",
    "Result",
    "Success",
    "RunProgress",
    "Completed",
    "Pending",
    "RunResult",
    "Progressed",
    "Rejected",
    "Admission",
    "Initialized",
    "InitializeResult",
    "InitializeRejected",
    "ResumeResult",
    "ResumeRejected",
    "Decoder",
    "Encoder",
    "Codec",
    "Runtime",
];

const HELPERS: &[&str] = &[
    "  @FunctionalInterface private interface Reader<T> { T read(Runtime _rt,necoherence.semantic.Checked checked,WireValue value) throws ValueRejection; }",
    "  @FunctionalInterface private interface Writer<T> { WireValue write(Runtime _rt,T value) throws ValueRejection; }",
    "  @FunctionalInterface private interface SlotReader { Object read(Runtime _rt,Slot<WireValue> slot) throws ValueRejection; }",
    "  @FunctionalInterface private interface ProductFactory<T> { T make(Object[] values,Map<String,WireValue> extra,List<String> order) throws ValueRejection; }",
    "  private static <T> T nonNull(T value,WireValue reference,List<WireValue> path) throws ValueRejection { if(value==null) throw new ValueRejection(reference,path,SimpleValueCondition.NULL_NOT_ALLOWED,List.of(),new NullSlot<>()); if(value instanceof String text) for(int i=0;i<text.length();i++){ char c=text.charAt(i); if(Character.isHighSurrogate(c)){ if(++i==text.length() || !Character.isLowSurrogate(text.charAt(i))) throw new ValueRejection(reference,path,SimpleValueCondition.INVALID_DATA_MODEL,List.of(),new Present<>(new necoherence.semantic.ExactJson.JsonStr(text))); } else if(Character.isLowSurrogate(c)) throw new ValueRejection(reference,path,SimpleValueCondition.INVALID_DATA_MODEL,List.of(),new Present<>(new necoherence.semantic.ExactJson.JsonStr(text))); } return value; }",
    "  private static WireValue parseWire(WireValue reference,String wire) { return SemanticGeneration.readJson(wire); }",
    "  private static <T> Slot<WireValue> wireSlot(Runtime _rt,Slot<T> value, Writer<T> writer) throws ValueRejection { if(value instanceof Absent<T>) return new Absent<>(); if(value instanceof NullSlot<T>) return new NullSlot<>(); return new Present<>(writer.write(_rt,((Present<T>)value).value())); }",
    "  private static Slot<WireValue> field(WireValue value) { return value == null ? new Absent<>() : value instanceof NullValue ? new NullSlot<>() : new Present<>(value); }",
    "  private static WireValue scalar(Slot<WireValue> value) { return ((Present<WireValue>)value).value(); }",
    "  private static WireValue tagged(WireValue reference,WireValue value, String tag) throws ValueRejection { ObjectValue object=(ObjectValue)value; WireValue previous=object.get($TAG$); if(previous != null && !new StringValue(tag).equals(previous)) throw new ValueRejection(reference,List.of(SemanticValues.variant(\"Field\",new StringValue($TAG$))),SimpleValueCondition.INVALID_TAG,List.of(),new Present<>(necoherence.semantic.WireJson.fromWire(previous))); if(previous != null) return value; return SemanticValues.withMember($TAG$,tag,value); }",
    "  private static void put(List<Member> fields,String key,Slot<WireValue> value) { if(value instanceof Present<WireValue> present) fields.add(new Member(key,present.value())); else if(value instanceof NullSlot<WireValue>) fields.add(new Member(key,new NullValue())); }",
    "  private static Map<String,WireValue> extras(ObjectValue value,Set<String> known) { Map<String,WireValue> result=new LinkedHashMap<>(); for(Member member:value.members()) if(!known.contains(member.key())) result.put(member.key(),member.value()); return result; }",
    "  private static Map<String,WireValue> copyExtra(Map<String,WireValue> value,Set<String> known,WireValue reference) throws ValueRejection { Map<String,WireValue> result=new LinkedHashMap<>(); for(var entry:nonNull(value,reference,List.of()).entrySet()){ List<WireValue> path=List.of(SemanticValues.variant(\"Field\",new StringValue(entry.getKey()))); WireValue item=nonNull(entry.getValue(),reference,path); if(known.contains(entry.getKey())) throw new ValueRejection(reference,path,new UnexpectedField(entry.getKey()),List.of(),new Present<>(necoherence.semantic.WireJson.fromWire(item))); result.put(entry.getKey(),item); } return Collections.unmodifiableMap(result); }",
    "  private static Boolean readSkelBool(WireValue value) { return ((BooleanValue)value).value(); }",
    "  private static WireValue writeSkelBool(WireValue reference,Boolean value) throws ValueRejection { return new BooleanValue(nonNull(value,reference,List.of())); }",
    "  private static BigInteger readSkelInt(Runtime _rt,WireValue reference,WireValue value) throws ValueRejection { return _rt.context.integerValue(reference,value); }",
    "  private static WireValue writeSkelIntNumber(WireValue reference,BigInteger value) throws ValueRejection { return new IntegerValue(nonNull(value,reference,List.of())); }",
    "  private static WireValue writeSkelIntDecimal(WireValue reference,BigInteger value) throws ValueRejection { return new DecimalValue(String.valueOf(nonNull(value,reference,List.of())) + \".0\"); }",
    "  private static WireValue writeSkelIntString(WireValue reference,BigInteger value) throws ValueRejection { return new StringValue(String.valueOf(nonNull(value,reference,List.of()))); }",
    "  private static String readSkelDec(WireValue value) { return ((DecimalValue)value).text(); }",
    "  private static WireValue writeSkelDec(WireValue reference,String value) throws ValueRejection { return new DecimalValue(nonNull(value,reference,List.of())); }",
    "  private static String readSkelStr(Runtime _rt,WireValue reference,WireValue value) throws ValueRejection { return _rt.context.decodeText(reference,value); }",
    "  private static WireValue writeSkelStr(Runtime _rt,WireValue reference,String value) throws ValueRejection { return _rt.context.encodeText(reference,nonNull(value,reference,List.of())); }",
    "  private static Bytes readSkelBytes(Runtime _rt,necoherence.semantic.Checked checked,WireValue value) throws ValueRejection { return _rt.context.bytes(checked,value); }",
    "  private static WireValue writeSkelBytes(Runtime _rt,WireValue reference,Bytes value) throws ValueRejection { return _rt.context.encodeBytes(nonNull(value,reference,List.of())); }",
    "  private static Unit readSkelUnit() { return Unit.VALUE; }",
    "  private static WireValue writeSkelUnit(WireValue reference,Unit value) throws ValueRejection { nonNull(value,reference,List.of()); return new NullValue(); }",
    "  private static WireValue writeSkelUnknown(WireValue reference,WireValue value) throws ValueRejection { return nonNull(value,reference,List.of()); }",
    "  private static <T> T readSkelNever(WireValue reference,WireValue value) throws ValueRejection { throw new ValueRejection(reference,List.of(),SimpleValueCondition.UNINHABITED,List.of(),new Present<>(necoherence.semantic.WireJson.fromWire(value))); }",
    "  private static WireValue writeSkelNever(WireValue reference,Object value) throws ValueRejection { nonNull(value,reference,List.of()); throw new AssertionError(\"uninhabited type\"); }",
    "  private static <T> List<T> readSkelArray(Runtime _rt,necoherence.semantic.Checked checked,WireValue value,Reader<T> itemReader) throws ValueRejection { List<T> items=new ArrayList<>(); for(WireValue item:((ArrayValue)value).items()) items.add(itemReader.read(_rt,checked,item)); return List.copyOf(items); }",
    "  private static <T> List<Nullable<T>> readSkelNullableArray(Runtime _rt,necoherence.semantic.Checked checked,WireValue value,Reader<T> itemReader) throws ValueRejection { List<Nullable<T>> items=new ArrayList<>(); for(WireValue item:((ArrayValue)value).items()) items.add(item instanceof NullValue ? new Null<>() : new NonNull<>(itemReader.read(_rt,checked,item))); return List.copyOf(items); }",
    "  private static <T> WireValue writeSkelArray(Runtime _rt,WireValue reference,List<T> items,Writer<T> itemWriter) throws ValueRejection { nonNull(items,reference,List.of()); List<WireValue> values=new ArrayList<>(); for(int i=0;i<items.size();i++) { T item=nonNull(items.get(i),reference,List.of(SemanticValues.variant(\"Index\",new StringValue(Integer.toString(i))))); values.add(itemWriter.write(_rt,item)); } return new ArrayValue(values); }",
    "  private static <T> WireValue writeSkelNullableArray(Runtime _rt,WireValue reference,List<Nullable<T>> items,Writer<T> itemWriter) throws ValueRejection { nonNull(items,reference,List.of()); List<WireValue> values=new ArrayList<>(); for(int i=0;i<items.size();i++) { Nullable<T> item=nonNull(items.get(i),reference,List.of(SemanticValues.variant(\"Index\",new StringValue(Integer.toString(i))))); values.add(item instanceof Null<T> ? new NullValue() : itemWriter.write(_rt,((NonNull<T>)item).value())); } return new ArrayValue(values); }",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Contract {
    pub(super) ty: usize,
    pub(super) required: bool,
    pub(super) nullable: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Port {
    pub(super) id: String,
    pub(super) contract: Contract,
}

#[derive(Clone, Debug)]
pub(super) struct Field {
    pub(super) wire: String,
    pub(super) name: String,
    pub(super) java_type: String,
    pub(super) write: String,
    pub(super) reference: Value,
}

pub(super) struct Model {
    pub(super) graph: Value,
    pub(super) library: Value,
    pub(super) table: crate::skeleton::SkeletonTable,
    pub(super) scope: crate::materialization::MaterializationScope,
    pub(super) entrypoints: Vec<String>,
    pub(super) composition: Option<Value>,
    pub(super) generation_basis: String,
    pub(super) signature_basis: String,
    pub(super) graph_asset_name: String,
    pub(super) graph_asset_sha256: String,
}

pub(super) struct Emitter {
    pub(super) package_name: String,
    pub(super) class_name: String,
    pub(super) nodes: Vec<Value>,
    pub(super) definition_names: Vec<String>,
    pub(super) names: Vec<String>,
    pub(super) types: Vec<usize>,
    pub(super) library: Value,
    pub(super) table: crate::skeleton::SkeletonTable,
    pub(super) scope: crate::materialization::MaterializationScope,
    pub(super) emitted_product_skeletons: HashSet<usize>,
    pub(super) emitted_union_skeletons: HashSet<usize>,
    pub(super) problem: Option<Value>,
    pub(super) generation_basis: String,
    pub(super) signature_basis: String,
    pub(super) graph_asset_name: String,
    pub(super) graph_asset_sha256: String,
    pub(super) tag_key: String,
    pub(super) integer_profile: Value,
    pub(super) providers: Vec<Value>,
    pub(super) functions: Vec<String>,
    pub(super) definitions: Vec<Value>,
    pub(super) contracts: Vec<Contract>,
    pub(super) reserved: HashSet<String>,
    pub(super) runtime_name: String,
    pub(super) initializer_id: usize,
    pub(super) out: String,
    pub(super) runtime: String,
}

impl Emitter {
    pub(super) fn new(model: Model, package_name: &str, class_name: &str) -> Result<Self> {
        let nodes = list(&model.graph, "nodes")?.to_vec();
        let mut definition_names = Vec::with_capacity(nodes.len());
        for node in &nodes {
            definition_names.push(text(field(node, "reference")?, "definition_name")?.to_owned());
        }
        let mut types: Vec<usize> = (0..nodes.len()).collect();
        types.sort_by_key(|&index| definition_names.get(index).cloned().unwrap_or_default());
        let profile = field(&model.graph, "profile")?.clone();
        let tag_key = match profile.get("tag") {
            None | Some(Value::Null) => String::new(),
            Some(tag_model) => text(tag_model, "key")?.to_owned(),
        };
        let problem = model.composition;
        let providers = match &problem {
            Some(problem) => list(problem, "signatures")?.to_vec(),
            None => Vec::new(),
        };
        let mut functions = Vec::with_capacity(providers.len());
        for provider in &providers {
            functions.push(prefix(text(field(provider, "reference")?, "identity")?));
        }
        let library_definitions = list(&model.library, "definitions")?.to_vec();
        let mut definitions = Vec::new();
        let mut seen_definitions = HashSet::new();
        for entry in &model.entrypoints {
            if !seen_definitions.insert(entry.clone()) {
                continue;
            }
            let definition = library_definitions
                .iter()
                .find(|candidate| candidate.get("id").and_then(Value::as_str) == Some(entry))
                .ok_or_else(|| emission(format!("unresolved entrypoint {entry}")))?;
            definitions.push(definition.clone());
        }
        let mut emitter = Self {
            package_name: package_name.to_owned(),
            class_name: class_name.to_owned(),
            names: vec![String::new(); nodes.len()],
            nodes,
            definition_names,
            types,
            library: model.library,
            table: model.table,
            scope: model.scope,
            emitted_product_skeletons: HashSet::new(),
            emitted_union_skeletons: HashSet::new(),
            problem,
            generation_basis: model.generation_basis,
            signature_basis: model.signature_basis,
            graph_asset_name: model.graph_asset_name,
            graph_asset_sha256: model.graph_asset_sha256,
            tag_key,
            integer_profile: profile,
            providers,
            functions,
            definitions,
            contracts: Vec::new(),
            reserved: RESERVED.iter().map(|name| (*name).to_owned()).collect(),
            runtime_name: String::new(),
            initializer_id: 0,
            out: String::new(),
            runtime: String::new(),
        };
        emitter.reserve(class_name)?;
        for ty in emitter.types.clone() {
            if !emitter.has_emitted_class(ty) {
                continue;
            }
            let name = format!("Type{}", prefix(&emitter.definition_name(ty)?));
            emitter.reserve(&name)?;
            *emitter
                .names
                .get_mut(ty)
                .ok_or_else(|| emission("type name"))? = name;
        }
        for (index, provider) in emitter.providers.clone().iter().enumerate() {
            let name = emitter.function(index)?;
            emitter.reserve(&format!("{name}Input"))?;
            emitter.reserve(&format!("{name}Outcome"))?;
            emitter.reserve(&format!("{name}Provider"))?;
            for port in list(provider, "inputs")? {
                let contract = emitter.library_contract(field(port, "contract")?)?;
                emitter.port(contract);
            }
            for outcome in list(provider, "outcomes")? {
                for output in list(outcome, "value_ports")? {
                    let contract = emitter.library_contract(field(output, "contract")?)?;
                    emitter.port(contract);
                }
            }
        }
        for definition in emitter.definitions.clone() {
            let shape = field(&definition, "shape")?;
            if tag(shape)? == "Operation" {
                let operation = emitter.payload(shape)?.clone();
                for port in list(&operation, "inputs")? {
                    let contract = emitter.library_contract(field(port, "contract")?)?;
                    emitter.port(contract);
                }
                for outcome in list(&operation, "outcomes")? {
                    for port in list(outcome, "value_ports")? {
                        let contract = emitter.library_contract(field(port, "contract")?)?;
                        emitter.port(contract);
                    }
                }
            }
        }
        for ty in emitter.types.clone() {
            if !emitter.has_emitted_class(ty) {
                continue;
            }
            let shape = emitter.shape(ty)?.clone();
            if tag(&shape)? == "Product" {
                for spec in list(emitter.payload(&shape)?, "fields")? {
                    let contract = emitter.graph_contract(field(spec, "slot")?)?;
                    emitter.port(contract);
                }
            }
        }
        if let Some(problem) = emitter.problem.clone() {
            let goal = field(&problem, "goal")?;
            for initial in list(&problem, "initial_inputs")? {
                let contract = emitter.library_contract(field(initial, "contract")?)?;
                emitter.port(contract);
            }
            for output in list(goal, "outputs")? {
                let contract = emitter.library_contract(field(output, "contract")?)?;
                emitter.port(contract);
            }
            for failure in list(goal, "failures")? {
                let contract = emitter.library_contract(field(failure, "contract")?)?;
                emitter.port(contract);
            }
        }
        emitter.runtime_name = emitter.runtime_identifier()?;
        let runtime_name = emitter.runtime_name.clone();
        emitter.reserve(&runtime_name)?;
        Ok(emitter)
    }

    pub(super) fn reserve(&mut self, name: &str) -> Result<()> {
        if !self.reserved.insert(name.to_owned()) {
            return Err(emission(format!("Java identifier collision: {name}")));
        }
        Ok(())
    }

    pub(super) fn function(&self, index: usize) -> Result<String> {
        self.functions
            .get(index)
            .cloned()
            .ok_or_else(|| emission("provider index"))
    }

    pub(super) fn provider_field(&self, index: usize) -> Result<String> {
        let name = self.function(index)?;
        let mut characters = name.chars();
        let first = characters.next().ok_or_else(|| emission("provider name"))?;
        Ok(format!(
            "{}{}",
            first.to_ascii_lowercase(),
            characters.as_str()
        ))
    }

    pub(super) fn outcome_name(function: &str, outcome: &Value) -> Result<String> {
        Ok(format!("{function}Outcome{}", prefix(text(outcome, "id")?)))
    }

    fn runtime_identifier(&self) -> Result<String> {
        let mut forbidden = self.reserved.clone();
        forbidden.insert(self.class_name.clone());
        for &ty in &self.types {
            if !self.has_emitted_class(ty) {
                continue;
            }
            let shape = self.shape(ty)?;
            if tag(shape)? == "Product" {
                for spec in list(self.payload(shape)?, "fields")? {
                    forbidden.insert(field_identifier(text(spec, "wire_name")?));
                }
            } else if tag(shape)? == "TaggedUnion" {
                let branches = list(self.payload(shape)?, "branches")?;
                for index in 0..branches.len() {
                    forbidden.insert(format!("{}Branch{index}", self.name(ty)?));
                }
            }
        }
        for index in 0..self.providers.len() {
            let name = self.function(index)?;
            let provider = self
                .providers
                .get(index)
                .ok_or_else(|| emission("provider index"))?;
            self.operation_names(&mut forbidden, &name, provider)?;
            forbidden.insert(self.provider_field(index)?);
            for outcome in list(provider, "outcomes")? {
                forbidden.insert(Self::outcome_name(&name, outcome)?);
            }
        }
        for definition in &self.definitions {
            let name = prefix(text(definition, "id")?);
            let shape = field(definition, "shape")?;
            if tag(shape)? == "Operation" {
                self.operation_names(&mut forbidden, &name, self.payload(shape)?)?;
            } else if tag(shape)? == "Symbol" {
                forbidden.insert(format!("{name}Symbol"));
            }
        }
        if let Some(problem) = &self.problem {
            let goal = field(problem, "goal")?;
            self.port_names(&mut forbidden, list(problem, "initial_inputs")?)?;
            self.port_names(&mut forbidden, list(goal, "outputs")?)?;
            for failure in list(goal, "failures")? {
                forbidden.insert(format!("{}Failure", prefix(text(failure, "id")?)));
            }
        }
        let mut name = "_Runtime".to_owned();
        while forbidden.contains(&name) {
            name.push('_');
        }
        Ok(name)
    }

    fn operation_names(
        &self,
        forbidden: &mut HashSet<String>,
        name: &str,
        operation: &Value,
    ) -> Result<()> {
        for suffix in [
            "Input",
            "Outcome",
            "Provider",
            "HttpBinding",
            "OperationInput",
            "Preparation",
            "Ready",
            "Completed",
            "Binding",
            "Start",
            "Prepared",
            "Started",
        ] {
            forbidden.insert(format!("{name}{suffix}"));
        }
        self.port_names(forbidden, list(operation, "inputs")?)?;
        for outcome in list(operation, "outcomes")? {
            forbidden.insert(format!("{name}{}", prefix(text(outcome, "id")?)));
            self.port_names(forbidden, list(outcome, "value_ports")?)?;
        }
        Ok(())
    }

    fn port_names(&self, forbidden: &mut HashSet<String>, ports: &[Value]) -> Result<()> {
        for port in ports {
            forbidden.insert(field_identifier(text(port, "id")?));
        }
        Ok(())
    }

    pub(super) fn shape(&self, ty: usize) -> Result<&Value> {
        let node = self.nodes.get(ty).ok_or_else(|| emission("type index"))?;
        field(node, "shape")
    }

    pub(super) fn payload<'v>(&self, shape: &'v Value) -> Result<&'v Value> {
        match tag(shape)? {
            "Alias" | "Sealed" | "RawBody" | "Opaque" => field(shape, "fields"),
            _ => field(shape, "value"),
        }
    }

    pub(super) fn reference_of(&self, ty: usize) -> Result<Value> {
        let node = self.nodes.get(ty).ok_or_else(|| emission("type index"))?;
        Ok(field(node, "reference")?.clone())
    }

    pub(super) fn index_of(&self, id: &str) -> Result<usize> {
        self.definition_names
            .iter()
            .position(|name| name == id)
            .ok_or_else(|| emission(format!("type outside admitted surface {id}")))
    }

    pub(super) fn library_contract(&self, slot: &Value) -> Result<Contract> {
        Ok(Contract {
            ty: self.index_of(text(slot, "type_id")?)?,
            required: flag(slot, "required")?,
            nullable: flag(slot, "nullable")?,
        })
    }

    pub(super) fn graph_contract(&self, slot: &Value) -> Result<Contract> {
        Ok(Contract {
            ty: self.index_of(text(field(slot, "type_ref")?, "definition_name")?)?,
            required: flag(slot, "required")?,
            nullable: flag(slot, "nullable")?,
        })
    }

    pub(super) fn ports_of(&self, slots: &[Value]) -> Result<Vec<Port>> {
        slots
            .iter()
            .map(|port| {
                Ok(Port {
                    id: text(port, "id")?.to_owned(),
                    contract: self.library_contract(field(port, "contract")?)?,
                })
            })
            .collect()
    }

    pub(super) fn port(&mut self, contract: Contract) -> usize {
        if let Some(index) = self.contracts.iter().position(|known| *known == contract) {
            return index;
        }
        self.contracts.push(contract);
        self.contracts.len() - 1
    }

    pub(super) fn definition_name(&self, ty: usize) -> Result<String> {
        self.definition_names
            .get(ty)
            .cloned()
            .ok_or_else(|| emission("type index"))
    }

    pub(super) fn name(&self, ty: usize) -> Result<String> {
        self.names
            .get(ty)
            .cloned()
            .ok_or_else(|| emission("type name"))
    }

    pub(super) fn type_ref(&self, ty: usize) -> String {
        let id = self
            .definition_names
            .get(ty)
            .map(String::as_str)
            .unwrap_or_default();
        format!("TypeSignatures.typeReference({})", quote(id))
    }

    pub(super) fn is_public(&self, ty: usize) -> bool {
        self.definition_names
            .get(ty)
            .is_some_and(|id| self.table.surface.is_public(id))
    }

    pub(super) fn is_anon_composite(&self, ty: usize) -> bool {
        self.definition_names
            .get(ty)
            .is_some_and(|id| self.table.surface.is_referenced_anon_composite(id))
    }

    pub(super) fn has_emitted_class(&self, ty: usize) -> bool {
        self.is_public(ty) || self.is_anon_composite(ty)
    }

    pub(super) fn resolve_alias_index(&self, ty: usize) -> Result<usize> {
        let name = self.definition_name(ty)?;
        let resolved = self.table.surface.resolve_alias(&name).to_owned();
        self.index_of(&resolved)
    }

    pub(super) fn storage(&self, ty: usize) -> Result<String> {
        Ok(match tag(self.shape(ty)?)? {
            "Boolean" => "Boolean".to_owned(),
            "Integer" => "BigInteger".to_owned(),
            "Decimal" | "String" => "String".to_owned(),
            "Bytes" | "RawBody" => "Bytes".to_owned(),
            "Unit" => "Unit".to_owned(),
            "Unknown" => "WireValue".to_owned(),
            "Sealed" => {
                if self.is_public(ty) {
                    self.name(ty)?
                } else {
                    "WireValue".to_owned()
                }
            }
            "Array" => {
                if self.has_emitted_class(ty) {
                    self.name(ty)?
                } else {
                    let item_contract = field(self.payload(self.shape(ty)?)?, "item")?;
                    let item =
                        self.index_of(text(field(item_contract, "type_ref")?, "definition_name")?)?;
                    let nullable = flag(item_contract, "nullable")?;
                    let item_storage = self.storage(item)?;
                    if nullable {
                        format!("List<Nullable<{item_storage}>>")
                    } else {
                        format!("List<{item_storage}>")
                    }
                }
            }
            "Alias" => {
                if self.is_public(ty) {
                    self.name(ty)?
                } else {
                    let target = self.resolve_alias_index(ty)?;
                    self.storage(target)?
                }
            }
            _ => self.name(ty)?,
        })
    }

    pub(super) fn native_port(&self, contract: &Contract) -> Result<String> {
        let ty = self.storage(contract.ty)?;
        Ok(match (contract.required, contract.nullable) {
            (true, true) => format!("Nullable<{ty}>"),
            (true, false) => ty,
            (false, true) => format!("Slot<{ty}>"),
            (false, false) => format!("Optional<{ty}>"),
        })
    }

    pub(super) fn runtime_line(&mut self, text: &str) {
        line(&mut self.runtime, text);
    }

    pub(super) fn embed(&mut self, method: &str, text: &str) {
        let statements: Vec<String> = chunks(text, 4000)
            .iter()
            .map(|chunk| format!("value.append({});", quote(chunk)))
            .collect();
        let initialized = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "StringBuilder",
            &format!("new StringBuilder({})", utf16_length(text)),
            "value",
            &statements,
        );
        line(
            &mut self.runtime,
            &format!("  private static String {method}() {{ return {initialized}.toString(); }}"),
        );
    }

    pub(super) fn emit(&mut self) -> Result<String> {
        let runtime_name = self.runtime_name.clone();
        let package_name = self.package_name.clone();
        let class_name = self.class_name.clone();
        for header in crate::renderer::generated_header_lines("//") {
            line(&mut self.out, &header);
        }
        if !package_name.is_empty() {
            line(&mut self.out, &format!("package {package_name};"));
        }
        for import in [
            "import necoherence.semantic.TypeSignatures;",
            "import java.math.BigInteger;",
            "import java.util.*;",
            "import necoherence.semantic.SemanticGeneration;",
            "import necoherence.semantic.SemanticGeneration.*;",
            "import necoherence.semantic.SemanticValues;",
            "import necoherence.semantic.SemanticValidation;",
            "import necoherence.semantic.SemanticValues.*;",
            "import necoherence.network.NetworkEffect;",
            "import necoherence.composition.SignatureCompositionWire;",
            "import necoherence.composition.SemanticComposition;",
            "import necoherence.composition.SemanticExecution;",
        ] {
            line(&mut self.out, import);
        }
        line(
            &mut self.out,
            &format!("public final class {class_name} {{"),
        );
        line(
            &mut self.out,
            &format!(
                "  public static final String GENERATION_PACKAGE = {};",
                quote(&package_name)
            ),
        );
        line(
            &mut self.out,
            &format!(
                "  public static final String GENERATION_CLASS = {};",
                quote(&class_name)
            ),
        );
        line(
            &mut self.out,
            &format!(
                "  public static final String GRAPH_ASSET_FILE = {};",
                quote(&self.graph_asset_name)
            ),
        );
        line(
            &mut self.out,
            &format!(
                "  public static final String GRAPH_ASSET_SHA256 = {};",
                quote(&self.graph_asset_sha256)
            ),
        );
        line(
            &mut self.out,
            &format!(
                "  public static final String MATERIALIZED_SCOPE_DIGEST = {};",
                quote(&self.scope.scope_digest)
            ),
        );
        line(&mut self.out, &format!("  private {class_name}() {{}}"));
        let signature_basis = self.signature_basis.clone();
        self.embed("signatureBasisText", &signature_basis);
        let basis = self.generation_basis.clone();
        self.embed("generationBasisText", &basis);
        self.emit_materialization_surface()?;
        self.helpers();
        for ty in self.types.clone() {
            if self.has_emitted_class(ty) {
                self.type_declaration(ty)?;
            }
        }
        for (id, contract) in self.contracts.clone().into_iter().enumerate() {
            self.port_codec(&contract, id)?;
        }
        for (index, provider) in self.providers.clone().iter().enumerate() {
            self.provider(index, provider)?;
        }
        self.signature_definitions()?;
        if self.problem.is_some() {
            self.composition()?;
        }
        line(
            &mut self.out,
            &format!("  private static final class {runtime_name} {{"),
        );
        let runtime = std::mem::take(&mut self.runtime);
        for text in runtime.lines() {
            line(&mut self.out, &format!("  {text}"));
        }
        line(&mut self.out, "  }");
        line(&mut self.out, "}");
        Ok(std::mem::take(&mut self.out))
    }

    fn emit_materialization_surface(&mut self) -> Result<()> {
        let rt = self.runtime_name.clone();
        let manifest_defs: Vec<String> = self
            .scope
            .materialized_definitions
            .iter()
            .map(|id| format!("value.add({});", quote(id)))
            .collect();
        let manifest_eps: Vec<String> = self
            .scope
            .materialized_entrypoints
            .iter()
            .map(|id| format!("value.add({});", quote(id)))
            .collect();
        let manifest_pub_types: Vec<String> = self
            .scope
            .materialized_public_types
            .iter()
            .map(|id| format!("value.add({});", quote(id)))
            .collect();
        let manifest_types: Vec<String> = self
            .scope
            .materialized_types
            .iter()
            .map(|id| format!("value.add({});", quote(id)))
            .collect();
        let defs_expr = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "List<String>",
            "new ArrayList<>()",
            "List.copyOf(value)",
            &manifest_defs,
        );
        let eps_expr = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "List<String>",
            "new ArrayList<>()",
            "List.copyOf(value)",
            &manifest_eps,
        );
        let pub_types_expr = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "List<String>",
            "new ArrayList<>()",
            "List.copyOf(value)",
            &manifest_pub_types,
        );
        let types_expr = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "List<String>",
            "new ArrayList<>()",
            "List.copyOf(value)",
            &manifest_types,
        );
        self.runtime_line(&format!(
            "  private static final TypeSignatures.MaterializationManifest MATERIALIZATION_MANIFEST = new TypeSignatures.MaterializationManifest({defs_expr},{eps_expr},{pub_types_expr},{types_expr});"
        ));
        self.runtime_line("  private static final TypeSignatures.MaterializationRequirement MATERIALIZATION_REQUIREMENT = new TypeSignatures.MaterializationRequirement(TypeSignatures.parseWire(signatureBasisText()),MATERIALIZED_SCOPE_DIGEST);");
        let library_definitions = list(&self.library, "definitions")?.to_vec();
        let mut all_def_entries = Vec::with_capacity(library_definitions.len());
        let mut mat_def_entries = Vec::new();
        for def in &library_definitions {
            let id = text(def, "id")?;
            all_def_entries.push(format!("value.add({});", quote(id)));
            if self.scope.is_definition_materialized(id) {
                let wire = text(def, "wire_identity")?;
                let kind = match tag(field(def, "shape")?)? {
                    "Value" => "VALUE",
                    "Message" => "MESSAGE",
                    "Operation" => "OPERATION",
                    "Symbol" => "SYMBOL",
                    _ => return Err(emission("unknown definition shape")),
                };
                mat_def_entries.push(format!(
                    "value.put({},new TypeSignatures.MaterializedDefinition({},{},TypeSignatures.DefinitionKind.{kind}));",
                    quote(id),
                    quote(id),
                    quote(wire),
                ));
            }
        }
        let all_defs_expr = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "Set<String>",
            "new HashSet<>()",
            "Set.copyOf(value)",
            &all_def_entries,
        );
        self.runtime_line(&format!(
            "  private static final Set<String> ALL_DEFINITION_IDS = {all_defs_expr};"
        ));
        let mat_defs_expr = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "Map<String,TypeSignatures.MaterializedDefinition>",
            "new HashMap<>()",
            "Map.copyOf(value)",
            &mat_def_entries,
        );
        self.runtime_line(&format!(
            "  private static final Map<String,TypeSignatures.MaterializedDefinition> MATERIALIZED_DEFINITIONS = {mat_defs_expr};"
        ));
        line(
            &mut self.out,
            &format!(
                "  public static SemanticGeneration.GenerationBasis signatureBasis() {{ return GenerationBasis.decode({rt}.generationBasisText()); }}"
            ),
        );
        line(
            &mut self.out,
            &format!(
                "  public static TypeSignatures.MaterializationManifest materializationManifest() {{ return {rt}.MATERIALIZATION_MANIFEST; }}"
            ),
        );
        line(
            &mut self.out,
            &format!(
                "  public static TypeSignatures.MaterializationRequirement materializationRequirement() {{ return {rt}.MATERIALIZATION_REQUIREMENT; }}"
            ),
        );
        line(
            &mut self.out,
            "  public static Runtime initializeFromBytes(byte[] compressedBytes) throws TypeSignatures.CompressedGraphFailure { return initializeFromBytes(compressedBytes,TypeSignatures.DEFAULT_MAX_DECOMPRESSED_BYTES); }",
        );
        line(
            &mut self.out,
            "  public static Runtime initializeFromBytes(byte[] compressedBytes,int maxBytes) throws TypeSignatures.CompressedGraphFailure { CheckedGeneration checked=TypeSignatures.admitCompressedGeneration(signatureBasis(),GRAPH_ASSET_SHA256,compressedBytes,maxBytes); return new Runtime(checked); }",
        );
        line(
            &mut self.out,
            "  public static Runtime initialize(CheckedGeneration checked) throws TypeSignatures.GenerationBasisMismatch { Objects.requireNonNull(checked,\"checked\"); GenerationBasis required=signatureBasis(); if(!checked.basis().equals(required)) throw new TypeSignatures.GenerationBasisMismatch(checked.basis(),required); return new Runtime(checked); }",
        );
        line(
            &mut self.out,
            "  public static TypeSignatures.CheckedMaterializationScope initializeWithRequirement(CheckedGeneration checked,TypeSignatures.MaterializationRequirement expected) throws TypeSignatures.MaterializationRequirementMismatch { return TypeSignatures.admitMaterializationRequirement(checked,materializationRequirement(),materializationManifest(),expected); }",
        );
        line(
            &mut self.out,
            &format!(
                "  public static TypeSignatures.MaterializationLookup<TypeSignatures.MaterializedDefinition> lookupDefinition(String targetId) {{ TypeSignatures.MaterializedDefinition def={rt}.MATERIALIZED_DEFINITIONS.get(targetId); if(def!=null) return new TypeSignatures.Materialized<>(def); if({rt}.ALL_DEFINITION_IDS.contains(targetId)) return new TypeSignatures.NotMaterialized<>(targetId,MATERIALIZED_SCOPE_DIGEST); return new TypeSignatures.UnknownTarget<>(targetId); }}"
            ),
        );
        let ep_def_entries: Vec<String> = self
            .definitions
            .iter()
            .map(|def| Ok(format!("value.add({});", quote(text(def, "id")?))))
            .collect::<Result<Vec<_>>>()?;
        let ep_defs_expr = collection(
            &mut self.runtime,
            &mut self.initializer_id,
            "Set<String>",
            "new HashSet<>()",
            "Set.copyOf(value)",
            &ep_def_entries,
        );
        self.runtime_line(&format!(
            "  private static final Set<String> MATERIALIZED_ENTRYPOINT_DEFINITIONS = {ep_defs_expr};"
        ));
        line(&mut self.out, "  public static final class Runtime {");
        line(
            &mut self.out,
            "    private final CheckedGeneration checked;",
        );
        line(&mut self.out, "    private final Context context;");
        line(
            &mut self.out,
            "    private final TypeSignatures.TypeSignatureLibrary library;",
        );
        line(
            &mut self.out,
            "    private final List<WireValue> annotations;",
        );
        line(
            &mut self.out,
            "    private final Map<String,WireValue> declarations;",
        );
        line(
            &mut self.out,
            "    private final Map<String,Codec<?>> codecs;",
        );
        line(&mut self.out, "    private final Set<String> allTypeIds;");
        line(&mut self.out, &format!("    private Runtime(CheckedGeneration checked) {{ this.checked=Objects.requireNonNull(checked); this.context=checked.valueContext(); this.library=TypeSignatures.TypeSignatureLibrary.ofChecked(checked); this.annotations=List.copyOf(this.library.annotations()); Map<String,WireValue> decls=new LinkedHashMap<>(); for(WireValue def:this.library.definitions()){{ String id=SemanticValues.s(SemanticValues.f(def,\"id\")); if({rt}.MATERIALIZED_ENTRYPOINT_DEFINITIONS.contains(id)) decls.put(id,def); }} this.declarations=Collections.unmodifiableMap(decls); Set<String> typeIds=new HashSet<>(); for(WireValue node:this.library.nodes()){{ typeIds.add(SemanticValues.s(SemanticValues.f(node,\"id\"))); }} this.allTypeIds=Set.copyOf(typeIds); this.codecs={rt}.buildCodecs(this); }}"));
        line(
            &mut self.out,
            "    public CheckedGeneration checked() { return checked; }",
        );
        line(
            &mut self.out,
            "    public TypeSignatures.TypeSignatureLibrary library() { return library; }",
        );
        line(
            &mut self.out,
            "    public List<WireValue> annotations() { return annotations; }",
        );
        line(&mut self.out, "    public List<WireValue> annotations(WireValue target) { return annotations.stream().filter(value->SemanticValues.f(value,\"target\").equals(target)).toList(); }");
        line(
            &mut self.out,
            "    public Map<String,WireValue> declarations() { return declarations; }",
        );
        line(
            &mut self.out,
            "    public Map<String,Codec<?>> codecs() { return codecs; }",
        );
        line(&mut self.out, "    public void validateValue(String targetId,WireValue value) throws ValueRejection { context.validate(TypeSignatures.typeReference(targetId),value); }");
        line(&mut self.out, "    public TypeSignatures.MaterializationLookup<Codec<?>> lookupType(String targetId) { Codec<?> codec=codecs.get(targetId); if(codec!=null) return new TypeSignatures.Materialized<>(codec); if(allTypeIds.contains(targetId)) return new TypeSignatures.NotMaterialized<>(targetId,MATERIALIZED_SCOPE_DIGEST); return new TypeSignatures.UnknownTarget<>(targetId); }");
        if self.problem.is_some() {
            line(&mut self.out, &format!("    public RunResult run(Providers providers,Arguments arguments,NetworkEffect.NetworkState network) {{ return {rt}.run(this,providers,arguments,network); }}"));
            line(&mut self.out, &format!("    public ResumeResult resume(SemanticExecution.Execution execution,SemanticExecution.ExecutionObservation observation) {{ var result={rt}.mapProgress(this,SemanticExecution.resume(execution,observation)); if(result instanceof {rt}.ProgressRejected rejected) return new ResumeRejected(rejected.failure()); return new Progressed((({rt}.ProgressAccepted)result).progress()); }}"));
        }
        line(&mut self.out, "  }");
        Ok(())
    }

    fn helpers(&mut self) {
        let runtime_name = self.runtime_name.clone();
        let discriminator = quote(&self.tag_key);
        for helper in HELPERS {
            let text = helper
                .replace("$RUNTIME$", &runtime_name)
                .replace("$TAG$", &discriminator);
            self.runtime_line(&text);
        }
    }

    fn type_declaration(&mut self, ty: usize) -> Result<()> {
        let kind = tag(self.shape(ty)?)?.to_owned();
        match kind.as_str() {
            "Product" => self.product(ty),
            "TaggedUnion" => self.union(ty),
            "Array" => self.array(ty),
            "Sealed" => self.opaque_carrier(ty),
            "Never" => self.never(ty),
            _ => self.scalar_type(ty),
        }
    }

    fn integer_writer_helper(&self, ty: usize) -> Result<&'static str> {
        let spec = self.payload(self.shape(ty)?)?;
        let profile = &self.integer_profile;
        let name = match spec.get("domain").and_then(Value::as_str) {
            Some(domain) => domain.to_owned(),
            None => text(profile, "default_integer_domain")?.to_owned(),
        };
        let binding = list(profile, "integer_domains")?
            .iter()
            .find(|candidate| candidate.get("name").and_then(Value::as_str) == Some(name.as_str()))
            .ok_or_else(|| emission("integer domain unresolved"))?;
        let forms: Vec<&str> = list(binding, "forms")?
            .iter()
            .filter_map(|form| form.get("tag").and_then(Value::as_str))
            .collect();
        if forms.contains(&"Number") {
            return Ok("writeSkelIntNumber");
        }
        if forms.contains(&"IntegralDecimal") {
            return Ok("writeSkelIntDecimal");
        }
        if forms.contains(&"DecimalString") {
            return Ok("writeSkelIntString");
        }
        Err(emission("integer domain has no encoding form"))
    }

    pub(super) fn read_expr(&self, ty: usize, checked: &str, value: &str) -> Result<String> {
        self.read_expr_at(ty, checked, value, 0)
    }

    fn read_expr_at(&self, ty: usize, checked: &str, value: &str, depth: usize) -> Result<String> {
        let rt = &self.runtime_name;
        let type_ref = self.type_ref(ty);
        Ok(match tag(self.shape(ty)?)? {
            "Boolean" => format!("{rt}.readSkelBool({value})"),
            "Integer" => format!("{rt}.readSkelInt(_rt,{type_ref},{value})"),
            "Decimal" => format!("{rt}.readSkelDec({value})"),
            "String" => format!("{rt}.readSkelStr(_rt,{type_ref},{value})"),
            "Bytes" | "RawBody" => format!("{rt}.readSkelBytes(_rt,{checked},{value})"),
            "Unit" => format!("{rt}.readSkelUnit()"),
            "Unknown" => value.to_owned(),
            "Never" => format!("{rt}.<{}>readSkelNever({type_ref},{value})", self.name(ty)?),
            "Sealed" => {
                if self.is_public(ty) {
                    format!("{}.decoded(_rt,{checked},{value})", self.name(ty)?)
                } else {
                    value.to_owned()
                }
            }
            "Array" => {
                if self.has_emitted_class(ty) {
                    format!("{}.decoded(_rt,{checked},{value})", self.name(ty)?)
                } else {
                    let item_contract = field(self.payload(self.shape(ty)?)?, "item")?;
                    let item =
                        self.index_of(text(field(item_contract, "type_ref")?, "definition_name")?)?;
                    let nullable = flag(item_contract, "nullable")?;
                    let c_var = format!("_c{depth}");
                    let v_var = format!("_v{depth}");
                    let inner = self.read_expr_at(item, &c_var, &v_var, depth + 1)?;
                    if nullable {
                        format!(
                            "{rt}.readSkelNullableArray(_rt,{checked},{value},(_r{depth},{c_var},{v_var})->{inner})"
                        )
                    } else {
                        format!("{rt}.readSkelArray(_rt,{checked},{value},(_r{depth},{c_var},{v_var})->{inner})")
                    }
                }
            }
            "Alias" => {
                if self.is_public(ty) {
                    format!("{}.decoded(_rt,{checked},{value})", self.name(ty)?)
                } else {
                    let target = self.resolve_alias_index(ty)?;
                    self.read_expr_at(target, checked, value, depth)?
                }
            }
            _ => format!("{}.decoded(_rt,{checked},{value})", self.name(ty)?),
        })
    }

    pub(super) fn write_expr(&self, ty: usize, value: &str) -> Result<String> {
        self.write_expr_at(ty, value, 0)
    }

    fn write_expr_at(&self, ty: usize, value: &str, depth: usize) -> Result<String> {
        let rt = &self.runtime_name;
        let type_ref = self.type_ref(ty);
        Ok(match tag(self.shape(ty)?)? {
            "Boolean" => format!("{rt}.writeSkelBool({type_ref},{value})"),
            "Integer" => format!(
                "{rt}.{}({type_ref},{value})",
                self.integer_writer_helper(ty)?
            ),
            "Decimal" => format!("{rt}.writeSkelDec({type_ref},{value})"),
            "String" => format!("{rt}.writeSkelStr(_rt,{type_ref},{value})"),
            "Bytes" | "RawBody" => format!("{rt}.writeSkelBytes(_rt,{type_ref},{value})"),
            "Unit" => format!("{rt}.writeSkelUnit({type_ref},{value})"),
            "Unknown" => format!("{rt}.writeSkelUnknown({type_ref},{value})"),
            "Never" => format!("{rt}.writeSkelNever({type_ref},{value})"),
            "Sealed" => {
                if self.is_public(ty) {
                    format!("{rt}.nonNull({value},{type_ref},List.of()).rawWire(_rt)")
                } else {
                    format!("{rt}.writeSkelUnknown({type_ref},{value})")
                }
            }
            "Array" => {
                if self.has_emitted_class(ty) {
                    format!("{rt}.nonNull({value},{type_ref},List.of()).rawWire(_rt)")
                } else {
                    let item_contract = field(self.payload(self.shape(ty)?)?, "item")?;
                    let item =
                        self.index_of(text(field(item_contract, "type_ref")?, "definition_name")?)?;
                    let nullable = flag(item_contract, "nullable")?;
                    let v_var = format!("_w{depth}");
                    let inner = self.write_expr_at(item, &v_var, depth + 1)?;
                    if nullable {
                        format!("{rt}.writeSkelNullableArray(_rt,{type_ref},{value},(_rw{depth},{v_var})->{inner})")
                    } else {
                        format!("{rt}.writeSkelArray(_rt,{type_ref},{value},(_rw{depth},{v_var})->{inner})")
                    }
                }
            }
            "Alias" => {
                if self.is_public(ty) {
                    format!("{rt}.nonNull({value},{type_ref},List.of()).rawWire(_rt)")
                } else {
                    let target = self.resolve_alias_index(ty)?;
                    self.write_expr_at(target, value, depth)?
                }
            }
            _ => format!("{rt}.nonNull({value},{type_ref},List.of()).rawWire(_rt)"),
        })
    }

    fn scalar_type(&mut self, ty: usize) -> Result<()> {
        let name = self.name(ty)?;
        let kind = tag(self.shape(ty)?)?.to_owned();
        let rt = self.runtime_name.clone();
        let type_ref = self.type_ref(ty);
        let target = if kind == "Alias" {
            self.resolve_alias_index(ty)?
        } else {
            ty
        };
        let stored = self.storage(target)?;
        line(
            &mut self.out,
            &format!("  public static final class {name} {{"),
        );
        line(&mut self.out, &format!("    private final {stored} value;"));
        line(&mut self.out, &format!("    private {name}({stored} value) throws ValueRejection {{ this.value={rt}.nonNull(value,{type_ref},List.of()); }}"));
        line(&mut self.out, &format!("    public static {name} of(Runtime _rt,{stored} value) throws ValueRejection {{ {name} result=new {name}(value); _rt.context.validate({type_ref},result.rawWire(_rt)); return result; }}"));
        let decode = self.read_expr(target, "checked", "value")?;
        line(&mut self.out, &format!("    private static {name} decoded(Runtime _rt,necoherence.semantic.Checked checked,WireValue value) throws ValueRejection {{ return new {name}({decode}); }}"));
        line(&mut self.out, &format!("    public static {name} fromWire(Runtime _rt,WireValue value) throws ValueRejection {{ necoherence.semantic.Checked checked=_rt.context.check({type_ref},value); return decoded(_rt,checked,value); }}"));
        line(&mut self.out, &format!("    public static {name} decode(Runtime _rt,String text) throws ValueRejection {{ necoherence.semantic.Checked checked=_rt.context.decodeChecked({type_ref},text); return decoded(_rt,checked,checked.value()); }}"));
        line(&mut self.out, &format!("    public static {name} decodeWithDefaults(Runtime _rt,String text) throws ValueRejection {{ necoherence.semantic.Checked checked=_rt.context.decodeCheckedWithDefaults({type_ref},text); return decoded(_rt,checked,checked.value()); }}"));
        line(
            &mut self.out,
            &format!("    public {stored} value() {{ return value; }}"),
        );
        let raw = self.write_expr(target, "value")?;
        line(
            &mut self.out,
            &format!("    private WireValue rawWire(Runtime _rt) throws ValueRejection {{ return {raw}; }}"),
        );
        line(&mut self.out, &format!("    public WireValue wire(Runtime _rt) throws ValueRejection {{ WireValue value=rawWire(_rt); _rt.context.validate({type_ref},value); return value; }}"));
        line(&mut self.out, "    public String encode(Runtime _rt) throws ValueRejection { return SemanticValues.encodeWire(wire(_rt)); }");
        line(&mut self.out, "  }");
        Ok(())
    }

    fn fields_of(&self, specs: &[Value]) -> Result<Vec<Field>> {
        let rt = &self.runtime_name;
        let mut fields = Vec::new();
        for spec in specs {
            let wire = text(spec, "wire_name")?.to_owned();
            let java = field_identifier(&wire);
            let slot = field(spec, "slot")?;
            let contract = self.graph_contract(slot)?;
            let port = self.port_index(&contract)?;
            fields.push(Field {
                java_type: self.native_port(&contract)?,
                write: format!("{rt}.wirePort{port}(_rt,{java})"),
                reference: self.reference_of(contract.ty)?,
                wire,
                name: java,
            });
        }
        Ok(fields)
    }

    pub(super) fn port_index(&self, contract: &Contract) -> Result<usize> {
        self.contracts
            .iter()
            .position(|known| known == contract)
            .ok_or_else(|| emission("unregistered contract"))
    }

    fn ensure_product_skeleton(&mut self, skel_id: usize, arity: usize) {
        if !self.emitted_product_skeletons.insert(skel_id) {
            return;
        }
        self.runtime_line(&format!(
            "  private static <T> T readSkelProduct_{skel_id}(Runtime _rt,WireValue value,Set<String> known,String[] wireNames,SlotReader[] readers,ProductFactory<T> factory) throws ValueRejection {{ ObjectValue object=(ObjectValue)value; Object[] values=new Object[{arity}]; for(int i=0;i<{arity};i++) values[i]=readers[i].read(_rt,field(object.get(wireNames[i]))); return factory.make(values,extras(object,known),object.members().stream().map(Member::key).toList()); }}"
        ));
        self.runtime_line(&format!(
            "  private static WireValue writeSkelProduct_{skel_id}(String[] wireNames,List<Slot<WireValue>> slots,Map<String,WireValue> extra,List<String> order) {{ List<Member> fields=new ArrayList<>(); for(int i=0;i<{arity};i++) put(fields,wireNames[i],slots.get(i)); for(var entry:extra.entrySet()) fields.add(new Member(entry.getKey(),entry.getValue())); return SemanticValues.orderedObject(fields,order); }}"
        ));
    }

    fn ensure_union_skeleton(&mut self, skel_id: usize, internal_flags: &[bool]) {
        if !self.emitted_union_skeletons.insert(skel_id) {
            return;
        }
        let count = internal_flags.len();
        let flags_lit = internal_flags
            .iter()
            .map(|flag| if *flag { "true" } else { "false" })
            .collect::<Vec<_>>()
            .join(",");
        self.runtime_line(&format!(
            "  private static <T> T readSkelUnion_{skel_id}(Runtime _rt,necoherence.semantic.Checked checked,WireValue reference,WireValue value,List<Reader<T>> readers) throws ValueRejection {{ int idx=_rt.context.selectBranch(reference,value); if(idx>=0&&idx<{count}) return readers.get(idx).read(_rt,checked,value); throw new ValueRejection(reference,List.of(),SimpleValueCondition.NO_BRANCH_SELECTED,List.of(),new Present<>(necoherence.semantic.WireJson.fromWire(value))); }}"
        ));
        self.runtime_line(&format!(
            "  private static final boolean[] SKEL_UNION_INTERNAL_{skel_id}=new boolean[]{{{flags_lit}}};"
        ));
        self.runtime_line(&format!(
            "  private static WireValue writeSkelUnion_{skel_id}(WireValue reference,int branchIndex,String wireTag,WireValue encoded) throws ValueRejection {{ return SKEL_UNION_INTERNAL_{skel_id}[branchIndex] ? tagged(reference,encoded,wireTag) : encoded; }}"
        ));
    }

    fn product(&mut self, ty: usize) -> Result<()> {
        let name = self.name(ty)?;
        let def_name = self.definition_name(ty)?;
        let skel_id = self
            .table
            .node_skeleton(&def_name)
            .ok_or_else(|| emission("missing product skeleton"))?
            .0;
        let public = self.is_public(ty);
        let rt = self.runtime_name.clone();
        let type_ref = self.type_ref(ty);
        let specs = list(self.payload(self.shape(ty)?)?, "fields")?.to_vec();
        let mut seen = HashSet::new();
        for spec in &specs {
            let java = field_identifier(text(spec, "wire_name")?);
            if !seen.insert(java.clone()) || java == "extra" {
                return Err(emission(format!("Java field collision: {name}.{java}")));
            }
        }
        let mut fields = self.fields_of(&specs)?;
        fields.push(Field {
            wire: String::new(),
            name: "extra".to_owned(),
            java_type: "Map<String,WireValue>".to_owned(),
            write: String::new(),
            reference: self.reference_of(ty)?,
        });
        let meta_wires: Vec<String> = self
            .table
            .meta(&def_name)
            .map(|meta| meta.fields.iter().map(|(wire, _)| quote(wire)).collect())
            .ok_or_else(|| emission("missing product wire meta"))?;
        self.ensure_product_skeleton(skel_id, meta_wires.len());
        line(
            &mut self.out,
            &format!("  public static final class {name} {{"),
        );
        line(
            &mut self.out,
            &format!(
                "    private static final String[] WIRE_NAMES=new String[]{{{}}};",
                meta_wires.join(",")
            ),
        );
        line(
            &mut self.out,
            &format!(
                "    private static final Set<String> KNOWN=Set.of({});",
                meta_wires.join(",")
            ),
        );
        let (_, known) = fields
            .split_last()
            .ok_or_else(|| emission("product fields"))?;
        let comma = if known.is_empty() { "" } else { "," };
        self.data_class(
            &name,
            &fields,
            "      this.extra=Collections.unmodifiableMap(new LinkedHashMap<>(extra));",
            false,
            true,
            !public,
            &type_ref,
        )?;
        if public {
            let mut local = "result".to_owned();
            while fields.iter().any(|field| field.name == local) {
                local.push('_');
            }
            let rt_comma = if fields.is_empty() { "" } else { "," };
            let known_rt_comma = if known.is_empty() { "" } else { "," };
            line(&mut self.out, &format!("    public static {name} of(Runtime _rt{rt_comma}{}) throws ValueRejection {{ extra={rt}.copyExtra(extra,KNOWN,{type_ref}); {name} {local}=new {name}({}); _rt.context.validate({type_ref},{local}.rawWire(_rt)); return {local}; }}", parameters(&fields), arguments(&fields)));
            line(&mut self.out, &format!("    public static {name} of(Runtime _rt{known_rt_comma}{}) throws ValueRejection {{ return of(_rt{known_rt_comma}{}{comma}Map.of()); }}", parameters(known), arguments(known)));
        } else {
            line(
                &mut self.out,
                &format!(
                    "    public {name}({}) throws ValueRejection {{ this({}{comma}Map.of()); }}",
                    parameters(known),
                    arguments(known)
                ),
            );
        }
        let mut reader_lambdas = Vec::with_capacity(known.len());
        let mut ctor_casts = Vec::with_capacity(known.len());
        for (idx, spec) in specs.iter().enumerate() {
            let contract = self.graph_contract(field(spec, "slot")?)?;
            let port = self.port_index(&contract)?;
            reader_lambdas.push(format!("{rt}::readPort{port}"));
            let java_ty = known
                .get(idx)
                .ok_or_else(|| emission("product field index"))?
                .java_type
                .as_str();
            ctor_casts.push(format!("({java_ty})_vals[{idx}]"));
        }
        let ctor_args = if ctor_casts.is_empty() {
            "_extra,_order".to_owned()
        } else {
            format!("{},_extra,_order", ctor_casts.join(","))
        };
        line(&mut self.out, &format!("    @SuppressWarnings(\"unchecked\") private static {name} decoded(Runtime _rt,necoherence.semantic.Checked checked,WireValue value) throws ValueRejection {{ return {rt}.readSkelProduct_{skel_id}(_rt,value,KNOWN,WIRE_NAMES,new {rt}.SlotReader[]{{{}}},(_vals,_extra,_order)->new {name}({ctor_args})); }}", reader_lambdas.join(",")));
        if public {
            self.common_decode(&name, ty)?;
        }
        let slot_writes: Vec<String> = known.iter().map(|field| field.write.clone()).collect();
        line(&mut self.out, &format!("    private WireValue rawWire(Runtime _rt) throws ValueRejection {{ return {rt}.writeSkelProduct_{skel_id}(WIRE_NAMES,List.of({}),extra,_memberOrder); }}", slot_writes.join(",")));
        if public {
            self.common_encode(ty)?;
        }
        line(&mut self.out, "  }");
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn data_class(
        &mut self,
        name: &str,
        fields: &[Field],
        special: &str,
        validate_ports: bool,
        ordered: bool,
        public_ordered_ctor: bool,
        type_ref: &str,
    ) -> Result<()> {
        let rt = self.runtime_name.clone();
        for field in fields {
            line(
                &mut self.out,
                &format!("    private final {} {};", field.java_type, field.name),
            );
        }
        if ordered {
            line(
                &mut self.out,
                "    private final List<String> _memberOrder;",
            );
            if public_ordered_ctor {
                let forwarded: Vec<String> = fields
                    .iter()
                    .map(|field| {
                        if field.name == "extra" {
                            format!("{rt}.copyExtra(extra,KNOWN,{type_ref})")
                        } else {
                            field.name.clone()
                        }
                    })
                    .collect();
                line(
                    &mut self.out,
                    &format!(
                        "    public {name}({}) throws ValueRejection {{ this({},List.of()); }}",
                        parameters(fields),
                        forwarded.join(",")
                    ),
                );
            } else {
                line(
                    &mut self.out,
                    &format!(
                        "    private {name}({}) throws ValueRejection {{ this({},List.of()); }}",
                        parameters(fields),
                        arguments(fields)
                    ),
                );
            }
        }
        let order = if ordered {
            ",List<String> _memberOrder"
        } else {
            ""
        };
        line(
            &mut self.out,
            &format!(
                "    private {name}({}{order}) throws ValueRejection {{",
                parameters(fields)
            ),
        );
        for field in fields {
            if field.name != "extra" || special.is_empty() {
                line(&mut self.out, &format!(
                    "      this.{n}={rt}.nonNull({n},TypeSignatures.parseWire({}),List.of(SemanticValues.variant(\"Field\",new StringValue({}))));",
                    quote(&wire_text(&field.reference)),
                    quote(&field.wire),
                    n = field.name
                ));
            }
        }
        if !special.is_empty() {
            line(&mut self.out, special);
        }
        if ordered {
            line(
                &mut self.out,
                "      this._memberOrder=List.copyOf(_memberOrder);",
            );
        }
        line(&mut self.out, "    }");
        for field in fields {
            line(
                &mut self.out,
                &format!(
                    "    public {} {}() {{ return {}; }}",
                    field.java_type, field.name, field.name
                ),
            );
        }
        if validate_ports {
            line(
                &mut self.out,
                "    public void validate(Runtime _rt) throws ValueRejection {",
            );
            for field in fields {
                line(&mut self.out, &format!("      {};", field.write));
            }
            line(&mut self.out, "    }");
        }
        Ok(())
    }

    fn common_decode(&mut self, name: &str, ty: usize) -> Result<()> {
        let type_ref = self.type_ref(ty);
        line(&mut self.out, &format!("    public static {name} fromWire(Runtime _rt,WireValue value) throws ValueRejection {{ necoherence.semantic.Checked checked=_rt.context.check({type_ref},value); return decoded(_rt,checked,value); }}"));
        line(&mut self.out, &format!("    public static {name} decode(Runtime _rt,String text) throws ValueRejection {{ necoherence.semantic.Checked checked=_rt.context.decodeChecked({type_ref},text); return decoded(_rt,checked,checked.value()); }}"));
        line(&mut self.out, &format!("    public static {name} decodeWithDefaults(Runtime _rt,String text) throws ValueRejection {{ necoherence.semantic.Checked checked=_rt.context.decodeCheckedWithDefaults({type_ref},text); return decoded(_rt,checked,checked.value()); }}"));
        Ok(())
    }

    fn common_encode(&mut self, ty: usize) -> Result<()> {
        let type_ref = self.type_ref(ty);
        line(&mut self.out, &format!("    public WireValue wire(Runtime _rt) throws ValueRejection {{ WireValue value=rawWire(_rt); _rt.context.validate({type_ref},value); return value; }}"));
        line(&mut self.out, "    public String encode(Runtime _rt) throws ValueRejection { return SemanticValues.encodeWire(wire(_rt)); }");
        Ok(())
    }

    fn opaque_carrier(&mut self, ty: usize) -> Result<()> {
        let name = self.name(ty)?;
        let type_ref = self.type_ref(ty);
        line(&mut self.out, &format!("  public static final class {name} {{ private final WireValue value; private {name}(WireValue value){{this.value=value;}} public static {name} fromWire(Runtime _rt,WireValue value) throws ValueRejection {{ _rt.context.validate({type_ref},value); return new {name}(value); }} private static {name} decoded(Runtime _rt,necoherence.semantic.Checked checked,WireValue value){{return new {name}(value);}} public WireValue value(){{return value;}} private WireValue rawWire(Runtime _rt){{return value;}} public String encode(Runtime _rt) throws ValueRejection {{ _rt.context.validate({type_ref},value); return SemanticValues.encodeWire(value); }} }}"));
        Ok(())
    }

    fn never(&mut self, ty: usize) -> Result<()> {
        let name = self.name(ty)?;
        line(&mut self.out, &format!("  public enum {name} {{}}"));
        Ok(())
    }

    fn array(&mut self, ty: usize) -> Result<()> {
        let name = self.name(ty)?;
        let public = self.is_public(ty);
        let rt = self.runtime_name.clone();
        let type_ref = self.type_ref(ty);
        let item_contract = field(self.payload(self.shape(ty)?)?, "item")?;
        let item = self.index_of(text(field(item_contract, "type_ref")?, "definition_name")?)?;
        let nullable = flag(item_contract, "nullable")?;
        let item_storage = self.storage(item)?;
        let item_type = if nullable {
            format!("Nullable<{item_storage}>")
        } else {
            item_storage.clone()
        };
        let item_read = self.read_expr_at(item, "_c0", "_v0", 1)?;
        let item_write = self.write_expr_at(item, "_w0", 1)?;
        let decode_list = if nullable {
            format!("{rt}.readSkelNullableArray(_rt,checked,value,(_r0,_c0,_v0)->{item_read})")
        } else {
            format!("{rt}.readSkelArray(_rt,checked,value,(_r0,_c0,_v0)->{item_read})")
        };
        let encode_list = if nullable {
            format!("{rt}.writeSkelNullableArray(_rt,{type_ref},items,(_rw0,_w0)->{item_write})")
        } else {
            format!("{rt}.writeSkelArray(_rt,{type_ref},items,(_rw0,_w0)->{item_write})")
        };
        line(
            &mut self.out,
            &format!("  public static final class {name} {{"),
        );
        line(
            &mut self.out,
            &format!("    private final List<{item_type}> items;"),
        );
        let ctor_vis = if public { "private" } else { "public" };
        line(&mut self.out, &format!("    {ctor_vis} {name}(List<{item_type}> items) throws ValueRejection {{ {rt}.nonNull(items,{type_ref},List.of()); for(int i=0;i<items.size();i++) {rt}.nonNull(items.get(i),{type_ref},List.of(SemanticValues.variant(\"Index\",new StringValue(Integer.toString(i))))); this.items=List.copyOf(items); }}"));
        if public {
            line(&mut self.out, &format!("    public static {name} of(Runtime _rt,List<{item_type}> items) throws ValueRejection {{ {name} result=new {name}(items); _rt.context.validate({type_ref},result.rawWire(_rt)); return result; }}"));
        }
        line(&mut self.out, &format!("    private static {name} decoded(Runtime _rt,necoherence.semantic.Checked checked,WireValue value) throws ValueRejection {{ return new {name}({decode_list}); }}"));
        if public {
            self.common_decode(&name, ty)?;
        }
        line(
            &mut self.out,
            &format!("    public List<{item_type}> items() {{ return items; }}"),
        );
        line(
            &mut self.out,
            &format!(
                "    private WireValue rawWire(Runtime _rt) throws ValueRejection {{ return {encode_list}; }}"
            ),
        );
        if public {
            self.common_encode(ty)?;
        }
        line(&mut self.out, "  }");
        Ok(())
    }

    fn union(&mut self, ty: usize) -> Result<()> {
        let name = self.name(ty)?;
        let def_name = self.definition_name(ty)?;
        let skel_id = self
            .table
            .node_skeleton(&def_name)
            .ok_or_else(|| emission("missing union skeleton"))?
            .0;
        let public = self.is_public(ty);
        let rt = self.runtime_name.clone();
        let type_ref = self.type_ref(ty);
        let branches = list(self.payload(self.shape(ty)?)?, "branches")?.to_vec();
        if branches.is_empty() {
            line(
                &mut self.out,
                &format!("  public static final class {name} {{"),
            );
            line(&mut self.out, &format!("    private {name}() {{}}"));
            line(&mut self.out, &format!("    private WireValue rawWire(Runtime _rt) throws ValueRejection {{ throw new ValueRejection({type_ref},List.of(),SimpleValueCondition.NO_BRANCH_SELECTED,List.of(),new NullSlot<>()); }}"));
            line(&mut self.out, &format!("    private static {name} decoded(Runtime _rt,necoherence.semantic.Checked checked,WireValue value) throws ValueRejection {{ throw new ValueRejection({type_ref},List.of(),SimpleValueCondition.NO_BRANCH_SELECTED,List.of(),new Present<>(necoherence.semantic.WireJson.fromWire(value))); }}"));
            if public {
                self.common_decode(&name, ty)?;
                self.common_encode(ty)?;
            }
            line(&mut self.out, "  }");
            return Ok(());
        }
        let internal_flags: Vec<bool> = match self.table.shape(crate::skeleton::SkeletonId(skel_id))
        {
            Some(crate::skeleton::SkeletonShape::TaggedUnion {
                branches: skel_branches,
            }) => skel_branches.iter().map(|b| b.internal_tag).collect(),
            _ => return Err(emission("union skeleton mismatch")),
        };
        self.ensure_union_skeleton(skel_id, &internal_flags);
        let mut variants = Vec::new();
        for index in 0..branches.len() {
            let variant = format!("{name}Branch{index}");
            self.reserve(&variant)?;
            variants.push(variant);
        }
        line(
            &mut self.out,
            &format!(
                "  public static abstract sealed class {name} permits {} {{",
                variants.join(",")
            ),
        );
        line(&mut self.out, &format!("    private {name}() {{}}"));
        line(
            &mut self.out,
            "    abstract WireValue rawWire(Runtime _rt) throws ValueRejection;",
        );
        let mut branch_readers = Vec::with_capacity(branches.len());
        for (index, branch) in branches.iter().enumerate() {
            let target = self.index_of(text(field(branch, "target")?, "definition_name")?)?;
            let read = self.read_expr_at(target, "_uc", "_uv", 1)?;
            branch_readers.push(format!("(_ur,_uc,_uv)->new {name}Branch{index}({read})"));
        }
        line(
            &mut self.out,
            &format!(
                "    private static {name} decoded(Runtime _rt,necoherence.semantic.Checked checked,WireValue value) throws ValueRejection {{ return {rt}.readSkelUnion_{skel_id}(_rt,checked,{type_ref},value,List.of({})); }}",
                branch_readers.join(",")
            ),
        );
        if public {
            self.common_decode(&name, ty)?;
            self.common_encode(ty)?;
        }
        line(&mut self.out, "  }");
        for (index, branch) in branches.iter().enumerate() {
            let target = self.index_of(text(field(branch, "target")?, "definition_name")?)?;
            let variant = format!("{name}Branch{index}");
            let java_type = self.storage(target)?;
            let write = self.write_expr(target, "value")?;
            let encoded = format!(
                "{rt}.writeSkelUnion_{skel_id}({type_ref},{index},{},{write})",
                quote(text(branch, "wire_tag")?)
            );
            line(
                &mut self.out,
                &format!("  public static final class {variant} extends {name} {{"),
            );
            line(
                &mut self.out,
                &format!("    private final {java_type} value;"),
            );
            if public {
                line(&mut self.out, &format!("    private {variant}({java_type} value) throws ValueRejection {{ this.value={rt}.nonNull(value,{type_ref},List.of()); }}"));
                line(&mut self.out, &format!("    public static {variant} of(Runtime _rt,{java_type} value) throws ValueRejection {{ {variant} result=new {variant}(value); _rt.context.validate({type_ref},result.rawWire(_rt)); return result; }}"));
            } else {
                line(&mut self.out, &format!("    public {variant}({java_type} value) throws ValueRejection {{ this.value={rt}.nonNull(value,{type_ref},List.of()); }}"));
            }
            line(
                &mut self.out,
                &format!("    public {java_type} value() {{ return value; }}"),
            );
            line(
                &mut self.out,
                &format!("    WireValue rawWire(Runtime _rt) throws ValueRejection {{ return {encoded}; }}"),
            );
            line(&mut self.out, "  }");
        }
        Ok(())
    }

    pub(super) fn port_codec(&mut self, contract: &Contract, id: usize) -> Result<()> {
        let ty = contract.ty;
        let type_ref = self.type_ref(ty);
        let storage = self.storage(ty)?;
        let native = self.native_port(contract)?;
        let (required, nullable) = (contract.required, contract.nullable);
        let read_scalar = self.read_expr(ty, "checked", "scalar(value)")?;
        self.runtime_line(&format!("  private static {native} readPort{id}(Runtime _rt,Slot<WireValue> value) throws ValueRejection {{ necoherence.semantic.Checked checked=_rt.context.checkSlot({type_ref},{required},{nullable},value);"));
        if required && !nullable {
            self.runtime_line(&format!("    return {read_scalar};"));
        } else if required {
            self.runtime_line(&format!("    return value instanceof NullSlot<WireValue> ? new Null<>() : new NonNull<>({read_scalar});"));
        } else if !nullable {
            self.runtime_line(&format!("    return value instanceof Absent<WireValue> ? Optional.empty() : Optional.of({read_scalar});"));
        } else {
            self.runtime_line(&format!("    if(value instanceof Absent<WireValue>) return new Absent<>(); if(value instanceof NullSlot<WireValue>) return new NullSlot<>(); return new Present<>({read_scalar});"));
        }
        self.runtime_line("  }");
        self.runtime_line(&format!("  private static Slot<WireValue> wirePort{id}(Runtime _rt,{native} value) throws ValueRejection {{ nonNull(value,{type_ref},List.of()); Slot<WireValue> result;"));
        if required && !nullable {
            let write = self.write_expr(ty, "value")?;
            self.runtime_line(&format!("    result=new Present<>({write});"));
        } else if required {
            let write = self.write_expr(ty, &format!("((NonNull<{storage}>)value).value()"))?;
            self.runtime_line(&format!(
                "    result=value instanceof Null<{storage}> ? new NullSlot<>() : new Present<>({write});"
            ));
        } else if !nullable {
            let write = self.write_expr(ty, "value.get()")?;
            self.runtime_line(&format!(
                "    result=value.isEmpty() ? new Absent<>() : new Present<>({write});"
            ));
        } else {
            let write = self.write_expr(ty, "_p")?;
            self.runtime_line(&format!(
                "    result=wireSlot(_rt,value,(_rw,_p)->{write});"
            ));
        }
        self.runtime_line(&format!("    _rt.context.validateSlot({type_ref},{required},{nullable},result); return result; }}"));
        self.runtime_line(&format!(
            "  private static Slot<{storage}> liftPort{id}({native} value) {{"
        ));
        if required && !nullable {
            self.runtime_line("    return new Present<>(value);");
        } else if required {
            self.runtime_line(&format!("    return value instanceof Null<{storage}> ? new NullSlot<>() : new Present<>((({}<{storage}>)value).value());", "NonNull"));
        } else if !nullable {
            self.runtime_line(
                "    return value.isEmpty() ? new Absent<>() : new Present<>(value.get());",
            );
        } else {
            self.runtime_line("    return value;");
        }
        self.runtime_line("  }");
        Ok(())
    }

    pub(super) fn port_class(
        &mut self,
        name: &str,
        ports: &[Port],
        extension: &str,
        extra_methods: &str,
    ) -> Result<()> {
        let mut fields = Vec::new();
        let mut names = HashSet::new();
        let rt = self.runtime_name.clone();
        for port in ports {
            let java = field_identifier(&port.id);
            if !names.insert(java.clone()) {
                return Err(emission(format!("Java port identifier collision: {java}")));
            }
            let index = self.port(port.contract.clone());
            fields.push(Field {
                wire: port.id.clone(),
                name: java.clone(),
                java_type: self.native_port(&port.contract)?,
                write: format!("{rt}.wirePort{index}(_rt,{java})"),
                reference: self.reference_of(port.contract.ty)?,
            });
        }
        line(
            &mut self.out,
            &format!("  public static final class {name}{extension} {{"),
        );
        self.data_class(name, &fields, "", true, false, false, "")?;
        let mut local = "result".to_owned();
        while fields.iter().any(|field| field.name == local) {
            local.push('_');
        }
        let rt_comma = if fields.is_empty() { "" } else { "," };
        line(&mut self.out, &format!("    public static {name} of(Runtime _rt{rt_comma}{}) throws ValueRejection {{ {name} {local}=new {name}({}); {local}.validate(_rt); return {local}; }}", parameters(&fields), arguments(&fields)));
        if !extra_methods.is_empty() {
            line(&mut self.out, extra_methods);
        }
        line(&mut self.out, "  }");
        Ok(())
    }
}

pub(super) fn parameters(fields: &[Field]) -> String {
    fields
        .iter()
        .map(|field| format!("{} {}", field.java_type, field.name))
        .collect::<Vec<_>>()
        .join(",")
}

pub(super) fn arguments(fields: &[Field]) -> String {
    fields
        .iter()
        .map(|field| field.name.clone())
        .collect::<Vec<_>>()
        .join(",")
}
