-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: AGPL-3.0-only

import Necoherence.SemanticTypes
import Necoherence.SemanticValidation
import NecoherenceGenerator.StructuralQuotient
import NecoQuotient.Observation
import NecoQuotient.Judgment
import NecoQuotient.Refinement

namespace NecoherenceTools.DemandMaterialization

open Necoherence.SemanticTypes
open Necoherence.SemanticValidation
open Necoherence.ExactJson
open NecoherenceTools.StructuralQuotient
open NecoQuotient

structure DefinitionCatalog where
  goalTarget : String → Option String
  definitionRefs : String → List TypeRef

structure DemandInput where
  types : List TypeRef
  definitions : List String
  goals : List String

def demandSub (d₁ d₂ : DemandInput) : Prop :=
  (∀ t, t ∈ d₁.types → t ∈ d₂.types) ∧
  (∀ defId, defId ∈ d₁.definitions → defId ∈ d₂.definitions) ∧
  (∀ g, g ∈ d₁.goals → g ∈ d₂.goals)

def demandEquiv (d₁ d₂ : DemandInput) : Prop :=
  demandSub d₁ d₂ ∧ demandSub d₂ d₁

def materializedDefinitions (cat : DefinitionCatalog) (d : DemandInput) : List String :=
  d.definitions ++ d.goals.filterMap cat.goalTarget

def materializedPublicRoots (cat : DefinitionCatalog) (d : DemandInput) : List TypeRef :=
  d.types ++ (materializedDefinitions cat d).flatMap cat.definitionRefs

theorem materializedDefinitions_mono (cat : DefinitionCatalog) {d₁ d₂ : DemandInput}
    (h : demandSub d₁ d₂) :
    ∀ defId, defId ∈ materializedDefinitions cat d₁ → defId ∈ materializedDefinitions cat d₂ := by
  intro defId hmem
  simp only [materializedDefinitions, List.mem_append, List.mem_filterMap] at hmem ⊢
  rcases hmem with hDef | ⟨g, hg, hgt⟩
  · exact Or.inl (h.2.1 defId hDef)
  · exact Or.inr ⟨g, h.2.2 g hg, hgt⟩

theorem materializedPublicRoots_mono (cat : DefinitionCatalog) {d₁ d₂ : DemandInput}
    (h : demandSub d₁ d₂) :
    ∀ t, t ∈ materializedPublicRoots cat d₁ → t ∈ materializedPublicRoots cat d₂ := by
  intro t hmem
  simp only [materializedPublicRoots, List.mem_append, List.mem_flatMap] at hmem ⊢
  rcases hmem with hTy | ⟨defId, hDef, hRef⟩
  · exact Or.inl (h.1 t hTy)
  · exact Or.inr ⟨defId, materializedDefinitions_mono cat h defId hDef, hRef⟩

theorem materializedPublicRoots_perm (cat : DefinitionCatalog) {d₁ d₂ : DemandInput}
    (h : demandEquiv d₁ d₂) :
    ∀ t, t ∈ materializedPublicRoots cat d₁ ↔ t ∈ materializedPublicRoots cat d₂ :=
  fun t => ⟨materializedPublicRoots_mono cat h.1 t, materializedPublicRoots_mono cat h.2 t⟩

def directRefsOfShape : TypeShape → List TypeRef
  | .product spec =>
    let fieldRefs := spec.fields.map (fun f => f.slot.typeRef)
    match spec.extras with
    | .reject => fieldRefs
    | .allow _ elem => fieldRefs ++ [elem.typeRef]
  | .array spec => [spec.item.typeRef]
  | .taggedUnion spec => spec.branches.map (fun b => b.target)
  | .alias target _ => [target]
  | _ => []

def directRefsOfNode (graph : SemanticGraph) (ref : TypeRef) : List TypeRef :=
  match lookupNode graph ref with
  | some node => directRefsOfShape node.shape
  | none => []

def DirectEdge (graph : SemanticGraph) (u v : TypeRef) : Prop :=
  v ∈ directRefsOfNode graph u

