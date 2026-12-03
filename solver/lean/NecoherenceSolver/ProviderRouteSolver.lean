-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: AGPL-3.0-only

import Necoherence.ProviderRoute
import NecoherenceSolver.TypedMappingSolver

namespace NecoherenceSolver.ProviderRouteSolver

open Necoherence
open Necoherence.ProviderRoute
open NecoherenceTools

structure CandidateSearchLimits where
  domainBound : DomainBound
  maxCandidates : Nat
  maxWorklistIterations : Nat
  maxProjectionDepth : Nat
  deriving DecidableEq, Repr

structure CandidateGraphBuild where
  base : SolverInput
  stepByTransitionId : List (String × CandidateStep)
  terminalTransitionIds : List String
  residuals : List CandidateResidual

inductive CandidateBuildOutcome where
  | ready (build : CandidateGraphBuild)
  | stopped (status : InspectionStatus) (residuals : List CandidateResidual)

private structure ActiveToken where
  role : String
  representation : RepresentationType
  target : String
  usedProjectionRegistrations : List String
  depth : Nat
  deriving DecidableEq, Repr

private structure PreFilterResult where
  eligibleProjections : List ProviderRegistration
  eligibleOperations : List ProviderRegistration
  residuals : List CandidateResidual

private def sortRegistrationsById (regs : List ProviderRegistration) : List ProviderRegistration :=
  regs.mergeSort (fun a b => a.registrationId ≤ b.registrationId)

private def preFilterRegistration
    (allRegs : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (reg : ProviderRegistration) : Except CandidateResidual (Option ProviderRegistration) :=
  match lookupUniqueRegistration allRegs reg.registrationId with
  | .duplicate => .error (.duplicateRegistrationId reg.registrationId)
  | .missing => .error (.duplicateRegistrationId reg.registrationId)
  | .unique _ =>
    match firstDuplicateSlotRole reg with
    | some role => .error (.duplicateInputSlotRole reg.registrationId role)
    | none =>
      let projErr : Option String :=
        match reg.kind, reg.inputSlots with
        | .projection, [s0] =>
          if s0.representation == reg.outputType then some "trivial projection" else none
        | .projection, _ => some "projection must have exactly one input slot"
        | .operation _, _ => none
      match projErr with
      | some reason => .error (.invalidProjection reg.registrationId reason)
      | none =>
        match lookupUniqueAvailability availabilities reg.registrationId with
        | .missing => .error (.availabilityMissing reg.registrationId)
        | .duplicate => .error (.duplicateAvailability reg.registrationId)
        | .unique entry =>
          match entry.availability with
          | .unavailable reason => .error (.providerUnavailable reg.registrationId reason)
          | .available =>
            let missingCond := missingConditions reg.requiredConditions demand.environmentConditions
            if !missingCond.isEmpty then
              .error (.applicabilityUnsatisfied reg.registrationId missingCond)
            else
              match lookupUniqueExpectation expectations reg.registrationId with
              | .missing => .error (.certificateExpectationMissing reg.registrationId)
              | .duplicate => .error (.duplicateCertificateExpectation reg.registrationId)
              | .unique exp =>
                match admitProviderCertificate reg exp with
                | .error f => .error (.certificateRejected reg.registrationId f)
                | .ok _ =>
                  match reg.kind with
                  | .projection => .ok (some reg)
                  | .operation providedGuarantees =>
                    if reg.operationIdentity == demand.operationIdentity &&
                        reg.outputType.identity == demand.requiredOutput.identity then
                      let missingGuar := missingConditions demand.requiredGuarantees providedGuarantees
                      if !missingGuar.isEmpty then
                        .error (.guaranteeUnsatisfied reg.registrationId missingGuar)
                      else if reg.outputType.revision != demand.requiredOutput.revision then
                        .error (.outputRevisionMismatch reg.registrationId
                          demand.requiredOutput.revision reg.outputType.revision)
                      else
                        .ok (some reg)
                    else
                      .ok none

private def preFilterRegistrations
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation) : PreFilterResult :=
  let sorted := sortRegistrationsById registrations
  sorted.foldl
    (fun acc reg =>
      match preFilterRegistration registrations availabilities demand expectations reg with
      | .error r => { acc with residuals := acc.residuals ++ [r] }
      | .ok none => acc
      | .ok (some eligible) =>
        match eligible.kind with
        | .projection => { acc with eligibleProjections := acc.eligibleProjections ++ [eligible] }
        | .operation _ => { acc with eligibleOperations := acc.eligibleOperations ++ [eligible] })
    { eligibleProjections := [], eligibleOperations := [], residuals := [] }

