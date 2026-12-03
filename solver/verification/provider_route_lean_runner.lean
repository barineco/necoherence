-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: AGPL-3.0-only

import Necoherence.ProviderRoute
import NecoherenceSolver.ProviderRouteSolver
import NecoherenceSolver.TypedMappingWire
import Lean.Data.Json

open Necoherence
open Necoherence.ProviderRoute
open NecoherenceSolver.ProviderRouteSolver
open NecoherenceTools
open TypedMappingSolverRunner
open Lean

namespace ProviderRouteCompareRunner

private def joptStr (j : Json) (k : String) : Except String (Option String) := do
  match ← jfield j k with
  | .null => .ok none
  | v => return some (← v.getStr?)

private def decRep (j : Json) : Except String RepresentationType := do
  return { identity := ← jstr j "identity", revision := ← jnat j "revision" }

private def decSlot (j : Json) : Except String InputSlot := do
  return { role := ← jstr j "role", representation := ← decRep (← jfield j "representation") }

private def decCond (j : Json) : Except String ConditionEntry := do
  return { key := ← jstr j "key", value := ← jstr j "value" }

private def decKind (j : Json) : Except String RegistrationKind := do
  match ← jstr j "tag" with
  | "operation" =>
    let gs ← (← jarr j "provided_guarantees").toList.mapM decCond
    .ok (.operation gs)
  | "projection" => .ok .projection
  | other => .error s!"unknown registration kind tag {other}"

private def decKindTag (s : String) : Except String RegistrationKindTag :=
  match s with
  | "operation" => .ok .operation
  | "projection" => .ok .projection
  | other => .error s!"unknown registration kind tag {other}"

private def decDemand (j : Json) : Except String ResourceDemand := do
  return {
    pending := ← jnat j "pending"
    inFlight := ← jnat j "in_flight"
    concurrent := ← jnat j "concurrent"
  }

private def decCertRef (j : Json) : Except String ProviderCertificateRef := do
  return {
    ruleRevision := ← jstr j "rule_revision"
    sourceIdentity := ← jstr j "source_identity"
    sourceRevision := ← jstr j "source_revision"
    ownerRuleRevision := ← jstr j "owner_rule_revision"
    ownerCertificateDigest := ← jstr j "owner_certificate_digest"
    ownerArtifactRef := ← jstr j "owner_artifact_ref"
    declaredDigest := ← jstr j "declared_digest"
    residuals := ← jstrs j "residuals"
  }

private def decRegistration (j : Json) : Except String ProviderRegistration := do
  return {
    registrationId := ← jstr j "registration_id"
    kind := ← decKind (← jfield j "kind")
    operationIdentity := ← jstr j "operation_identity"
    providerIdentity := ← jstr j "provider_identity"
    providerRevision := ← jnat j "provider_revision"
    inputSlots := ← (← jarr j "input_slots").toList.mapM decSlot
    outputType := ← decRep (← jfield j "output_type")
    certificate := ← decCertRef (← jfield j "certificate")
    requiredConditions := ← (← jarr j "required_conditions").toList.mapM decCond
    resourceDemand := ← decDemand (← jfield j "resource_demand")
  }

private def decAvailability (j : Json) : Except String ProviderAvailability := do
  match ← jstr j "kind" with
  | "available" => .ok .available
  | "unavailable" => .ok (.unavailable (← jstr j "reason"))
  | other => .error s!"unknown availability kind {other}"

private def decAvailabilityEntry (j : Json) : Except String ProviderAvailabilityEntry := do
  return {
    registrationId := ← jstr j "registration_id"
    availability := ← decAvailability (← jfield j "availability")
  }

private def decAvailableInput (j : Json) : Except String AvailableInput := do
  return {
    role := ← jstr j "role"
    representation := ← decRep (← jfield j "representation")
    tokenIdentity := ← jstr j "token_identity"
  }

private def decRouteDemand (j : Json) : Except String RouteDemand := do
  return {
    operationIdentity := ← jstr j "operation_identity"
    availableInputs := ← (← jarr j "available_inputs").toList.mapM decAvailableInput
    requiredOutput := ← decRep (← jfield j "required_output")
    environmentConditions := ← (← jarr j "environment_conditions").toList.mapM decCond
    requiredGuarantees := ← (← jarr j "required_guarantees").toList.mapM decCond
  }

