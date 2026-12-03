// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use crate::renderer::RenderFailure;
use necoherence::semantic_composition::{CompositionInput, FunctionForm};
use necoherence::signature_admission::materialized_scope_digest;
use necoherence::type_signatures::{
    DefinitionInput, MaterializationManifest, SignatureDefinitionShape, SignatureEntrypoint,
    TypeNodeInput, TypeSignatureLibrary,
};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemandFailureKind {
    UnknownType,
    NonPublicType,
    UnknownDefinition,
    UnknownGoal,
    CompositionScopeIncomplete,
}

impl DemandFailureKind {
    pub fn reason_code(self) -> &'static str {
        match self {
            Self::UnknownType => "unknown_type",
            Self::NonPublicType => "non_public_type",
            Self::UnknownDefinition => "unknown_definition",
            Self::UnknownGoal => "unknown_goal",
            Self::CompositionScopeIncomplete => "composition_scope_incomplete",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterializationDemand {
    pub types: BTreeSet<String>,
    pub definitions: BTreeSet<String>,
    pub goals: BTreeSet<String>,
}

impl MaterializationDemand {
    pub fn decode_json(text: &str) -> Result<Self, &'static str> {
        let value: Value = serde_json::from_str(text).map_err(|_| "demand_json")?;
        let Some(object) = value.as_object() else {
            return Err("demand_json");
        };
        for key in object.keys() {
            if !matches!(key.as_str(), "types" | "definitions" | "goals") {
                return Err("demand_json");
            }
        }
        let read_set = |key: &str| -> Result<BTreeSet<String>, &'static str> {
            let Some(field) = object.get(key) else {
                return Ok(BTreeSet::new());
            };
            let Some(items) = field.as_array() else {
                return Err("demand_json");
            };
            let mut out = BTreeSet::new();
            for item in items {
                let Some(s) = item.as_str() else {
                    return Err("demand_json");
                };
                out.insert(s.to_owned());
            }
            Ok(out)
        };
        Ok(Self {
            types: read_set("types")?,
            definitions: read_set("definitions")?,
            goals: read_set("goals")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializationScope {
    pub manifest: MaterializationManifest,
    pub scope_digest: String,
    pub materialized_definitions: BTreeSet<String>,
    pub materialized_entrypoints: BTreeSet<String>,
    pub materialized_public_types: BTreeSet<String>,
    pub materialized_types: BTreeSet<String>,
}

impl MaterializationScope {
    pub fn is_type_materialized(&self, id: &str) -> bool {
        self.materialized_public_types.contains(id)
    }

    pub fn is_definition_materialized(&self, id: &str) -> bool {
        self.materialized_definitions.contains(id)
    }

    pub fn is_entrypoint_materialized(&self, id: &str) -> bool {
        self.materialized_entrypoints.contains(id)
    }
}

fn definition_direct_refs(definition: &DefinitionInput) -> Vec<String> {
    let mut out = Vec::new();
    match &definition.shape {
        SignatureDefinitionShape::Value(id) | SignatureDefinitionShape::Message(id) => {
            out.push(id.clone());
        }
        SignatureDefinitionShape::Operation(operation) => {
            for port in &operation.inputs {
                out.push(port.contract.type_id.clone());
            }
            for outcome in &operation.outcomes {
                for port in &outcome.value_ports {
                    out.push(port.contract.type_id.clone());
                }
                for resource in &outcome.produced_resources {
                    out.push(resource.token_type.clone());
                }
            }
        }
        SignatureDefinitionShape::Symbol(_) => {}
    }
    out
}

fn composition_operation_definitions(problem: &CompositionInput) -> BTreeSet<String> {
    let mut defs = BTreeSet::new();
    for signature in &problem.signatures {
        if let FunctionForm::Operation(reference) = &signature.form {
            defs.insert(reference.name.to_string());
        }
    }
    defs
}

fn least_fixpoint_closure(
    roots: &BTreeSet<String>,
    node_map: &HashMap<&str, &TypeNodeInput>,
) -> BTreeSet<String> {
    let mut visited = BTreeSet::new();
    let mut stack: Vec<&str> = roots.iter().map(String::as_str).collect();
    while let Some(id) = stack.pop() {
        if !visited.insert(id.to_owned()) {
            continue;
        }
        let Some(node) = node_map.get(id).copied() else {
            continue;
        };
        for child in node.shape.references() {
            if !visited.contains(child) {
                stack.push(child);
            }
        }
    }
    visited
}

pub fn build_materialization_scope(
    library: &TypeSignatureLibrary,
    entrypoints: &[SignatureEntrypoint],
    composition_problem: Option<&CompositionInput>,
    demand: Option<&MaterializationDemand>,
) -> Result<MaterializationScope, RenderFailure> {
    let node_map: HashMap<&str, &TypeNodeInput> = library
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    let def_map: HashMap<&str, &DefinitionInput> = library
        .definitions
        .iter()
        .map(|def| (def.id.as_str(), def))
        .collect();
    let entrypoint_map: HashMap<&str, &SignatureEntrypoint> = entrypoints
        .iter()
        .map(|ep| (ep.identity.as_str(), ep))
        .collect();

    let comp_type_ids = composition_problem
        .map(crate::skeleton::composition_problem_type_ids)
        .unwrap_or_default();
    let mut full_public: BTreeSet<String> = BTreeSet::new();
    for def in &library.definitions {
        for ty in definition_direct_refs(def) {
            full_public.insert(ty);
        }
    }
    for ty in &comp_type_ids {
        full_public.insert(ty.clone());
    }

    let (materialized_entrypoints, materialized_definitions, materialized_public_types) =
        match demand {
            None => {
                let all_entries: BTreeSet<String> =
                    entrypoints.iter().map(|ep| ep.identity.clone()).collect();
                let all_defs: BTreeSet<String> = library
                    .definitions
                    .iter()
                    .map(|def| def.id.clone())
                    .collect();
                (all_entries, all_defs, full_public)
            }
            Some(demand) => {
                for ty in &demand.types {
                    if !node_map.contains_key(ty.as_str()) {
                        return Err(RenderFailure::InvalidDemand {
                            kind: DemandFailureKind::UnknownType,
                            id: ty.clone(),
                        });
                    }
                    if !full_public.contains(ty.as_str()) {
                        return Err(RenderFailure::InvalidDemand {
                            kind: DemandFailureKind::NonPublicType,
                            id: ty.clone(),
                        });
                    }
                }
                for def_id in &demand.definitions {
                    if !def_map.contains_key(def_id.as_str()) {
                        return Err(RenderFailure::InvalidDemand {
                            kind: DemandFailureKind::UnknownDefinition,
                            id: def_id.clone(),
                        });
                    }
                }
                for goal_id in &demand.goals {
                    if !entrypoint_map.contains_key(goal_id.as_str()) {
                        return Err(RenderFailure::InvalidDemand {
                            kind: DemandFailureKind::UnknownGoal,
                            id: goal_id.clone(),
                        });
                    }
                }

                let mat_entries = demand.goals.clone();
                let mut mat_defs = demand.definitions.clone();
                for goal_id in &mat_entries {
                    if let Some(ep) = entrypoint_map.get(goal_id.as_str()).copied() {
                        mat_defs.insert(ep.definition.clone());
                    }
                }
                let mut mat_public = demand.types.clone();
                for def_id in &mat_defs {
                    if let Some(def) = def_map.get(def_id.as_str()).copied() {
                        for ty in definition_direct_refs(def) {
                            mat_public.insert(ty);
                        }
                    }
                }

                if let Some(problem) = composition_problem {
                    for ty in &comp_type_ids {
                        if !mat_public.contains(ty.as_str()) {
                            return Err(RenderFailure::InvalidDemand {
                                kind: DemandFailureKind::CompositionScopeIncomplete,
                                id: ty.clone(),
                            });
                        }
                    }
                    for op_def in composition_operation_definitions(problem) {
                        if !mat_defs.contains(op_def.as_str()) {
                            return Err(RenderFailure::InvalidDemand {
                                kind: DemandFailureKind::CompositionScopeIncomplete,
                                id: op_def,
                            });
                        }
                    }
                }

                (mat_entries, mat_defs, mat_public)
            }
        };

    let materialized_types = least_fixpoint_closure(&materialized_public_types, &node_map);
    let manifest = MaterializationManifest::canonical(
        materialized_definitions.iter().cloned(),
        materialized_entrypoints.iter().cloned(),
        materialized_public_types.iter().cloned(),
        materialized_types.iter().cloned(),
    );
    let scope_digest = materialized_scope_digest(&manifest);

    Ok(MaterializationScope {
        manifest,
        scope_digest,
        materialized_definitions,
        materialized_entrypoints,
        materialized_public_types,
        materialized_types,
    })
}
