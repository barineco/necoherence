// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use crate::renderer::RenderFailure;
use necoherence::semantic_types::{BranchSelector, SealedLeaf};
use necoherence::type_signatures::{
    Shape, SignatureDefinitionShape, SignatureExtraMembers, TypeNodeInput, TypeSignatureLibrary,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkeletonId(pub usize);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SealedLeafSkeleton {
    String(Option<String>),
    Integer(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SlotSkeleton {
    pub required: bool,
    pub nullable: bool,
    pub skeleton: SkeletonId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ElementSkeleton {
    pub nullable: bool,
    pub skeleton: SkeletonId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BranchSkeleton {
    pub internal_tag: bool,
    pub target: SkeletonId,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SkeletonShape {
    Boolean,
    Integer {
        domain: Option<String>,
    },
    Decimal,
    String {
        wrapper: Option<String>,
    },
    Bytes,
    Unit,
    Unknown,
    Never,
    Sealed {
        tag: String,
        refinements: Vec<(String, SealedLeafSkeleton)>,
    },
    Array {
        nullable: bool,
        item: SkeletonId,
    },
    Product {
        fields: Vec<SlotSkeleton>,
        extras: Option<ElementSkeleton>,
    },
    TaggedUnion {
        branches: Vec<BranchSkeleton>,
    },
    Recursive(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireNodeMeta {
    pub node_id: String,
    pub closed_skeleton: SkeletonId,
    pub fields: Vec<(String, String)>,
    pub extra_target: Option<String>,
    pub array_item: Option<String>,
    pub branches: Vec<(String, BranchSelector, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicSurface {
    pub public_nodes: BTreeSet<String>,
    pub resolved_aliases: BTreeMap<String, String>,
    pub referenced_anon_composites: BTreeSet<String>,
    pub alias_only_anon_composites: BTreeSet<String>,
    pub referenced_anon_sealed: BTreeSet<String>,
    pub cyclic_anon_nodes: BTreeSet<String>,
    pub shared_or_cyclic_anon: BTreeSet<String>,
}

impl PublicSurface {
    pub fn is_public(&self, id: &str) -> bool {
        self.public_nodes.contains(id)
    }

    pub fn resolve_alias<'a>(&'a self, id: &'a str) -> &'a str {
        self.resolved_aliases.get(id).map_or(id, String::as_str)
    }

    pub fn is_referenced_anon_composite(&self, id: &str) -> bool {
        self.referenced_anon_composites.contains(id)
    }

    pub fn is_non_alias_anon_composite(&self, id: &str) -> bool {
        self.referenced_anon_composites.contains(id)
            && !self.alias_only_anon_composites.contains(id)
    }

    pub fn is_referenced_anon_sealed(&self, id: &str) -> bool {
        self.referenced_anon_sealed.contains(id)
    }

    pub fn is_cyclic_anon(&self, id: &str) -> bool {
        self.cyclic_anon_nodes.contains(id)
    }

    pub fn is_shared_or_cyclic_anon(&self, id: &str) -> bool {
        self.shared_or_cyclic_anon.contains(id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkeletonTable {
    pub surface: PublicSurface,
    pub shapes: Vec<SkeletonShape>,
    pub node_skeletons: BTreeMap<String, SkeletonId>,
    pub wire_meta: BTreeMap<String, WireNodeMeta>,
    pub non_array_cyclic_scc: BTreeMap<String, usize>,
}

impl SkeletonTable {
    pub fn shape(&self, id: SkeletonId) -> Option<&SkeletonShape> {
        self.shapes.get(id.0)
    }

    pub fn node_skeleton(&self, id: &str) -> Option<SkeletonId> {
        self.node_skeletons.get(id).copied()
    }

    pub fn meta(&self, id: &str) -> Option<&WireNodeMeta> {
        self.wire_meta.get(id)
    }

    pub fn needs_box(&self, parent_raw_id: &str, child_raw_id: &str) -> bool {
        let parent = self.surface.resolve_alias(parent_raw_id);
        let child = self.surface.resolve_alias(child_raw_id);
        match (
            self.non_array_cyclic_scc.get(parent),
            self.non_array_cyclic_scc.get(child),
        ) {
            (Some(parent_scc), Some(child_scc)) => parent_scc == child_scc,
            _ => false,
        }
    }

    pub fn closed_skeleton_count(&self) -> usize {
        self.node_skeletons
            .values()
            .copied()
            .collect::<BTreeSet<_>>()
            .len()
    }

    pub fn public_skeleton_count(&self) -> usize {
        self.surface
            .public_nodes
            .iter()
            .filter_map(|id| self.node_skeletons.get(id).copied())
            .collect::<BTreeSet<_>>()
            .len()
    }
}

pub fn composition_problem_type_ids(
    problem: &necoherence::semantic_composition::CompositionInput,
) -> Vec<String> {
    let mut ids = Vec::new();
    for port in &problem.initial_inputs {
        ids.push(port.contract.type_ref.definition_name.as_ref().to_owned());
    }
    for port in &problem.goal.outputs {
        ids.push(port.contract.type_ref.definition_name.as_ref().to_owned());
    }
    for port in &problem.goal.failures {
        ids.push(port.contract.type_ref.definition_name.as_ref().to_owned());
    }
    for signature in &problem.signatures {
        for port in &signature.inputs {
            ids.push(port.contract.type_ref.definition_name.as_ref().to_owned());
        }
        for outcome in &signature.outcomes {
            for port in &outcome.value_ports {
                ids.push(port.contract.type_ref.definition_name.as_ref().to_owned());
            }
        }
    }
    ids
}

fn collect_public_roots(
    library: &TypeSignatureLibrary,
    composition_type_ids: &[String],
) -> BTreeSet<String> {
    let mut roots = BTreeSet::new();
    for definition in &library.definitions {
        match &definition.shape {
            SignatureDefinitionShape::Value(id) | SignatureDefinitionShape::Message(id) => {
                roots.insert(id.clone());
            }
            SignatureDefinitionShape::Operation(operation) => {
                for port in &operation.inputs {
                    roots.insert(port.contract.type_id.clone());
                }
                for outcome in &operation.outcomes {
                    for port in &outcome.value_ports {
                        roots.insert(port.contract.type_id.clone());
                    }
                    for resource in &outcome.produced_resources {
                        roots.insert(resource.token_type.clone());
                    }
                }
            }
            SignatureDefinitionShape::Symbol(_) => {}
        }
    }
    for id in composition_type_ids {
        roots.insert(id.clone());
    }
    roots
}

fn resolve_all_aliases(
    node_map: &HashMap<&str, &TypeNodeInput>,
    nodes: &[TypeNodeInput],
) -> Result<BTreeMap<String, String>, RenderFailure> {
    let mut resolved = BTreeMap::new();
    for node in nodes {
        if !matches!(node.shape, Shape::Alias { .. }) {
            continue;
        }
        let mut current = node.id.as_str();
        let mut seen = HashSet::new();
        loop {
            if !seen.insert(current) {
                return Err(RenderFailure::InvalidCheckedPlan(format!(
                    "cyclic alias involving {current}"
                )));
            }
            let target_node = node_map
                .get(current)
                .copied()
                .ok_or_else(|| RenderFailure::UndefinedType(current.to_owned()))?;
            match &target_node.shape {
                Shape::Alias { target } => {
                    current = target.as_str();
                }
                _ => {
                    resolved.insert(node.id.clone(), current.to_owned());
                    break;
                }
            }
        }
    }
    Ok(resolved)
}

fn resolved_children<'a>(
    node: &'a TypeNodeInput,
    resolved_aliases: &'a BTreeMap<String, String>,
) -> Vec<&'a str> {
    node.shape
        .references()
        .into_iter()
        .map(|child| resolved_aliases.get(child).map_or(child, String::as_str))
        .collect()
}

fn is_composite_carrier(shape: &Shape) -> bool {
    matches!(
        shape,
        Shape::Product(_) | Shape::TaggedUnion(_) | Shape::Never
    )
}

struct AnonReachability {
    composites: BTreeSet<String>,
    alias_only_composites: BTreeSet<String>,
    sealed: BTreeSet<String>,
    shared_or_cyclic: BTreeSet<String>,
}

fn compute_referenced_anon_carriers(
    public_nodes: &BTreeSet<String>,
    resolved_aliases: &BTreeMap<String, String>,
    cyclic_anon_nodes: &BTreeSet<String>,
    node_map: &HashMap<&str, &TypeNodeInput>,
) -> AnonReachability {
    let mut visited = HashSet::new();
    let mut stack: Vec<&str> = Vec::new();
    let mut non_alias_refs: HashSet<String> = HashSet::new();
    let mut in_degree: HashMap<String, usize> = HashMap::new();

    for root in public_nodes {
        let concrete = resolved_aliases
            .get(root.as_str())
            .map_or(root.as_str(), String::as_str);
        if !public_nodes.contains(concrete) {
            *in_degree.entry(concrete.to_owned()).or_insert(0) += 1;
        }
        stack.push(concrete);
    }

    let mut composites = BTreeSet::new();
    let mut sealed = BTreeSet::new();
    while let Some(concrete) = stack.pop() {
        if !visited.insert(concrete) {
            continue;
        }
        let Some(node) = node_map.get(concrete).copied() else {
            continue;
        };
        if !public_nodes.contains(concrete) {
            if is_composite_carrier(&node.shape)
                || (matches!(node.shape, Shape::Array(_)) && cyclic_anon_nodes.contains(concrete))
            {
                composites.insert(concrete.to_owned());
            } else if matches!(node.shape, Shape::Sealed { .. }) {
                sealed.insert(concrete.to_owned());
            }
        }
        for child in resolved_children(node, resolved_aliases) {
            if !public_nodes.contains(child) {
                non_alias_refs.insert(child.to_owned());
                *in_degree.entry(child.to_owned()).or_insert(0) += 1;
            }
            stack.push(child);
        }
    }

    let alias_only_composites = composites
        .iter()
        .filter(|id| !non_alias_refs.contains(id.as_str()))
        .cloned()
        .collect();
    let mut shared_or_cyclic: BTreeSet<String> = cyclic_anon_nodes
        .iter()
        .filter(|id| visited.contains(id.as_str()))
        .cloned()
        .collect();
    for (id, count) in in_degree {
        if count >= 2 {
            shared_or_cyclic.insert(id);
        }
    }
    AnonReachability {
        composites,
        alias_only_composites,
        sealed,
        shared_or_cyclic,
    }
}

fn tarjan_cyclic_scc_map(
    ids: &[&str],
    edges: &HashMap<&str, Vec<&str>>,
) -> BTreeMap<String, usize> {
    struct State<'a> {
        index: usize,
        next_scc: usize,
        indices: HashMap<&'a str, usize>,
        lowlink: HashMap<&'a str, usize>,
        stack: Vec<&'a str>,
        on_stack: HashSet<&'a str>,
        cyclic_scc: BTreeMap<String, usize>,
    }

    fn strongconnect<'a>(
        v: &'a str,
        edges: &HashMap<&'a str, Vec<&'a str>>,
        state: &mut State<'a>,
    ) {
        let v_idx = state.index;
        state.index += 1;
        state.indices.insert(v, v_idx);
        state.lowlink.insert(v, v_idx);
        state.stack.push(v);
        state.on_stack.insert(v);

        let mut self_loop = false;
        if let Some(neighbors) = edges.get(v) {
            for &w in neighbors {
                if w == v {
                    self_loop = true;
                }
                if !state.indices.contains_key(w) {
                    strongconnect(w, edges, state);
                    if let (Some(&v_low), Some(&w_low)) =
                        (state.lowlink.get(v), state.lowlink.get(w))
                    {
                        if w_low < v_low {
                            state.lowlink.insert(v, w_low);
                        }
                    }
                } else if state.on_stack.contains(w) {
                    if let (Some(&v_low), Some(&w_idx)) =
                        (state.lowlink.get(v), state.indices.get(w))
                    {
                        if w_idx < v_low {
                            state.lowlink.insert(v, w_idx);
                        }
                    }
                }
            }
        }

        if state.lowlink.get(v) == state.indices.get(v) {
            let mut component = Vec::new();
            while let Some(w) = state.stack.pop() {
                state.on_stack.remove(w);
                component.push(w);
                if w == v {
                    break;
                }
            }
            if component.len() > 1 || self_loop {
                let scc_id = state.next_scc;
                state.next_scc += 1;
                for member in component {
                    state.cyclic_scc.insert(member.to_owned(), scc_id);
                }
            }
        }
    }

    let mut state = State {
        index: 0,
        next_scc: 0,
        indices: HashMap::new(),
        lowlink: HashMap::new(),
        stack: Vec::new(),
        on_stack: HashSet::new(),
        cyclic_scc: BTreeMap::new(),
    };
    for &id in ids {
        if !state.indices.contains_key(id) {
            strongconnect(id, edges, &mut state);
        }
    }
    state.cyclic_scc
}

fn tarjan_cyclic_nodes(ids: &[&str], edges: &HashMap<&str, Vec<&str>>) -> HashSet<String> {
    tarjan_cyclic_scc_map(ids, edges).into_keys().collect()
}

fn compute_non_array_cyclic_scc(
    nodes: &[TypeNodeInput],
    node_map: &HashMap<&str, &TypeNodeInput>,
) -> BTreeMap<String, usize> {
    let all_ids: Vec<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
    let mut edges: HashMap<&str, Vec<&str>> = HashMap::with_capacity(all_ids.len());
    for node in nodes {
        let targets: Vec<&str> = match &node.shape {
            Shape::Product(spec) => spec
                .fields
                .iter()
                .map(|field| field.slot.type_id.as_str())
                .filter(|target| node_map.contains_key(target))
                .collect(),
            Shape::TaggedUnion(spec) => spec
                .branches
                .iter()
                .map(|branch| branch.target.as_str())
                .filter(|target| node_map.contains_key(target))
                .collect(),
            Shape::Alias { target } => {
                if node_map.contains_key(target.as_str()) {
                    vec![target.as_str()]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        };
        edges.insert(node.id.as_str(), targets);
    }
    tarjan_cyclic_scc_map(&all_ids, &edges)
}

fn compute_cyclic_anon_nodes(
    public_nodes: &BTreeSet<String>,
    resolved_aliases: &BTreeMap<String, String>,
    node_map: &HashMap<&str, &TypeNodeInput>,
    nodes: &[TypeNodeInput],
) -> BTreeSet<String> {
    let anon_ids: Vec<&str> = nodes
        .iter()
        .map(|node| node.id.as_str())
        .filter(|id| !public_nodes.contains(*id) && !resolved_aliases.contains_key(*id))
        .collect();
    let anon_set: HashSet<&str> = anon_ids.iter().copied().collect();
    let mut edges: HashMap<&str, Vec<&str>> = HashMap::new();
    for &id in &anon_ids {
        if let Some(node) = node_map.get(id).copied() {
            let filtered = resolved_children(node, resolved_aliases)
                .into_iter()
                .filter(|child| anon_set.contains(child))
                .collect();
            edges.insert(id, filtered);
        }
    }
    tarjan_cyclic_nodes(&anon_ids, &edges).into_iter().collect()
}

struct Interner<'a> {
    node_map: &'a HashMap<&'a str, &'a TypeNodeInput>,
    resolved_aliases: &'a BTreeMap<String, String>,
    cyclic_nodes: HashSet<String>,
    shapes: Vec<SkeletonShape>,
    shape_index: HashMap<SkeletonShape, SkeletonId>,
    acyclic_memo: HashMap<String, SkeletonId>,
}

impl<'a> Interner<'a> {
    fn intern(&mut self, shape: SkeletonShape) -> SkeletonId {
        if let Some(&existing) = self.shape_index.get(&shape) {
            return existing;
        }
        let id = SkeletonId(self.shapes.len());
        self.shapes.push(shape.clone());
        self.shape_index.insert(shape, id);
        id
    }

    fn compute(
        &mut self,
        raw_id: &str,
        stack: &mut Vec<String>,
    ) -> Result<SkeletonId, RenderFailure> {
        let id = self
            .resolved_aliases
            .get(raw_id)
            .map_or(raw_id, String::as_str);
        if let Some(pos) = stack.iter().rposition(|entry| entry == id) {
            let depth = stack.len().saturating_sub(1).saturating_sub(pos);
            return Ok(self.intern(SkeletonShape::Recursive(depth)));
        }
        let is_cyclic = self.cyclic_nodes.contains(id);
        if !is_cyclic {
            if let Some(&cached) = self.acyclic_memo.get(id) {
                return Ok(cached);
            }
        }
        let node = self
            .node_map
            .get(id)
            .copied()
            .ok_or_else(|| RenderFailure::UndefinedType(id.to_owned()))?;
        stack.push(id.to_owned());
        let skeleton_shape = match &node.shape {
            Shape::Boolean(_) => SkeletonShape::Boolean,
            Shape::Integer(spec) => SkeletonShape::Integer {
                domain: spec.domain.clone(),
            },
            Shape::Decimal(_) => SkeletonShape::Decimal,
            Shape::String(spec) => SkeletonShape::String {
                wrapper: spec.wrapper.clone(),
            },
            Shape::Bytes(_) | Shape::RawBody { .. } => SkeletonShape::Bytes,
            Shape::Unit => SkeletonShape::Unit,
            Shape::Unknown(_) => SkeletonShape::Unknown,
            Shape::Never => SkeletonShape::Never,
            Shape::Opaque { .. } => {
                stack.pop();
                return Err(RenderFailure::UndefinedType(node.id.clone()));
            }
            Shape::Sealed { tag, refinements } => {
                let mut entries: Vec<(String, SealedLeafSkeleton)> = refinements
                    .iter()
                    .map(|refinement| {
                        let leaf = match &refinement.leaf {
                            SealedLeaf::String(spec) => {
                                SealedLeafSkeleton::String(spec.wrapper.clone())
                            }
                            SealedLeaf::Integer(spec) => {
                                SealedLeafSkeleton::Integer(spec.domain.clone())
                            }
                        };
                        (refinement.key.clone(), leaf)
                    })
                    .collect();
                entries.sort_by(|left, right| left.0.cmp(&right.0));
                SkeletonShape::Sealed {
                    tag: tag.clone(),
                    refinements: entries,
                }
            }
            Shape::Array(spec) => {
                let item = self.compute(&spec.item.type_id, stack)?;
                SkeletonShape::Array {
                    nullable: spec.item.nullable,
                    item,
                }
            }
            Shape::Product(spec) => {
                let mut fields = Vec::with_capacity(spec.fields.len());
                for field in &spec.fields {
                    let skeleton = self.compute(&field.slot.type_id, stack)?;
                    fields.push(SlotSkeleton {
                        required: field.slot.required,
                        nullable: field.slot.nullable,
                        skeleton,
                    });
                }
                let extras = match &spec.extras {
                    SignatureExtraMembers::Reject => None,
                    SignatureExtraMembers::Allow { value, .. } => Some(ElementSkeleton {
                        nullable: value.nullable,
                        skeleton: self.compute(&value.type_id, stack)?,
                    }),
                };
                SkeletonShape::Product { fields, extras }
            }
            Shape::TaggedUnion(spec) => {
                let mut branches = Vec::with_capacity(spec.branches.len());
                for branch in &spec.branches {
                    let target = self.compute(&branch.target, stack)?;
                    branches.push(BranchSkeleton {
                        internal_tag: branch.selector == BranchSelector::InternalTag,
                        target,
                    });
                }
                SkeletonShape::TaggedUnion { branches }
            }
            Shape::Alias { .. } => {
                stack.pop();
                return Err(RenderFailure::InvalidCheckedPlan(format!(
                    "unresolved alias {id}"
                )));
            }
        };
        stack.pop();
        let interned = self.intern(skeleton_shape);
        if !is_cyclic {
            self.acyclic_memo.insert(id.to_owned(), interned);
        }
        Ok(interned)
    }
}

pub fn build_skeleton_table(
    library: &TypeSignatureLibrary,
    composition_type_ids: &[String],
) -> Result<SkeletonTable, RenderFailure> {
    let public_nodes = collect_public_roots(library, composition_type_ids);
    build_skeleton_table_for_public_roots(library, public_nodes)
}

pub fn build_skeleton_table_for_public_roots(
    library: &TypeSignatureLibrary,
    public_nodes: BTreeSet<String>,
) -> Result<SkeletonTable, RenderFailure> {
    let mut node_map: HashMap<&str, &TypeNodeInput> = HashMap::with_capacity(library.nodes.len());
    for node in &library.nodes {
        node_map.insert(node.id.as_str(), node);
    }
    let resolved_aliases = resolve_all_aliases(&node_map, &library.nodes)?;
    for root in &public_nodes {
        if !node_map.contains_key(root.as_str()) {
            return Err(RenderFailure::UndefinedType(root.clone()));
        }
    }
    let cyclic_anon_nodes =
        compute_cyclic_anon_nodes(&public_nodes, &resolved_aliases, &node_map, &library.nodes);
    let reachability = compute_referenced_anon_carriers(
        &public_nodes,
        &resolved_aliases,
        &cyclic_anon_nodes,
        &node_map,
    );

    let all_ids: Vec<&str> = library.nodes.iter().map(|node| node.id.as_str()).collect();
    let mut all_edges: HashMap<&str, Vec<&str>> = HashMap::with_capacity(all_ids.len());
    for node in &library.nodes {
        all_edges.insert(node.id.as_str(), resolved_children(node, &resolved_aliases));
    }
    let cyclic_nodes = tarjan_cyclic_nodes(&all_ids, &all_edges);
    let non_array_cyclic_scc = compute_non_array_cyclic_scc(&library.nodes, &node_map);

    let mut interner = Interner {
        node_map: &node_map,
        resolved_aliases: &resolved_aliases,
        cyclic_nodes,
        shapes: Vec::new(),
        shape_index: HashMap::new(),
        acyclic_memo: HashMap::new(),
    };

    let mut sorted_ids: Vec<&str> = library.nodes.iter().map(|node| node.id.as_str()).collect();
    sorted_ids.sort_unstable();

    let mut node_skeletons = BTreeMap::new();
    let mut wire_meta = BTreeMap::new();
    for id in sorted_ids {
        let mut stack = Vec::new();
        let closed_skeleton = interner.compute(id, &mut stack)?;
        node_skeletons.insert(id.to_owned(), closed_skeleton);

        let concrete_id = resolved_aliases.get(id).map_or(id, String::as_str);
        let concrete_node = node_map
            .get(concrete_id)
            .copied()
            .ok_or_else(|| RenderFailure::UndefinedType(concrete_id.to_owned()))?;
        let mut fields = Vec::new();
        let mut extra_target = None;
        let mut array_item = None;
        let mut branches = Vec::new();
        match &concrete_node.shape {
            Shape::Product(spec) => {
                for field in &spec.fields {
                    let target = resolved_aliases
                        .get(&field.slot.type_id)
                        .cloned()
                        .unwrap_or_else(|| field.slot.type_id.clone());
                    fields.push((field.wire_name.clone(), target));
                }
                if let SignatureExtraMembers::Allow { value, .. } = &spec.extras {
                    let target = resolved_aliases
                        .get(&value.type_id)
                        .cloned()
                        .unwrap_or_else(|| value.type_id.clone());
                    extra_target = Some(target);
                }
            }
            Shape::Array(spec) => {
                let target = resolved_aliases
                    .get(&spec.item.type_id)
                    .cloned()
                    .unwrap_or_else(|| spec.item.type_id.clone());
                array_item = Some(target);
            }
            Shape::TaggedUnion(spec) => {
                for branch in &spec.branches {
                    let target = resolved_aliases
                        .get(&branch.target)
                        .cloned()
                        .unwrap_or_else(|| branch.target.clone());
                    branches.push((branch.wire_tag.clone(), branch.selector.clone(), target));
                }
            }
            _ => {}
        }
        wire_meta.insert(
            id.to_owned(),
            WireNodeMeta {
                node_id: id.to_owned(),
                closed_skeleton,
                fields,
                extra_target,
                array_item,
                branches,
            },
        );
    }

    let shapes = interner.shapes;
    Ok(SkeletonTable {
        surface: PublicSurface {
            public_nodes,
            resolved_aliases,
            referenced_anon_composites: reachability.composites,
            alias_only_anon_composites: reachability.alias_only_composites,
            referenced_anon_sealed: reachability.sealed,
            cyclic_anon_nodes,
            shared_or_cyclic_anon: reachability.shared_or_cyclic,
        },
        shapes,
        node_skeletons,
        wire_meta,
        non_array_cyclic_scc,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use necoherence::semantic_types::{
        IntegerDomain, IntegerDomainBinding, IntegerForm, NumberModel, ProfileRef, SourceIdentity,
        StringSpec,
    };
    use necoherence::type_signatures::{
        DefinitionInput, SignatureArray, SignatureElementContract, SignatureField,
        SignatureProduct, SignatureSlot, SignatureUnion, SignatureUnionBranch,
        ValueSemanticProfile,
    };

    fn test_library(
        nodes: Vec<TypeNodeInput>,
        definitions: Vec<DefinitionInput>,
    ) -> TypeSignatureLibrary {
        let reference = ProfileRef {
            identity: "skeleton-unit-profile".into(),
            revision: "1".into(),
            content_digest: "a".repeat(64),
        };
        TypeSignatureLibrary {
            schema: "ncoh-type-signatures@1".into(),
            identity: "skeleton.unit".into(),
            revision: "1".into(),
            profile: ValueSemanticProfile {
                reference: reference.clone(),
                source_refs: vec![],
                integer_domains: vec![IntegerDomainBinding {
                    name: "integer".into(),
                    reference,
                    range: IntegerDomain::Unbounded,
                    forms: vec![IntegerForm::Number],
                }],
                default_integer_domain: "integer".into(),
                numbers: NumberModel { decimals: false },
                grapheme_rules: None,
                format_bindings: vec![],
                wrappers: vec![],
                tag: None,
                bytes_policy: None,
            },
            sources: vec![SourceIdentity {
                repository: "skeleton-unit".into(),
                revision: "1".into(),
                path: "unit".into(),
                content_digest: "b".repeat(64),
            }],
            provenance: vec![],
            groups: vec![],
            annotations: vec![],
            nodes,
            definitions,
        }
    }

    fn text_node(id: &str) -> TypeNodeInput {
        TypeNodeInput {
            id: id.into(),
            shape: Shape::String(StringSpec {
                format: None,
                lengths: vec![],
                wrapper: None,
                const_value: None,
                enum_values: None,
                examples: vec![],
                default_value: None,
            }),
        }
    }

    fn optional_field(wire_name: &str, type_id: &str) -> SignatureField {
        SignatureField {
            wire_name: wire_name.into(),
            slot: SignatureSlot {
                type_id: type_id.into(),
                required: false,
                nullable: false,
            },
        }
    }

    #[test]
    fn needs_box_detects_non_array_cycles_and_excludes_array_and_extras_cycles(
    ) -> Result<(), RenderFailure> {
        let nodes = vec![
            text_node("leaf"),
            TypeNodeInput {
                id: "self_rec".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![
                        optional_field("label", "leaf"),
                        optional_field("next", "self_rec"),
                    ],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "wrapper".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("rec", "self_rec")],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "mutual_a".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("b", "mutual_b")],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "mutual_b".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("a", "mutual_a")],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "pub_alias_cycle".into(),
                shape: Shape::Alias {
                    target: "anon_alias_only_rec".into(),
                },
            },
            TypeNodeInput {
                id: "anon_alias_only_rec".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("back", "pub_alias_cycle")],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "priv_alias_parent".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("back", "priv_alias_to_parent")],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "priv_alias_to_parent".into(),
                shape: Shape::Alias {
                    target: "priv_alias_parent".into(),
                },
            },
            TypeNodeInput {
                id: "union_cycle".into(),
                shape: Shape::TaggedUnion(SignatureUnion {
                    branches: vec![SignatureUnionBranch {
                        target: "union_member".into(),
                        wire_tag: "m".into(),
                        selector: BranchSelector::Otherwise,
                    }],
                }),
            },
            TypeNodeInput {
                id: "union_member".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("u", "union_cycle")],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "arr_outer".into(),
                shape: Shape::Array(SignatureArray {
                    item: SignatureElementContract {
                        type_id: "arr_inner".into(),
                        nullable: false,
                    },
                    minimum: None,
                    maximum: None,
                }),
            },
            TypeNodeInput {
                id: "arr_inner".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("back", "arr_outer")],
                    extras: SignatureExtraMembers::Reject,
                }),
            },
            TypeNodeInput {
                id: "extras_rec".into(),
                shape: Shape::Product(SignatureProduct {
                    fields: vec![optional_field("label", "leaf")],
                    extras: SignatureExtraMembers::Allow {
                        key_format: None,
                        value: SignatureElementContract {
                            type_id: "extras_rec".into(),
                            nullable: false,
                        },
                    },
                }),
            },
        ];
        let defs = vec![
            "self_rec",
            "wrapper",
            "mutual_a",
            "pub_alias_cycle",
            "priv_alias_parent",
            "union_cycle",
            "arr_outer",
            "extras_rec",
        ]
        .into_iter()
        .map(|id| DefinitionInput {
            id: format!("def_{id}"),
            wire_identity: id.into(),
            shape: SignatureDefinitionShape::Value(id.into()),
        })
        .collect();

        let library = test_library(nodes, defs);
        let table = build_skeleton_table(&library, &[])?;

        assert!(table.needs_box("self_rec", "self_rec"));
        assert!(!table.needs_box("self_rec", "leaf"));
        assert!(!table.needs_box("wrapper", "self_rec"));
        assert!(table.needs_box("mutual_a", "mutual_b"));
        assert!(table.needs_box("mutual_b", "mutual_a"));
        assert!(table.needs_box("pub_alias_cycle", "pub_alias_cycle"));
        assert!(table.needs_box("anon_alias_only_rec", "pub_alias_cycle"));
        assert!(table.needs_box("priv_alias_parent", "priv_alias_to_parent"));
        assert!(table.needs_box("union_cycle", "union_member"));
        assert!(table.needs_box("union_member", "union_cycle"));
        assert!(!table.needs_box("arr_inner", "arr_outer"));
        assert!(!table.needs_box("arr_outer", "arr_inner"));
        assert!(!table.needs_box("extras_rec", "extras_rec"));
        Ok(())
    }
}