private def decExpectation (j : Json) : Except String CertificateExpectation := do
  return {
    registrationId := ← jstr j "registration_id"
    expectedSourceIdentity := ← jstr j "expected_source_identity"
    expectedSourceRevision := ← jstr j "expected_source_revision"
    expectedOwnerRuleRevision := ← jstr j "expected_owner_rule_revision"
    expectedOwnerCertificateDigest := ← jstr j "expected_owner_certificate_digest"
    expectedOwnerArtifactRef := ← jstr j "expected_owner_artifact_ref"
    expectedOperationIdentity := ← jstr j "expected_operation_identity"
    expectedKindTag := ← decKindTag (← jstr j "expected_kind_tag")
    expectedProviderIdentity := ← jstr j "expected_provider_identity"
    expectedProviderRevision := ← jnat j "expected_provider_revision"
    expectedDeclaredDigest := ← jstr j "expected_declared_digest"
    expectedResiduals := ← jstrs j "expected_residuals"
  }

private def decEvidence (j : Json) : Except String EvidenceVersion := do
  return {
    identifier := ← jstr j "identifier"
    digest := ← jstr j "digest"
    artifactPath := ← jstr j "artifact_path"
  }

private def decCostEntry (j : Json) : Except String ProviderCostEntry := do
  let ci ← jfield j "cost_input"
  return {
    registrationId := ← jstr j "registration_id"
    costInput := {
      evidence := ← decEvidence (← jfield ci "evidence")
      estimatedCost := ← jnat ci "estimated_cost"
    }
  }

private def decLimits (j : Json) : Except String CandidateSearchLimits := do
  return {
    domainBound := ← decBound (← jfield j "domain_bound")
    maxCandidates := ← jnat j "max_candidates"
    maxWorklistIterations := ← jnat j "max_worklist_iterations"
    maxProjectionDepth := ← jnat j "max_projection_depth"
  }

private def decPolicy (s : String) : Except String RequestPolicy :=
  match s with
  | "fifo" => .ok .fifo
  | "latest_wins" => .ok .latestWins
  | "all_execute" => .ok .allExecute
  | other => .error s!"unknown policy {other}"

private def decLimit (j : Json) : Except String ConfiguredSafetyLimit := do
  return { resource := ← jstr j "resource", maximum := ← jnat j "maximum" }

private def decBudget (j : Json) : Except String ResourceBudget := do
  return {
    pendingMaximum := ← decLimit (← jfield j "pending_maximum")
    inFlightMaximum := ← decLimit (← jfield j "in_flight_maximum")
    concurrentMaximum := ← decLimit (← jfield j "concurrent_maximum")
  }

private def decReqId (j : Json) : Except String RequestIdentity := do
  return {
    kind := ← jstr j "kind"
    provenance := ← jstr j "provenance"
    revision := ← jnat j "revision"
  }

private def decEffectClass (s : String) : Except String RequestEffectClass :=
  match s with
  | "pure" => .ok .pure
  | "ordered_effect" => .ok .orderedEffect
  | other => .error s!"unknown effect class {other}"

private def decFootprint (j : Json) : Except String RequestFootprint := do
  return {
    reads := ← jstrs j "reads"
    writes := ← jstrs j "writes"
    effectClass := ← decEffectClass (← jstr j "effect_class")
  }

private def decPermission (j : Json) : Except String MeaningPermission := do
  let reqId ← decReqId (← jfield j "request_identity")
  match ← jstr j "kind" with
  | "permitted" =>
    let ev ← (← jarr j "evidence").toList.mapM decEvidence
    .ok (.permitted reqId ev)
  | "ordered" =>
    let ev ← (← jarr j "evidence").toList.mapM decEvidence
    .ok (.ordered reqId ev)
  | "denied" => .ok (.denied reqId (.denial (← jstr j "reason")))
  | other => .error s!"unknown permission kind {other}"

private def decStartMode (s : String) : Except String RouteStartMode :=
  match s with
  | "submit_only" => .ok .submitOnly
  | "execute_now" => .ok .executeNow
  | "remain_pending" => .ok .remainPending
  | other => .error s!"unknown start mode {other}"

private def decInitialState (j : Json) : Except String DynamicAdmissionState := do
  let policy ← decPolicy (← jstr j "policy")
  let progBudget ← decBudget (← jfield j "progression_budget")
  let safety ← decBudget (← jfield j "configured_safety_limit")
  return {
    progression := {
      policy := policy
      budget := progBudget
      currentIdentity := none
      entries := []
      revision := 0
    }
    configuredSafetyLimit := safety
    provenance := { futureUses := [], outstandingSignals := [] }
  }