private def probeTransition
    (step : CandidateStep)
    (reg : ProviderRegistration)
    (sourceTokens : List ActiveToken)
    (domainBound : DomainBound) : Option InvalidReason :=
  match lowerStep step reg with
  | none => none
  | some (stepPlaces, tr, bindings) =>
    let sourcePlaces : List TypedPlace :=
      sourceTokens.map fun tok =>
        { identity := argPlace tok.role tok.representation.identity
          tokenType := tok.representation.identity
          revision := 0 }
    let places := sortUniquePlaces (sourcePlaces ++ stepPlaces)
    let probeMarking : Marking :=
      { places := sourceTokens.map fun tok =>
          (argPlace tok.role tok.representation.identity,
            [{ target := tok.target
               index := 0
               revision := tok.representation.revision
               kind := if tok.depth == 0 then .input else .output }]) }
    let probeInput : SolverInput :=
      { places := places
        transitions := [tr]
        bindings := bindings
        goal := .placeHasAtLeast "" 0
        graph := buildDeclarationGraph places [tr]
        marking := probeMarking
        bound := { domainBound with maxBindings := bindings.length + 1 } }
    Necoherence.validate probeInput

private structure ExpansionAcc where
  places : List TypedPlace
  transitions : List TypedTransition
  bindings : List InputBinding
  stepByTid : List (String × CandidateStep)
  terminalTids : List String
  seenTids : List String
  residuals : List CandidateResidual
  boundHit : Bool

private def addCandidateTransition
    (acc : ExpansionAcc)
    (cap : Nat)
    (step : CandidateStep)
    (reg : ProviderRegistration)
    (sourceTokens : List ActiveToken)
    (isTerminal : Bool)
    (domainBound : DomainBound) : ExpansionAcc × Bool :=
  let tid := stepTransitionId step
  if acc.seenTids.contains tid then
    (acc, false)
  else
    match probeTransition step reg sourceTokens domainBound with
    | some reason =>
      ({ acc with residuals := acc.residuals ++ [.typeOrRevisionRejected reg.registrationId reason] }, false)
    | none =>
      if acc.bindings.length >= cap || acc.transitions.length >= cap then
        ({ acc with boundHit := true }, false)
      else
        match lowerStep step reg with
        | none => (acc, false)
        | some (stepPlaces, tr, stepBindings) =>
          let nextAcc : ExpansionAcc :=
            { places := acc.places ++ stepPlaces
              transitions := acc.transitions ++ [tr]
              bindings := acc.bindings ++ stepBindings
              stepByTid := acc.stepByTid ++ [(tid, step)]
              terminalTids := if isTerminal then acc.terminalTids ++ [tid] else acc.terminalTids
              seenTids := tid :: acc.seenTids
              residuals := acc.residuals
              boundHit := acc.boundHit ||
                (acc.bindings.length + stepBindings.length >= cap) ||
                (acc.transitions.length + 1 >= cap) }
          (nextAcc, true)

private def enumerateSlotCombinations
    (activeTokens : List ActiveToken) : List InputSlot → List (List ActiveToken)
  | [] => [[]]
  | slot :: rest =>
    let matching := activeTokens.filter fun tok =>
      tok.role == slot.role && tok.representation.identity == slot.representation.identity
    let restCombos := enumerateSlotCombinations activeTokens rest
    matching.flatMap fun tok => restCombos.map fun tail => tok :: tail

private def expandOperations
    (eligibleOps : List ProviderRegistration)
    (activeTokens : List ActiveToken)
    (domainBound : DomainBound)
    (cap : Nat)
    (acc : ExpansionAcc) : ExpansionAcc :=
  eligibleOps.foldl
    (fun curAcc op =>
      if curAcc.boundHit then curAcc
      else
        let combos := enumerateSlotCombinations activeTokens op.inputSlots
        combos.foldl
          (fun innerAcc chosen =>
            if innerAcc.boundHit then innerAcc
            else
              let sources := (op.inputSlots.zip chosen).map fun (slot, tok) => (slot.role, tok.target)
              let step : CandidateStep :=
                { registrationId := op.registrationId
                  targetRole := none
                  inputSources := sources }
              (addCandidateTransition innerAcc cap step op chosen true domainBound).1)
          curAcc)
    acc

private def expandProjectionWave
    (eligibleProjs : List ProviderRegistration)
    (frontier : List ActiveToken)
    (depth : Nat)
    (domainBound : DomainBound)
    (cap : Nat)
    (acc : ExpansionAcc) : ExpansionAcc × List ActiveToken :=
  frontier.foldl
    (fun (curAcc, newToks) tok =>
      if curAcc.boundHit then (curAcc, newToks)
      else
        eligibleProjs.foldl
          (fun (innerAcc, innerToks) proj =>
            if innerAcc.boundHit then (innerAcc, innerToks)
            else
              match proj.inputSlots with
              | [slot0] =>
                if tok.representation.identity == slot0.representation.identity &&
                    !tok.usedProjectionRegistrations.contains proj.registrationId then
                  let step : CandidateStep :=
                    { registrationId := proj.registrationId
                      targetRole := some tok.role
                      inputSources := [(slot0.role, tok.target)] }
                  let (nextAcc, added) :=
                    addCandidateTransition innerAcc cap step proj [tok] false domainBound
                  if added then
                    let produced : ActiveToken :=
                      { role := tok.role
                        representation := proj.outputType
                        target := stepTransitionId step
                        usedProjectionRegistrations := proj.registrationId :: tok.usedProjectionRegistrations
                        depth := depth }
                    (nextAcc, innerToks ++ [produced])
                  else
                    (nextAcc, innerToks)
                else
                  (innerAcc, innerToks)
              | _ => (innerAcc, innerToks))
          (curAcc, newToks))
    (acc, [])