inductive Reachable (graph : SemanticGraph) (roots : List TypeRef) : TypeRef → Prop where
  | base {r : TypeRef} : r ∈ roots → Reachable graph roots r
  | step {u v : TypeRef} : Reachable graph roots u → DirectEdge graph u v → Reachable graph roots v

inductive ReachableWithin (graph : SemanticGraph) (roots : List TypeRef) : Nat → TypeRef → Prop where
  | base {n : Nat} {r : TypeRef} : r ∈ roots → ReachableWithin graph roots n r
  | step {n : Nat} {u v : TypeRef} :
      ReachableWithin graph roots n u → DirectEdge graph u v → ReachableWithin graph roots (n + 1) v

def stepClosure (graph : SemanticGraph) (frontier : List TypeRef) : List TypeRef :=
  frontier ++ frontier.flatMap (directRefsOfNode graph)

def demandClosure (graph : SemanticGraph) : Nat → List TypeRef → List TypeRef
  | 0, roots => roots
  | n + 1, roots => stepClosure graph (demandClosure graph n roots)

theorem demandClosure_empty (graph : SemanticGraph) :
    ∀ fuel, demandClosure graph fuel [] = []
  | 0 => rfl
  | n + 1 => by
    simp [demandClosure, stepClosure, demandClosure_empty graph n]

theorem mem_stepClosure_iff (graph : SemanticGraph) (frontier : List TypeRef) (t : TypeRef) :
    t ∈ stepClosure graph frontier ↔
      t ∈ frontier ∨ ∃ u, u ∈ frontier ∧ DirectEdge graph u t := by
  simp [stepClosure, DirectEdge]

theorem demandClosure_sound (graph : SemanticGraph) (roots : List TypeRef) :
    ∀ fuel t, t ∈ demandClosure graph fuel roots → Reachable graph roots t
  | 0, t, h => Reachable.base h
  | n + 1, t, h => by
    rw [demandClosure, mem_stepClosure_iff] at h
    rcases h with hPrev | ⟨u, hu, hedge⟩
    · exact demandClosure_sound graph roots n t hPrev
    · exact Reachable.step (demandClosure_sound graph roots n u hu) hedge

theorem demandClosure_roots_subset (graph : SemanticGraph) (roots : List TypeRef) :
    ∀ fuel t, t ∈ roots → t ∈ demandClosure graph fuel roots
  | 0, _, h => h
  | n + 1, t, h => by
    rw [demandClosure, mem_stepClosure_iff]
    exact Or.inl (demandClosure_roots_subset graph roots n t h)

theorem demandClosure_complete (graph : SemanticGraph) (roots : List TypeRef) :
    ∀ fuel t, ReachableWithin graph roots fuel t → t ∈ demandClosure graph fuel roots := by
  intro fuel t h
  induction h with
  | base hr => exact demandClosure_roots_subset graph roots _ _ hr
  | step _ hedge ih =>
    rw [demandClosure, mem_stepClosure_iff]
    exact Or.inr ⟨_, ih, hedge⟩

def graphRefs (graph : SemanticGraph) : List TypeRef :=
  graph.nodes.map (·.ref)

theorem directEdge_source_mem_graphRefs (graph : SemanticGraph) {u v : TypeRef}
    (hedge : DirectEdge graph u v) : u ∈ graphRefs graph := by
  unfold DirectEdge directRefsOfNode at hedge
  cases h : lookupNode graph u with
  | none => simp [h] at hedge
  | some node =>
    unfold lookupNode at h
    have hmem : node ∈ graph.nodes := List.mem_of_find?_eq_some h
    have heq := List.find?_some h
    have href : node.ref = u := beq_iff_eq.mp heq
    rw [← href]
    exact List.mem_map_of_mem hmem