private def decContext (j : Json) (bound : DomainBound) : Except String RouteSelectionContext := do
  let envJ ← jfield j "environment_specification"
  let capJ ← jfield j "capacity_observation"
  return {
    requestIdentity := ← decReqId (← jfield j "request_identity")
    domainBound := bound
    environmentSpecification := { maxObservationAge := ← jnat envJ "max_observation_age" }
    capacityObservation := {
      observed := ← decBudget (← jfield capJ "observed")
      observedAt := ← jnat capJ "observed_at"
    }
    observedAt := ← jnat j "observed_at"
    footprint := ← decFootprint (← jfield j "footprint")
    permission := ← decPermission (← jfield j "permission")
    startMode := ← decStartMode (← jstr j "start_mode")
  }

private def decPair (j : Json) : Except String (String × String) := do
  let arr ← j.getArr?
  match arr.toList with
  | [a, b] => return (← a.getStr?, ← b.getStr?)
  | _ => .error "pair must have two elements"

private def decCandidateStep (j : Json) : Except String CandidateStep := do
  return {
    registrationId := ← jstr j "registration_id"
    targetRole := ← joptStr j "target_role"
    inputSources := ← (← jarr j "input_sources").toList.mapM decPair
  }

private def decCandidateRoute (j : Json) : Except String CandidateRoute := do
  let wJ ← jfield j "reachability_witness"
  return {
    steps := ← (← jarr j "steps").toList.mapM decCandidateStep
    reachabilityWitness := {
      path := ← jstrs wJ "path"
      finalMarking := ← decMarking (← jfield wJ "final_marking")
    }
  }

private def encPair (p : String × String) : Json :=
  Json.arr #[toJson p.1, toJson p.2]

private def encCandidateStep (s : CandidateStep) : Json :=
  Json.mkObj [
    ("registration_id", toJson s.registrationId),
    ("target_role", match s.targetRole with | none => Json.null | some r => toJson r),
    ("input_sources", Json.arr (s.inputSources.toArray.map encPair))
  ]

private def encWitness (w : ReachabilityWitness) : Json :=
  Json.mkObj [
    ("path", Json.arr (w.path.toArray.map toJson)),
    ("final_marking", encMarking w.finalMarking)
  ]

private def encCandidateRoute (c : CandidateRoute) : Json :=
  Json.mkObj [
    ("steps", Json.arr (c.steps.toArray.map encCandidateStep)),
    ("reachability_witness", encWitness c.reachabilityWitness)
  ]

private def encClosureWitness (w : ClosureWitness) : Json :=
  Json.mkObj [
    ("explored_markings", Json.arr (w.exploredMarkings.toArray.map encMarking)),
    ("steps", toJson w.steps),
    ("frontier", Json.arr (w.frontier.toArray.map encMarking))
  ]

private def encInspectionStatus : InspectionStatus → Json
  | .candidatesFound => Json.mkObj [("kind", toJson "candidates_found")]
  | .noRegistrations => Json.mkObj [("kind", toJson "no_registrations")]
  | .demandInvalid r => Json.mkObj [("kind", toJson "demand_invalid"), ("reason", toJson r)]
  | .noEligibleProviders => Json.mkObj [("kind", toJson "no_eligible_providers")]
  | .invalid r => Json.mkObj [("kind", toJson "invalid"), ("reason", encInvalid r)]
  | .unreachable w => Json.mkObj [("kind", toJson "unreachable"), ("closure", encClosureWitness w)]
  | .boundExhausted r => Json.mkObj [("kind", toJson "bound_exhausted"), ("reason", encUnknown r)]

private def encResidual (r : CandidateResidual) : Json :=
  Json.mkObj [("canonical_key", toJson (canonicalResidualKey r))]

private def encDemand (d : ResourceDemand) : Json :=
  Json.mkObj [
    ("pending", toJson d.pending),
    ("in_flight", toJson d.inFlight),
    ("concurrent", toJson d.concurrent)
  ]

private def encLimit (l : ConfiguredSafetyLimit) : Json :=
  Json.mkObj [("resource", toJson l.resource), ("maximum", toJson l.maximum)]

