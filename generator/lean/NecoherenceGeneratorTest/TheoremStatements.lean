-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: AGPL-3.0-only

import NecoherenceGenerator.SemanticRenderer
import NecoherenceGenerator.SignatureGeneration
import NecoherenceGenerator.StructuralQuotient
import NecoherenceGenerator.DemandMaterialization
import Lean

example : ∀ (prepared : Necoherence.SemanticComposition.PreparedCompositionInput)
  (checked : Necoherence.SemanticComposition.CheckedComposition prepared)
  (branch : Necoherence.SemanticComposition.BranchTrace),
  branch ∈ Necoherence.SemanticComposition.planBranches [] checked.candidate.raw.plan.root →
    Nonempty (Necoherence.SemanticComposition.CheckedResourceTrace prepared branch) :=
  @NecoherenceTools.SemanticRenderer.generatedCompositionSound

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (n₁ n₂ : Necoherence.SemanticTypes.TypeNode),
  NecoQuotient.ObsEquiv (NecoherenceTools.StructuralQuotient.packObsDomain graph fuel) n₁ n₂ →
    NecoQuotient.ObsEquiv NecoherenceTools.StructuralQuotient.packObsCodomain
      (NecoherenceTools.StructuralQuotient.metaPack graph fuel n₁)
      (NecoherenceTools.StructuralQuotient.metaPack graph fuel n₂) :=
  @NecoherenceTools.StructuralQuotient.metaPack_congruent

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (n₁ n₂ : Necoherence.SemanticTypes.TypeNode),
  NecoQuotient.ObsEquiv (NecoherenceTools.StructuralQuotient.unpackObsDomain graph fuel) n₁ n₂ →
    NecoQuotient.ObsEquiv NecoherenceTools.StructuralQuotient.unpackObsCodomain
      (NecoherenceTools.StructuralQuotient.metaUnpack graph fuel n₁)
      (NecoherenceTools.StructuralQuotient.metaUnpack graph fuel n₂) :=
  @NecoherenceTools.StructuralQuotient.metaUnpack_congruent

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (n₁ n₂ : Necoherence.SemanticTypes.TypeNode),
  NecoherenceTools.StructuralQuotient.skeletonOf graph fuel n₁ =
    NecoherenceTools.StructuralQuotient.skeletonOf graph fuel n₂ →
    NecoherenceTools.StructuralQuotient.quotientPack graph fuel
      (NecoQuotient.q (NecoherenceTools.StructuralQuotient.packObsDomain graph fuel) n₁) =
    NecoherenceTools.StructuralQuotient.quotientPack graph fuel
      (NecoQuotient.q (NecoherenceTools.StructuralQuotient.packObsDomain graph fuel) n₂) :=
  @NecoherenceTools.StructuralQuotient.quotientPack_rep_independent

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (n₁ n₂ : Necoherence.SemanticTypes.TypeNode),
  NecoherenceTools.StructuralQuotient.skeletonOf graph fuel n₁ =
    NecoherenceTools.StructuralQuotient.skeletonOf graph fuel n₂ →
    NecoherenceTools.StructuralQuotient.quotientUnpack graph fuel
      (NecoQuotient.q (NecoherenceTools.StructuralQuotient.unpackObsDomain graph fuel) n₁) =
    NecoherenceTools.StructuralQuotient.quotientUnpack graph fuel
      (NecoQuotient.q (NecoherenceTools.StructuralQuotient.unpackObsDomain graph fuel) n₂) :=
  @NecoherenceTools.StructuralQuotient.quotientUnpack_rep_independent

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (node : Necoherence.SemanticTypes.TypeNode) (val : NecoherenceTools.StructuralQuotient.CodecValue),
  NecoherenceTools.StructuralQuotient.extractPackBehavior
    (NecoherenceTools.StructuralQuotient.quotientPack graph fuel
      (NecoQuotient.q (NecoherenceTools.StructuralQuotient.packObsDomain graph fuel) node))
    (NecoherenceTools.StructuralQuotient.wireMetaOf graph fuel node) val =
    NecoherenceTools.StructuralQuotient.directPack graph fuel node val :=
  @NecoherenceTools.StructuralQuotient.quotientPack_applied_eq_directPack

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicSurface : Necoherence.SemanticTypes.TypeRef → Bool)
  (node : Necoherence.SemanticTypes.TypeNode)
  (_hPublic : publicSurface node.ref = true)
  (val : NecoherenceTools.StructuralQuotient.CodecValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceConstruct graph fuel publicSurface node val =
    some (NecoherenceTools.StructuralQuotient.directConstruct graph fuel node val) :=
  @NecoherenceTools.StructuralQuotient.publicSurface_checkedValue_preserved

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicSurface : Necoherence.SemanticTypes.TypeRef → Bool)
  (node : Necoherence.SemanticTypes.TypeNode)
  (_hAnon : publicSurface node.ref = false)
  (val : NecoherenceTools.StructuralQuotient.CodecValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceConstruct graph fuel publicSurface node val = none :=
  @NecoherenceTools.StructuralQuotient.publicSurface_anonymous_construct_suppressed

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (node : Necoherence.SemanticTypes.TypeNode) (raw : Necoherence.ExactJson.JsonValue),
  NecoherenceTools.StructuralQuotient.extractUnpackBehavior
    (NecoherenceTools.StructuralQuotient.quotientUnpack graph fuel
      (NecoQuotient.q (NecoherenceTools.StructuralQuotient.unpackObsDomain graph fuel) node))
    (NecoherenceTools.StructuralQuotient.wireMetaOf graph fuel node) raw =
    NecoherenceTools.StructuralQuotient.directUnpack graph fuel node raw :=
  @NecoherenceTools.StructuralQuotient.quotientUnpack_applied_eq_directUnpack

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicSurface : Necoherence.SemanticTypes.TypeRef → Bool)
  (node : Necoherence.SemanticTypes.TypeNode)
  (_hPublic : publicSurface node.ref = true)
  (raw : Necoherence.ExactJson.JsonValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceDecode graph fuel publicSurface node raw =
    some (NecoherenceTools.StructuralQuotient.directDecode graph fuel node raw) :=
  @NecoherenceTools.StructuralQuotient.publicSurface_decode_preserved

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicSurface : Necoherence.SemanticTypes.TypeRef → Bool)
  (node : Necoherence.SemanticTypes.TypeNode)
  (_hAnon : publicSurface node.ref = false)
  (raw : Necoherence.ExactJson.JsonValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceDecode graph fuel publicSurface node raw = none :=
  @NecoherenceTools.StructuralQuotient.publicSurface_anonymous_decode_suppressed

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicSurface : Necoherence.SemanticTypes.TypeRef → Bool)
  (node : Necoherence.SemanticTypes.TypeNode)
  (_hPublic : publicSurface node.ref = true)
  (raw : Necoherence.ExactJson.JsonValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceRoundtripDecodeEncode graph fuel publicSurface node raw =
    some (NecoherenceTools.StructuralQuotient.directRoundtripDecodeEncode graph fuel node raw) :=
  @NecoherenceTools.StructuralQuotient.publicSurface_roundtrip_decode_encode_preserved

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicSurface : Necoherence.SemanticTypes.TypeRef → Bool)
  (node : Necoherence.SemanticTypes.TypeNode)
  (_hPublic : publicSurface node.ref = true)
  (val : NecoherenceTools.StructuralQuotient.CodecValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceRoundtripEncodeDecode graph fuel publicSurface node val =
    some (NecoherenceTools.StructuralQuotient.directRoundtripEncodeDecode graph fuel node val) :=
  @NecoherenceTools.StructuralQuotient.publicSurface_roundtrip_encode_decode_preserved

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph)
  (roots : List Necoherence.SemanticTypes.TypeRef) (fuel : Nat)
  (t : Necoherence.SemanticTypes.TypeRef),
  t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph fuel roots →
    NecoherenceTools.DemandMaterialization.Reachable graph roots t :=
  @NecoherenceTools.DemandMaterialization.demandClosure_sound

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph)
  (roots : List Necoherence.SemanticTypes.TypeRef) (fuel : Nat)
  (t : Necoherence.SemanticTypes.TypeRef),
  NecoherenceTools.DemandMaterialization.ReachableWithin graph roots fuel t →
    t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph fuel roots :=
  @NecoherenceTools.DemandMaterialization.demandClosure_complete

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat),
  NecoherenceTools.DemandMaterialization.demandClosure graph fuel [] = [] :=
  @NecoherenceTools.DemandMaterialization.demandClosure_empty

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (r₁ r₂ : List Necoherence.SemanticTypes.TypeRef),
  (∀ x, x ∈ r₁ → x ∈ r₂) →
  ∀ t, t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph fuel r₁ →
    t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph fuel r₂ :=
  @NecoherenceTools.DemandMaterialization.demandClosure_mono

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (r₁ r₂ : List Necoherence.SemanticTypes.TypeRef),
  (∀ x, x ∈ r₁ ↔ x ∈ r₂) →
  ∀ t, t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph fuel r₁ ↔
    t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph fuel r₂ :=
  @NecoherenceTools.DemandMaterialization.demandClosure_perm

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph)
  (p₁ p₂ : List Necoherence.SemanticTypes.TypeRef),
  (∀ x, x ∈ p₁ → x ∈ p₂) →
  NecoQuotient.ObservationFamilyRefines
    (NecoherenceTools.DemandMaterialization.materializationObsFamily graph p₁)
    (NecoherenceTools.DemandMaterialization.materializationObsFamily graph p₂) :=
  @NecoherenceTools.DemandMaterialization.materializationObsFamily_refines

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph)
  (roots : List Necoherence.SemanticTypes.TypeRef)
  (t : Necoherence.SemanticTypes.TypeRef),
  t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph graph.nodes.length roots ↔
    NecoherenceTools.DemandMaterialization.Reachable graph roots t :=
  @NecoherenceTools.DemandMaterialization.demandClosure_iff_reachable

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph)
  (roots : List Necoherence.SemanticTypes.TypeRef)
  (t : Necoherence.SemanticTypes.TypeRef),
  t ∈ NecoherenceTools.DemandMaterialization.stepClosure graph
    (NecoherenceTools.DemandMaterialization.demandClosure graph graph.nodes.length roots) ↔
    t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph graph.nodes.length roots :=
  @NecoherenceTools.DemandMaterialization.demandClosure_fixpoint

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph)
  (roots closed : List Necoherence.SemanticTypes.TypeRef),
  (∀ r, r ∈ roots → r ∈ closed) →
  (∀ t, t ∈ NecoherenceTools.DemandMaterialization.stepClosure graph closed → t ∈ closed) →
  ∀ t, t ∈ NecoherenceTools.DemandMaterialization.demandClosure graph graph.nodes.length roots →
    t ∈ closed :=
  @NecoherenceTools.DemandMaterialization.demandClosure_least_fixpoint