theorem reachableWithin_mono (graph : SemanticGraph) (roots : List TypeRef) :
    ∀ {m n : Nat} {t : TypeRef}, m ≤ n →
      ReachableWithin graph roots m t → ReachableWithin graph roots n t := by
  intro m n t hle h
  induction h generalizing n with
  | base hr => exact ReachableWithin.base hr
  | step _ hedge ih =>
    cases n with
    | zero => omega
    | succ k =>
      exact ReachableWithin.step (ih (Nat.le_of_succ_le_succ hle)) hedge

inductive SimpleReach (graph : SemanticGraph) (roots : List TypeRef) :
    List TypeRef → TypeRef → Prop where
  | base {r : TypeRef} : r ∈ roots → SimpleReach graph roots [] r
  | step {path : List TypeRef} {u v : TypeRef} :
      SimpleReach graph roots path u → DirectEdge graph u v → u ∉ path →
      SimpleReach graph roots (u :: path) v

theorem simpleReach_nodup (graph : SemanticGraph) (roots : List TypeRef)
    {path : List TypeRef} {t : TypeRef} (h : SimpleReach graph roots path t) :
    path.Nodup := by
  induction h with
  | base _ => exact List.nodup_nil
  | step _ _ hnot ih => exact List.nodup_cons.mpr ⟨hnot, ih⟩

theorem simpleReach_sources_in_graph (graph : SemanticGraph) (roots : List TypeRef)
    {path : List TypeRef} {t : TypeRef} (h : SimpleReach graph roots path t) :
    ∀ x, x ∈ path → x ∈ graphRefs graph := by
  induction h with
  | base _ => intro x hx; cases hx
  | step _ hedge _ ih =>
    intro x hx
    rcases List.mem_cons.mp hx with rfl | htail
    · exact directEdge_source_mem_graphRefs graph hedge
    · exact ih x htail

theorem simpleReach_to_reachableWithin (graph : SemanticGraph) (roots : List TypeRef)
    {path : List TypeRef} {t : TypeRef} (h : SimpleReach graph roots path t) :
    ReachableWithin graph roots path.length t := by
  induction h with
  | base hr => exact ReachableWithin.base hr
  | step _ hedge _ ih => exact ReachableWithin.step ih hedge

theorem simpleReach_prefix (graph : SemanticGraph) (roots : List TypeRef)
    {path : List TypeRef} {t : TypeRef} (h : SimpleReach graph roots path t) :
    ∀ x, x ∈ path → ∃ p', SimpleReach graph roots p' x ∧ p'.length < path.length := by
  induction h with
  | base _ => intro x hx; cases hx
  | step hprev _ _ ih =>
    intro x hx
    rcases List.mem_cons.mp hx with rfl | htail
    · exact ⟨_, hprev, Nat.lt_succ_self _⟩
    · obtain ⟨p', hp', hlt⟩ := ih x htail
      exact ⟨p', hp', Nat.lt_trans hlt (Nat.lt_succ_self _)⟩

theorem extendSimpleReach (graph : SemanticGraph) (roots : List TypeRef) :
    ∀ (n : Nat) (path : List TypeRef) (u v : TypeRef),
      path.length ≤ n → SimpleReach graph roots path u → DirectEdge graph u v →
      ∃ path', SimpleReach graph roots path' v := by
  intro n
  induction n with
  | zero =>
    intro path u v hle h hedge
    cases path with
    | nil => exact ⟨[u], SimpleReach.step h hedge (by simp)⟩
    | cons _ _ => simp at hle
  | succ k ih =>
    intro path u v hle h hedge
    by_cases hmem : u ∈ path
    · obtain ⟨p', hp', hlt⟩ := simpleReach_prefix graph roots h u hmem
      exact ih p' u v (by omega) hp' hedge
    · exact ⟨u :: path, SimpleReach.step h hedge hmem⟩

theorem reachable_implies_simpleReach (graph : SemanticGraph) (roots : List TypeRef)
    {t : TypeRef} (h : Reachable graph roots t) :
    ∃ path, SimpleReach graph roots path t := by
  induction h with
  | base hr => exact ⟨[], SimpleReach.base hr⟩
  | step _ hedge ih =>
    obtain ⟨path, hpath⟩ := ih
    exact extendSimpleReach graph roots path.length path _ _ (Nat.le_refl _) hpath hedge