private def encBudget (b : ResourceBudget) : Json :=
  Json.mkObj [
    ("pending_maximum", encLimit b.pendingMaximum),
    ("in_flight_maximum", encLimit b.inFlightMaximum),
    ("concurrent_maximum", encLimit b.concurrentMaximum)
  ]

private def encEvidence (e : EvidenceVersion) : Json :=
  Json.mkObj [
    ("identifier", toJson e.identifier),
    ("digest", toJson e.digest),
    ("artifact_path", toJson e.artifactPath)
  ]

private def encCostInput (c : RouteCostInput) : Json :=
  Json.mkObj [
    ("evidence", encEvidence c.evidence),
    ("estimated_cost", toJson c.estimatedCost)
  ]

private def encReqId (id : RequestIdentity) : Json :=
  Json.mkObj [
    ("kind", toJson id.kind),
    ("provenance", toJson id.provenance),
    ("revision", toJson id.revision)
  ]

private def encEffectClass : RequestEffectClass → String
  | .pure => "pure"
  | .orderedEffect => "ordered_effect"

private def encFootprint (f : RequestFootprint) : Json :=
  Json.mkObj [
    ("reads", Json.arr (f.reads.toArray.map toJson)),
    ("writes", Json.arr (f.writes.toArray.map toJson)),
    ("effect_class", toJson (encEffectClass f.effectClass))
  ]

private def encPermission : MeaningPermission → Json
  | .permitted id ev =>
    Json.mkObj [
      ("kind", toJson "permitted"),
      ("request_identity", encReqId id),
      ("evidence", Json.arr (ev.toArray.map encEvidence))
    ]
  | .ordered id ev =>
    Json.mkObj [
      ("kind", toJson "ordered"),
      ("request_identity", encReqId id),
      ("evidence", Json.arr (ev.toArray.map encEvidence))
    ]
  | .denied id (.denial reason) =>
    Json.mkObj [
      ("kind", toJson "denied"),
      ("request_identity", encReqId id),
      ("reason", toJson reason)
    ]

private def encCostSelection : CostSelection → Json
  | .executeNow id ev cost =>
    Json.mkObj [
      ("kind", toJson "execute_now"),
      ("request_identity", encReqId id),
      ("evidence", encEvidence ev),
      ("estimated_cost", toJson cost)
    ]
  | .remainPending id ev cost =>
    Json.mkObj [
      ("kind", toJson "remain_pending"),
      ("request_identity", encReqId id),
      ("evidence", encEvidence ev),
      ("estimated_cost", toJson cost)
    ]

private def encPhase : RequestPhase → String
  | .pending => "pending"
  | .preparing => "preparing"
  | .publishing => "publishing"
  | .published => "published"
  | .superseded => "superseded"
  | .cancelled => "cancelled"
  | .failed => "failed"

private def encPolicy : RequestPolicy → String
  | .fifo => "fifo"
  | .latestWins => "latest_wins"
  | .allExecute => "all_execute"

private def encRequestEntry (e : RequestEntry) : Json :=
  Json.mkObj [
    ("identity", encReqId e.identity),
    ("footprint", encFootprint e.footprint),
    ("demand", encDemand e.demand),
    ("phase", toJson (encPhase e.phase)),
    ("meaning_permission", encPermission e.meaningPermission),
    ("cost_selection", match e.costSelection with | none => Json.null | some c => encCostSelection c),
    ("execution_handle", match e.executionHandle with | none => Json.null | some h => toJson h.value)
  ]

private def encState (s : DynamicAdmissionState) : Json :=
  Json.mkObj [
    ("progression", Json.mkObj [
      ("policy", toJson (encPolicy s.progression.policy)),
      ("budget", encBudget s.progression.budget),
      ("current_identity", match s.progression.currentIdentity with | none => Json.null | some id => encReqId id),
      ("entries", Json.arr (s.progression.entries.toArray.map encRequestEntry)),
      ("revision", toJson s.progression.revision)
    ]),
    ("configured_safety_limit", encBudget s.configuredSafetyLimit),
    ("future_uses", Json.arr (s.provenance.futureUses.toArray.map encReqId)),
    ("outstanding_signals_count", toJson s.provenance.outstandingSignals.length)
  ]

private def encAdapterCommand : AdapterCommand → Json
  | .startCommand id fp =>
    Json.mkObj [
      ("kind", toJson "start_command"),
      ("identity", encReqId id),
      ("footprint", encFootprint fp)
    ]
  | .cancelCommand id h =>
    Json.mkObj [
      ("kind", toJson "cancel_command"),
      ("identity", encReqId id),
      ("handle", toJson h.value)
    ]

