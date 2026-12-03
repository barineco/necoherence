-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: MIT

import Lean
import Necoherence.ProviderRoute

namespace Tests.ProviderRoute

open Necoherence
open Necoherence.SemanticComposition
open Necoherence.ProviderRoute

private theorem theorem1 :
    ∀ (reg : ProviderRegistration) (exp : CertificateExpectation)
      (checked : ProviderCertificateAdmission),
      admitProviderCertificate reg exp = .ok checked →
      reg.certificate.ruleRevision = providerRouteCertificateRule ∧
      reg.certificate.sourceIdentity = exp.expectedSourceIdentity ∧
      reg.certificate.sourceRevision = exp.expectedSourceRevision ∧
      registrationCoordinate reg = expectedCertificateCoordinate exp ∧
      NecoQuotient.ResidualSet.same
        (NecoQuotient.ResidualSet.ofList (sortUniqueStrings reg.certificate.residuals))
        (NecoQuotient.ResidualSet.ofList (sortUniqueStrings exp.expectedResiduals)) = true ∧
      reg.certificate.declaredDigest = registrationBindingDigest reg :=
  @admitProviderCertificate_sound

private theorem theorem2 :
    ∀ (demand : RouteDemand) (termIds : List String),
      termIds ≠ [] →
      evalGoal (initialMarking demand) (disjoinRouteGoals demand termIds) = false :=
  @zeroStepGoalImpossible

private theorem theorem2Single :
    ∀ (demand : RouteDemand) (termId : String),
      evalGoal (initialMarking demand) (routeGoal demand termId) = false :=
  @zeroStepGoalImpossible_single

private theorem theorem3 :
    ∀ (registrations : List ProviderRegistration)
      (availabilities : List ProviderAvailabilityEntry)
      (demand : RouteDemand)
      (expectations : List CertificateExpectation)
      (costInputs : List ProviderCostEntry)
      (inspection : CandidateInspection)
      (initialState : DynamicAdmissionState)
      (context : RouteSelectionContext)
      (nextState : DynamicAdmissionState)
      (route : SelectedRoute),
      selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context =
        (nextState, .selected route) →
      ∃ (cand : CandidateRoute) (verified : VerifiedCandidateRoute),
        cand ∈ inspection.candidates ∧
        verifyCandidateRoute registrations availabilities demand expectations context.domainBound cand = .ok verified ∧
        route.reachabilityWitness = cand.reachabilityWitness ∧
        verified.reachabilityWitness = cand.reachabilityWitness ∧
        route.steps.map SelectedStep.step = cand.steps ∧
        (∀ pre step tail,
          route.steps.map SelectedStep.step = pre ++ step :: tail → tail ≠ [] →
          tail.any (fun later => later.inputSources.any (fun pair => pair.2 == stepTransitionId step)) = true) ∧
        verifyReachabilityWitness verified.routeInput verified.reachabilityWitness = .ok verified.checkedReachability ∧
        (∀ s ∈ route.steps,
          ∃ reg exp,
            lookupUniqueRegistration registrations s.step.registrationId = .unique reg ∧
            lookupUniqueAvailability availabilities reg.registrationId =
              .unique { registrationId := reg.registrationId, availability := .available } ∧
            missingConditions reg.requiredConditions demand.environmentConditions = [] ∧
            lookupUniqueExpectation expectations reg.registrationId = .unique exp ∧
            admitProviderCertificate reg exp = .ok s.admittedCertificate) ∧
        admitDynamicRequest
          { state := initialState
            request :=
              { identity := context.requestIdentity
                footprint := context.footprint
                demand := route.totalDemand
                permission := context.permission }
            environmentSpecification := context.environmentSpecification
            capacityObservation := context.capacityObservation
            observedAt := context.observedAt
            start := costSelectionOf context (route.steps.map SelectedStep.costInput) } =
          .applied route.admissionResult ∧
        nextState = admissionResultState route.admissionResult ∧
        (∀ (other : CandidateRoute) (ev : EvaluatedCandidate),
          other ∈ inspection.candidates →
          evaluateCandidate registrations availabilities demand expectations costInputs initialState context other = .ok ev →
          selectionKeyLe route.selectionKey ev.key = true) :=
  @selectAdmittedRoute_selected_valid

private theorem theorem4 :
    ∀ (registrations : List ProviderRegistration)
      (availabilities : List ProviderAvailabilityEntry)
      (demand : RouteDemand)
      (expectations : List CertificateExpectation)
      (costInputs : List ProviderCostEntry)
      (inspection : CandidateInspection)
      (initialState : DynamicAdmissionState)
      (context : RouteSelectionContext)
      (nextState : DynamicAdmissionState)
      (res : RouteResidual),
      selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context =
        (nextState, .residual res) →
      nextState = initialState :=
  @selectAdmittedRoute_residual_preserves_state