theorem nodup_length_le_of_subset {α : Type} [BEq α] [LawfulBEq α] :
    ∀ (xs ys : List α), xs.Nodup → (∀ x, x ∈ xs → x ∈ ys) → xs.length ≤ ys.length := by
  intro xs
  induction xs with
  | nil => intro ys _ _; exact Nat.zero_le _
  | cons a as ih =>
    intro ys hnodup hsub
    have ⟨hnot, hnodup'⟩ := List.nodup_cons.mp hnodup
    have ha : a ∈ ys := hsub a (List.mem_cons_self ..)
    have hsub' : ∀ x, x ∈ as → x ∈ ys.erase a := by
      intro x hx
      have hne : x ≠ a := fun heq => hnot (heq ▸ hx)
      exact (List.mem_erase_of_ne hne).mpr (hsub x (List.mem_cons_of_mem a hx))
    have hih := ih (ys.erase a) hnodup' hsub'
    have hlen : (ys.erase a).length = ys.length - 1 := List.length_erase_of_mem ha
    have hpos : 0 < ys.length := List.length_pos_of_mem ha
    simp only [List.length_cons]
    omega

theorem reachable_implies_reachableWithin (graph : SemanticGraph) (roots : List TypeRef)
    {t : TypeRef} (h : Reachable graph roots t) :
    ReachableWithin graph roots graph.nodes.length t := by
  obtain ⟨path, hpath⟩ := reachable_implies_simpleReach graph roots h
  have hnodup := simpleReach_nodup graph roots hpath
  have hsub := simpleReach_sources_in_graph graph roots hpath
  have hlen : path.length ≤ (graphRefs graph).length :=
    nodup_length_le_of_subset path (graphRefs graph) hnodup hsub
  have hnodes : (graphRefs graph).length = graph.nodes.length := by
    simp [graphRefs]
  rw [hnodes] at hlen
  exact reachableWithin_mono graph roots hlen (simpleReach_to_reachableWithin graph roots hpath)

theorem demandClosure_iff_reachable (graph : SemanticGraph) (roots : List TypeRef) (t : TypeRef) :
    t ∈ demandClosure graph graph.nodes.length roots ↔ Reachable graph roots t :=
  ⟨demandClosure_sound graph roots graph.nodes.length t,
   fun h => demandClosure_complete graph roots graph.nodes.length t
     (reachable_implies_reachableWithin graph roots h)⟩

theorem demandClosure_fixpoint (graph : SemanticGraph) (roots : List TypeRef) (t : TypeRef) :
    t ∈ stepClosure graph (demandClosure graph graph.nodes.length roots) ↔
      t ∈ demandClosure graph graph.nodes.length roots := by
  rw [mem_stepClosure_iff, demandClosure_iff_reachable]
  constructor
  · rintro (h | ⟨u, hu, hedge⟩)
    · exact h
    · exact Reachable.step ((demandClosure_iff_reachable graph roots u).mp hu) hedge
  · intro h
    exact Or.inl h

theorem demandClosure_least_fixpoint (graph : SemanticGraph) (roots closed : List TypeRef)
    (hroots : ∀ r, r ∈ roots → r ∈ closed)
    (hclosed : ∀ t, t ∈ stepClosure graph closed → t ∈ closed) :
    ∀ t, t ∈ demandClosure graph graph.nodes.length roots → t ∈ closed := by
  intro t ht
  have hreach : Reachable graph roots t := (demandClosure_iff_reachable graph roots t).mp ht
  clear ht
  induction hreach with
  | base hr => exact hroots _ hr
  | step _ hedge ih =>
    exact hclosed _ ((mem_stepClosure_iff graph closed _).mpr (Or.inr ⟨_, ih, hedge⟩))