private def encAdmissionDecision : AdmissionDecision → Json
  | .submitted _ acc =>
    Json.mkObj [("kind", toJson "submitted"), ("identity", encReqId acc.identity)]
  | .started _ (.execute _ starting cmd) =>
    Json.mkObj [
      ("kind", toJson "executed"),
      ("identity", encReqId starting.identity),
      ("command", encAdapterCommand cmd)
    ]
  | .started _ (.deferred _ acc) =>
    Json.mkObj [("kind", toJson "deferred"), ("identity", encReqId acc.identity)]
  | .started _ (.rejected _ _) =>
    Json.mkObj [("kind", toJson "start_rejected")]
  | .coalesced _ id =>
    Json.mkObj [("kind", toJson "coalesced"), ("identity", encReqId id)]

private def encSelectedStep (s : SelectedStep) : Json :=
  let reg := s.registration
  Json.mkObj [
    ("step", encCandidateStep s.step),
    ("registration_id", toJson reg.registrationId),
    ("operation_identity", toJson reg.operationIdentity),
    ("provider_identity", toJson reg.providerIdentity),
    ("provider_revision", toJson reg.providerRevision),
    ("owner_certificate_digest", toJson reg.certificate.ownerCertificateDigest),
    ("resource_demand", encDemand s.resourceDemand),
    ("cost_input", encCostInput s.costInput)
  ]

private def encRouteResidualKind : RouteResidualKind → Json
  | .noRegistrations => Json.mkObj [("kind", toJson "no_registrations")]
  | .demandInvalid r => Json.mkObj [("kind", toJson "demand_invalid"), ("reason", toJson r)]
  | .noMatchingProviders => Json.mkObj [("kind", toJson "no_matching_providers")]
  | .providerUnavailable => Json.mkObj [("kind", toJson "provider_unavailable")]
  | .applicabilityOrGuaranteeUnsatisfied => Json.mkObj [("kind", toJson "applicability_or_guarantee_unsatisfied")]
  | .certificateRejected => Json.mkObj [("kind", toJson "certificate_rejected")]
  | .outputRevisionMismatch => Json.mkObj [("kind", toJson "output_revision_mismatch")]
  | .typeOrRevisionInvalid r => Json.mkObj [("kind", toJson "type_or_revision_invalid"), ("reason", encInvalid r)]
  | .unreachable w => Json.mkObj [("kind", toJson "unreachable"), ("closure", encClosureWitness w)]
  | .searchBoundExhausted r => Json.mkObj [("kind", toJson "search_bound_exhausted"), ("reason", encUnknown r)]
  | .witnessVerificationFailed => Json.mkObj [("kind", toJson "witness_verification_failed")]
  | .costInputRejected => Json.mkObj [("kind", toJson "cost_input_rejected")]
  | .resourceAdmissionRejected => Json.mkObj [("kind", toJson "resource_admission_rejected")]

private def encOutcome : RouteSelectionOutcome → Json
  | .selected route =>
    Json.mkObj [
      ("kind", toJson "selected"),
      ("registration_path", Json.arr (route.registrationPath.toArray.map toJson)),
      ("steps", Json.arr (route.steps.toArray.map encSelectedStep)),
      ("reachability_witness", encWitness route.reachabilityWitness),
      ("total_demand", encDemand route.totalDemand),
      ("total_estimated_cost", toJson route.totalEstimatedCost),
      ("effective_budget", encBudget route.effectiveBudget),
      ("admission_decision", encAdmissionDecision route.admissionResult.admissionDecision),
      ("residuals", Json.arr (route.residuals.toArray.map encResidual))
    ]
  | .residual res =>
    Json.mkObj [
      ("kind", toJson "residual"),
      ("residual_kind", encRouteResidualKind res.kind),
      ("candidate_residuals", Json.arr (res.candidateResiduals.toArray.map encResidual))
    ]

