-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: AGPL-3.0-only

import Lean
import NecoherenceSolver.ProviderRouteSolver

namespace NecoherenceSolverTest.ProviderRouteSolverTest

open Necoherence
open Necoherence.ProviderRoute
open NecoherenceSolver.ProviderRouteSolver

private theorem theorem1 :
    ∀ (demand : RouteDemand) (terminalIds : List String)
      (base sub : SolverInput) (excluded : List String),
      base.goal = disjoinRouteGoals demand terminalIds →
      restrictSolverInput demand terminalIds base excluded = some sub →
      sub.marking = base.marking ∧
      (∀ (m m' : Marking) (path : List String),
        pathReplay sub m path = some m' →
        pathReplay base m path = some m') ∧
      (∀ (m : Marking),
        evalGoal m sub.goal = true →
        evalGoal m base.goal = true) :=
  @subInput_replay_preserves

private theorem theorem2 :
    ∀ (registrations : List ProviderRegistration)
      (availabilities : List ProviderAvailabilityEntry)
      (demand : RouteDemand)
      (expectations : List CertificateExpectation)
      (limits : CandidateSearchLimits),
      ∀ cand ∈ (inspectCandidates registrations availabilities demand expectations limits).candidates,
        ∃ build,
          buildCandidateSolverInput registrations availabilities demand expectations limits = .ready build ∧
          pathReplay build.base build.base.marking cand.reachabilityWitness.path = some cand.reachabilityWitness.finalMarking ∧
          evalGoal cand.reachabilityWitness.finalMarking build.base.goal = true :=
  @inspectCandidates_witnesses_sound

private theorem theorem3 :
    ∀ (registrations : List ProviderRegistration)
      (availabilities : List ProviderAvailabilityEntry)
      (demand : RouteDemand)
      (expectations : List CertificateExpectation)
      (limits : CandidateSearchLimits),
      ∀ cand ∈ (inspectCandidates registrations availabilities demand expectations limits).candidates,
        ∃ verified,
          verifyCandidateRoute registrations availabilities demand expectations limits.domainBound cand = .ok verified :=
  @inspectCandidates_verifies_on_routeInput

open Lean in
run_meta do
  let allowed : List Name := [`propext, `Quot.sound, `Classical.choice]
  let env ← getEnv
  let module : Name := `NecoherenceSolver.ProviderRouteSolver
  let some index := env.header.moduleNames.findIdx? (· == module) | throwError "{module} is not imported"
  let some data := env.header.moduleData[index]? | throwError "{module} has no data"
  let mut checked := 0
  for info in data.constants do
    match info with
    | .axiomInfo _ =>
      throwError "forbidden axiom declaration {info.name} in {module}"
    | .thmInfo _ | .defnInfo _ | .opaqueInfo _ =>
      let axioms ← collectAxioms info.name
      let outside := axioms.filter (fun used => !allowed.contains used)
      unless outside.isEmpty do
        throwError "{info.name} depends on the axioms {outside}"
      checked := checked + 1
    | _ => pure ()
  if checked == 0 then throwError "no declaration was checked in {module}"

private def mkReg
    (regId : String)
    (kind : RegistrationKind)
    (opId : String)
    (provId : String)
    (provRev : Nat)
    (slots : List InputSlot)
    (outType : RepresentationType)
    (conds : List ConditionEntry)
    (demand : ResourceDemand) : ProviderRegistration :=
  let cert := buildProviderCertificateRef
    regId kind opId provId provRev
    s!"src:{provId}" s!"v{provRev}" "owner-rule@1" s!"owner-digest:{regId}" s!"artifact:{regId}"
    slots outType conds demand []
  { registrationId := regId
    kind := kind
    operationIdentity := opId
    providerIdentity := provId
    providerRevision := provRev
    inputSlots := slots
    outputType := outType
    certificate := cert
    requiredConditions := conds
    resourceDemand := demand }

private def repA1 : RepresentationType := { identity := "rep:a", revision := 1 }
private def repA2 : RepresentationType := { identity := "rep:a", revision := 2 }
private def repB1 : RepresentationType := { identity := "rep:b", revision := 1 }
private def repB2 : RepresentationType := { identity := "rep:b", revision := 2 }
private def repOut1 : RepresentationType := { identity := "rep:out", revision := 1 }
private def repOut2 : RepresentationType := { identity := "rep:out", revision := 2 }

private def regDirect : ProviderRegistration :=
  mkReg "reg-direct" (.operation [{ key := "g", value := "ok" }]) "op:solve" "prov-direct" 1
    [{ role := "lhs", representation := repA1 }] repOut1 [] { pending := 1, inFlight := 1, concurrent := 1 }

private def regProjAB : ProviderRegistration :=
  mkReg "reg-proj-ab" .projection "op:proj" "prov-proj" 1
    [{ role := "in", representation := repA1 }] repB1 [] { pending := 1, inFlight := 0, concurrent := 0 }

private def regProjBA : ProviderRegistration :=
  mkReg "reg-proj-ba" .projection "op:proj" "prov-proj-rev" 1
    [{ role := "in", representation := repB1 }] repA1 [] { pending := 1, inFlight := 0, concurrent := 0 }

private def regViaB : ProviderRegistration :=
  mkReg "reg-via-b" (.operation [{ key := "g", value := "ok" }]) "op:solve" "prov-b" 1
    [{ role := "lhs", representation := repB1 }] repOut1 [] { pending := 1, inFlight := 1, concurrent := 1 }

private def regStaleInput : ProviderRegistration :=
  mkReg "reg-stale-in" (.operation [{ key := "g", value := "ok" }]) "op:solve" "prov-stale" 1
    [{ role := "lhs", representation := repA2 }] repOut1 [] { pending := 1, inFlight := 1, concurrent := 1 }

private def regStaleAfterProj : ProviderRegistration :=
  mkReg "reg-stale-b" (.operation [{ key := "g", value := "ok" }]) "op:solve" "prov-stale-b" 1
    [{ role := "lhs", representation := repB2 }] repOut1 [] { pending := 1, inFlight := 1, concurrent := 1 }

private def regWrongOutRev : ProviderRegistration :=
  mkReg "reg-wrong-out" (.operation [{ key := "g", value := "ok" }]) "op:solve" "prov-out2" 1
    [{ role := "lhs", representation := repA1 }] repOut2 [] { pending := 1, inFlight := 1, concurrent := 1 }

private def demandA1 : RouteDemand :=
  { operationIdentity := "op:solve"
    availableInputs := [{ role := "lhs", representation := repA1, tokenIdentity := "tok-0" }]
    requiredOutput := repOut1
    environmentConditions := []
    requiredGuarantees := [{ key := "g", value := "ok" }] }

private def mkAvails (regs : List ProviderRegistration) : List ProviderAvailabilityEntry :=
  regs.map fun r => { registrationId := r.registrationId, availability := .available }

private def defaultLimits : CandidateSearchLimits :=
  { domainBound := { targetIdentity := "test:solver", index := 0, revision := 1, maxBindings := 32, maxSearchSteps := 32 }
    maxCandidates := 8
    maxWorklistIterations := 16
    maxProjectionDepth := 3 }

#guard
  let regs := [regDirect, regProjAB, regProjBA, regViaB]
  let res := inspectCandidates regs (mkAvails regs) demandA1 (regs.map expectRegistration) defaultLimits
  res.status == .candidatesFound &&
    res.candidates.length == 3 &&
    res.candidates.all (fun c => (c.steps.filter (fun s => s.registrationId == "reg-proj-ab")).length <= 1)

#guard
  let regs := [regStaleInput]
  let res := inspectCandidates regs (mkAvails regs) demandA1 (regs.map expectRegistration) defaultLimits
  match res.status with
  | .invalid (.revisionMismatch _ _ 2 1) => true
  | _ => false

#guard
  let regs := [regProjAB, regStaleAfterProj]
  let res := inspectCandidates regs (mkAvails regs) demandA1 (regs.map expectRegistration) defaultLimits
  match res.status with
  | .invalid (.revisionMismatch _ _ 2 1) => true
  | _ => false

#guard
  let regs := [regWrongOutRev]
  let res := inspectCandidates regs (mkAvails regs) demandA1 (regs.map expectRegistration) defaultLimits
  res.status == .noEligibleProviders &&
    res.residuals.any (fun r => match r with | .outputRevisionMismatch "reg-wrong-out" 1 2 => true | _ => false)

#guard
  let regs := [regStaleInput, regDirect]
  let tightLimits : CandidateSearchLimits :=
    { domainBound := { targetIdentity := "test:tight", index := 0, revision := 1, maxBindings := 1, maxSearchSteps := 8 }
      maxCandidates := 4
      maxWorklistIterations := 8
      maxProjectionDepth := 0 }
  let res := inspectCandidates regs (mkAvails regs) demandA1 (regs.map expectRegistration) tightLimits
  res.status == .candidatesFound && res.candidates.length == 1

#guard
  let regs := [regDirect, regProjAB, regViaB]
  let zeroIter : CandidateSearchLimits := { defaultLimits with maxWorklistIterations := 0 }
  let res := inspectCandidates regs (mkAvails regs) demandA1 (regs.map expectRegistration) zeroIter
  res.status == .candidatesFound &&
    res.candidates.length == 1 &&
    res.residuals.any (fun r => match r with | .searchBoundTruncated (.searchStepBoundExhausted 0) => true | _ => false)

#guard
  let regs := [regDirect]
  let zeroCands : CandidateSearchLimits := { defaultLimits with maxCandidates := 0 }
  let res := inspectCandidates regs (mkAvails regs) demandA1 (regs.map expectRegistration) zeroCands
  res.status == .boundExhausted (.searchStepBoundExhausted 0) && res.candidates.isEmpty

end NecoherenceSolverTest.ProviderRouteSolverTest