private def runWaves
    (eligibleProjs : List ProviderRegistration)
    (eligibleOps : List ProviderRegistration)
    (domainBound : DomainBound)
    (cap : Nat)
    (remainingDepth : Nat)
    (currentDepth : Nat)
    (activeTokens : List ActiveToken)
    (frontier : List ActiveToken)
    (acc : ExpansionAcc) : ExpansionAcc :=
  match remainingDepth with
  | 0 => acc
  | rem + 1 =>
    if acc.boundHit || frontier.isEmpty then
      acc
    else
      let nextDepth := currentDepth + 1
      let (accAfterProj, newTokens) :=
        expandProjectionWave eligibleProjs frontier nextDepth domainBound cap acc
      if newTokens.isEmpty then
        accAfterProj
      else
        let nextActive := activeTokens ++ newTokens
        let accAfterOps := expandOperations eligibleOps nextActive domainBound cap accAfterProj
        runWaves eligibleProjs eligibleOps domainBound cap rem nextDepth nextActive newTokens accAfterOps

def buildCandidateSolverInput
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (limits : CandidateSearchLimits) : CandidateBuildOutcome :=
  match firstDuplicateInputRole demand with
  | some role =>
    .stopped (.demandInvalid s!"duplicate input role: {role}") []
  | none =>
    if registrations.isEmpty then
      .stopped .noRegistrations []
    else
      let pre := preFilterRegistrations registrations availabilities demand expectations
      let sortedInputs := sortAvailableInputs demand.availableInputs
      let initialPlaces : List TypedPlace :=
        sortedInputs.map fun inp =>
          { identity := argPlace inp.role inp.representation.identity
            tokenType := inp.representation.identity
            revision := 0 }
      let initialTokens : List ActiveToken :=
        sortedInputs.map fun inp =>
          { role := inp.role
            representation := inp.representation
            target := inputTarget inp.role inp.tokenIdentity
            usedProjectionRegistrations := []
            depth := 0 }
      let cap := limits.domainBound.maxBindings + 1
      let acc0 : ExpansionAcc :=
        { places := initialPlaces
          transitions := []
          bindings := []
          stepByTid := []
          terminalTids := []
          seenTids := []
          residuals := pre.residuals
          boundHit := false }
      let accWave0 := expandOperations pre.eligibleOperations initialTokens limits.domainBound cap acc0
      let accFinal :=
        runWaves pre.eligibleProjections pre.eligibleOperations limits.domainBound cap
          limits.maxProjectionDepth 0 initialTokens initialTokens accWave0
      let normRes := normalizeResiduals accFinal.residuals
      if accFinal.transitions.length >= cap && accFinal.bindings.length <= limits.domainBound.maxBindings then
        .stopped (.boundExhausted (.bindingBoundExhausted limits.domainBound.maxBindings)) normRes
      else if accFinal.terminalTids.isEmpty then
        if accFinal.bindings.length > limits.domainBound.maxBindings || accFinal.boundHit then
          .stopped (.boundExhausted (.bindingBoundExhausted limits.domainBound.maxBindings)) normRes
        else
          match normRes.findSome? (fun r => match r with | .typeOrRevisionRejected _ reason => some reason | _ => none) with
          | some reason => .stopped (.invalid reason) normRes
          | none => .stopped .noEligibleProviders normRes
      else
        let places := sortUniquePlaces accFinal.places
        let base : SolverInput :=
          { places := places
            transitions := accFinal.transitions
            bindings := accFinal.bindings
            goal := disjoinRouteGoals demand accFinal.terminalTids
            graph := buildDeclarationGraph places accFinal.transitions
            marking := initialMarking demand
            bound := limits.domainBound }
        .ready
          { base := base
            stepByTransitionId := accFinal.stepByTid
            terminalTransitionIds := accFinal.terminalTids
            residuals := normRes }

def restrictSolverInput
    (demand : RouteDemand)
    (terminalIds : List String)
    (base : SolverInput)
    (excluded : List String) : Option SolverInput :=
  let remainingTransitions := base.transitions.filter (fun t => !excluded.contains t.identity)
  let remainingTerminalIds := terminalIds.filter (fun tid => !excluded.contains tid)
  if remainingTerminalIds.isEmpty then
    none
  else
    let remainingBindings := base.bindings.filter (fun b => !excluded.contains b.transitionId)
    some
      { places := base.places
        transitions := remainingTransitions
        bindings := remainingBindings
        goal := disjoinRouteGoals demand remainingTerminalIds
        graph :=
          { places := base.graph.places
            transitions := remainingTransitions.map TypedTransition.identity
            edges := remainingTransitions.flatMap transitionEdges
            revision := base.graph.revision }
        marking := base.marking
        bound := base.bound }