private def evalCertCheck (j : Json) : Except String Json := do
  let label ← jstr j "label"
  let reg ← decRegistration (← jfield j "registration")
  let exp ← decExpectation (← jfield j "expectation")
  match admitProviderCertificate reg exp with
  | .ok checked =>
    return Json.mkObj [
      ("label", toJson label),
      ("status", toJson "ok"),
      ("rule_revision", toJson checked.input.ruleRevision),
      ("source_identity", toJson checked.input.source.identity),
      ("source_revision", toJson checked.input.source.revision),
      ("coordinate", toJson (encodeCoordinate checked.input.coordinate))
    ]
  | .error failure =>
    return Json.mkObj [
      ("label", toJson label),
      ("status", toJson "err"),
      ("failure_key", toJson (canonicalResidualKey (.certificateRejected reg.registrationId failure)))
    ]

private def runCase (c : Json) : Except String Json := do
  let name ← jstr c "name"
  let regs ← (← jarr c "registrations").toList.mapM decRegistration
  let avails ← (← jarr c "availabilities").toList.mapM decAvailabilityEntry
  let demand ← decRouteDemand (← jfield c "demand")
  let exps ← (← jarr c "expectations").toList.mapM decExpectation
  let costs ← (← jarr c "cost_inputs").toList.mapM decCostEntry
  let limits ← decLimits (← jfield c "limits")
  let initState ← decInitialState (← jfield c "initial_state")
  let ctx ← decContext (← jfield c "context") limits.domainBound
  let certChecks ← (← jarr c "certificate_checks").toList.mapM evalCertCheck

  let digests := regs.toArray.map fun r =>
    Json.mkObj [("registration_id", toJson r.registrationId), ("digest", toJson (registrationBindingDigest r))]

  let inspection := inspectCandidates regs avails demand exps limits

  let restrictCheck : Json ← match ← joptStr c "restrict_exclude_registration_id" with
    | none => .ok Json.null
    | some exRegId =>
      match buildCandidateSolverInput regs avails demand exps limits with
      | .stopped _ _ => .ok (Json.mkObj [("status", toJson "stopped")])
      | .ready build =>
        match build.stepByTransitionId.find? (fun p => p.2.registrationId == exRegId) with
        | none => .ok (Json.mkObj [("status", toJson "no_transition")])
        | some (tid, _) =>
          match restrictSolverInput demand build.terminalTransitionIds build.base [tid] with
          | none => .ok (Json.mkObj [("status", toJson "none")])
          | some sub =>
            .ok (Json.mkObj [
              ("status", toJson "checked"),
              ("reachability", encReachability (checkReachability sub))
            ])

  let selInspection : CandidateInspection ← match ← jfield c "override_candidates" with
    | .null => .ok inspection
    | arrJ =>
      let arr ← arrJ.getArr?
      let cands ← arr.toList.mapM decCandidateRoute
      .ok { inspection with candidates := cands }

  let (nextState, outcome) := selectAdmittedRoute regs avails demand exps costs selInspection initState ctx

  return Json.mkObj [
    ("case", toJson name),
    ("registration_binding_digests", Json.arr digests),
    ("certificate_checks", Json.arr certChecks.toArray),
    ("inspection", Json.mkObj [
      ("status", encInspectionStatus inspection.status),
      ("candidates", Json.arr (inspection.candidates.toArray.map encCandidateRoute)),
      ("residuals", Json.arr (inspection.residuals.toArray.map encResidual))
    ]),
    ("restrict_check", restrictCheck),
    ("selection", Json.mkObj [
      ("outcome", encOutcome outcome),
      ("next_state_unchanged", toJson (nextState == initState)),
      ("next_state", encState nextState)
    ])
  ]