theorem demandClosure_mono (graph : SemanticGraph) :
    ∀ fuel {r₁ r₂ : List TypeRef},
      (∀ x, x ∈ r₁ → x ∈ r₂) →
      ∀ t, t ∈ demandClosure graph fuel r₁ → t ∈ demandClosure graph fuel r₂
  | 0, _, _, hsub, t, ht => hsub t ht
  | n + 1, r₁, r₂, hsub, t, ht => by
    rw [demandClosure, mem_stepClosure_iff] at ht ⊢
    rcases ht with hPrev | ⟨u, hu, hedge⟩
    · exact Or.inl (demandClosure_mono graph n hsub t hPrev)
    · exact Or.inr ⟨u, demandClosure_mono graph n hsub u hu, hedge⟩

theorem demandClosure_perm (graph : SemanticGraph) (fuel : Nat) {r₁ r₂ : List TypeRef}
    (heq : ∀ x, x ∈ r₁ ↔ x ∈ r₂) :
    ∀ t, t ∈ demandClosure graph fuel r₁ ↔ t ∈ demandClosure graph fuel r₂ :=
  fun t =>
    ⟨demandClosure_mono graph fuel (fun x hx => (heq x).mp hx) t,
     demandClosure_mono graph fuel (fun x hx => (heq x).mpr hx) t⟩

def inGraph (graph : SemanticGraph) (ref : TypeRef) : Bool :=
  (lookupNode graph ref).isSome

theorem inGraph_eq_true_iff (graph : SemanticGraph) (ref : TypeRef) :
    inGraph graph ref = true ↔ ∃ node, lookupNode graph ref = some node := by
  unfold inGraph
  cases h : lookupNode graph ref with
  | none => simp
  | some node => simp

inductive MaterializationOutcome (α : Type) where
  | materialized (value : α)
  | notMaterialized (targetRef : TypeRef) (materializedScopeDigest : String)
  | unknownTarget (targetRef : TypeRef)
  deriving BEq

def isMaterializedRef (publicRoots : List TypeRef) (ref : TypeRef) : Bool :=
  publicRoots.any (fun r => r == ref)

theorem isMaterializedRef_eq_true_iff (publicRoots : List TypeRef) (ref : TypeRef) :
    isMaterializedRef publicRoots ref = true ↔ ref ∈ publicRoots := by
  simp [isMaterializedRef]

theorem isMaterializedRef_mono {p₁ p₂ : List TypeRef} (hsub : ∀ x, x ∈ p₁ → x ∈ p₂)
    (ref : TypeRef) (h : isMaterializedRef p₁ ref = true) :
    isMaterializedRef p₂ ref = true := by
  rw [isMaterializedRef_eq_true_iff] at h ⊢
  exact hsub ref h

def lookupMaterialized {α : Type} (graph : SemanticGraph) (publicRoots : List TypeRef)
    (scopeDigest : String) (onNode : TypeNode → α) (ref : TypeRef) : MaterializationOutcome α :=
  match lookupNode graph ref with
  | none => .unknownTarget ref
  | some node =>
    if isMaterializedRef publicRoots ref then
      .materialized (onNode node)
    else
      .notMaterialized ref scopeDigest

theorem notMaterialized_implies_lookupNode {α : Type} (graph : SemanticGraph)
    (publicRoots : List TypeRef) (scopeDigest : String) (onNode : TypeNode → α) (ref : TypeRef)
    (h : lookupMaterialized graph publicRoots scopeDigest onNode ref =
      .notMaterialized ref scopeDigest) :
    ∃ node, lookupNode graph ref = some node ∧ isMaterializedRef publicRoots ref = false := by
  unfold lookupMaterialized at h
  cases hLook : lookupNode graph ref with
  | none => simp [hLook] at h
  | some node =>
    cases hMat : isMaterializedRef publicRoots ref with
    | true => simp [hLook, hMat] at h
    | false => exact ⟨node, rfl, rfl⟩