private def collectNeededTids (revSteps : List CandidateStep) (needed : List String) : List String :=
  match revSteps with
  | [] => needed
  | step :: rest =>
    let tid := stepTransitionId step
    if needed.contains tid then
      let srcTids := step.inputSources.map Prod.snd
      collectNeededTids rest (srcTids ++ needed)
    else
      collectNeededTids rest needed

private def pruneToTerminalAncestors (steps : List CandidateStep) (terminalIds : List String) : List CandidateStep :=
  match steps.reverse.find? (fun s => terminalIds.contains (stepTransitionId s)) with
  | none => []
  | some termStep =>
    let termTid := stepTransitionId termStep
    let needed := collectNeededTids steps.reverse [termTid]
    steps.filter (fun s => needed.contains (stepTransitionId s))

private def reconstructSteps (stepMap : List (String × CandidateStep)) (path : List String) : Option (List CandidateStep) :=
  path.mapM fun tid => (stepMap.find? (fun p => p.1 == tid)).map Prod.snd

private def tryAcceptWitness
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (domainBound : DomainBound)
    (build : CandidateGraphBuild)
    (witness : ReachabilityWitness) : Option CandidateRoute :=
  match reconstructSteps build.stepByTransitionId witness.path with
  | none => none
  | some rawSteps =>
    let prunedSteps := pruneToTerminalAncestors rawSteps build.terminalTransitionIds
    let prunedPath := prunedSteps.map stepTransitionId
    match pathReplay build.base build.base.marking prunedPath with
    | none => none
    | some fm =>
      if evalGoal fm build.base.goal then
        let cand : CandidateRoute :=
          { steps := prunedSteps
            reachabilityWitness := { path := prunedPath, finalMarking := fm } }
        match verifyCandidateRoute registrations availabilities demand expectations domainBound cand with
        | .ok _ => some cand
        | .error _ => none
      else
        none

private def insertSortedUnique (x : String) : List String → List String
  | [] => [x]
  | y :: rest =>
    if x == y then y :: rest
    else if x < y then x :: y :: rest
    else y :: insertSortedUnique x rest

private def dedupPreserveOrder [DecidableEq α] : List α → List α
  | [] => []
  | x :: rest =>
    let tail := dedupPreserveOrder rest
    if rest.contains x then
      x :: tail.filter (fun y => decide (y ≠ x))
    else
      x :: tail

private def enqueueExclusions
    (ex : List String)
    (path : List String)
    (queue : List (List String))
    (seen : List (List String)) : List (List String) × List (List String) :=
  path.foldl
    (fun (q, s) tid =>
      let nextEx := insertSortedUnique tid ex
      if s.contains nextEx then (q, s)
      else (q ++ [nextEx], nextEx :: s))
    (queue, seen)

private def worklistLoop
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (limits : CandidateSearchLimits)
    (build : CandidateGraphBuild)
    (fuel : Nat)
    (queue : List (List String))
    (seen : List (List String))
    (found : List CandidateRoute)
    (residuals : List CandidateResidual) : List CandidateRoute × List CandidateResidual :=
  if found.length >= limits.maxCandidates then
    if !queue.isEmpty then
      (found, residuals ++ [.searchBoundTruncated (.searchStepBoundExhausted limits.maxCandidates)])
    else
      (found, residuals)
  else
    match queue with
    | [] => (found, residuals)
    | ex :: restQueue =>
      match fuel with
      | 0 =>
        (found, residuals ++ [.searchBoundTruncated (.searchStepBoundExhausted limits.maxWorklistIterations)])
      | f + 1 =>
        match restrictSolverInput demand build.terminalTransitionIds build.base ex with
        | none =>
          worklistLoop registrations availabilities demand expectations limits build f restQueue seen found residuals
        | some sub =>
          match checkReachability sub with
          | .reachable w =>
            match tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w with
            | some cand =>
              if found.any (fun existing => existing.reachabilityWitness.path == cand.reachabilityWitness.path) then
                worklistLoop registrations availabilities demand expectations limits build f restQueue seen found residuals
              else
                let found' := found ++ [cand]
                let (nextQueue, nextSeen) := enqueueExclusions ex w.path restQueue seen
                worklistLoop registrations availabilities demand expectations limits build f nextQueue nextSeen found' residuals
            | none =>
              worklistLoop registrations availabilities demand expectations limits build f restQueue seen found residuals
          | .unknown reason =>
            worklistLoop registrations availabilities demand expectations limits build f restQueue seen found
              (residuals ++ [.searchBoundTruncated reason])
          | .unreachable _ | .invalid _ =>
            worklistLoop registrations availabilities demand expectations limits build f restQueue seen found residuals