private def witnessFailureKeys : Json :=
  let srcNeg : Necoherence.SemanticTypes.SourceRef := {
    repository := "repo-a"
    revision := "rev-1"
    path := "defs/a.json"
    contentDigest := "digest-a"
    documentId := "doc-a"
    declaredRevision := some (-1)
  }
  let srcNone : Necoherence.SemanticTypes.SourceRef := {
    repository := "repo-b"
    revision := "rev-2"
    path := "defs/b.json"
    contentDigest := "digest-b"
    documentId := "doc-b"
    declaredRevision := none
  }
  let prof : Necoherence.SemanticTypes.ProfileRef := {
    identity := "prof-1"
    revision := "1"
    contentDigest := "pdigest"
  }
  let trefA : Necoherence.SemanticTypes.TypeRef := {
    source := srcNeg
    definitionName := "DefA"
    pointer := ["defs", "DefA"]
  }
  let trefB : Necoherence.SemanticTypes.TypeRef := {
    source := srcNone
    definitionName := "DefB"
    pointer := ["defs", "DefB"]
  }
  let occA : Necoherence.SemanticTypes.OccurrenceRef := {
    source := srcNeg
    pointer := ["root", "field"]
  }
  let vpath : Necoherence.SemanticTypes.ValuePath := [
    .field "alpha",
    .index 2,
    .variant "tag-v"
  ]
  let semOb : Necoherence.SemanticTypes.SemanticObligation := {
    typeRef := trefA
    origin := occA
    valuePath := vpath
    profile := prof
    reason := .unknownFormat "fmt-x"
  }
  let pairTagged : Necoherence.SemanticComposition.TypePair := {
    source := { typeRef := trefA, required := true, nullable := false }
    destination := { typeRef := trefB, required := false, nullable := true }
    sourceTag := some "src-tag"
  }
  let typeOb : Necoherence.SemanticComposition.TypeObligation := {
    pair := pairTagged
    path := vpath
    reason := .meaning [semOb]
  }
  let vrefInit : Necoherence.SemanticComposition.ValueRef := {
    producer := .initial { value := "in-val" }
    path := vpath
  }
  let vrefInv : Necoherence.SemanticComposition.ValueRef := {
    producer := .invocationOutcome { value := "site-1" } { value := "out-1" } { value := "port-1" }
    path := [.field "beta"]
  }
  let samples : List (String × Necoherence.SemanticComposition.WitnessFailure) := [
    ("input_revision_mismatch", .inputRevisionMismatch),
    ("initial_membership", .initialMembership { value := "in0" }),
    ("producer_mismatch", .producerMismatch vrefInv),
    ("projection_mismatch_wrong_shape", .projectionMismatch (.wrongShape trefA vpath)),
    ("projection_mismatch_unresolved", .projectionMismatch (.unresolved [semOb])),
    ("source_constraint_mismatch", .sourceConstraintMismatch vrefInit),
    ("inclusion_unresolved", .inclusion (.unresolved typeOb)),
    ("inclusion_pair_mismatch", .inclusion (.pairMismatch 3)),
    ("supplied_value_mismatch", .suppliedValueMismatch vrefInit),
    ("construction_mismatch", .constructionMismatch trefB),
    ("missing_binding", .missingBinding "b0"),
    ("signature_mismatch", .signatureMismatch { value := "site0" }),
    ("guard_not_dominating", .guardNotDominating vrefInv),
    ("incomplete_branch_coverage", .incompleteBranchCoverage "br0"),
    ("failure_embedding_mismatch", .failureEmbeddingMismatch { value := "fe0" }),
    ("goal_mismatch", .goalMismatch),
    ("rank_violation", .rankViolation),
    ("resource_lowering_mismatch", .resourceLoweringMismatch "low"),
    ("resource_replay_mismatch", .resourceReplayMismatch "rep"),
    ("forged_closure", .forgedClosure "cls"),
    ("forged_acyclicity", .forgedAcyclicity "acy"),
    ("missing_evidence", .missingEvidence "ev")
  ]
  Json.arr (samples.toArray.map fun (label, wf) =>
    Json.mkObj [
      ("label", toJson label),
      ("key", toJson (canonicalResidualKey (.candidateValidationRejected ["r"] (.reachabilityWitnessRejected wf))))
    ])

end ProviderRouteCompareRunner

open ProviderRouteCompareRunner in
def main : IO Unit := do
  let path := (← IO.getEnv "PR_CASES").getD "../verification/provider_route_cases.json"
  let text ← IO.FS.readFile path
  let doc ← match Json.parse text with
    | .error e =>
      IO.eprintln s!"provider_route_lean_runner: cannot parse {path}: {e}"
      IO.Process.exit 1
    | .ok d => pure d
  let arr ← match doc.getObjVal? "cases" >>= Json.getArr? with
    | .error e =>
      IO.eprintln s!"provider_route_lean_runner: bad cases: {e}"
      IO.Process.exit 1
    | .ok a => pure a
  let mut results : Array Json := #[]
  for c in arr do
    match runCase c with
    | .error e =>
      IO.eprintln s!"provider_route_lean_runner: {e}"
      IO.Process.exit 1
    | .ok r => results := results.push r
  let out := Json.mkObj [
    ("producer", toJson "lean"),
    ("witness_failure_keys", witnessFailureKeys),
    ("results", Json.arr results)
  ]
  IO.println (Json.compress out)

#eval main