example : ∀ (cat : NecoherenceTools.DemandMaterialization.DefinitionCatalog)
  {d₁ d₂ : NecoherenceTools.DemandMaterialization.DemandInput},
  NecoherenceTools.DemandMaterialization.demandSub d₁ d₂ →
  ∀ defId, defId ∈ NecoherenceTools.DemandMaterialization.materializedDefinitions cat d₁ →
    defId ∈ NecoherenceTools.DemandMaterialization.materializedDefinitions cat d₂ :=
  @NecoherenceTools.DemandMaterialization.materializedDefinitions_mono

example : ∀ (cat : NecoherenceTools.DemandMaterialization.DefinitionCatalog)
  {d₁ d₂ : NecoherenceTools.DemandMaterialization.DemandInput},
  NecoherenceTools.DemandMaterialization.demandSub d₁ d₂ →
  ∀ t, t ∈ NecoherenceTools.DemandMaterialization.materializedPublicRoots cat d₁ →
    t ∈ NecoherenceTools.DemandMaterialization.materializedPublicRoots cat d₂ :=
  @NecoherenceTools.DemandMaterialization.materializedPublicRoots_mono

example : ∀ (cat : NecoherenceTools.DemandMaterialization.DefinitionCatalog)
  {d₁ d₂ : NecoherenceTools.DemandMaterialization.DemandInput},
  NecoherenceTools.DemandMaterialization.demandEquiv d₁ d₂ →
  ∀ t, t ∈ NecoherenceTools.DemandMaterialization.materializedPublicRoots cat d₁ ↔
    t ∈ NecoherenceTools.DemandMaterialization.materializedPublicRoots cat d₂ :=
  @NecoherenceTools.DemandMaterialization.materializedPublicRoots_perm