theorem notMaterialized_disjoint_from_unknown {α : Type} (graph : SemanticGraph)
    (publicRoots : List TypeRef) (scopeDigest : String) (onNode : TypeNode → α) (ref : TypeRef) :
    ¬ (lookupMaterialized graph publicRoots scopeDigest onNode ref =
        .notMaterialized ref scopeDigest ∧
      lookupMaterialized graph publicRoots scopeDigest onNode ref =
        .unknownTarget ref) := by
  intro ⟨h1, h2⟩
  rw [h1] at h2
  cases h2

theorem notMaterialized_antitone {α : Type} (graph : SemanticGraph)
    {p₁ p₂ : List TypeRef} (hsub : ∀ x, x ∈ p₁ → x ∈ p₂)
    (d₁ d₂ : String) (onNode : TypeNode → α) (ref : TypeRef)
    (h₂ : lookupMaterialized graph p₂ d₂ onNode ref = .notMaterialized ref d₂) :
    lookupMaterialized graph p₁ d₁ onNode ref = .notMaterialized ref d₁ := by
  obtain ⟨node, hLook, hMat₂⟩ := notMaterialized_implies_lookupNode graph p₂ d₂ onNode ref h₂
  have hMat₁ : isMaterializedRef p₁ ref = false := by
    cases h : isMaterializedRef p₁ ref with
    | false => rfl
    | true =>
      have h' := isMaterializedRef_mono hsub ref h
      rw [h'] at hMat₂
      cases hMat₂
  unfold lookupMaterialized
  simp [hLook, hMat₁]

theorem materialized_preserved_under_refinement {α : Type} (graph : SemanticGraph)
    {p₁ p₂ : List TypeRef} (hsub : ∀ x, x ∈ p₁ → x ∈ p₂)
    (d₁ d₂ : String) (onNode : TypeNode → α) (ref : TypeRef) (v : α)
    (h₁ : lookupMaterialized graph p₁ d₁ onNode ref = .materialized v) :
    lookupMaterialized graph p₂ d₂ onNode ref = .materialized v := by
  unfold lookupMaterialized at h₁ ⊢
  cases hLook : lookupNode graph ref with
  | none => simp [hLook] at h₁
  | some node =>
    cases hMat₁ : isMaterializedRef p₁ ref with
    | false => simp [hLook, hMat₁] at h₁
    | true =>
      have hMat₂ := isMaterializedRef_mono hsub ref hMat₁
      simp [hLook, hMat₁] at h₁
      simp [hMat₂, h₁]

def materializationJudgment (graph : SemanticGraph) (publicRoots : List TypeRef)
    (ref : TypeRef) : Judgment :=
  match lookupNode graph ref with
  | none => .determined .neg
  | some _ =>
    if isMaterializedRef publicRoots ref then
      .determined .pos
    else
      .undetermined

def materializationObsFamily (graph : SemanticGraph) (publicRoots : List TypeRef) :
    ObservationFamily TypeRef Judgment :=
  [materializationJudgment graph publicRoots]

theorem materializationJudgment_refines (graph : SemanticGraph)
    {p₁ p₂ : List TypeRef} (hsub : ∀ x, x ∈ p₁ → x ∈ p₂) :
    RefinesObs (materializationJudgment graph p₁) (materializationJudgment graph p₂) := by
  intro ref hdet
  unfold materializationJudgment at hdet ⊢
  cases hLook : lookupNode graph ref with
  | none => rfl
  | some node =>
    cases hMat₁ : isMaterializedRef p₁ ref with
    | false =>
      simp [hLook, hMat₁] at hdet
    | true =>
      have hMat₂ := isMaterializedRef_mono hsub ref hMat₁
      simp [hMat₂]

theorem materializationObsFamily_refines (graph : SemanticGraph)
    {p₁ p₂ : List TypeRef} (hsub : ∀ x, x ∈ p₁ → x ∈ p₂) :
    ObservationFamilyRefines (materializationObsFamily graph p₁)
      (materializationObsFamily graph p₂) := by
  intro o ho
  simp [materializationObsFamily] at ho
  subst ho
  exact ⟨materializationJudgment graph p₂, by simp [materializationObsFamily],
    materializationJudgment_refines graph hsub⟩

theorem materialization_determined_preserved_via_quotient (graph : SemanticGraph)
    {p₁ p₂ : List TypeRef} (hsub : ∀ x, x ∈ p₁ → x ∈ p₂)
    (ref : TypeRef) (hdet : materializationJudgment graph p₁ ref ≠ .undetermined) :
    ∃ o', o' ∈ materializationObsFamily graph p₂ ∧
      o' ref = materializationJudgment graph p₁ ref :=
  observationFamilyRefines_determined_preserved
    (materializationObsFamily_refines graph hsub)
    (by simp [materializationObsFamily])
    hdet

theorem materialized_construct_agrees_with_full (graph : SemanticGraph) (fuel : Nat)
    (publicRoots fullRoots : List TypeRef) (hsub : ∀ x, x ∈ publicRoots → x ∈ fullRoots)
    (node : TypeNode) (hMat : node.ref ∈ publicRoots) (val : CodecValue) :
    quotientSurfaceConstruct graph fuel (isMaterializedRef publicRoots) node val =
      quotientSurfaceConstruct graph fuel (isMaterializedRef fullRoots) node val := by
  have hp : isMaterializedRef publicRoots node.ref = true :=
    (isMaterializedRef_eq_true_iff publicRoots node.ref).mpr hMat
  have hf : isMaterializedRef fullRoots node.ref = true :=
    isMaterializedRef_mono hsub node.ref hp
  rw [publicSurface_checkedValue_preserved graph fuel (isMaterializedRef publicRoots) node hp val,
      publicSurface_checkedValue_preserved graph fuel (isMaterializedRef fullRoots) node hf val]

theorem materialized_decode_agrees_with_full (graph : SemanticGraph) (fuel : Nat)
    (publicRoots fullRoots : List TypeRef) (hsub : ∀ x, x ∈ publicRoots → x ∈ fullRoots)
    (node : TypeNode) (hMat : node.ref ∈ publicRoots) (raw : JsonValue) :
    quotientSurfaceDecode graph fuel (isMaterializedRef publicRoots) node raw =
      quotientSurfaceDecode graph fuel (isMaterializedRef fullRoots) node raw := by
  have hp : isMaterializedRef publicRoots node.ref = true :=
    (isMaterializedRef_eq_true_iff publicRoots node.ref).mpr hMat
  have hf : isMaterializedRef fullRoots node.ref = true :=
    isMaterializedRef_mono hsub node.ref hp
  rw [publicSurface_decode_preserved graph fuel (isMaterializedRef publicRoots) node hp raw,
      publicSurface_decode_preserved graph fuel (isMaterializedRef fullRoots) node hf raw]

def genericValidateInScope (graph : SemanticGraph) (_publicRoots : List TypeRef)
    (ref : TypeRef) (raw : JsonValue) :
    Except ValidationFailure (ValidatedValue graph ref raw) :=
  Necoherence.SemanticValidation.validateValue graph ref raw

theorem generic_validateValue_preserved_on_notMaterialized {α : Type}
    (graph : SemanticGraph) (publicRoots fullRoots : List TypeRef)
    (scopeDigest : String) (onNode : TypeNode → α) (ref : TypeRef) (raw : JsonValue)
    (hNotMat : lookupMaterialized graph publicRoots scopeDigest onNode ref =
      .notMaterialized ref scopeDigest) :
    (∃ node, lookupNode graph ref = some node) ∧
      genericValidateInScope graph publicRoots ref raw =
        genericValidateInScope graph fullRoots ref raw := by
  obtain ⟨node, hLook, _⟩ := notMaterialized_implies_lookupNode graph publicRoots scopeDigest onNode ref hNotMat
  exact ⟨⟨node, hLook⟩, rfl⟩

end NecoherenceTools.DemandMaterialization