def inspectCandidates
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (limits : CandidateSearchLimits) : CandidateInspection :=
  match firstDuplicateInputRole demand with
  | some role =>
    { status := .demandInvalid s!"duplicate input role: {role}", candidates := [], residuals := [] }
  | none =>
    if registrations.isEmpty then
      { status := .noRegistrations, candidates := [], residuals := [] }
    else if limits.maxCandidates == 0 then
      { status := .boundExhausted (.searchStepBoundExhausted 0), candidates := [], residuals := [] }
    else
      match buildCandidateSolverInput registrations availabilities demand expectations limits with
      | .stopped status residuals =>
        { status := status, candidates := [], residuals := residuals }
      | .ready build =>
        match checkReachability build.base with
        | .invalid reason =>
          { status := .invalid reason, candidates := [], residuals := build.residuals }
        | .unreachable closure =>
          { status := .unreachable closure, candidates := [], residuals := build.residuals }
        | .unknown reason =>
          { status := .boundExhausted reason, candidates := [], residuals := build.residuals }
        | .reachable w0 =>
          let initFound :=
            match tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w0 with
            | some c0 => [c0]
            | none => []
          let initQueue := dedupPreserveOrder (w0.path.map fun tid => [tid])
          let initSeen := [] :: initQueue
          let (finalFound, finalResiduals) :=
            worklistLoop registrations availabilities demand expectations limits build
              limits.maxWorklistIterations initQueue initSeen initFound build.residuals
          let status := if finalFound.isEmpty then .noEligibleProviders else .candidatesFound
          { status := status
            candidates := finalFound
            residuals := normalizeResiduals finalResiduals }

private theorem find_filter_eq_of_pred_implies
    {α : Type} {p q : α → Bool} {xs : List α} {x : α}
    (h : (xs.filter q).find? p = some x)
    (himp : ∀ y, p y = true → q y = true) :
    xs.find? p = some x := by
  induction xs with
  | nil => simp at h
  | cons a rest ih =>
    by_cases hqa : q a = true
    · simp only [List.filter_cons, hqa, ↓reduceIte, List.find?_cons] at h
      by_cases hpa : p a = true
      · simp only [hpa] at h
        simp only [List.find?_cons, hpa]
        exact h
      · have hpaF : p a = false := Bool.eq_false_iff.mpr hpa
        simp only [hpaF] at h
        simp only [List.find?_cons, hpaF]
        exact ih h
    · have hqaF : q a = false := Bool.eq_false_iff.mpr hqa
      have hpaF : p a = false := by
        cases hpa : p a
        · rfl
        · exfalso; exact hqa (himp a hpa)
      simp only [List.filter_cons, hqaF, Bool.false_eq_true, ↓reduceIte] at h
      simp only [List.find?_cons, hpaF]
      exact ih h

private theorem filter_filter_of_pred_implies
    {α : Type} {p q : α → Bool} (xs : List α)
    (himp : ∀ y, p y = true → q y = true) :
    (xs.filter q).filter p = xs.filter p := by
  induction xs with
  | nil => rfl
  | cons a rest ih =>
    by_cases hqa : q a = true
    · simp only [List.filter_cons, hqa, ↓reduceIte]
      by_cases hpa : p a = true
      · simp only [hpa, ↓reduceIte, ih]
      · have hpaF : p a = false := Bool.eq_false_iff.mpr hpa
        simp only [hpaF, Bool.false_eq_true, ↓reduceIte, ih]
    · have hqaF : q a = false := Bool.eq_false_iff.mpr hqa
      have hpaF : p a = false := by
        cases hpa : p a
        · rfl
        · exfalso; exact hqa (himp a hpa)
      simp only [List.filter_cons, hqaF, hpaF, Bool.false_eq_true, ↓reduceIte, ih]

private theorem evalGoal_disjoinRouteGoals_iff
    (demand : RouteDemand) (m : Marking) :
    ∀ {tids : List String}, tids ≠ [] →
      (evalGoal m (disjoinRouteGoals demand tids) = true ↔
        ∃ t ∈ tids, evalGoal m (routeGoal demand t) = true)
  | [], h => absurd rfl h
  | [t], _ => by
    simp [disjoinRouteGoals]
  | t :: t2 :: rest, _ => by
    have ih := evalGoal_disjoinRouteGoals_iff demand m (tids := t2 :: rest) (by simp)
    simp only [disjoinRouteGoals, evalGoal, Bool.or_eq_true, ih]
    constructor
    · intro h
      rcases h with h1 | ⟨x, hx, h2⟩
      · exact ⟨t, List.mem_cons_self, h1⟩
      · exact ⟨x, List.mem_cons_of_mem t hx, h2⟩
    · intro ⟨x, hx, h2⟩
      rcases List.mem_cons.mp hx with rfl | hxrest
      · exact Or.inl h2
      · exact Or.inr ⟨x, hxrest, h2⟩