example : ∀ {α : Type} (graph : Necoherence.SemanticTypes.SemanticGraph)
  (publicRoots : List Necoherence.SemanticTypes.TypeRef) (scopeDigest : String)
  (onNode : Necoherence.SemanticTypes.TypeNode → α) (ref : Necoherence.SemanticTypes.TypeRef),
  ¬ (NecoherenceTools.DemandMaterialization.lookupMaterialized graph publicRoots scopeDigest onNode ref =
      .notMaterialized ref scopeDigest ∧
    NecoherenceTools.DemandMaterialization.lookupMaterialized graph publicRoots scopeDigest onNode ref =
      .unknownTarget ref) :=
  @NecoherenceTools.DemandMaterialization.notMaterialized_disjoint_from_unknown

example : ∀ {α : Type} (graph : Necoherence.SemanticTypes.SemanticGraph)
  {p₁ p₂ : List Necoherence.SemanticTypes.TypeRef},
  (∀ x, x ∈ p₁ → x ∈ p₂) →
  ∀ (d₁ d₂ : String) (onNode : Necoherence.SemanticTypes.TypeNode → α)
  (ref : Necoherence.SemanticTypes.TypeRef),
  NecoherenceTools.DemandMaterialization.lookupMaterialized graph p₂ d₂ onNode ref =
    .notMaterialized ref d₂ →
  NecoherenceTools.DemandMaterialization.lookupMaterialized graph p₁ d₁ onNode ref =
    .notMaterialized ref d₁ :=
  @NecoherenceTools.DemandMaterialization.notMaterialized_antitone

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph)
  {p₁ p₂ : List Necoherence.SemanticTypes.TypeRef},
  (∀ x, x ∈ p₁ → x ∈ p₂) →
  ∀ (ref : Necoherence.SemanticTypes.TypeRef),
  NecoherenceTools.DemandMaterialization.materializationJudgment graph p₁ ref ≠ .undetermined →
  ∃ o', o' ∈ NecoherenceTools.DemandMaterialization.materializationObsFamily graph p₂ ∧
    o' ref = NecoherenceTools.DemandMaterialization.materializationJudgment graph p₁ ref :=
  @NecoherenceTools.DemandMaterialization.materialization_determined_preserved_via_quotient

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicRoots fullRoots : List Necoherence.SemanticTypes.TypeRef),
  (∀ x, x ∈ publicRoots → x ∈ fullRoots) →
  ∀ (node : Necoherence.SemanticTypes.TypeNode),
  node.ref ∈ publicRoots →
  ∀ (val : NecoherenceTools.StructuralQuotient.CodecValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceConstruct graph fuel
    (NecoherenceTools.DemandMaterialization.isMaterializedRef publicRoots) node val =
  NecoherenceTools.StructuralQuotient.quotientSurfaceConstruct graph fuel
    (NecoherenceTools.DemandMaterialization.isMaterializedRef fullRoots) node val :=
  @NecoherenceTools.DemandMaterialization.materialized_construct_agrees_with_full

example : ∀ (graph : Necoherence.SemanticTypes.SemanticGraph) (fuel : Nat)
  (publicRoots fullRoots : List Necoherence.SemanticTypes.TypeRef),
  (∀ x, x ∈ publicRoots → x ∈ fullRoots) →
  ∀ (node : Necoherence.SemanticTypes.TypeNode),
  node.ref ∈ publicRoots →
  ∀ (raw : Necoherence.ExactJson.JsonValue),
  NecoherenceTools.StructuralQuotient.quotientSurfaceDecode graph fuel
    (NecoherenceTools.DemandMaterialization.isMaterializedRef publicRoots) node raw =
  NecoherenceTools.StructuralQuotient.quotientSurfaceDecode graph fuel
    (NecoherenceTools.DemandMaterialization.isMaterializedRef fullRoots) node raw :=
  @NecoherenceTools.DemandMaterialization.materialized_decode_agrees_with_full

example : ∀ {α : Type} (graph : Necoherence.SemanticTypes.SemanticGraph)
  (publicRoots fullRoots : List Necoherence.SemanticTypes.TypeRef)
  (scopeDigest : String) (onNode : Necoherence.SemanticTypes.TypeNode → α)
  (ref : Necoherence.SemanticTypes.TypeRef) (raw : Necoherence.ExactJson.JsonValue),
  NecoherenceTools.DemandMaterialization.lookupMaterialized graph publicRoots scopeDigest onNode ref =
    .notMaterialized ref scopeDigest →
  (∃ node, NecoherenceTools.StructuralQuotient.lookupNode graph ref = some node) ∧
    NecoherenceTools.DemandMaterialization.genericValidateInScope graph publicRoots ref raw =
      NecoherenceTools.DemandMaterialization.genericValidateInScope graph fullRoots ref raw :=
  @NecoherenceTools.DemandMaterialization.generic_validateValue_preserved_on_notMaterialized

open Lean in
run_meta do
  let allowed : List Name := [`propext, `Quot.sound, `Classical.choice]
  let env ← getEnv
  let mut checked := 0
  for module in [`NecoherenceGenerator.SemanticRenderer, `NecoherenceGenerator.SignatureGeneration, `NecoherenceGenerator.StructuralQuotient, `NecoherenceGenerator.DemandMaterialization] do
    let some index := env.header.moduleNames.findIdx? (· == module) | throwError "{module} is not imported"
    let some data := env.header.moduleData[index]? | throwError "{module} has no data"
    for info in data.constants do
      match info with
      | .thmInfo _ | .defnInfo _ =>
        let axioms ← collectAxioms info.name
        let outside := axioms.filter (fun used => !allowed.contains used)
        unless outside.isEmpty do
          throwError "{info.name} depends on the axioms {outside}"
        checked := checked + 1
      | _ => pure ()
  if checked == 0 then throwError "no declaration was checked"