private theorem theorem5 :
    ∀ (registrations : List ProviderRegistration)
      (availabilities : List ProviderAvailabilityEntry)
      (demand : RouteDemand)
      (expectations : List CertificateExpectation)
      (costInputs : List ProviderCostEntry)
      (inspection : CandidateInspection)
      (initialState : DynamicAdmissionState)
      (context : RouteSelectionContext),
      (∀ (nextState : DynamicAdmissionState) (route : SelectedRoute) (forged : CandidateRoute),
        selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context = (nextState, .selected route) →
        (verifyCandidateRoute registrations availabilities demand expectations context.domainBound forged).isOk = false →
        route.steps.map SelectedStep.step ≠ forged.steps ∨ route.reachabilityWitness ≠ forged.reachabilityWitness) ∧
      ((∀ c ∈ inspection.candidates,
          (verifyCandidateRoute registrations availabilities demand expectations context.domainBound c).isOk = false) →
        ∃ res, selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context =
          (initialState, .residual res)) :=
  @selectAdmittedRoute_rejects_forged_witness

private theorem theorem6 :
    ∀ (registrations : List ProviderRegistration)
      (availabilities : List ProviderAvailabilityEntry)
      (demand : RouteDemand)
      (expectations : List CertificateExpectation)
      (costInputs : List ProviderCostEntry)
      (inspection : CandidateInspection)
      (initialState : DynamicAdmissionState)
      (context : RouteSelectionContext),
      (∀ (nextState : DynamicAdmissionState) (route : SelectedRoute),
        selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context = (nextState, .selected route) →
        ∀ s ∈ route.steps,
          ∃ reg exp,
            lookupUniqueRegistration registrations s.step.registrationId = .unique reg ∧
            lookupUniqueExpectation expectations reg.registrationId = .unique exp ∧
            admitProviderCertificate reg exp = .ok s.admittedCertificate) ∧
      ((∀ c ∈ inspection.candidates,
          ∃ step ∈ c.steps,
            ∀ reg exp,
              lookupUniqueRegistration registrations step.registrationId = .unique reg →
              lookupUniqueExpectation expectations reg.registrationId = .unique exp →
              (admitProviderCertificate reg exp).isOk = false) →
        ∃ res, selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context =
          (initialState, .residual res)) :=
  @selectAdmittedRoute_rejects_invalid_certificate

private theorem theorem7 :
    ∀ (registrations : List ProviderRegistration)
      (availabilities : List ProviderAvailabilityEntry)
      (demand : RouteDemand)
      (expectations : List CertificateExpectation)
      (costInputs : List ProviderCostEntry)
      (status : InspectionStatus)
      (residuals1 residuals2 : List CandidateResidual)
      {cands1 cands2 : List CandidateRoute},
      cands1.Perm cands2 →
      ∀ (initialState : DynamicAdmissionState)
        (context : RouteSelectionContext),
      match selectAdmittedRoute registrations availabilities demand expectations costInputs
          { status := status, candidates := cands1, residuals := residuals1 } initialState context,
        selectAdmittedRoute registrations availabilities demand expectations costInputs
          { status := status, candidates := cands2, residuals := residuals2 } initialState context with
      | (_, .selected r1), (_, .selected r2) =>
        r1.registrationPath = r2.registrationPath ∧
        r1.steps.map SelectedStep.step = r2.steps.map SelectedStep.step ∧
        r1.totalEstimatedCost = r2.totalEstimatedCost ∧
        r1.totalDemand = r2.totalDemand ∧
        r1.reachabilityWitness = r2.reachabilityWitness
      | (s1, .residual _), (s2, .residual _) => s1 = initialState ∧ s2 = initialState
      | _, _ => False :=
  @selectAdmittedRoute_candidate_permutation_invariant

private theorem theorem8 :
    ∀ {regs1 regs2 : List ProviderRegistration},
      regs1.Perm regs2 →
      ∀ (availabilities : List ProviderAvailabilityEntry)
        (demand : RouteDemand)
        (expectations : List CertificateExpectation)
        (costInputs : List ProviderCostEntry)
        (inspection : CandidateInspection)
        (initialState : DynamicAdmissionState)
        (context : RouteSelectionContext),
      selectAdmittedRoute regs1 availabilities demand expectations costInputs inspection initialState context =
        selectAdmittedRoute regs2 availabilities demand expectations costInputs inspection initialState context :=
  @selectAdmittedRoute_registration_permutation_invariant