theorem subInput_replay_preserves
    (demand : RouteDemand)
    (terminalIds : List String)
    (base sub : SolverInput)
    (excluded : List String)
    (hgoal : base.goal = disjoinRouteGoals demand terminalIds)
    (hsub : restrictSolverInput demand terminalIds base excluded = some sub) :
    sub.marking = base.marking ∧
    (∀ (m m' : Marking) (path : List String),
      pathReplay sub m path = some m' →
      pathReplay base m path = some m') ∧
    (∀ (m : Marking),
      evalGoal m sub.goal = true →
      evalGoal m base.goal = true) := by
  unfold restrictSolverInput at hsub
  dsimp only at hsub
  split at hsub
  · cases hsub
  · next hnotEmpty =>
    cases hsub
    have hremNe : terminalIds.filter (fun tid => !excluded.contains tid) ≠ [] := by
      intro hnil
      apply hnotEmpty
      rw [hnil]
      rfl
    let subInput : SolverInput :=
      { places := base.places
        transitions := base.transitions.filter (fun t => !excluded.contains t.identity)
        bindings := base.bindings.filter (fun b => !excluded.contains b.transitionId)
        goal := disjoinRouteGoals demand (terminalIds.filter (fun tid => !excluded.contains tid))
        graph :=
          { places := base.graph.places
            transitions := (base.transitions.filter (fun t => !excluded.contains t.identity)).map TypedTransition.identity
            edges := (base.transitions.filter (fun t => !excluded.contains t.identity)).flatMap transitionEdges
            revision := base.graph.revision }
        marking := base.marking
        bound := base.bound }
    have hstep : ∀ (m m' : Marking) (tid : String),
        stepAt subInput m tid = some m' →
        stepAt base m tid = some m' := by
      intro m m' tid hs
      unfold stepAt at hs ⊢
      split at hs
      · cases hs
      · next tr hf =>
        have hf' : (base.transitions.filter (fun t => !excluded.contains t.identity)).find? (fun t => t.identity == tid) = some tr := hf
        have hmemFilt : tr ∈ base.transitions.filter (fun t => !excluded.contains t.identity) :=
          List.mem_of_find?_eq_some hf'
        have hnotExTr : (!excluded.contains tr.identity) = true := (List.mem_filter.mp hmemFilt).2
        have htrBeq : (tr.identity == tid) = true :=
          List.find?_some (p := fun t : TypedTransition => t.identity == tid) hf'
        have htrEq : tr.identity = tid := beq_iff_eq.mp htrBeq
        have hnotExTid : (!excluded.contains tid) = true := htrEq ▸ hnotExTr
        have hfBase : base.transitions.find? (fun t => t.identity == tid) = some tr :=
          find_filter_eq_of_pred_implies hf' (fun y hy => by
            have hyEq : y.identity = tid := beq_iff_eq.mp hy
            exact hyEq ▸ hnotExTid)
        have hbindEq :
            (base.bindings.filter (fun b => !excluded.contains b.transitionId)).filter (fun b => b.transitionId == tid) =
              base.bindings.filter (fun b => b.transitionId == tid) :=
          filter_filter_of_pred_implies base.bindings (fun b hb => by
            have hbEq : b.transitionId = tid := beq_iff_eq.mp hb
            exact hbEq ▸ hnotExTid)
        have hbindSub : bindingsFor subInput tid = bindingsFor base tid := hbindEq
        rw [hbindSub] at hs
        have hftBase :
            (match base.transitions.find? (fun t => t.identity == tid) with
             | none => none
             | some t =>
               let bs := bindingsFor base tid
               if transitionEnabledAt bs m then some (applyBranchAt m t bs) else none) = some m' := by
          rw [hfBase]
          exact hs
        exact hftBase
    have hreplay : ∀ (path : List String) (m m' : Marking),
        pathReplay subInput m path = some m' →
        pathReplay base m path = some m' := by
      intro path
      induction path with
      | nil => intro m m' h; exact h
      | cons tid rest ih =>
        intro m m' h
        unfold pathReplay at h ⊢
        cases hs : stepAt subInput m tid with
        | none => simp [hs] at h
        | some mid =>
          simp only [hs] at h
          have hsBase := hstep m mid tid hs
          rw [hsBase]
          exact ih mid m' h
    refine ⟨rfl, fun m m' path h => hreplay path m m' h, ?_⟩
    intro m hg
    obtain ⟨t, htMem, htGoal⟩ := (evalGoal_disjoinRouteGoals_iff demand m hremNe).mp hg
    have htIn : t ∈ terminalIds := (List.mem_filter.mp htMem).1
    have htermNe : terminalIds ≠ [] := by
      intro hnil; rw [hnil] at htIn; cases htIn
    rw [hgoal]
    exact (evalGoal_disjoinRouteGoals_iff demand m htermNe).mpr ⟨t, htIn, htGoal⟩

private theorem tryAcceptWitness_sound
    {registrations : List ProviderRegistration}
    {availabilities : List ProviderAvailabilityEntry}
    {demand : RouteDemand}
    {expectations : List CertificateExpectation}
    {domainBound : DomainBound}
    {build : CandidateGraphBuild}
    {witness : ReachabilityWitness}
    {cand : CandidateRoute}
    (h : tryAcceptWitness registrations availabilities demand expectations domainBound build witness = some cand) :
    pathReplay build.base build.base.marking cand.reachabilityWitness.path = some cand.reachabilityWitness.finalMarking ∧
    evalGoal cand.reachabilityWitness.finalMarking build.base.goal = true ∧
    ∃ verified, verifyCandidateRoute registrations availabilities demand expectations domainBound cand = .ok verified := by
  unfold tryAcceptWitness at h
  cases hrec : reconstructSteps build.stepByTransitionId witness.path with
  | none => simp [hrec] at h
  | some rawSteps =>
    simp only [hrec] at h
    cases hrep : pathReplay build.base build.base.marking ((pruneToTerminalAncestors rawSteps build.terminalTransitionIds).map stepTransitionId) with
    | none => simp [hrep] at h
    | some fm =>
      simp only [hrep] at h
      by_cases hg : evalGoal fm build.base.goal = true
      · simp only [hg, ↓reduceIte] at h
        cases hv : verifyCandidateRoute registrations availabilities demand expectations domainBound
            { steps := pruneToTerminalAncestors rawSteps build.terminalTransitionIds
              reachabilityWitness := { path := (pruneToTerminalAncestors rawSteps build.terminalTransitionIds).map stepTransitionId, finalMarking := fm } } with
        | error _ => simp [hv] at h
        | ok verified =>
          simp only [hv, Option.some.injEq] at h
          subst h
          exact ⟨hrep, hg, verified, hv⟩
      · have hgF : evalGoal fm build.base.goal = false := Bool.eq_false_iff.mpr hg
        simp [hgF] at h

private theorem worklistLoop_preserves_invariant
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (limits : CandidateSearchLimits)
    (build : CandidateGraphBuild)
    (P : CandidateRoute → Prop)
    (haccept : ∀ w c,
      tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w = some c → P c) :
    ∀ (fuel : Nat) (queue seen : List (List String)) (found : List CandidateRoute) (residuals : List CandidateResidual),
      (∀ c ∈ found, P c) →
      ∀ c ∈ (worklistLoop registrations availabilities demand expectations limits build fuel queue seen found residuals).1, P c := by
  intro fuel
  induction fuel with
  | zero =>
    intro queue seen found residuals hinv c hc
    unfold worklistLoop at hc
    by_cases hmax : found.length >= limits.maxCandidates
    · simp only [hmax, ↓reduceIte] at hc
      split at hc <;> exact hinv c hc
    · simp only [hmax, ↓reduceIte] at hc
      cases queue with
      | nil => exact hinv c hc
      | cons _ _ => exact hinv c hc
  | succ f ih =>
    intro queue seen found residuals hinv c hc
    unfold worklistLoop at hc
    by_cases hmax : found.length >= limits.maxCandidates
    · simp only [hmax, ↓reduceIte] at hc
      split at hc <;> exact hinv c hc
    · simp only [hmax, ↓reduceIte] at hc
      cases queue with
      | nil => exact hinv c hc
      | cons ex restQueue =>
        cases hsub : restrictSolverInput demand build.terminalTransitionIds build.base ex with
        | none =>
          simp only [hsub] at hc
          exact ih restQueue seen found residuals hinv c hc
        | some sub =>
          simp only [hsub] at hc
          cases hchk : checkReachability sub with
          | unreachable _ | invalid _ =>
            simp only [hchk] at hc
            exact ih restQueue seen found residuals hinv c hc
          | unknown reason =>
            simp only [hchk] at hc
            exact ih restQueue seen found (residuals ++ [.searchBoundTruncated reason]) hinv c hc
          | reachable w =>
            simp only [hchk] at hc
            cases hacc : tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w with
            | none =>
              simp only [hacc] at hc
              exact ih restQueue seen found residuals hinv c hc
            | some cand =>
              simp only [hacc] at hc
              by_cases hdup : found.any (fun existing => existing.reachabilityWitness.path == cand.reachabilityWitness.path) = true
              · simp only [hdup, ↓reduceIte] at hc
                exact ih restQueue seen found residuals hinv c hc
              · have hdupF : found.any (fun existing => existing.reachabilityWitness.path == cand.reachabilityWitness.path) = false :=
                  Bool.eq_false_iff.mpr hdup
                simp only [hdupF, Bool.false_eq_true, ↓reduceIte] at hc
                have hinv' : ∀ x ∈ found ++ [cand], P x := by
                  intro x hx
                  rcases List.mem_append.mp hx with hx1 | hx2
                  · exact hinv x hx1
                  · have hxeq : x = cand := by simpa using hx2
                    rw [hxeq]
                    exact haccept w cand hacc
                exact ih _ _ (found ++ [cand]) residuals hinv' c hc

private theorem inspectCandidates_all_candidates_satisfy
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (limits : CandidateSearchLimits)
    (P : CandidateGraphBuild → CandidateRoute → Prop)
    (haccept : ∀ build w c,
      buildCandidateSolverInput registrations availabilities demand expectations limits = .ready build →
      tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w = some c →
      P build c) :
    ∀ cand ∈ (inspectCandidates registrations availabilities demand expectations limits).candidates,
      ∃ build,
        buildCandidateSolverInput registrations availabilities demand expectations limits = .ready build ∧
        P build cand := by
  intro cand hcand
  unfold inspectCandidates at hcand
  cases hdup : firstDuplicateInputRole demand with
  | some _ => simp [hdup] at hcand
  | none =>
    simp only [hdup] at hcand
    by_cases hempty : registrations.isEmpty = true
    · simp [hempty] at hcand
    · have hemptyF : registrations.isEmpty = false := Bool.eq_false_iff.mpr hempty
      simp only [hemptyF, Bool.false_eq_true, ↓reduceIte] at hcand
      by_cases hzero : (limits.maxCandidates == 0) = true
      · simp [hzero] at hcand
      · have hzeroF : (limits.maxCandidates == 0) = false := Bool.eq_false_iff.mpr hzero
        simp only [hzeroF, Bool.false_eq_true, ↓reduceIte] at hcand
        cases hbuild : buildCandidateSolverInput registrations availabilities demand expectations limits with
        | stopped _ _ => simp [hbuild] at hcand
        | ready build =>
          simp only [hbuild] at hcand
          cases hchk0 : checkReachability build.base with
          | invalid _ | unreachable _ | unknown _ => simp [hchk0] at hcand
          | reachable w0 =>
            simp only [hchk0] at hcand
            have hinit : ∀ c ∈ (match tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w0 with
                | some c0 => [c0]
                | none => []), P build c := by
              cases ha0 : tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w0 with
              | none => intro _ hc; cases hc
              | some c0 =>
                intro c hc
                have hceq : c = c0 := by simpa using hc
                rw [hceq]
                exact haccept build w0 c0 hbuild ha0
            have hres := worklistLoop_preserves_invariant registrations availabilities demand expectations limits build
              (P build) (fun w c ha => haccept build w c hbuild ha)
              limits.maxWorklistIterations
              (dedupPreserveOrder (w0.path.map fun tid => [tid]))
              ([] :: dedupPreserveOrder (w0.path.map fun tid => [tid]))
              (match tryAcceptWitness registrations availabilities demand expectations limits.domainBound build w0 with
                | some c0 => [c0]
                | none => [])
              build.residuals hinit cand hcand
            exact ⟨build, rfl, hres⟩

theorem inspectCandidates_witnesses_sound
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (limits : CandidateSearchLimits) :
    ∀ cand ∈ (inspectCandidates registrations availabilities demand expectations limits).candidates,
      ∃ build,
        buildCandidateSolverInput registrations availabilities demand expectations limits = .ready build ∧
        pathReplay build.base build.base.marking cand.reachabilityWitness.path = some cand.reachabilityWitness.finalMarking ∧
        evalGoal cand.reachabilityWitness.finalMarking build.base.goal = true := by
  intro cand hcand
  obtain ⟨build, hbuild, hrep, hg⟩ :=
    inspectCandidates_all_candidates_satisfy registrations availabilities demand expectations limits
      (fun b c =>
        pathReplay b.base b.base.marking c.reachabilityWitness.path = some c.reachabilityWitness.finalMarking ∧
        evalGoal c.reachabilityWitness.finalMarking b.base.goal = true)
      (fun _ _ _ _ ha =>
        let hs := tryAcceptWitness_sound ha
        ⟨hs.1, hs.2.1⟩)
      cand hcand
  exact ⟨build, hbuild, hrep, hg⟩

theorem inspectCandidates_verifies_on_routeInput
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (limits : CandidateSearchLimits) :
    ∀ cand ∈ (inspectCandidates registrations availabilities demand expectations limits).candidates,
      ∃ verified,
        verifyCandidateRoute registrations availabilities demand expectations limits.domainBound cand = .ok verified := by
  intro cand hcand
  obtain ⟨_, _, hv⟩ :=
    inspectCandidates_all_candidates_satisfy registrations availabilities demand expectations limits
      (fun _ c => ∃ verified,
        verifyCandidateRoute registrations availabilities demand expectations limits.domainBound c = .ok verified)
      (fun _ _ _ _ ha => (tryAcceptWitness_sound ha).2.2)
      cand hcand
  exact hv

end NecoherenceSolver.ProviderRouteSolver