open Lean in
run_meta do
  let allowed : List Name := [`propext, `Quot.sound, `Classical.choice]
  let env ← getEnv
  let module : Name := `Necoherence.ProviderRoute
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

private def mkSignedReg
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

private def repA : RepresentationType := { identity := "rep:a", revision := 1 }
private def repB : RepresentationType := { identity := "rep:b", revision := 1 }
private def repOut : RepresentationType := { identity := "rep:out", revision := 2 }

private def regDirect : ProviderRegistration :=
  mkSignedReg "reg-direct" (.operation [{ key := "guarantee", value := "exact" }]) "op:eval" "prov-direct" 1
    [{ role := "lhs", representation := repA }] repOut
    [{ key := "env", value := "ready" }] { pending := 1, inFlight := 1, concurrent := 1 }

private def regProj : ProviderRegistration :=
  mkSignedReg "reg-proj" .projection "op:proj" "prov-proj" 1
    [{ role := "src", representation := repA }] repB
    [{ key := "env", value := "ready" }] { pending := 1, inFlight := 0, concurrent := 0 }

private def regViaB : ProviderRegistration :=
  mkSignedReg "reg-via-b" (.operation [{ key := "guarantee", value := "exact" }]) "op:eval" "prov-b" 2
    [{ role := "lhs", representation := repB }] repOut
    [{ key := "env", value := "ready" }] { pending := 1, inFlight := 1, concurrent := 1 }

private def sampleDemand : RouteDemand :=
  { operationIdentity := "op:eval"
    availableInputs := [{ role := "lhs", representation := repA, tokenIdentity := "tok-0" }]
    requiredOutput := repOut
    environmentConditions := [{ key := "env", value := "ready" }]
    requiredGuarantees := [{ key := "guarantee", value := "exact" }] }

private def sampleBound : DomainBound :=
  { targetIdentity := "test:provider-route", index := 0, revision := 1, maxBindings := 32, maxSearchSteps := 16 }

private def sampleBudget (m : Nat) : ResourceBudget :=
  { pendingMaximum := { resource := "pending", maximum := m }
    inFlightMaximum := { resource := "in_flight", maximum := m }
    concurrentMaximum := { resource := "concurrent", maximum := m } }

private def sampleEnvSpec : EnvironmentSpecification :=
  { maxObservationAge := 5 }

private def sampleCapacity (atTime : Nat) : CapacityObservation :=
  { observed := sampleBudget 8
    observedAt := atTime }

private def sampleContext (now : Nat) : RouteSelectionContext :=
  { requestIdentity := { kind := "route", provenance := "test", revision := 1 }
    domainBound := sampleBound
    environmentSpecification := sampleEnvSpec
    capacityObservation := sampleCapacity 10
    observedAt := now
    footprint := { reads := ["lhs"], writes := ["out"], effectClass := .pure }
    permission := .permitted { kind := "route", provenance := "test", revision := 1 } []
    startMode := .executeNow }

private def sampleInitialState : DynamicAdmissionState :=
  { progression :=
      { policy := .fifo
        budget := sampleBudget 10
        currentIdentity := none
        entries := []
        revision := 0 }
    configuredSafetyLimit := sampleBudget 10
    provenance := { futureUses := [], outstandingSignals := [] } }

private def mkCandidateWithReplay (regs : List ProviderRegistration) (steps : List CandidateStep) : CandidateRoute :=
  let draft : CandidateRoute := { steps := steps, reachabilityWitness := { path := steps.map stepTransitionId, finalMarking := { places := [] } } }
  match buildRouteSolverInput regs sampleDemand sampleBound draft with
  | none => draft
  | some ri =>
    match pathReplay ri ri.marking (steps.map stepTransitionId) with
    | none => draft
    | some fm => { steps := steps, reachabilityWitness := { path := steps.map stepTransitionId, finalMarking := fm } }

private def directStep : CandidateStep :=
  { registrationId := "reg-direct", targetRole := none, inputSources := [("lhs", inputTarget "lhs" "tok-0")] }

private def projStep : CandidateStep :=
  { registrationId := "reg-proj", targetRole := some "lhs", inputSources := [("src", inputTarget "lhs" "tok-0")] }

private def viaBStep : CandidateStep :=
  { registrationId := "reg-via-b", targetRole := none, inputSources := [("lhs", stepTransitionId projStep)] }

private def sampleRegs : List ProviderRegistration := [regDirect, regProj, regViaB]
private def sampleAvails : List ProviderAvailabilityEntry :=
  [ { registrationId := "reg-direct", availability := .available },
    { registrationId := "reg-proj", availability := .available },
    { registrationId := "reg-via-b", availability := .available } ]
private def sampleExps : List CertificateExpectation := sampleRegs.map expectRegistration
private def sampleCosts : List ProviderCostEntry :=
  [ { registrationId := "reg-direct", costInput := { evidence := { identifier := "c-direct", digest := "d1", artifactPath := "a1" }, estimatedCost := 50 } },
    { registrationId := "reg-proj", costInput := { evidence := { identifier := "c-proj", digest := "d2", artifactPath := "a2" }, estimatedCost := 5 } },
    { registrationId := "reg-via-b", costInput := { evidence := { identifier := "c-via-b", digest := "d3", artifactPath := "a3" }, estimatedCost := 10 } } ]

private def candDirect : CandidateRoute := mkCandidateWithReplay sampleRegs [directStep]
private def candMultiHop : CandidateRoute := mkCandidateWithReplay sampleRegs [projStep, viaBStep]

#guard (admitProviderCertificate regDirect (expectRegistration regDirect)).isOk == true

#guard (admitProviderCertificate { regDirect with resourceDemand := { pending := 9, inFlight := 1, concurrent := 1 } } (expectRegistration regDirect)).isOk == false

#guard (admitProviderCertificate { regDirect with certificate := { regDirect.certificate with ownerCertificateDigest := "tampered" } } (expectRegistration regDirect)).isOk == false

#guard (admitProviderCertificate { regDirect with certificate := { regDirect.certificate with sourceIdentity := "other-source" } } (expectRegistration regDirect)).isOk == false

#guard (verifyCandidateRoute sampleRegs sampleAvails sampleDemand sampleExps sampleBound candDirect).isOk == true

#guard (verifyCandidateRoute sampleRegs sampleAvails sampleDemand sampleExps sampleBound candMultiHop).isOk == true

#guard match verifyCandidateRoute sampleRegs sampleAvails sampleDemand sampleExps sampleBound { steps := [], reachabilityWitness := { path := [], finalMarking := { places := [] } } } with
  | .error .emptySteps => true
  | _ => false

#guard match verifyCandidateRoute sampleRegs sampleAvails sampleDemand sampleExps sampleBound
    (mkCandidateWithReplay sampleRegs [projStep, directStep]) with
  | .error (.deadProjectionStep "reg-proj") => true
  | _ => false

#guard match verifyCandidateRoute sampleRegs sampleAvails sampleDemand sampleExps sampleBound
    { steps := [{ directStep with inputSources := [("lhs", inputTarget "lhs" "tok-0"), ("extra", inputTarget "lhs" "tok-0")] }]
      reachabilityWitness := { path := [stepTransitionId { directStep with inputSources := [("lhs", inputTarget "lhs" "tok-0"), ("extra", inputTarget "lhs" "tok-0")] }], finalMarking := { places := [] } } } with
  | .error (.inputSourcesMismatch "reg-direct") => true
  | _ => false

#guard match selectAdmittedRoute sampleRegs sampleAvails sampleDemand sampleExps sampleCosts
    { status := .candidatesFound, candidates := [candDirect, candMultiHop], residuals := [] }
    sampleInitialState (sampleContext 12) with
  | (_, .selected r) =>
    r.registrationPath == ["reg-proj", "reg-via-b"] &&
    r.totalEstimatedCost == 15 &&
    r.totalDemand == { pending := 2, inFlight := 1, concurrent := 1 }
  | _ => false

#guard match selectAdmittedRoute sampleRegs sampleAvails sampleDemand sampleExps sampleCosts
    { status := .candidatesFound, candidates := [candMultiHop, candDirect], residuals := [] }
    sampleInitialState (sampleContext 12) with
  | (_, .selected r) =>
    r.registrationPath == ["reg-proj", "reg-via-b"] &&
    r.totalEstimatedCost == 15
  | _ => false

#guard match selectAdmittedRoute sampleRegs sampleAvails sampleDemand sampleExps sampleCosts
    { status := .candidatesFound, candidates := [candDirect, candMultiHop], residuals := [] }
    sampleInitialState (sampleContext 100) with
  | (st, .residual res) =>
    st == sampleInitialState && res.kind == .resourceAdmissionRejected
  | _ => false

#guard evalGoal (initialMarking sampleDemand) (routeGoal sampleDemand (stepTransitionId directStep)) == false

end Tests.ProviderRoute
