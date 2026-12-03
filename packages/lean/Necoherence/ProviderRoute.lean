-- SPDX-FileCopyrightText: 2026 barineco
-- SPDX-License-Identifier: MIT

import Necoherence.Core
import Necoherence.TypedMapping
import Necoherence.RequestProgression
import Necoherence.DynamicAdmission
import Necoherence.SemanticComposition
import Necoherence.Sha256
import NecoQuotient.RuleTable

namespace Necoherence.ProviderRoute

open Necoherence
open Necoherence.SemanticComposition

def providerRouteCertificateRule : String := "necoherence-provider-route-certificate@1"

def providerRouteCertificateProvenance : String := "admit_provider_route_certificate"

structure RepresentationType where
  identity : String
  revision : Nat
  deriving DecidableEq, Repr

structure InputSlot where
  role : String
  representation : RepresentationType
  deriving DecidableEq, Repr

structure ConditionEntry where
  key : String
  value : String
  deriving DecidableEq, Repr

inductive RegistrationKindTag where
  | operation
  | projection
  deriving DecidableEq, Repr

inductive RegistrationKind where
  | operation (providedGuarantees : List ConditionEntry)
  | projection
  deriving DecidableEq, Repr

def RegistrationKind.tag : RegistrationKind → RegistrationKindTag
  | .operation _ => .operation
  | .projection => .projection

structure ProviderCertificateRef where
  ruleRevision : String
  sourceIdentity : String
  sourceRevision : String
  ownerRuleRevision : String
  ownerCertificateDigest : String
  ownerArtifactRef : String
  declaredDigest : String
  residuals : List String
  deriving DecidableEq, Repr

structure ProviderRegistration where
  registrationId : String
  kind : RegistrationKind
  operationIdentity : String
  providerIdentity : String
  providerRevision : Nat
  inputSlots : List InputSlot
  outputType : RepresentationType
  certificate : ProviderCertificateRef
  requiredConditions : List ConditionEntry
  resourceDemand : ResourceDemand
  deriving DecidableEq, Repr

inductive ProviderAvailability where
  | available
  | unavailable (reason : String)
  deriving DecidableEq, Repr

structure ProviderAvailabilityEntry where
  registrationId : String
  availability : ProviderAvailability
  deriving DecidableEq, Repr

structure RouteCostInput where
  evidence : EvidenceVersion
  estimatedCost : Nat
  deriving DecidableEq, Repr

structure ProviderCostEntry where
  registrationId : String
  costInput : RouteCostInput
  deriving DecidableEq, Repr

structure AvailableInput where
  role : String
  representation : RepresentationType
  tokenIdentity : String
  deriving DecidableEq, Repr

structure RouteDemand where
  operationIdentity : String
  availableInputs : List AvailableInput
  requiredOutput : RepresentationType
  environmentConditions : List ConditionEntry
  requiredGuarantees : List ConditionEntry
  deriving DecidableEq, Repr

structure CertificateExpectation where
  registrationId : String
  expectedSourceIdentity : String
  expectedSourceRevision : String
  expectedOwnerRuleRevision : String
  expectedOwnerCertificateDigest : String
  expectedOwnerArtifactRef : String
  expectedOperationIdentity : String
  expectedKindTag : RegistrationKindTag
  expectedProviderIdentity : String
  expectedProviderRevision : Nat
  expectedDeclaredDigest : String
  expectedResiduals : List String
  deriving DecidableEq, Repr

inductive RouteStartMode where
  | submitOnly
  | executeNow
  | remainPending
  deriving DecidableEq, Repr

structure RouteSelectionContext where
  requestIdentity : RequestIdentity
  domainBound : DomainBound
  environmentSpecification : EnvironmentSpecification
  capacityObservation : CapacityObservation
  observedAt : Nat
  footprint : RequestFootprint
  permission : MeaningPermission
  startMode : RouteStartMode
  deriving DecidableEq, Repr

structure CandidateStep where
  registrationId : String
  targetRole : Option String
  inputSources : List (String × String)
  deriving DecidableEq, Repr

structure CandidateRoute where
  steps : List CandidateStep
  reachabilityWitness : ReachabilityWitness
  deriving DecidableEq, Repr

structure ProviderCertificateCoordinate where
  registrationId : String
  kindTag : RegistrationKindTag
  operationIdentity : String
  providerIdentity : String
  providerRevision : Nat
  ownerRuleRevision : String
  ownerCertificateDigest : String
  ownerArtifactRef : String
  declaredDigest : String
  deriving DecidableEq, Repr

structure ProviderCertificateEvidence where
  registration : ProviderRegistration
  deriving DecidableEq, Repr

inductive ProviderCertificateFailure where
  | certificate (failure : NecoQuotient.Mismatch String)
  | ruleTable (duplicateRule : String)

inductive CandidateValidationFailure where
  | demandDuplicateInputRole (role : String)
  | emptySteps
  | witnessPathMismatch
  | duplicateRegistrationId (registrationId : String)
  | unknownRegistration (registrationId : String)
  | duplicateInputSlotRole (registrationId : String) (role : String)
  | invalidProjection (registrationId : String) (reason : String)
  | availabilityMissing (registrationId : String)
  | duplicateAvailability (registrationId : String)
  | providerUnavailable (registrationId : String) (reason : String)
  | applicabilityUnsatisfied (registrationId : String) (missing : List ConditionEntry)
  | invalidStepKindOrRole (registrationId : String)
  | operationMismatch (registrationId : String)
  | outputTypeMismatch (registrationId : String)
  | guaranteeUnsatisfied (registrationId : String) (missing : List ConditionEntry)
  | inputSourcesMismatch (registrationId : String)
  | unknownUpstreamSource (registrationId : String) (sourceTarget : String)
  | deadProjectionStep (registrationId : String)
  | cyclicProjectionChain (registrationId : String) (role : String)
  | certificateExpectationMissing (registrationId : String)
  | duplicateCertificateExpectation (registrationId : String)
  | certificateRejected (registrationId : String) (failure : ProviderCertificateFailure)
  | reachabilityWitnessRejected (failure : WitnessFailure)

inductive CandidateResidual where
  | duplicateRegistrationId (registrationId : String)
  | duplicateInputSlotRole (registrationId : String) (role : String)
  | invalidProjection (registrationId : String) (reason : String)
  | availabilityMissing (registrationId : String)
  | duplicateAvailability (registrationId : String)
  | providerUnavailable (registrationId : String) (reason : String)
  | applicabilityUnsatisfied (registrationId : String) (missing : List ConditionEntry)
  | guaranteeUnsatisfied (registrationId : String) (missing : List ConditionEntry)
  | certificateExpectationMissing (registrationId : String)
  | duplicateCertificateExpectation (registrationId : String)
  | certificateRejected (registrationId : String) (failure : ProviderCertificateFailure)
  | typeOrRevisionRejected (registrationId : String) (reason : InvalidReason)
  | outputRevisionMismatch (registrationId : String) (expected actual : Nat)
  | candidateValidationRejected (registrationPath : List String) (failure : CandidateValidationFailure)
  | costInputMissing (registrationId : String)
  | duplicateCostInput (registrationId : String)
  | resourceRejected (registrationPath : List String) (failure : DynamicAdmissionFailure)
  | outrankedByCost (registrationPath : List String) (estimatedCost : Nat) (selectedPath : List String) (selectedCost : Nat)
  | searchBoundTruncated (reason : UnknownReason)

inductive InspectionStatus where
  | candidatesFound
  | noRegistrations
  | demandInvalid (reason : String)
  | noEligibleProviders
  | invalid (reason : InvalidReason)
  | unreachable (closure : ClosureWitness)
  | boundExhausted (reason : UnknownReason)
  deriving DecidableEq, Repr

structure CandidateInspection where
  status : InspectionStatus
  candidates : List CandidateRoute
  residuals : List CandidateResidual

inductive RouteResidualKind where
  | noRegistrations
  | demandInvalid (reason : String)
  | noMatchingProviders
  | providerUnavailable
  | applicabilityOrGuaranteeUnsatisfied
  | certificateRejected
  | outputRevisionMismatch
  | typeOrRevisionInvalid (reason : InvalidReason)
  | unreachable (closure : ClosureWitness)
  | searchBoundExhausted (reason : UnknownReason)
  | witnessVerificationFailed
  | costInputRejected
  | resourceAdmissionRejected
  deriving DecidableEq, Repr

structure RouteResidual where
  kind : RouteResidualKind
  candidateResiduals : List CandidateResidual

structure ProviderResidualLabel where
  value : String
  deriving DecidableEq, Repr

abbrev ProviderCertificateAdmission :=
  NecoQuotient.Checked String String ProviderCertificateCoordinate Unit ProviderResidualLabel ProviderCertificateEvidence

def encodeStr (s : String) : String :=
  s!"{s.toUTF8.size}:{s};"

instance : ToString ProviderResidualLabel := ⟨fun r => encodeStr r.value⟩

def encodeNat (n : Nat) : String :=
  s!"N{n};"

def encodeOptStr : Option String → String
  | none => "0;"
  | some s => "1:" ++ encodeStr s

def encodePair (p : String × String) : String :=
  "P(" ++ encodeStr p.1 ++ encodeStr p.2 ++ ")"

def encodeList (f : α → String) (xs : List α) : String :=
  "L" ++ toString xs.length ++ "[" ++ String.join (xs.map f) ++ "]"

def encodeRep (r : RepresentationType) : String :=
  "R(" ++ encodeStr r.identity ++ encodeNat r.revision ++ ")"

def encodeSlot (s : InputSlot) : String :=
  "S(" ++ encodeStr s.role ++ encodeRep s.representation ++ ")"

def encodeCond (c : ConditionEntry) : String :=
  "C(" ++ encodeStr c.key ++ encodeStr c.value ++ ")"

def encodeKind : RegistrationKind → String
  | .operation gs => "op:" ++ encodeList encodeCond gs
  | .projection => "proj;"

def encodeKindTag : RegistrationKindTag → String
  | .operation => "op;"
  | .projection => "proj;"

def encodeCoordinate (c : ProviderCertificateCoordinate) : String :=
  "COORD(" ++
    encodeStr c.registrationId ++
    encodeKindTag c.kindTag ++
    encodeStr c.operationIdentity ++
    encodeStr c.providerIdentity ++
    encodeNat c.providerRevision ++
    encodeStr c.ownerRuleRevision ++
    encodeStr c.ownerCertificateDigest ++
    encodeStr c.ownerArtifactRef ++
    encodeStr c.declaredDigest ++ ")"

instance : ToString ProviderCertificateCoordinate := ⟨encodeCoordinate⟩

def encodeDemand (d : ResourceDemand) : String :=
  "D(" ++ encodeNat d.pending ++ encodeNat d.inFlight ++ encodeNat d.concurrent ++ ")"

def encodeEvidence (e : EvidenceVersion) : String :=
  "E(" ++ encodeStr e.identifier ++ encodeStr e.digest ++ encodeStr e.artifactPath ++ ")"

def dedupSortedStrings : List String → List String
  | [] => []
  | [x] => [x]
  | x :: y :: rest =>
    if x == y then dedupSortedStrings (y :: rest)
    else x :: dedupSortedStrings (y :: rest)

def sortUniqueStrings (xs : List String) : List String :=
  dedupSortedStrings (xs.mergeSort (fun a b => a ≤ b))

def condLe (a b : ConditionEntry) : Bool :=
  if a.key == b.key then a.value ≤ b.value else a.key < b.key

def dedupSortedConds : List ConditionEntry → List ConditionEntry
  | [] => []
  | [x] => [x]
  | x :: y :: rest =>
    if x == y then dedupSortedConds (y :: rest)
    else x :: dedupSortedConds (y :: rest)

def sortUniqueConds (xs : List ConditionEntry) : List ConditionEntry :=
  dedupSortedConds (xs.mergeSort condLe)

def missingConditions (required provided : List ConditionEntry) : List ConditionEntry :=
  sortUniqueConds (required.filter (fun c => !provided.contains c))

def registrationBindingPayload (reg : ProviderRegistration) : String :=
  "necoherence-provider-route-v1|" ++
    encodeStr reg.registrationId ++
    encodeKind reg.kind ++
    encodeStr reg.operationIdentity ++
    encodeStr reg.providerIdentity ++
    encodeNat reg.providerRevision ++
    encodeStr reg.certificate.sourceIdentity ++
    encodeStr reg.certificate.sourceRevision ++
    encodeStr reg.certificate.ownerRuleRevision ++
    encodeStr reg.certificate.ownerCertificateDigest ++
    encodeStr reg.certificate.ownerArtifactRef ++
    encodeList encodeSlot reg.inputSlots ++
    encodeRep reg.outputType ++
    encodeList encodeCond reg.requiredConditions ++
    encodeDemand reg.resourceDemand ++
    encodeList encodeStr (sortUniqueStrings reg.certificate.residuals)

def registrationBindingDigest (reg : ProviderRegistration) : String :=
  Necoherence.Sha256.digest (registrationBindingPayload reg)

def buildProviderCertificateRef
    (registrationId : String)
    (kind : RegistrationKind)
    (operationIdentity : String)
    (providerIdentity : String)
    (providerRevision : Nat)
    (sourceIdentity : String)
    (sourceRevision : String)
    (ownerRuleRevision : String)
    (ownerCertificateDigest : String)
    (ownerArtifactRef : String)
    (inputSlots : List InputSlot)
    (outputType : RepresentationType)
    (requiredConditions : List ConditionEntry)
    (resourceDemand : ResourceDemand)
    (residuals : List String) : ProviderCertificateRef :=
  let provisional : ProviderCertificateRef :=
    { ruleRevision := providerRouteCertificateRule
      sourceIdentity := sourceIdentity
      sourceRevision := sourceRevision
      ownerRuleRevision := ownerRuleRevision
      ownerCertificateDigest := ownerCertificateDigest
      ownerArtifactRef := ownerArtifactRef
      declaredDigest := ""
      residuals := sortUniqueStrings residuals }
  let reg : ProviderRegistration :=
    { registrationId := registrationId
      kind := kind
      operationIdentity := operationIdentity
      providerIdentity := providerIdentity
      providerRevision := providerRevision
      inputSlots := inputSlots
      outputType := outputType
      certificate := provisional
      requiredConditions := requiredConditions
      resourceDemand := resourceDemand }
  { provisional with declaredDigest := registrationBindingDigest reg }

def expectRegistration (reg : ProviderRegistration) : CertificateExpectation :=
  { registrationId := reg.registrationId
    expectedSourceIdentity := reg.certificate.sourceIdentity
    expectedSourceRevision := reg.certificate.sourceRevision
    expectedOwnerRuleRevision := reg.certificate.ownerRuleRevision
    expectedOwnerCertificateDigest := reg.certificate.ownerCertificateDigest
    expectedOwnerArtifactRef := reg.certificate.ownerArtifactRef
    expectedOperationIdentity := reg.operationIdentity
    expectedKindTag := reg.kind.tag
    expectedProviderIdentity := reg.providerIdentity
    expectedProviderRevision := reg.providerRevision
    expectedDeclaredDigest := reg.certificate.declaredDigest
    expectedResiduals := sortUniqueStrings reg.certificate.residuals }

def scopedSha256Digest (digest : String) : NecoQuotient.ProjectionDigest :=
  { digest := digest, scope := .crossLanguage "sha256" }

def registrationProjectionDigests (digest : String) : NecoQuotient.ProjectionDigests :=
  NecoQuotient.NameMap.empty.addNew "registration_binding" (scopedSha256Digest digest)

def registrationCoordinate (reg : ProviderRegistration) : ProviderCertificateCoordinate :=
  { registrationId := reg.registrationId
    kindTag := reg.kind.tag
    operationIdentity := reg.operationIdentity
    providerIdentity := reg.providerIdentity
    providerRevision := reg.providerRevision
    ownerRuleRevision := reg.certificate.ownerRuleRevision
    ownerCertificateDigest := reg.certificate.ownerCertificateDigest
    ownerArtifactRef := reg.certificate.ownerArtifactRef
    declaredDigest := reg.certificate.declaredDigest }

def expectedCertificateCoordinate (exp : CertificateExpectation) : ProviderCertificateCoordinate :=
  { registrationId := exp.registrationId
    kindTag := exp.expectedKindTag
    operationIdentity := exp.expectedOperationIdentity
    providerIdentity := exp.expectedProviderIdentity
    providerRevision := exp.expectedProviderRevision
    ownerRuleRevision := exp.expectedOwnerRuleRevision
    ownerCertificateDigest := exp.expectedOwnerCertificateDigest
    ownerArtifactRef := exp.expectedOwnerArtifactRef
    declaredDigest := exp.expectedDeclaredDigest }

def providerCertificateOf (reg : ProviderRegistration) :
    NecoQuotient.Certificate String String ProviderCertificateCoordinate Unit ProviderResidualLabel ProviderCertificateEvidence :=
  { ruleRevision := reg.certificate.ruleRevision
    source := { identity := reg.certificate.sourceIdentity, revision := reg.certificate.sourceRevision }
    coordinate := registrationCoordinate reg
    digests := registrationProjectionDigests reg.certificate.declaredDigest
    residuals := NecoQuotient.ResidualSet.ofList ((sortUniqueStrings reg.certificate.residuals).map ProviderResidualLabel.mk)
    observations := ()
    evidence := { registration := reg } }

def providerExpectedOf (exp : CertificateExpectation) :
    NecoQuotient.Expected String String ProviderCertificateCoordinate Unit ProviderResidualLabel :=
  { ruleRevision := providerRouteCertificateRule
    source := { identity := exp.expectedSourceIdentity, revision := exp.expectedSourceRevision }
    coordinate := expectedCertificateCoordinate exp
    observations := ()
    residuals := NecoQuotient.ResidualSet.ofList ((sortUniqueStrings exp.expectedResiduals).map ProviderResidualLabel.mk) }

def providerCertificateRecompute :
    NecoQuotient.Recompute String String ProviderCertificateCoordinate Unit ProviderCertificateEvidence :=
  fun _ _ _ evidence =>
    registrationProjectionDigests (registrationBindingDigest evidence.registration)

def providerCertificateRuleTable :
    NecoQuotient.RuleTable String String ProviderCertificateCoordinate Unit ProviderCertificateEvidence :=
  [(providerRouteCertificateRule, { recompute := providerCertificateRecompute })]

def admitProviderCertificate (reg : ProviderRegistration) (exp : CertificateExpectation) :
    Except ProviderCertificateFailure ProviderCertificateAdmission :=
  match NecoQuotient.admitWithRules providerCertificateRuleTable (providerCertificateOf reg)
      (providerExpectedOf exp) providerRouteCertificateProvenance with
  | .ok checked => .ok checked
  | .error mismatch => .error (.certificate mismatch)

def encodeStage : NecoQuotient.Stage → String
  | .decode => "decode;"
  | .source => "source;"
  | .coordinate => "coordinate;"
  | .observations => "observations;"
  | .digest => "digest;"
  | .residual => "residual;"

def encodeOrigin (o : NecoQuotient.Origin) : String :=
  "O(" ++ encodeStr o.ruleRevision ++ encodeStr o.sourceIdentity ++ encodeStr o.sourceRevision ++ ")"

def encodeConditionFailure {s : NecoQuotient.Stage} (f : NecoQuotient.ConditionFailure s String) : String :=
  "CF(" ++ encodeStage s ++ encodeStr f.operation ++ encodeStr f.expected ++ encodeStr f.actual ++
    encodeOrigin f.origin ++ encodeStr f.provenance ++ ")"

def encodeCheckResult {s : NecoQuotient.Stage} :
    NecoQuotient.CheckResult (NecoQuotient.ConditionFailure s String) → String
  | .matched => "M;"
  | .mismatched f => "X(" ++ encodeConditionFailure f ++ ")"

def encodeDigestScope : NecoQuotient.DigestScope → String
  | .withinRuntime rt => "within:" ++ encodeStr rt
  | .crossLanguage algo => "cross:" ++ encodeStr algo

def encodeProjectionDigest (d : NecoQuotient.ProjectionDigest) : String :=
  "PD(" ++ encodeStr d.digest ++ encodeDigestScope d.scope ++ ")"

def encodeProjectionResult : NecoQuotient.ProjectionResult → String
  | .matched d => "PM(" ++ encodeProjectionDigest d ++ ")"
  | .certificateOnly d => "PC(" ++ encodeProjectionDigest d ++ ")"
  | .recomputedOnly d => "PR(" ++ encodeProjectionDigest d ++ ")"
  | .different e a => "PDiff(" ++ encodeProjectionDigest e ++ encodeProjectionDigest a ++ ")"

def encodeDigestChecks (d : NecoQuotient.DigestChecks) : String :=
  let sorted := d.entries.mergeSort (fun a b => a.1 ≤ b.1)
  encodeList (fun entry => "DC(" ++ encodeStr entry.1 ++ encodeProjectionResult entry.2 ++ ")") sorted

def encodeMismatch (m : NecoQuotient.Mismatch String) : String :=
  let c := m.checks
  let dec := match c.decode with
    | .failed f => "F(" ++ encodeConditionFailure f ++ ")"
    | .established d => "E(" ++ encodeDigestChecks d ++ ")"
  let src := match c.source with
    | .failed f => "F(" ++ encodeConditionFailure f ++ ")"
    | .established s =>
      "E(" ++ encodeCheckResult s.coordinate ++ encodeCheckResult s.observations ++ encodeCheckResult s.residual ++ ")"
  "MM(" ++ encodeOrigin c.origin ++ encodeStr c.provenance ++ dec ++ src ++ ")"

def encodeCertificateFailure : ProviderCertificateFailure → String
  | .certificate m => "C(" ++ encodeMismatch m ++ ")"
  | .ruleTable d => "RT(" ++ encodeStr d ++ ")"

def encodeInvalidReason : InvalidReason → String
  | .unknownPlace p => "00:" ++ encodeStr p
  | .unknownTransition t => "01:" ++ encodeStr t
  | .unknownInputPlace t p => "02:" ++ encodeStr t ++ encodeStr p
  | .missingInputBinding t p => "03:" ++ encodeStr t ++ encodeStr p
  | .duplicateTransitionIdentity t => "04:" ++ encodeStr t
  | .typeMismatch p e a => "05:" ++ encodeStr p ++ encodeStr e ++ encodeStr a
  | .multiplicityMismatch t n e a => "06:" ++ encodeStr t ++ encodeStr n ++ encodeNat e ++ encodeNat a
  | .revisionMismatch t n e a => "07:" ++ encodeStr t ++ encodeStr n ++ encodeNat e ++ encodeNat a
  | .identityMismatch t n => "08:" ++ encodeStr t ++ encodeStr n
  | .dependencyMismatch t p => "09:" ++ encodeStr t ++ encodeStr p

def encodeUnknownReason : UnknownReason → String
  | .bindingBoundExhausted n => "00:" ++ encodeNat n
  | .searchStepBoundExhausted n => "01:" ++ encodeNat n

def encodeRequestIdentity (id : RequestIdentity) : String :=
  "RI(" ++ encodeStr id.kind ++ encodeStr id.provenance ++ encodeNat id.revision ++ ")"

def encodeConfiguredLimit (l : ConfiguredSafetyLimit) : String :=
  "CL(" ++ encodeStr l.resource ++ encodeNat l.maximum ++ ")"

def encodeBudget (b : ResourceBudget) : String :=
  "RB(" ++ encodeConfiguredLimit b.pendingMaximum ++ encodeConfiguredLimit b.inFlightMaximum ++
    encodeConfiguredLimit b.concurrentMaximum ++ ")"

def encodePermissionDenial : PermissionDenial → String
  | .denial s => "DN(" ++ encodeStr s ++ ")"

def encodeSubmitFailure : SubmitFailure → String
  | .duplicateIdentity id => "00:" ++ encodeRequestIdentity id
  | .pendingLimitExceeded d b => "01:" ++ encodeDemand d ++ encodeBudget b

def encodeStartDecisionFailure : StartDecisionFailure → String
  | .unknownRequest id => "00:" ++ encodeRequestIdentity id
  | .requestNotPending id => "01:" ++ encodeRequestIdentity id
  | .policyOrderBlocked id => "02:" ++ encodeRequestIdentity id
  | .permissionDenied id d => "03:" ++ encodeRequestIdentity id ++ encodePermissionDenial d
  | .permissionIdentityMismatch a b => "04:" ++ encodeRequestIdentity a ++ encodeRequestIdentity b
  | .permissionNotOrdered id => "05:" ++ encodeRequestIdentity id
  | .costSelectionIdentityMismatch a b => "06:" ++ encodeRequestIdentity a ++ encodeRequestIdentity b
  | .inFlightLimitExceeded d b => "07:" ++ encodeDemand d ++ encodeBudget b
  | .concurrentLimitExceeded d b => "08:" ++ encodeDemand d ++ encodeBudget b

def encodeMissingInput : NecoQuotient.MissingInput → String
  | .removedObservationsUndeclared => "00;"
  | .recoverabilityUnknown => "01;"

def encodeProvenanceObservation : ProvenanceObservation → String
  | .footprint => "00;"
  | .evidence => "01;"

def encodeErasureRetention : ErasureRetention → String
  | .activeBasis () => "00;"
  | .branchRoot id => "01:" ++ encodeRequestIdentity id
  | .futureUse id => "02:" ++ encodeRequestIdentity id
  | .outstandingEffect id => "03:" ++ encodeRequestIdentity id
  | .outstandingSignal id => "04:" ++ encodeRequestIdentity id
  | .externalReobservation => "05;"
  | .observationNotPreserved obs => "06:" ++ encodeProvenanceObservation obs

def encodeDynamicAdmissionFailure : DynamicAdmissionFailure → String
  | .capacityObservationUnavailable a m => "00:" ++ encodeNat a ++ encodeNat m
  | .resourceCoordinateMismatch c o => "01:" ++ encodeStr c ++ encodeStr o
  | .configuredSafetyLimitExceeded r o a => "02:" ++ encodeStr r ++ encodeNat o ++ encodeNat a
  | .meaningDenied id d => "03:" ++ encodeRequestIdentity id ++ encodePermissionDenial d
  | .permissionIdentityMismatch a b => "04:" ++ encodeRequestIdentity a ++ encodeRequestIdentity b
  | .adapterBindingUnavailable id => "05:" ++ encodeRequestIdentity id
  | .bindingSelectionMismatch id => "06:" ++ encodeRequestIdentity id
  | .progressionSubmitFailure f => "07:" ++ encodeSubmitFailure f
  | .progressionStartFailure f => "08:" ++ encodeStartDecisionFailure f
  | .provenanceRetentionRequired id rs => "09:" ++ encodeRequestIdentity id ++ encodeList encodeErasureRetention rs
  | .erasureInputIncomplete id m => "10:" ++ encodeRequestIdentity id ++ encodeMissingInput m
  | .unknownRequest id => "11:" ++ encodeRequestIdentity id
  | .requestNotTerminal id => "12:" ++ encodeRequestIdentity id

def encodeBool (b : Bool) : String :=
  if b then "1;" else "0;"

def encodeOptInt : Option Int → String
  | none => "0;"
  | some i => "1:I" ++ toString i ++ ";"

def encodeSourceRef (sr : Necoherence.SemanticTypes.SourceRef) : String :=
  "SR(" ++ encodeStr sr.repository ++ encodeStr sr.revision ++ encodeStr sr.path ++
    encodeStr sr.contentDigest ++ encodeStr sr.documentId ++ encodeOptInt sr.declaredRevision ++ ")"

def encodeProfileRef (pr : Necoherence.SemanticTypes.ProfileRef) : String :=
  "PR(" ++ encodeStr pr.identity ++ encodeStr pr.revision ++ encodeStr pr.contentDigest ++ ")"

def encodeTypeRef (tr : Necoherence.SemanticTypes.TypeRef) : String :=
  "TR(" ++ encodeSourceRef tr.source ++ encodeStr tr.definitionName ++ encodeList encodeStr tr.pointer ++ ")"

def encodeOccurrenceRef (orf : Necoherence.SemanticTypes.OccurrenceRef) : String :=
  "OR(" ++ encodeSourceRef orf.source ++ encodeList encodeStr orf.pointer ++ ")"

def encodePathStep : Necoherence.SemanticTypes.PathStep → String
  | .field w => "F:" ++ encodeStr w
  | .index n => "I:" ++ encodeNat n
  | .variant t => "V:" ++ encodeStr t

def encodeValuePath (vp : Necoherence.SemanticTypes.ValuePath) : String :=
  encodeList encodePathStep vp

def encodeSlotContract (sc : Necoherence.SemanticTypes.SlotContract) : String :=
  "SC(" ++ encodeTypeRef sc.typeRef ++ encodeBool sc.required ++ encodeBool sc.nullable ++ ")"

def encodeTypePair (tp : TypePair) : String :=
  "TP(" ++ encodeSlotContract tp.source ++ encodeSlotContract tp.destination ++ encodeOptStr tp.sourceTag ++ ")"

def encodeSemanticReason : Necoherence.SemanticTypes.SemanticReason → String
  | .unknownFormat name => "00:" ++ encodeStr name
  | .missingGraphemeRules => "01;"
  | .missingBytesPolicy => "02;"
  | .unknownIntegerDomain name => "03:" ++ encodeStr name
  | .unknownWrapper name => "04:" ++ encodeStr name
  | .wrapperPayload name => "05:" ++ encodeStr name
  | .unknownSealedTag tag => "06:" ++ encodeStr tag
  | .decimalNotAdmitted => "07;"
  | .integerBound => "08;"
  | .opaqueType name => "09:" ++ encodeStr name
  | .missingTagModel => "10;"
  | .uninterpretedExtension key => "11:" ++ encodeStr key
  | .unresolvedType => "12;"
  | .invalidProfile c => "13:" ++ encodeStr c
  | .membershipBound => "14;"
  | .certificateMismatch c => "15:" ++ encodeStr c
  | .projectionUnavailable c => "16:" ++ encodeStr c

def encodeSemanticObligation (ob : Necoherence.SemanticTypes.SemanticObligation) : String :=
  "SO(" ++ encodeTypeRef ob.typeRef ++ encodeOccurrenceRef ob.origin ++ encodeValuePath ob.valuePath ++
    encodeProfileRef ob.profile ++ encodeSemanticReason ob.reason ++ ")"

def encodeTypeObligationReason : TypeObligationReason → String
  | .meaning obs => "00:" ++ encodeList encodeSemanticObligation obs
  | .constraintImplication => "01;"
  | .presence => "02;"
  | .unionRemainder => "03;"
  | .extraField name => "04:" ++ encodeStr name
  | .inhabitation => "05;"
  | .obligationBoundExhausted => "06;"

def encodeTypeObligation (o : TypeObligation) : String :=
  "TO(" ++ encodeTypePair o.pair ++ encodeValuePath o.path ++ encodeTypeObligationReason o.reason ++ ")"

def encodeProducerRef : ProducerRef → String
  | .initial id => "0:" ++ encodeStr id.value
  | .invocationOutcome site outcome port =>
    "1:" ++ encodeStr site.value ++ encodeStr outcome.value ++ encodeStr port.value

def encodeValueRef (vr : ValueRef) : String :=
  "VR(" ++ encodeProducerRef vr.producer ++ encodeValuePath vr.path ++ ")"

def encodeProjectionFailure : Necoherence.SemanticValidation.ProjectionFailure → String
  | .wrongShape ref path => "00:" ++ encodeTypeRef ref ++ encodeValuePath path
  | .missingField ref name => "01:" ++ encodeTypeRef ref ++ encodeStr name
  | .missingVariant ref tag => "02:" ++ encodeTypeRef ref ++ encodeStr tag
  | .branchAssumptionRequired path tag => "03:" ++ encodeValuePath path ++ encodeStr tag
  | .variantSelectionUndetermined path tag => "04:" ++ encodeValuePath path ++ encodeStr tag
  | .unresolved obs => "05:" ++ encodeList encodeSemanticObligation obs
  | .certificateMismatch c => "06:" ++ encodeStr c

def encodeInclusionFailure : InclusionFailure → String
  | .basisMismatch => "00;"
  | .contractMismatch => "01;"
  | .undefinedMeaning obs => "02:" ++ encodeList encodeSemanticObligation obs
  | .missingPair => "03;"
  | .pairMismatch idx => "04:" ++ encodeNat idx
  | .ruleMismatch idx => "05:" ++ encodeNat idx
  | .childCoverage idx => "06:" ++ encodeNat idx
  | .forgedEmptiness => "07;"
  | .counterexampleMismatch => "08;"
  | .unresolved ob => "09:" ++ encodeTypeObligation ob

def encodeWitnessFailure : WitnessFailure → String
  | .inputRevisionMismatch => "00;"
  | .initialMembership id => "01:" ++ encodeStr id.value
  | .producerMismatch ref => "02:" ++ encodeValueRef ref
  | .projectionMismatch f => "03:" ++ encodeProjectionFailure f
  | .sourceConstraintMismatch ref => "04:" ++ encodeValueRef ref
  | .inclusion f => "05:" ++ encodeInclusionFailure f
  | .suppliedValueMismatch ref => "06:" ++ encodeValueRef ref
  | .constructionMismatch ref => "07:" ++ encodeTypeRef ref
  | .missingBinding id => "08:" ++ encodeStr id
  | .signatureMismatch site => "09:" ++ encodeStr site.value
  | .guardNotDominating ref => "10:" ++ encodeValueRef ref
  | .incompleteBranchCoverage id => "11:" ++ encodeStr id
  | .failureEmbeddingMismatch id => "12:" ++ encodeStr id.value
  | .goalMismatch => "13;"
  | .rankViolation => "14;"
  | .resourceLoweringMismatch reason => "15:" ++ encodeStr reason
  | .resourceReplayMismatch reason => "16:" ++ encodeStr reason
  | .forgedClosure reason => "17:" ++ encodeStr reason
  | .forgedAcyclicity reason => "18:" ++ encodeStr reason
  | .missingEvidence reason => "19:" ++ encodeStr reason

def encodeCandidateValidationFailure : CandidateValidationFailure → String
  | .demandDuplicateInputRole role => "00:" ++ encodeStr role
  | .emptySteps => "01;"
  | .witnessPathMismatch => "02;"
  | .duplicateRegistrationId id => "03:" ++ encodeStr id
  | .unknownRegistration id => "04:" ++ encodeStr id
  | .duplicateInputSlotRole id role => "05:" ++ encodeStr id ++ encodeStr role
  | .invalidProjection id reason => "06:" ++ encodeStr id ++ encodeStr reason
  | .availabilityMissing id => "07:" ++ encodeStr id
  | .duplicateAvailability id => "08:" ++ encodeStr id
  | .providerUnavailable id reason => "09:" ++ encodeStr id ++ encodeStr reason
  | .applicabilityUnsatisfied id missing => "10:" ++ encodeStr id ++ encodeList encodeCond (sortUniqueConds missing)
  | .invalidStepKindOrRole id => "11:" ++ encodeStr id
  | .operationMismatch id => "12:" ++ encodeStr id
  | .outputTypeMismatch id => "13:" ++ encodeStr id
  | .guaranteeUnsatisfied id missing => "14:" ++ encodeStr id ++ encodeList encodeCond (sortUniqueConds missing)
  | .inputSourcesMismatch id => "15:" ++ encodeStr id
  | .unknownUpstreamSource id target => "16:" ++ encodeStr id ++ encodeStr target
  | .deadProjectionStep id => "17:" ++ encodeStr id
  | .cyclicProjectionChain id role => "18:" ++ encodeStr id ++ encodeStr role
  | .certificateExpectationMissing id => "19:" ++ encodeStr id
  | .duplicateCertificateExpectation id => "20:" ++ encodeStr id
  | .certificateRejected id f => "21:" ++ encodeStr id ++ encodeCertificateFailure f
  | .reachabilityWitnessRejected f => "22:" ++ encodeWitnessFailure f

def canonicalResidualKey : CandidateResidual → String
  | .duplicateRegistrationId id => "00:" ++ encodeStr id
  | .duplicateInputSlotRole id role => "01:" ++ encodeStr id ++ encodeStr role
  | .invalidProjection id reason => "02:" ++ encodeStr id ++ encodeStr reason
  | .availabilityMissing id => "03:" ++ encodeStr id
  | .duplicateAvailability id => "04:" ++ encodeStr id
  | .providerUnavailable id reason => "05:" ++ encodeStr id ++ encodeStr reason
  | .applicabilityUnsatisfied id missing => "06:" ++ encodeStr id ++ encodeList encodeCond (sortUniqueConds missing)
  | .guaranteeUnsatisfied id missing => "07:" ++ encodeStr id ++ encodeList encodeCond (sortUniqueConds missing)
  | .certificateExpectationMissing id => "08:" ++ encodeStr id
  | .duplicateCertificateExpectation id => "09:" ++ encodeStr id
  | .certificateRejected id f => "10:" ++ encodeStr id ++ encodeCertificateFailure f
  | .typeOrRevisionRejected id r => "11:" ++ encodeStr id ++ encodeInvalidReason r
  | .outputRevisionMismatch id e a => "12:" ++ encodeStr id ++ encodeNat e ++ encodeNat a
  | .candidateValidationRejected path f => "13:" ++ encodeList encodeStr path ++ encodeCandidateValidationFailure f
  | .costInputMissing id => "14:" ++ encodeStr id
  | .duplicateCostInput id => "15:" ++ encodeStr id
  | .resourceRejected path f => "16:" ++ encodeList encodeStr path ++ encodeDynamicAdmissionFailure f
  | .outrankedByCost path cost selPath selCost =>
    "17:" ++ encodeList encodeStr path ++ encodeNat cost ++ encodeList encodeStr selPath ++ encodeNat selCost
  | .searchBoundTruncated r => "18:" ++ encodeUnknownReason r

def dedupSortedResiduals : List CandidateResidual → List CandidateResidual
  | [] => []
  | [x] => [x]
  | x :: y :: rest =>
    if canonicalResidualKey x == canonicalResidualKey y then dedupSortedResiduals (x :: rest)
    else x :: dedupSortedResiduals (y :: rest)
termination_by xs => xs.length

def normalizeResiduals (xs : List CandidateResidual) : List CandidateResidual :=
  dedupSortedResiduals (xs.mergeSort (fun a b => canonicalResidualKey a ≤ canonicalResidualKey b))

def argPlace (role repId : String) : String :=
  "arg:" ++ encodeStr role ++ encodeStr repId

def resultPlace (repId : String) : String :=
  "result:" ++ encodeStr repId

def inputTarget (role tokenId : String) : String :=
  "in:" ++ encodeStr role ++ encodeStr tokenId

def stepTransitionId (step : CandidateStep) : String :=
  "step:" ++ encodeStr step.registrationId ++ encodeOptStr step.targetRole ++ encodeList encodePair step.inputSources

def routeGoal (demand : RouteDemand) (termTransitionId : String) : GoalPredicate :=
  .placeHasToken (resultPlace demand.requiredOutput.identity) termTransitionId 0 demand.requiredOutput.revision

def disjoinRouteGoals (demand : RouteDemand) : List String → GoalPredicate
  | [] => .placeHasAtLeast (resultPlace demand.requiredOutput.identity) 1
  | [t] => routeGoal demand t
  | t :: rest => .glOr (routeGoal demand t) (disjoinRouteGoals demand rest)

def availableInputLe (a b : AvailableInput) : Bool :=
  if a.role != b.role then a.role < b.role
  else if a.representation.identity != b.representation.identity then
    a.representation.identity < b.representation.identity
  else if a.tokenIdentity != b.tokenIdentity then a.tokenIdentity < b.tokenIdentity
  else a.representation.revision ≤ b.representation.revision

def sortAvailableInputs (xs : List AvailableInput) : List AvailableInput :=
  xs.mergeSort availableInputLe

def initialMarking (demand : RouteDemand) : Marking :=
  { places := (sortAvailableInputs demand.availableInputs).map fun inp =>
      (argPlace inp.role inp.representation.identity,
        [{ target := inputTarget inp.role inp.tokenIdentity
           index := 0
           revision := inp.representation.revision
           kind := .input }]) }

def firstDuplicateString : List String → Option String
  | [] => none
  | x :: rest => if rest.contains x then some x else firstDuplicateString rest

def firstDuplicateInputRole (demand : RouteDemand) : Option String :=
  firstDuplicateString ((sortAvailableInputs demand.availableInputs).map AvailableInput.role)

def firstDuplicateSlotRole (reg : ProviderRegistration) : Option String :=
  firstDuplicateString (reg.inputSlots.map InputSlot.role)

def dedupSortedPlaces : List TypedPlace → List TypedPlace
  | [] => []
  | [x] => [x]
  | x :: y :: rest =>
    if x.identity == y.identity then dedupSortedPlaces (x :: rest)
    else x :: dedupSortedPlaces (y :: rest)
termination_by xs => xs.length

def sortUniquePlaces (xs : List TypedPlace) : List TypedPlace :=
  dedupSortedPlaces (xs.mergeSort (fun a b => a.identity ≤ b.identity))

def lowerStep (step : CandidateStep) (reg : ProviderRegistration) :
    Option (List TypedPlace × TypedTransition × List InputBinding) :=
  let tid := stepTransitionId step
  match reg.kind, step.targetRole, reg.inputSlots, step.inputSources with
  | .projection, some role, [slot0], [(srcRole, srcTarget)] =>
    if srcRole != slot0.role then none
    else
      let inPlace := argPlace role slot0.representation.identity
      let outPlace := argPlace role reg.outputType.identity
      let places : List TypedPlace :=
        [ { identity := inPlace, tokenType := slot0.representation.identity, revision := 0 },
          { identity := outPlace, tokenType := reg.outputType.identity, revision := 0 } ]
      let tr : TypedTransition :=
        { identity := tid
          inputPlaces := [inPlace]
          outputPlaces := [outPlace]
          failurePlaces := []
          revision := reg.outputType.revision }
      let binding : InputBinding :=
        { transitionId := tid
          name := slot0.role
          place := inPlace
          tokenType := slot0.representation.identity
          identity := srcTarget
          provenance := reg.registrationId
          multiplicity := 1
          mode := .consume
          requiredRevision := slot0.representation.revision }
      some (places, tr, [binding])
  | .operation _, none, slots, sources =>
    if sources.map Prod.fst != slots.map InputSlot.role then none
    else
      let inPlaces := slots.map fun s => argPlace s.role s.representation.identity
      let outPlace := resultPlace reg.outputType.identity
      let places : List TypedPlace :=
        (slots.map fun s => { identity := argPlace s.role s.representation.identity, tokenType := s.representation.identity, revision := 0 }) ++
        [{ identity := outPlace, tokenType := reg.outputType.identity, revision := 0 }]
      let tr : TypedTransition :=
        { identity := tid
          inputPlaces := inPlaces
          outputPlaces := [outPlace]
          failurePlaces := []
          revision := reg.outputType.revision }
      let bindings : List InputBinding :=
        (slots.zip sources).map fun (slot, (_, srcTarget)) =>
          { transitionId := tid
            name := slot.role
            place := argPlace slot.role slot.representation.identity
            tokenType := slot.representation.identity
            identity := srcTarget
            provenance := reg.registrationId
            multiplicity := 1
            mode := .consume
            requiredRevision := slot.representation.revision }
      some (places, tr, bindings)
  | _, _, _, _ => none

def transitionEdges (t : TypedTransition) : List (String × String) :=
  (t.inputPlaces.map fun p => (p, t.identity)) ++ (t.outputPlaces.map fun p => (t.identity, p))

def buildDeclarationGraph (places : List TypedPlace) (transitions : List TypedTransition) : DeclarationGraph :=
  { places := places.map TypedPlace.identity
    transitions := transitions.map TypedTransition.identity
    edges := transitions.flatMap transitionEdges
    revision := 0 }

inductive UniqueLookupResult (α : Type) where
  | missing
  | duplicate
  | unique (value : α)
  deriving DecidableEq, Repr

def lookupUnique (xs : List α) (pred : α → Bool) : UniqueLookupResult α :=
  match xs.filter pred with
  | [] => .missing
  | [x] => .unique x
  | _ :: _ :: _ => .duplicate

def lookupUniqueRegistration (regs : List ProviderRegistration) (regId : String) :
    UniqueLookupResult ProviderRegistration :=
  lookupUnique regs (fun r => r.registrationId == regId)

def lookupUniqueAvailability (avails : List ProviderAvailabilityEntry) (regId : String) :
    UniqueLookupResult ProviderAvailabilityEntry :=
  lookupUnique avails (fun a => a.registrationId == regId)

def lookupUniqueExpectation (exps : List CertificateExpectation) (regId : String) :
    UniqueLookupResult CertificateExpectation :=
  lookupUnique exps (fun e => e.registrationId == regId)

def lookupUniqueCostInput (costs : List ProviderCostEntry) (regId : String) :
    UniqueLookupResult ProviderCostEntry :=
  lookupUnique costs (fun c => c.registrationId == regId)

def buildRouteSolverInput
    (registrations : List ProviderRegistration)
    (demand : RouteDemand)
    (domainBound : DomainBound)
    (candidate : CandidateRoute) : Option SolverInput :=
  match candidate.steps.reverse with
  | [] => none
  | termStep :: _ =>
    let initialPlaces : List TypedPlace :=
      (sortAvailableInputs demand.availableInputs).map fun inp =>
        { identity := argPlace inp.role inp.representation.identity
          tokenType := inp.representation.identity
          revision := 0 }
    let loweredOpt : Option (List (List TypedPlace × TypedTransition × List InputBinding)) :=
      candidate.steps.mapM fun step =>
        match lookupUniqueRegistration registrations step.registrationId with
        | .unique reg => lowerStep step reg
        | _ => none
    match loweredOpt with
    | none => none
    | some lowered =>
      let places := sortUniquePlaces (initialPlaces ++ lowered.flatMap fun x => x.1)
      let transitions := lowered.map fun x => x.2.1
      let bindings := lowered.flatMap fun x => x.2.2
      some
        { places := places
          transitions := transitions
          bindings := bindings
          goal := routeGoal demand (stepTransitionId termStep)
          graph := buildDeclarationGraph places transitions
          marking := initialMarking demand
          bound := domainBound }

structure AdmittedCandidateStep where
  step : CandidateStep
  admittedCertificate : ProviderCertificateAdmission

structure VerifiedCandidateRoute where
  private mk ::
  steps : List AdmittedCandidateStep
  routeInput : SolverInput
  reachabilityWitness : ReachabilityWitness
  checkedReachability : CheckedReachability routeInput reachabilityWitness

private def checkProjectionValidity (reg : ProviderRegistration) : Option String :=
  match reg.kind, reg.inputSlots with
  | .projection, [s0] =>
    if s0.representation == reg.outputType then some "trivial projection" else none
  | .projection, _ => some "projection must have exactly one input slot"
  | .operation _, _ => none

private def verifyStepRegistrationCommon
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (regId : String) : Except CandidateValidationFailure ProviderRegistration :=
  match lookupUniqueRegistration registrations regId with
  | .missing => .error (.unknownRegistration regId)
  | .duplicate => .error (.duplicateRegistrationId regId)
  | .unique reg =>
    match firstDuplicateSlotRole reg with
    | some role => .error (.duplicateInputSlotRole reg.registrationId role)
    | none =>
      match checkProjectionValidity reg with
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
              .ok reg

private def verifyStepCertificate
    (expectations : List CertificateExpectation)
    (reg : ProviderRegistration) : Except CandidateValidationFailure ProviderCertificateAdmission :=
  match lookupUniqueExpectation expectations reg.registrationId with
  | .missing => .error (.certificateExpectationMissing reg.registrationId)
  | .duplicate => .error (.duplicateCertificateExpectation reg.registrationId)
  | .unique exp =>
    match admitProviderCertificate reg exp with
    | .ok c => .ok c
    | .error f => .error (.certificateRejected reg.registrationId f)

private def verifyStepsAux
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (knownTargets : List String)
    (projectionHistory : List (String × List String)) :
    List CandidateStep → Except CandidateValidationFailure (List AdmittedCandidateStep)
  | [] => .error .emptySteps
  | [termStep] =>
    match verifyStepRegistrationCommon registrations availabilities demand termStep.registrationId with
    | .error e => .error e
    | .ok reg =>
      match reg.kind, termStep.targetRole with
      | .operation gs, none =>
        if reg.operationIdentity != demand.operationIdentity then
          .error (.operationMismatch reg.registrationId)
        else if reg.outputType != demand.requiredOutput then
          .error (.outputTypeMismatch reg.registrationId)
        else
          let missingGuar := missingConditions demand.requiredGuarantees gs
          if !missingGuar.isEmpty then
            .error (.guaranteeUnsatisfied reg.registrationId missingGuar)
          else if termStep.inputSources.map Prod.fst != reg.inputSlots.map InputSlot.role then
            .error (.inputSourcesMismatch reg.registrationId)
          else
            match termStep.inputSources.find? (fun pair => !knownTargets.contains pair.2) with
            | some (_, srcTarget) => .error (.unknownUpstreamSource reg.registrationId srcTarget)
            | none =>
              match verifyStepCertificate expectations reg with
              | .error e => .error e
              | .ok admitted => .ok [{ step := termStep, admittedCertificate := admitted }]
      | _, _ => .error (.invalidStepKindOrRole reg.registrationId)
  | step :: rest =>
    match verifyStepRegistrationCommon registrations availabilities demand step.registrationId with
    | .error e => .error e
    | .ok reg =>
      match reg.kind, step.targetRole, reg.inputSlots with
      | .projection, some role, [slot0] =>
        match step.inputSources with
        | [(srcRole, srcTarget)] =>
          if srcRole != slot0.role then
            .error (.inputSourcesMismatch reg.registrationId)
          else if !knownTargets.contains srcTarget then
            .error (.unknownUpstreamSource reg.registrationId srcTarget)
          else
            let usedOnSrc := (projectionHistory.find? (fun p => p.1 == srcTarget)).map Prod.snd |>.getD []
            if usedOnSrc.contains reg.registrationId then
              .error (.cyclicProjectionChain reg.registrationId role)
            else
              let tid := stepTransitionId step
              let consumedLater := rest.any (fun later => later.inputSources.any (fun pair => pair.2 == tid))
              if !consumedLater then
                .error (.deadProjectionStep reg.registrationId)
              else
                match verifyStepCertificate expectations reg with
                | .error e => .error e
                | .ok admitted =>
                  match verifyStepsAux registrations availabilities demand expectations
                      (tid :: knownTargets) ((tid, reg.registrationId :: usedOnSrc) :: projectionHistory) rest with
                  | .error e => .error e
                  | .ok tailAdmitted => .ok ({ step := step, admittedCertificate := admitted } :: tailAdmitted)
        | _ => .error (.inputSourcesMismatch reg.registrationId)
      | _, _, _ => .error (.invalidStepKindOrRole reg.registrationId)

def verifyCandidateRoute
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (domainBound : DomainBound)
    (candidate : CandidateRoute) : Except CandidateValidationFailure VerifiedCandidateRoute :=
  match firstDuplicateInputRole demand with
  | some role => .error (.demandDuplicateInputRole role)
  | none =>
    if candidate.steps.isEmpty then
      .error .emptySteps
    else if candidate.reachabilityWitness.path != candidate.steps.map stepTransitionId then
      .error .witnessPathMismatch
    else
      let initialTargets := (sortAvailableInputs demand.availableInputs).map fun inp =>
        inputTarget inp.role inp.tokenIdentity
      match verifyStepsAux registrations availabilities demand expectations initialTargets [] candidate.steps with
      | .error e => .error e
      | .ok admittedSteps =>
        match buildRouteSolverInput registrations demand domainBound candidate with
        | none => .error .emptySteps
        | some routeInput =>
          match verifyReachabilityWitness routeInput candidate.reachabilityWitness with
          | .error f => .error (.reachabilityWitnessRejected f)
          | .ok checked =>
            .ok { steps := admittedSteps
                  routeInput := routeInput
                  reachabilityWitness := candidate.reachabilityWitness
                  checkedReachability := checked }

structure SelectedStep where
  step : CandidateStep
  admittedCertificate : ProviderCertificateAdmission
  costInput : RouteCostInput

def SelectedStep.registration (s : SelectedStep) : ProviderRegistration :=
  s.admittedCertificate.input.evidence.registration

def SelectedStep.registrationId (s : SelectedStep) : String :=
  s.registration.registrationId

def SelectedStep.resourceDemand (s : SelectedStep) : ResourceDemand :=
  s.registration.resourceDemand

def accumulateDemand : List ResourceDemand → ResourceDemand
  | [] => { pending := 0, inFlight := 0, concurrent := 0 }
  | d :: rest =>
    let tail := accumulateDemand rest
    { pending := d.pending + tail.pending
      inFlight := d.inFlight + tail.inFlight
      concurrent := d.concurrent + tail.concurrent }

def sumEstimatedCost : List RouteCostInput → Nat
  | [] => 0
  | c :: rest => c.estimatedCost + sumEstimatedCost rest

def aggregateCostEvidence (costs : List RouteCostInput) : EvidenceVersion :=
  match costs with
  | [] => { identifier := "route-cost:empty", digest := Necoherence.Sha256.digest "necoherence-route-cost-v1|L0[]", artifactPath := "" }
  | [single] => single.evidence
  | _ =>
    let evidences := costs.map RouteCostInput.evidence
    let digest := Necoherence.Sha256.digest ("necoherence-route-cost-v1|" ++ encodeList encodeEvidence evidences)
    let lastPath := (evidences.reverse.head?).map EvidenceVersion.artifactPath |>.getD ""
    { identifier := "route-cost:" ++ digest.take 16
      digest := digest
      artifactPath := lastPath }

structure SelectedRoute where
  private mk ::
  steps : List SelectedStep
  reachabilityWitness : ReachabilityWitness
  admissionResult : DynamicAdmissionResult
  residuals : List CandidateResidual

def SelectedRoute.registrationPath (r : SelectedRoute) : List String :=
  r.steps.map SelectedStep.registrationId

def SelectedRoute.effectiveBudget (r : SelectedRoute) : EffectiveBudget :=
  r.admissionResult.effectiveBudget

def SelectedRoute.totalDemand (r : SelectedRoute) : ResourceDemand :=
  accumulateDemand (r.steps.map SelectedStep.resourceDemand)

def SelectedRoute.totalEstimatedCost (r : SelectedRoute) : Nat :=
  sumEstimatedCost (r.steps.map SelectedStep.costInput)

inductive RouteSelectionOutcome where
  | selected (route : SelectedRoute)
  | residual (residual : RouteResidual)

structure SelectionKey where
  totalEstimatedCost : Nat
  stepCount : Nat
  pending : Nat
  inFlight : Nat
  concurrent : Nat
  registrationPath : List String
  witnessPath : List String
  deriving DecidableEq, Repr

def lexStringListLt : List String → List String → Bool
  | [], [] => false
  | [], _ :: _ => true
  | _ :: _, [] => false
  | a :: as, b :: bs => if a == b then lexStringListLt as bs else a < b

def selectionKeyLt (a b : SelectionKey) : Bool :=
  if a.totalEstimatedCost != b.totalEstimatedCost then a.totalEstimatedCost < b.totalEstimatedCost
  else if a.stepCount != b.stepCount then a.stepCount < b.stepCount
  else if a.pending != b.pending then a.pending < b.pending
  else if a.inFlight != b.inFlight then a.inFlight < b.inFlight
  else if a.concurrent != b.concurrent then a.concurrent < b.concurrent
  else if a.registrationPath != b.registrationPath then lexStringListLt a.registrationPath b.registrationPath
  else lexStringListLt a.witnessPath b.witnessPath

def selectionKeyLe (a b : SelectionKey) : Bool :=
  a == b || selectionKeyLt a b

def selectionKeyOf (steps : List SelectedStep) (witness : ReachabilityWitness) : SelectionKey :=
  let demand := accumulateDemand (steps.map SelectedStep.resourceDemand)
  { totalEstimatedCost := sumEstimatedCost (steps.map SelectedStep.costInput)
    stepCount := steps.length
    pending := demand.pending
    inFlight := demand.inFlight
    concurrent := demand.concurrent
    registrationPath := steps.map SelectedStep.registrationId
    witnessPath := witness.path }

def SelectedRoute.selectionKey (r : SelectedRoute) : SelectionKey :=
  selectionKeyOf r.steps r.reachabilityWitness

def admissionResultState (r : DynamicAdmissionResult) : DynamicAdmissionState :=
  match r.admissionDecision with
  | .submitted s _ => s
  | .started s _ => s
  | .coalesced s _ => s

def costSelectionOf (context : RouteSelectionContext) (costs : List RouteCostInput) : Option CostSelection :=
  let evidence := aggregateCostEvidence costs
  let totalCost := sumEstimatedCost costs
  match context.startMode with
  | .submitOnly => none
  | .executeNow => some (.executeNow context.requestIdentity evidence totalCost)
  | .remainPending => some (.remainPending context.requestIdentity evidence totalCost)

structure EvaluatedCandidate where
  verified : VerifiedCandidateRoute
  steps : List SelectedStep
  admissionResult : DynamicAdmissionResult
  nextState : DynamicAdmissionState
  key : SelectionKey

private def resolveStepCosts
    (costInputs : List ProviderCostEntry) :
    List AdmittedCandidateStep → Except CandidateResidual (List SelectedStep)
  | [] => .ok []
  | s :: rest =>
    match lookupUniqueCostInput costInputs s.step.registrationId with
    | .missing => .error (.costInputMissing s.step.registrationId)
    | .duplicate => .error (.duplicateCostInput s.step.registrationId)
    | .unique entry =>
      match resolveStepCosts costInputs rest with
      | .error e => .error e
      | .ok tail =>
        .ok ({ step := s.step, admittedCertificate := s.admittedCertificate, costInput := entry.costInput } :: tail)

def evaluateCandidate
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext)
    (candidate : CandidateRoute) : Except CandidateResidual EvaluatedCandidate :=
  let regPath := candidate.steps.map CandidateStep.registrationId
  match verifyCandidateRoute registrations availabilities demand expectations context.domainBound candidate with
  | .error f => .error (.candidateValidationRejected regPath f)
  | .ok verified =>
    match resolveStepCosts costInputs verified.steps with
    | .error e => .error e
    | .ok selectedSteps =>
      let totalDemand := accumulateDemand (selectedSteps.map SelectedStep.resourceDemand)
      let costs := selectedSteps.map SelectedStep.costInput
      let dynInput : DynamicAdmissionInput :=
        { state := initialState
          request :=
            { identity := context.requestIdentity
              footprint := context.footprint
              demand := totalDemand
              permission := context.permission }
          environmentSpecification := context.environmentSpecification
          capacityObservation := context.capacityObservation
          observedAt := context.observedAt
          start := costSelectionOf context costs }
      match admitDynamicRequest dynInput with
      | .applied res =>
        .ok
          { verified := verified
            steps := selectedSteps
            admissionResult := res
            nextState := admissionResultState res
            key := selectionKeyOf selectedSteps verified.reachabilityWitness }
      | .rejected f => .error (.resourceRejected regPath f)

def pickBestCandidate : List EvaluatedCandidate → Option EvaluatedCandidate
  | [] => none
  | c :: rest =>
    match pickBestCandidate rest with
    | none => some c
    | some best => if selectionKeyLt c.key best.key then some c else some best

def dedupEvaluatedByKey : List EvaluatedCandidate → List EvaluatedCandidate
  | [] => []
  | c :: rest =>
    let tail := dedupEvaluatedByKey rest
    if tail.any (fun other => other.key == c.key) then tail else c :: tail

def classifyRouteResidualKind (status : InspectionStatus) (residuals : List CandidateResidual) : RouteResidualKind :=
  match status with
  | .noRegistrations => .noRegistrations
  | .demandInvalid reason => .demandInvalid reason
  | .invalid reason => .typeOrRevisionInvalid reason
  | .unreachable closure => .unreachable closure
  | .boundExhausted reason => .searchBoundExhausted reason
  | .candidatesFound | .noEligibleProviders =>
    if residuals.any (fun r => match r with | .resourceRejected _ _ => true | _ => false) then
      .resourceAdmissionRejected
    else if residuals.any (fun r => match r with | .costInputMissing _ | .duplicateCostInput _ => true | _ => false) then
      .costInputRejected
    else if residuals.any (fun r => match r with | .candidateValidationRejected _ _ => true | _ => false) then
      .witnessVerificationFailed
    else if residuals.any (fun r => match r with
        | .certificateRejected _ _ | .certificateExpectationMissing _ | .duplicateCertificateExpectation _ => true
        | _ => false) then
      .certificateRejected
    else if residuals.any (fun r => match r with | .outputRevisionMismatch _ _ _ => true | _ => false) then
      .outputRevisionMismatch
    else
      match residuals.findSome? (fun r => match r with | .typeOrRevisionRejected _ reason => some reason | _ => none) with
      | some reason => .typeOrRevisionInvalid reason
      | none =>
        if residuals.any (fun r => match r with
            | .applicabilityUnsatisfied _ _ | .guaranteeUnsatisfied _ _ => true
            | _ => false) then
          .applicabilityOrGuaranteeUnsatisfied
        else if residuals.any (fun r => match r with
            | .providerUnavailable _ _ | .availabilityMissing _ | .duplicateAvailability _ => true
            | _ => false) then
          .providerUnavailable
        else
          .noMatchingProviders

def selectAdmittedRoute
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (inspection : CandidateInspection)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext) :
    DynamicAdmissionState × RouteSelectionOutcome :=
  match firstDuplicateInputRole demand with
  | some role =>
    let residuals := normalizeResiduals (inspection.residuals ++
      [.candidateValidationRejected [] (.demandDuplicateInputRole role)])
    (initialState, .residual { kind := .demandInvalid s!"duplicate input role: {role}", candidateResiduals := residuals })
  | none =>
    let evaluated := inspection.candidates.map (evaluateCandidate registrations availabilities demand expectations costInputs initialState context)
    let admitted := evaluated.filterMap fun r => match r with | .ok c => some c | .error _ => none
    let evalResiduals := evaluated.filterMap fun r => match r with | .error e => some e | .ok _ => none
    let uniqueAdmitted := dedupEvaluatedByKey admitted
    match pickBestCandidate uniqueAdmitted with
    | some winner =>
      let outranked := uniqueAdmitted.filterMap fun other =>
        if selectionKeyLt winner.key other.key then
          some (.outrankedByCost other.key.registrationPath other.key.totalEstimatedCost
            winner.key.registrationPath winner.key.totalEstimatedCost)
        else none
      let allResiduals := normalizeResiduals (inspection.residuals ++ evalResiduals ++ outranked)
      (winner.nextState,
        .selected
          { steps := winner.steps
            reachabilityWitness := winner.verified.reachabilityWitness
            admissionResult := winner.admissionResult
            residuals := allResiduals })
    | none =>
      let allResiduals := normalizeResiduals (inspection.residuals ++ evalResiduals)
      let kind := classifyRouteResidualKind inspection.status allResiduals
      (initialState, .residual { kind := kind, candidateResiduals := allResiduals })

private theorem providerCertificateRuleTable_lookup
    {v : String}
    {r : NecoQuotient.Rule String String ProviderCertificateCoordinate Unit ProviderCertificateEvidence}
    (h : providerCertificateRuleTable.lookup v = some r) :
    v = providerRouteCertificateRule ∧ r.recompute = providerCertificateRecompute := by
  by_cases hv : v = providerRouteCertificateRule
  · subst hv
    simp [providerCertificateRuleTable, NecoQuotient.RuleTable.lookup] at h
    subst h
    exact ⟨rfl, rfl⟩
  · simp [providerCertificateRuleTable, NecoQuotient.RuleTable.lookup, Ne.symm hv] at h

private theorem scopedSha256Digest_injective {a b : String}
    (h : scopedSha256Digest a = scopedSha256Digest b) : a = b := by
  cases h
  rfl

private theorem providerResidualLabel_mk_injective : Function.Injective ProviderResidualLabel.mk := by
  intro a b h
  cases h
  rfl

private theorem residualSet_deduplicate_map_label (xs : List String) :
    NecoQuotient.ResidualSet.deduplicate (xs.map ProviderResidualLabel.mk) =
      (NecoQuotient.ResidualSet.deduplicate xs).map ProviderResidualLabel.mk := by
  induction xs with
  | nil => rfl
  | cons head rest ih =>
    simp only [List.map_cons, NecoQuotient.ResidualSet.deduplicate]
    have hmem : (ProviderResidualLabel.mk head ∈ rest.map ProviderResidualLabel.mk) ↔ (head ∈ rest) := by
      constructor
      · intro h
        rcases List.mem_map.1 h with ⟨x, hx, heq⟩
        exact providerResidualLabel_mk_injective heq ▸ hx
      · intro h
        exact List.mem_map.2 ⟨head, h, rfl⟩
    by_cases hm : head ∈ rest
    · rw [if_pos (hmem.2 hm), if_pos hm]
      exact ih
    · rw [if_neg (fun h => hm (hmem.1 h)), if_neg hm, List.map_cons, ih]

private theorem residualSet_contains_map_label (xs : List String) (s : String) :
    NecoQuotient.ResidualSet.contains (xs.map ProviderResidualLabel.mk) (ProviderResidualLabel.mk s) =
      NecoQuotient.ResidualSet.contains xs s := by
  induction xs with
  | nil => rfl
  | cons head rest ih =>
    simp only [List.map_cons, NecoQuotient.ResidualSet.contains]
    by_cases h : head = s
    · subst h; simp
    · have hne : ProviderResidualLabel.mk head ≠ ProviderResidualLabel.mk s :=
        fun heq => h (providerResidualLabel_mk_injective heq)
      simp [h, hne, ih]

private theorem residualSet_same_of_map_label (xs ys : List String)
    (h : NecoQuotient.ResidualSet.same
      (NecoQuotient.ResidualSet.ofList (xs.map ProviderResidualLabel.mk))
      (NecoQuotient.ResidualSet.ofList (ys.map ProviderResidualLabel.mk)) = true) :
    NecoQuotient.ResidualSet.same
      (NecoQuotient.ResidualSet.ofList xs)
      (NecoQuotient.ResidualSet.ofList ys) = true := by
  simp only [NecoQuotient.ResidualSet.same, NecoQuotient.ResidualSet.ofList,
    residualSet_deduplicate_map_label, List.all_map] at h ⊢
  simpa [Function.comp, residualSet_contains_map_label] using h

theorem admitProviderCertificate_sound
    (reg : ProviderRegistration) (exp : CertificateExpectation)
    (checked : ProviderCertificateAdmission)
    (h : admitProviderCertificate reg exp = .ok checked) :
    reg.certificate.ruleRevision = providerRouteCertificateRule ∧
    reg.certificate.sourceIdentity = exp.expectedSourceIdentity ∧
    reg.certificate.sourceRevision = exp.expectedSourceRevision ∧
    registrationCoordinate reg = expectedCertificateCoordinate exp ∧
    NecoQuotient.ResidualSet.same
      (NecoQuotient.ResidualSet.ofList (sortUniqueStrings reg.certificate.residuals))
      (NecoQuotient.ResidualSet.ofList (sortUniqueStrings exp.expectedResiduals)) = true ∧
    reg.certificate.declaredDigest = registrationBindingDigest reg := by
  unfold admitProviderCertificate at h
  cases hadm : NecoQuotient.admitWithRules providerCertificateRuleTable (providerCertificateOf reg)
      (providerExpectedOf exp) providerRouteCertificateProvenance with
  | error e => simp [hadm] at h
  | ok c =>
    have hiff := (NecoQuotient.admitWithRules_ok_iff providerCertificateRuleTable
      (providerCertificateOf reg) (providerExpectedOf exp) providerRouteCertificateProvenance).1 ⟨c, hadm⟩
    obtain ⟨r, hlook, hrule, hsrc, hcoord, _, hdig, hres⟩ := hiff
    obtain ⟨-, hr⟩ := providerCertificateRuleTable_lookup hlook
    rw [hr] at hdig
    have hbind := hdig "registration_binding"
    simp only [NecoQuotient.NameMap.getElem?_eq, providerCertificateOf, providerCertificateRecompute,
      registrationProjectionDigests, NecoQuotient.NameMap.addNew_get?] at hbind
    have hdigEq : reg.certificate.declaredDigest = registrationBindingDigest reg :=
      scopedSha256Digest_injective (Option.some.inj hbind)
    have hsrcEq :
        reg.certificate.sourceIdentity = exp.expectedSourceIdentity ∧
        reg.certificate.sourceRevision = exp.expectedSourceRevision := by
      simpa [providerCertificateOf, providerExpectedOf] using hsrc
    have hresStr := residualSet_same_of_map_label
      (sortUniqueStrings reg.certificate.residuals) (sortUniqueStrings exp.expectedResiduals) hres
    exact ⟨hrule, hsrcEq.1, hsrcEq.2, hcoord, hresStr, hdigEq⟩

private theorem argPlace_ne_resultPlace (role repId outId : String) :
    argPlace role repId ≠ resultPlace outId := by
  intro heq
  have h1 : (argPlace role repId).toList.head? = some 'a' := by
    simp [argPlace, String.toList_append]
  have h2 : (resultPlace outId).toList.head? = some 'r' := by
    simp [resultPlace, String.toList_append]
  rw [heq] at h1
  rw [h2] at h1
  cases h1

private theorem find_initialMarking_resultPlace_none (inps : List AvailableInput) (outId : String) :
    (inps.map fun inp =>
      (argPlace inp.role inp.representation.identity,
        ([({ target := inputTarget inp.role inp.tokenIdentity
             index := 0
             revision := inp.representation.revision
             kind := TokenKind.input } : ColoredToken)]))).find?
      (fun p => p.1 == resultPlace outId) = none := by
  induction inps with
  | nil => rfl
  | cons head rest ih =>
    have hne : (argPlace head.role head.representation.identity == resultPlace outId) = false :=
      beq_false_of_ne (argPlace_ne_resultPlace head.role head.representation.identity outId)
    simp only [List.map_cons, List.find?_cons, hne]
    exact ih

theorem zeroStepGoalImpossible_single (demand : RouteDemand) (termId : String) :
    evalGoal (initialMarking demand) (routeGoal demand termId) = false := by
  have hnone := find_initialMarking_resultPlace_none (sortAvailableInputs demand.availableInputs)
    demand.requiredOutput.identity
  simp [evalGoal, routeGoal, tokensAt, initialMarking, hnone]

theorem zeroStepGoalImpossible (demand : RouteDemand) (termIds : List String) (hne : termIds ≠ []) :
    evalGoal (initialMarking demand) (disjoinRouteGoals demand termIds) = false := by
  induction termIds with
  | nil => contradiction
  | cons t rest ih =>
    cases rest with
    | nil =>
      exact zeroStepGoalImpossible_single demand t
    | cons t2 rest2 =>
      simp only [disjoinRouteGoals, evalGoal, zeroStepGoalImpossible_single, Bool.false_or]
      exact ih (by simp)

private theorem lexStringListLt_irrefl (xs : List String) : lexStringListLt xs xs = false := by
  induction xs with
  | nil => rfl
  | cons x rest ih =>
    simp [lexStringListLt, ih]

private theorem list_char_lt_trichotomy :
    ∀ (xs ys : List Char), List.Lex (· < ·) xs ys ∨ xs = ys ∨ List.Lex (· < ·) ys xs
  | [], [] => Or.inr (Or.inl rfl)
  | [], _ :: _ => Or.inl List.Lex.nil
  | _ :: _, [] => Or.inr (Or.inr List.Lex.nil)
  | x :: xs, y :: ys => by
    rcases Nat.lt_trichotomy x.val.toNat y.val.toNat with h | h | h
    · exact Or.inl (List.Lex.rel h)
    · have hxy : x = y := by
        cases x with
        | mk xv hx =>
          cases y with
          | mk yv hy =>
            cases xv with
            | ofBitVec xbv =>
              cases yv with
              | ofBitVec ybv =>
                have hbv : xbv = ybv := BitVec.eq_of_toNat_eq h
                subst hbv; rfl
      subst hxy
      rcases list_char_lt_trichotomy xs ys with h1 | h2 | h3
      · exact Or.inl (List.Lex.cons h1)
      · subst h2; exact Or.inr (Or.inl rfl)
      · exact Or.inr (Or.inr (List.Lex.cons h3))
    · exact Or.inr (Or.inr (List.Lex.rel h))

private theorem string_lt_trans {a b c : String} (h1 : a < b) (h2 : b < c) : a < c := by
  exact List.lt_trans h1 h2

private theorem string_lt_trichotomy (a b : String) : a < b ∨ a = b ∨ b < a := by
  rcases list_char_lt_trichotomy a.toList b.toList with h | h | h
  · exact Or.inl h
  · exact Or.inr (Or.inl (String.toList_inj.mp h))
  · exact Or.inr (Or.inr h)

private theorem lexStringListLt_trans :
    ∀ {xs ys zs : List String}, lexStringListLt xs ys = true → lexStringListLt ys zs = true →
      lexStringListLt xs zs = true
  | [], [], _, h1, _ => by simp [lexStringListLt] at h1
  | [], _ :: _, [], _, h2 => by simp [lexStringListLt] at h2
  | [], _ :: _, _ :: _, _, _ => rfl
  | _ :: _, [], _, h1, _ => by simp [lexStringListLt] at h1
  | x :: xs, y :: ys, [], _, h2 => by simp [lexStringListLt] at h2
  | x :: xs, y :: ys, z :: zs, h1, h2 => by
    unfold lexStringListLt at h1 h2 ⊢
    by_cases hxy : x == y
    · have hx : x = y := beq_iff_eq.mp hxy
      subst hx
      simp only [beq_self_eq_true, ↓reduceIte] at h1
      by_cases hyz : x == z
      · have hz : x = z := beq_iff_eq.mp hyz
        subst hz
        simp only [beq_self_eq_true, ↓reduceIte] at h2 ⊢
        exact lexStringListLt_trans h1 h2
      · simp only [hyz, Bool.false_eq_true, ↓reduceIte] at h2 ⊢
        exact h2
    · simp only [hxy, Bool.false_eq_true, ↓reduceIte] at h1
      have hxyLt : x < y := of_decide_eq_true h1
      by_cases hyz : y == z
      · have hz : y = z := beq_iff_eq.mp hyz
        subst hz
        simp only [hxy, Bool.false_eq_true, ↓reduceIte]
        exact h1
      · simp only [hyz, Bool.false_eq_true, ↓reduceIte] at h2
        have hyzLt : y < z := of_decide_eq_true h2
        have hxzLt : x < z := string_lt_trans hxyLt hyzLt
        have hxzNe : (x == z) = false := beq_false_of_ne (by
          intro heq; subst heq; exact (List.lt_irrefl x.toList) hxzLt)
        simp only [hxzNe, Bool.false_eq_true, ↓reduceIte]
        exact decide_eq_true hxzLt

private theorem lexStringListLt_trichotomy :
    ∀ (xs ys : List String), lexStringListLt xs ys = true ∨ xs = ys ∨ lexStringListLt ys xs = true
  | [], [] => Or.inr (Or.inl rfl)
  | [], _ :: _ => Or.inl rfl
  | _ :: _, [] => Or.inr (Or.inr rfl)
  | x :: xs, y :: ys => by
    rcases string_lt_trichotomy x y with hlt | heq | hgt
    · have hne : (x == y) = false := beq_false_of_ne (by
        intro h; subst h; exact List.lt_irrefl x.toList hlt)
      exact Or.inl (by simp [lexStringListLt, hne, hlt])
    · subst heq
      rcases lexStringListLt_trichotomy xs ys with h1 | h2 | h3
      · exact Or.inl (by simp [lexStringListLt, h1])
      · subst h2; exact Or.inr (Or.inl rfl)
      · exact Or.inr (Or.inr (by simp [lexStringListLt, h3]))
    · have hne : (y == x) = false := beq_false_of_ne (by
        intro h; subst h; exact List.lt_irrefl y.toList hgt)
      exact Or.inr (Or.inr (by simp [lexStringListLt, hne, hgt]))

private theorem selectionKeyLt_irrefl (a : SelectionKey) : selectionKeyLt a a = false := by
  simp [selectionKeyLt, lexStringListLt_irrefl]

private theorem lexNatStep {x y z : Nat} {p q r : Bool}
    (hpqr : p = true → q = true → r = true)
    (h1 : (if (x != y) = true then decide (x < y) else p) = true)
    (h2 : (if (y != z) = true then decide (y < z) else q) = true) :
    (if (x != z) = true then decide (x < z) else r) = true := by
  by_cases hxy : x = y
  · subst hxy
    simp only [bne_self_eq_false, Bool.false_eq_true, ↓reduceIte] at h1
    by_cases hyz : x = z
    · subst hyz
      simp only [bne_self_eq_false, Bool.false_eq_true, ↓reduceIte] at h2 ⊢
      exact hpqr h1 h2
    · have hne : (x != z) = true := bne_iff_ne.mpr hyz
      simp only [hne, ↓reduceIte] at h2 ⊢
      exact h2
  · have hxyNe : (x != y) = true := bne_iff_ne.mpr hxy
    simp only [hxyNe, ↓reduceIte] at h1
    have hxyLt : x < y := of_decide_eq_true h1
    by_cases hyz : y = z
    · subst hyz
      simp only [hxyNe, ↓reduceIte]
      exact decide_eq_true hxyLt
    · have hyzNe : (y != z) = true := bne_iff_ne.mpr hyz
      simp only [hyzNe, ↓reduceIte] at h2
      have hyzLt : y < z := of_decide_eq_true h2
      have hxzLt : x < z := Nat.lt_trans hxyLt hyzLt
      have hxzNe : (x != z) = true := bne_iff_ne.mpr (by omega)
      simp only [hxzNe, ↓reduceIte]
      exact decide_eq_true hxzLt

private theorem lexListStep {x y z : List String} {p q r : Bool}
    (hpqr : p = true → q = true → r = true)
    (h1 : (if (x != y) = true then lexStringListLt x y else p) = true)
    (h2 : (if (y != z) = true then lexStringListLt y z else q) = true) :
    (if (x != z) = true then lexStringListLt x z else r) = true := by
  by_cases hxy : x = y
  · subst hxy
    simp only [bne_self_eq_false, Bool.false_eq_true, ↓reduceIte] at h1
    by_cases hyz : x = z
    · subst hyz
      simp only [bne_self_eq_false, Bool.false_eq_true, ↓reduceIte] at h2 ⊢
      exact hpqr h1 h2
    · have hne : (x != z) = true := bne_iff_ne.mpr hyz
      simp only [hne, ↓reduceIte] at h2 ⊢
      exact h2
  · have hxyNe : (x != y) = true := bne_iff_ne.mpr hxy
    simp only [hxyNe, ↓reduceIte] at h1
    by_cases hyz : y = z
    · subst hyz
      simp only [hxyNe, ↓reduceIte]
      exact h1
    · have hyzNe : (y != z) = true := bne_iff_ne.mpr hyz
      simp only [hyzNe, ↓reduceIte] at h2
      have hxzLt : lexStringListLt x z = true := lexStringListLt_trans h1 h2
      have hxzNe : (x != z) = true := bne_iff_ne.mpr (by
        intro heq; subst heq; rw [lexStringListLt_irrefl] at hxzLt; cases hxzLt)
      simp only [hxzNe, ↓reduceIte]
      exact hxzLt

private theorem selectionKeyLt_trans {a b c : SelectionKey}
    (h1 : selectionKeyLt a b = true) (h2 : selectionKeyLt b c = true) :
    selectionKeyLt a c = true := by
  unfold selectionKeyLt at h1 h2 ⊢
  exact lexNatStep (lexNatStep (lexNatStep (lexNatStep (lexNatStep (lexListStep lexStringListLt_trans))))) h1 h2

private theorem selectionKeyLt_trichotomy (a b : SelectionKey) :
    selectionKeyLt a b = true ∨ a = b ∨ selectionKeyLt b a = true := by
  cases a with
  | mk c1 s1 p1 f1 u1 r1 w1 =>
    cases b with
    | mk c2 s2 p2 f2 u2 r2 w2 =>
      unfold selectionKeyLt
      dsimp only
      by_cases hc : c1 = c2
      · subst hc
        by_cases hs : s1 = s2
        · subst hs
          by_cases hp : p1 = p2
          · subst hp
            by_cases hf : f1 = f2
            · subst hf
              by_cases hu : u1 = u2
              · subst hu
                by_cases hr : r1 = r2
                · subst hr
                  rcases lexStringListLt_trichotomy w1 w2 with hw | hw | hw
                  · exact Or.inl (by simp [hw])
                  · subst hw; exact Or.inr (Or.inl rfl)
                  · exact Or.inr (Or.inr (by simp [hw]))
                · rcases lexStringListLt_trichotomy r1 r2 with h | h | h
                  · exact Or.inl (by simp [hr, h])
                  · exact absurd h hr
                  · exact Or.inr (Or.inr (by simp [Ne.symm hr, h]))
              · rcases Nat.lt_trichotomy u1 u2 with h | h | h
                · exact Or.inl (by simp [hu, h])
                · exact absurd h hu
                · exact Or.inr (Or.inr (by simp [Ne.symm hu, h]))
            · rcases Nat.lt_trichotomy f1 f2 with h | h | h
              · exact Or.inl (by simp [hf, h])
              · exact absurd h hf
              · exact Or.inr (Or.inr (by simp [Ne.symm hf, h]))
          · rcases Nat.lt_trichotomy p1 p2 with h | h | h
            · exact Or.inl (by simp [hp, h])
            · exact absurd h hp
            · exact Or.inr (Or.inr (by simp [Ne.symm hp, h]))
        · rcases Nat.lt_trichotomy s1 s2 with h | h | h
          · exact Or.inl (by simp [hs, h])
          · exact absurd h hs
          · exact Or.inr (Or.inr (by simp [Ne.symm hs, h]))
      · rcases Nat.lt_trichotomy c1 c2 with h | h | h
        · exact Or.inl (by simp [hc, h])
        · exact absurd h hc
        · exact Or.inr (Or.inr (by simp [Ne.symm hc, h]))

private theorem selectionKeyLe_antisymm {a b : SelectionKey}
    (h1 : selectionKeyLe a b = true) (h2 : selectionKeyLe b a = true) : a = b := by
  unfold selectionKeyLe at h1 h2
  simp only [Bool.or_eq_true, beq_iff_eq] at h1 h2
  rcases h1 with rfl | h1
  · rfl
  · rcases h2 with rfl | h2
    · rfl
    · have hloop := selectionKeyLt_trans h1 h2
      rw [selectionKeyLt_irrefl] at hloop
      cases hloop

private theorem selectionKeyLe_of_not_lt {a b : SelectionKey}
    (h : selectionKeyLt b a = false) : selectionKeyLe a b = true := by
  rcases selectionKeyLt_trichotomy a b with h1 | h2 | h3
  · simp [selectionKeyLe, h1]
  · simp [selectionKeyLe, h2]
  · rw [h3] at h; cases h

private theorem pickBestCandidate_mem_and_min :
    ∀ {xs : List EvaluatedCandidate} {best : EvaluatedCandidate},
      pickBestCandidate xs = some best →
      best ∈ xs ∧ ∀ c ∈ xs, selectionKeyLe best.key c.key = true
  | [], _, h => by simp [pickBestCandidate] at h
  | x :: rest, best, h => by
    unfold pickBestCandidate at h
    cases hp : pickBestCandidate rest with
    | none =>
      rw [hp] at h
      cases h
      have hnil : rest = [] := by
        cases rest with
        | nil => rfl
        | cons y ys =>
          unfold pickBestCandidate at hp
          cases hq : pickBestCandidate ys with
          | none => simp [hq] at hp
          | some b =>
            simp only [hq] at hp
            split at hp <;> cases hp
      subst hnil
      refine ⟨List.mem_cons_self, fun c hc => ?_⟩
      have hc' : c = x := by simpa using hc
      subst hc'
      simp [selectionKeyLe]
    | some rbest =>
      rw [hp] at h
      obtain ⟨hmem, hmin⟩ := pickBestCandidate_mem_and_min hp
      by_cases hlt : selectionKeyLt x.key rbest.key = true
      · simp only [hlt, ↓reduceIte, Option.some.injEq] at h
        subst h
        refine ⟨List.mem_cons_self, fun c hc => ?_⟩
        rcases List.mem_cons.mp hc with rfl | hcrest
        · simp [selectionKeyLe]
        · have hrc := hmin c hcrest
          unfold selectionKeyLe at hrc ⊢
          simp only [Bool.or_eq_true, beq_iff_eq] at hrc ⊢
          rcases hrc with heq | hrlt
          · rw [← heq]; exact Or.inr hlt
          · exact Or.inr (selectionKeyLt_trans hlt hrlt)
      · have hltf : selectionKeyLt x.key rbest.key = false := by
          cases hb : selectionKeyLt x.key rbest.key
          · rfl
          · exact absurd hb hlt
        simp only [hltf, Bool.false_eq_true, ↓reduceIte, Option.some.injEq] at h
        subst h
        refine ⟨List.mem_cons_of_mem x hmem, fun c hc => ?_⟩
        rcases List.mem_cons.mp hc with rfl | hcrest
        · exact selectionKeyLe_of_not_lt hltf
        · exact hmin c hcrest

private theorem pickBestCandidate_none_iff (xs : List EvaluatedCandidate) :
    pickBestCandidate xs = none ↔ xs = [] := by
  constructor
  · intro h
    cases xs with
    | nil => rfl
    | cons x rest =>
      unfold pickBestCandidate at h
      cases hq : pickBestCandidate rest with
      | none => simp [hq] at h
      | some b =>
        simp only [hq] at h
        split at h <;> cases h
  · intro h; subst h; rfl

private theorem dedupEvaluatedByKey_mem_iff (xs : List EvaluatedCandidate) (k : SelectionKey) :
    (∃ c ∈ dedupEvaluatedByKey xs, c.key = k) ↔ (∃ c ∈ xs, c.key = k) := by
  induction xs with
  | nil => simp [dedupEvaluatedByKey]
  | cons x rest ih =>
    unfold dedupEvaluatedByKey
    dsimp only
    by_cases hdup : (dedupEvaluatedByKey rest).any (fun other => other.key == x.key) = true
    · simp only [hdup]
      constructor
      · intro ⟨c, hc, hck⟩
        obtain ⟨c', hc', hck'⟩ := ih.mp ⟨c, hc, hck⟩
        exact ⟨c', List.mem_cons_of_mem x hc', hck'⟩
      · intro ⟨c, hc, hck⟩
        rcases List.mem_cons.mp hc with hcx | hrest
        · subst hcx
          rcases List.any_eq_true.mp hdup with ⟨o, ho, hok⟩
          exact ⟨o, ho, (beq_iff_eq.mp hok).trans hck⟩
        · exact ih.mpr ⟨c, hrest, hck⟩
    · simp only [hdup]
      constructor
      · intro ⟨c, hc, hck⟩
        rcases List.mem_cons.mp hc with hcx | hrest
        · subst hcx; exact ⟨c, List.mem_cons_self, hck⟩
        · obtain ⟨c', hc', hck'⟩ := ih.mp ⟨c, hrest, hck⟩
          exact ⟨c', List.mem_cons_of_mem x hc', hck'⟩
      · intro ⟨c, hc, hck⟩
        rcases List.mem_cons.mp hc with hcx | hrest
        · subst hcx; exact ⟨c, List.mem_cons_self, hck⟩
        · obtain ⟨c', hc', hck'⟩ := ih.mpr ⟨c, hrest, hck⟩
          exact ⟨c', List.mem_cons_of_mem x hc', hck'⟩

private theorem dedupEvaluatedByKey_subset (xs : List EvaluatedCandidate) {c : EvaluatedCandidate}
    (h : c ∈ dedupEvaluatedByKey xs) : c ∈ xs := by
  induction xs with
  | nil => simp [dedupEvaluatedByKey] at h
  | cons x rest ih =>
    unfold dedupEvaluatedByKey at h
    dsimp only at h
    split at h
    · exact List.mem_cons_of_mem x (ih h)
    · rcases List.mem_cons.mp h with rfl | hrest
      · exact List.mem_cons_self
      · exact List.mem_cons_of_mem x (ih hrest)

private theorem verifyStepRegistrationCommon_sound
    {registrations : List ProviderRegistration}
    {availabilities : List ProviderAvailabilityEntry}
    {demand : RouteDemand}
    {regId : String}
    {reg : ProviderRegistration}
    (h : verifyStepRegistrationCommon registrations availabilities demand regId = .ok reg) :
    lookupUniqueRegistration registrations regId = .unique reg ∧
    lookupUniqueAvailability availabilities reg.registrationId =
      .unique { registrationId := reg.registrationId, availability := .available } ∧
    missingConditions reg.requiredConditions demand.environmentConditions = [] := by
  unfold verifyStepRegistrationCommon at h
  cases hreg : lookupUniqueRegistration registrations regId with
  | missing => simp [hreg] at h
  | duplicate => simp [hreg] at h
  | unique r =>
    simp only [hreg] at h
    cases hslot : firstDuplicateSlotRole r with
    | some _ => simp [hslot] at h
    | none =>
      simp only [hslot] at h
      cases hproj : checkProjectionValidity r with
      | some _ => simp [hproj] at h
      | none =>
        simp only [hproj] at h
        cases havail : lookupUniqueAvailability availabilities r.registrationId with
        | missing => simp [havail] at h
        | duplicate => simp [havail] at h
        | unique entry =>
          simp only [havail] at h
          cases hav : entry.availability with
          | unavailable _ => simp [hav] at h
          | available =>
            simp only [hav] at h
            by_cases hcond : (missingConditions r.requiredConditions demand.environmentConditions).isEmpty = true
            · simp only [hcond, Bool.not_true, Bool.false_eq_true, ↓reduceIte, Except.ok.injEq] at h
              subst h
              have hcondNil : missingConditions r.requiredConditions demand.environmentConditions = [] := by
                cases hm : missingConditions r.requiredConditions demand.environmentConditions
                · rfl
                · simp [hm] at hcond
              have hentryId : entry.registrationId = r.registrationId := by
                have hfilt := havail
                unfold lookupUniqueAvailability lookupUnique at hfilt
                have hmem : entry ∈ availabilities.filter (fun a => a.registrationId == r.registrationId) := by
                  cases hf : availabilities.filter (fun a => a.registrationId == r.registrationId) with
                  | nil => simp [hf] at hfilt
                  | cons a as =>
                    cases as with
                    | nil =>
                      simp only [hf, UniqueLookupResult.unique.injEq] at hfilt
                      subst hfilt
                      exact List.mem_cons_self
                    | cons _ _ => simp [hf] at hfilt
                exact beq_iff_eq.mp (List.mem_filter.mp hmem).2
              have hentryEq : entry = { registrationId := r.registrationId, availability := .available } := by
                cases entry; simp_all
              rw [hentryEq] at havail
              exact ⟨rfl, havail, hcondNil⟩
            · have hcondF : (missingConditions r.requiredConditions demand.environmentConditions).isEmpty = false := by
                cases hb : (missingConditions r.requiredConditions demand.environmentConditions).isEmpty
                · rfl
                · exact absurd hb hcond
              simp [hcondF] at h

private theorem verifyStepCertificate_sound
    {expectations : List CertificateExpectation}
    {reg : ProviderRegistration}
    {cert : ProviderCertificateAdmission}
    (h : verifyStepCertificate expectations reg = .ok cert) :
    ∃ exp,
      lookupUniqueExpectation expectations reg.registrationId = .unique exp ∧
      admitProviderCertificate reg exp = .ok cert := by
  unfold verifyStepCertificate at h
  cases hexp : lookupUniqueExpectation expectations reg.registrationId with
  | missing => simp [hexp] at h
  | duplicate => simp [hexp] at h
  | unique exp =>
    simp only [hexp] at h
    cases hadm : admitProviderCertificate reg exp with
    | error _ => simp [hadm] at h
    | ok c =>
      simp only [hadm, Except.ok.injEq] at h
      subst h
      exact ⟨exp, rfl, hadm⟩

private theorem verifyStepsAux_sound
    {registrations : List ProviderRegistration}
    {availabilities : List ProviderAvailabilityEntry}
    {demand : RouteDemand}
    {expectations : List CertificateExpectation}
    {knownTargets : List String}
    {projectionHistory : List (String × List String)}
    {steps : List CandidateStep}
    {admitted : List AdmittedCandidateStep}
    (h : verifyStepsAux registrations availabilities demand expectations knownTargets projectionHistory steps = .ok admitted) :
    admitted.map AdmittedCandidateStep.step = steps ∧
    (∀ s ∈ admitted,
      ∃ reg exp,
        lookupUniqueRegistration registrations s.step.registrationId = .unique reg ∧
        lookupUniqueAvailability availabilities reg.registrationId =
          .unique { registrationId := reg.registrationId, availability := .available } ∧
        missingConditions reg.requiredConditions demand.environmentConditions = [] ∧
        lookupUniqueExpectation expectations reg.registrationId = .unique exp ∧
        admitProviderCertificate reg exp = .ok s.admittedCertificate) ∧
    (∀ pre step tail,
      steps = pre ++ step :: tail → tail ≠ [] →
      tail.any (fun later => later.inputSources.any (fun pair => pair.2 == stepTransitionId step)) = true) := by
  induction steps generalizing knownTargets projectionHistory admitted with
  | nil => simp [verifyStepsAux] at h
  | cons head tail ih =>
    cases tail with
    | nil =>
      unfold verifyStepsAux at h
      cases hcom : verifyStepRegistrationCommon registrations availabilities demand head.registrationId with
      | error _ => simp [hcom] at h
      | ok reg =>
        simp only [hcom] at h
        cases hkind : reg.kind with
        | projection => simp [hkind] at h
        | operation gs =>
          cases htr : head.targetRole with
          | some _ => simp [hkind, htr] at h
          | none =>
            simp only [hkind, htr] at h
            by_cases hop : (reg.operationIdentity != demand.operationIdentity) = true
            · simp [hop] at h
            · have hopF : (reg.operationIdentity != demand.operationIdentity) = false := Bool.eq_false_iff.mpr hop
              simp only [hopF, Bool.false_eq_true, ↓reduceIte] at h
              by_cases hout : (reg.outputType != demand.requiredOutput) = true
              · simp [hout] at h
              · have houtF : (reg.outputType != demand.requiredOutput) = false := Bool.eq_false_iff.mpr hout
                simp only [houtF, Bool.false_eq_true, ↓reduceIte] at h
                by_cases hguar : (missingConditions demand.requiredGuarantees gs).isEmpty = true
                · simp only [hguar, Bool.not_true, Bool.false_eq_true, ↓reduceIte] at h
                  by_cases hsrc : (head.inputSources.map Prod.fst != reg.inputSlots.map InputSlot.role) = true
                  · simp [hsrc] at h
                  · have hsrcF : (head.inputSources.map Prod.fst != reg.inputSlots.map InputSlot.role) = false := Bool.eq_false_iff.mpr hsrc
                    simp only [hsrcF, Bool.false_eq_true, ↓reduceIte] at h
                    split at h
                    · cases h
                    · cases hcert : verifyStepCertificate expectations reg with
                      | error _ => simp [hcert] at h
                      | ok cert =>
                        simp only [hcert, Except.ok.injEq] at h
                        cases h
                        obtain ⟨hreg, havail, hcond⟩ := verifyStepRegistrationCommon_sound hcom
                        obtain ⟨exp, hexp, hadm⟩ := verifyStepCertificate_sound hcert
                        refine ⟨rfl, ?_, ?_⟩
                        · intro s hs
                          have hseq : s = { step := head, admittedCertificate := cert } := by simpa using hs
                          subst hseq
                          exact ⟨reg, exp, hreg, havail, hcond, hexp, hadm⟩
                        · intro pre step tl hsplit hne
                          cases pre with
                          | nil =>
                            simp only [List.nil_append, List.cons.injEq] at hsplit
                            exact absurd hsplit.2.symm hne
                          | cons p ps =>
                            simp only [List.cons_append, List.cons.injEq] at hsplit
                            have := congrArg List.length hsplit.2
                            simp at this
                · have hguarF : (missingConditions demand.requiredGuarantees gs).isEmpty = false := Bool.eq_false_iff.mpr hguar
                  simp [hguarF] at h
    | cons t2 rest2 =>
      unfold verifyStepsAux at h
      cases hcom : verifyStepRegistrationCommon registrations availabilities demand head.registrationId with
      | error _ => simp [hcom] at h
      | ok reg =>
        simp only [hcom] at h
        cases hkind : reg.kind with
        | operation _ => simp [hkind] at h
        | projection =>
          cases htr : head.targetRole with
          | none => simp [hkind, htr] at h
          | some role =>
            cases hslots : reg.inputSlots with
            | nil => simp [hkind, htr, hslots] at h
            | cons s0 sr =>
              cases sr with
              | cons _ _ => simp [hkind, htr, hslots] at h
              | nil =>
                simp only [hkind, htr, hslots] at h
                cases hsrcs : head.inputSources with
                | nil => simp [hsrcs] at h
                | cons p0 pr =>
                  cases pr with
                  | cons _ _ => simp [hsrcs] at h
                  | nil =>
                    rcases p0 with ⟨srcRole, srcTarget⟩
                    simp only [hsrcs] at h
                    by_cases hsr : (srcRole != s0.role) = true
                    · simp [hsr] at h
                    · have hsrF : (srcRole != s0.role) = false := Bool.eq_false_iff.mpr hsr
                      simp only [hsrF, Bool.false_eq_true, ↓reduceIte] at h
                      split at h
                      · cases h
                      · split at h
                        · cases h
                        · split at h
                          · cases h
                          · next _ _ hco =>
                            have hcoTrue : ((t2 :: rest2).any (fun later => later.inputSources.any (fun pair => pair.2 == stepTransitionId head))) = true := by
                              cases hb : ((t2 :: rest2).any (fun later => later.inputSources.any (fun pair => pair.2 == stepTransitionId head)))
                              · exfalso; apply hco; simp [hb]
                              · rfl
                            cases hcert : verifyStepCertificate expectations reg with
                            | error _ => simp [hcert] at h
                            | ok cert =>
                              simp only [hcert] at h
                              cases htail : verifyStepsAux registrations availabilities demand expectations
                                  (stepTransitionId head :: knownTargets)
                                  ((stepTransitionId head, reg.registrationId :: ((projectionHistory.find? (fun p => p.1 == srcTarget)).map Prod.snd |>.getD [])) :: projectionHistory)
                                  (t2 :: rest2) with
                              | error _ => simp [htail] at h
                              | ok tailAdm =>
                                simp only [htail, Except.ok.injEq] at h
                                cases h
                                obtain ⟨hreg, havail, hcond⟩ := verifyStepRegistrationCommon_sound hcom
                                obtain ⟨exp, hexp, hadm⟩ := verifyStepCertificate_sound hcert
                                obtain ⟨htailMap, htailAdm, htailNoDead⟩ := ih htail
                                refine ⟨by simp [htailMap], ?_, ?_⟩
                                · intro s hs
                                  rcases List.mem_cons.mp hs with rfl | hstail
                                  · exact ⟨reg, exp, hreg, havail, hcond, hexp, hadm⟩
                                  · exact htailAdm s hstail
                                · intro pre step tl hsplit hne
                                  cases pre with
                                  | nil =>
                                    simp only [List.nil_append, List.cons.injEq] at hsplit
                                    obtain ⟨rfl, rfl⟩ := hsplit
                                    exact hcoTrue
                                  | cons p ps =>
                                    simp only [List.cons_append, List.cons.injEq] at hsplit
                                    exact htailNoDead ps step tl hsplit.2 hne

private theorem resolveStepCosts_steps_map
    {costInputs : List ProviderCostEntry}
    {admitted : List AdmittedCandidateStep}
    {selected : List SelectedStep}
    (h : resolveStepCosts costInputs admitted = .ok selected) :
    selected.map (fun s => ({ step := s.step, admittedCertificate := s.admittedCertificate } : AdmittedCandidateStep)) = admitted := by
  induction admitted generalizing selected with
  | nil =>
    simp [resolveStepCosts] at h
    subst h
    rfl
  | cons head tail ih =>
    unfold resolveStepCosts at h
    cases hl : lookupUniqueCostInput costInputs head.step.registrationId with
    | missing => simp [hl] at h
    | duplicate => simp [hl] at h
    | unique entry =>
      simp only [hl] at h
      cases hrest : resolveStepCosts costInputs tail with
      | error _ => simp [hrest] at h
      | ok selTail =>
        simp only [hrest, Except.ok.injEq] at h
        subst h
        simp [ih hrest]

theorem selectAdmittedRoute_selected_valid
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (inspection : CandidateInspection)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext)
    (nextState : DynamicAdmissionState)
    (route : SelectedRoute)
    (h : selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context =
      (nextState, .selected route)) :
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
        selectionKeyLe route.selectionKey ev.key = true) := by
  unfold selectAdmittedRoute at h
  cases hdup : firstDuplicateInputRole demand with
  | some _ => simp [hdup] at h
  | none =>
    simp only [hdup] at h
    let eval := evaluateCandidate registrations availabilities demand expectations costInputs initialState context
    let ext : Except CandidateResidual EvaluatedCandidate → Option EvaluatedCandidate :=
      fun r => match r with | .ok c => some c | .error _ => none
    let admitted := (inspection.candidates.map eval).filterMap ext
    let uniqueAdmitted := dedupEvaluatedByKey admitted
    change (match pickBestCandidate uniqueAdmitted with
      | some winner => _
      | none => _) = (nextState, RouteSelectionOutcome.selected route) at h
    cases hbest : pickBestCandidate uniqueAdmitted with
    | none => simp [hbest] at h
    | some winner =>
      simp only [hbest, Prod.mk.injEq, RouteSelectionOutcome.selected.injEq] at h
      obtain ⟨hstate, hroute⟩ := h
      obtain ⟨hwMemUnique, hwMinUnique⟩ := pickBestCandidate_mem_and_min hbest
      have hwMemAdmitted : winner ∈ admitted := dedupEvaluatedByKey_subset admitted hwMemUnique
      rcases List.mem_filterMap.mp hwMemAdmitted with ⟨res, hresMem, hresOk⟩
      rcases List.mem_map.mp hresMem with ⟨cand, hcandMem, hcandEval⟩
      cases res with
      | error _ => simp [ext] at hresOk
      | ok evWinner =>
        simp only [ext, Option.some.injEq] at hresOk
        subst hresOk
        unfold eval evaluateCandidate at hcandEval
        cases hv : verifyCandidateRoute registrations availabilities demand expectations context.domainBound cand with
        | error _ => simp [hv] at hcandEval
        | ok verified =>
          simp only [hv] at hcandEval
          cases hc : resolveStepCosts costInputs verified.steps with
          | error _ => simp [hc] at hcandEval
          | ok selSteps =>
            simp only [hc] at hcandEval
            cases hdyn : admitDynamicRequest
              { state := initialState
                request :=
                  { identity := context.requestIdentity
                    footprint := context.footprint
                    demand := accumulateDemand (selSteps.map SelectedStep.resourceDemand)
                    permission := context.permission }
                environmentSpecification := context.environmentSpecification
                capacityObservation := context.capacityObservation
                observedAt := context.observedAt
                start := costSelectionOf context (selSteps.map SelectedStep.costInput) } with
            | rejected _ => simp [hdyn] at hcandEval
            | conflicted e => nomatch e
            | boundaryFailed e => nomatch e
            | applied dynRes =>
              simp only [hdyn, Except.ok.injEq] at hcandEval
              subst hcandEval
              subst hroute
              subst hstate
              have hvCopy := hv
              unfold verifyCandidateRoute at hvCopy
              simp only [hdup] at hvCopy
              by_cases hempty : cand.steps.isEmpty = true
              · simp [hempty] at hvCopy
              · by_cases hpath : (cand.reachabilityWitness.path != cand.steps.map stepTransitionId) = true
                · simp [hempty, hpath] at hvCopy
                · simp only [hempty, Bool.false_eq_true, ↓reduceIte, hpath] at hvCopy
                  cases hvs : verifyStepsAux registrations availabilities demand expectations
                    ((sortAvailableInputs demand.availableInputs).map fun inp => inputTarget inp.role inp.tokenIdentity) [] cand.steps with
                  | error _ => simp [hvs] at hvCopy
                  | ok admSteps =>
                    simp only [hvs] at hvCopy
                    cases hri : buildRouteSolverInput registrations demand context.domainBound cand with
                    | none => simp [hri] at hvCopy
                    | some rInput =>
                      simp only [hri] at hvCopy
                      cases hwr : verifyReachabilityWitness rInput cand.reachabilityWitness with
                      | error _ => simp [hwr] at hvCopy
                      | ok chk =>
                        simp only [hwr, Except.ok.injEq] at hvCopy
                        subst hvCopy
                        have hmapSteps := resolveStepCosts_steps_map hc
                        dsimp only at hmapSteps
                        obtain ⟨hvsMap, hAllAdm, hNoDead⟩ := verifyStepsAux_sound hvs
                        have hstepEq : selSteps.map SelectedStep.step = cand.steps := by
                          have h1 : selSteps.map SelectedStep.step = admSteps.map AdmittedCandidateStep.step := by
                            rw [← hmapSteps, List.map_map]; rfl
                          exact h1.trans hvsMap
                        refine ⟨cand, { steps := admSteps, routeInput := rInput, reachabilityWitness := cand.reachabilityWitness, checkedReachability := chk },
                          hcandMem, hv, rfl, rfl, hstepEq, ?_, hwr, ?_, hdyn, rfl, ?_⟩
                        · intro pre step tl hsplit hne
                          rw [hstepEq] at hsplit
                          exact hNoDead pre step tl hsplit hne
                        · intro s hs
                          dsimp only at hs
                          have hmemAdm : ({ step := s.step, admittedCertificate := s.admittedCertificate } : AdmittedCandidateStep) ∈ admSteps := by
                            rw [← hmapSteps]
                            exact List.mem_map.mpr ⟨s, hs, rfl⟩
                          exact hAllAdm _ hmemAdm
                        · intro other ev hotherMem hotherEval
                          have hevAdmitted : ev ∈ admitted := by
                            refine List.mem_filterMap.mpr ⟨.ok ev, ?_, rfl⟩
                            rw [← hotherEval]
                            exact List.mem_map.mpr ⟨other, hotherMem, rfl⟩
                          obtain ⟨ev', hev'Unique, hev'Key⟩ := (dedupEvaluatedByKey_mem_iff admitted ev.key).mpr ⟨ev, hevAdmitted, rfl⟩
                          have hle := hwMinUnique ev' hev'Unique
                          rw [hev'Key] at hle
                          exact hle

theorem selectAdmittedRoute_residual_preserves_state
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (inspection : CandidateInspection)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext)
    (nextState : DynamicAdmissionState)
    (res : RouteResidual)
    (h : selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context =
      (nextState, .residual res)) :
    nextState = initialState := by
  unfold selectAdmittedRoute at h
  cases hdup : firstDuplicateInputRole demand with
  | some _ =>
    simp only [hdup, Prod.mk.injEq] at h
    exact h.1.symm
  | none =>
    simp only [hdup] at h
    let eval := evaluateCandidate registrations availabilities demand expectations costInputs initialState context
    let ext : Except CandidateResidual EvaluatedCandidate → Option EvaluatedCandidate :=
      fun r => match r with | .ok c => some c | .error _ => none
    let uniqueAdmitted := dedupEvaluatedByKey ((inspection.candidates.map eval).filterMap ext)
    change (match pickBestCandidate uniqueAdmitted with
      | some winner => _
      | none => _) = (nextState, RouteSelectionOutcome.residual res) at h
    cases hbest : pickBestCandidate uniqueAdmitted with
    | some _ => simp [hbest] at h
    | none =>
      simp only [hbest, Prod.mk.injEq] at h
      exact h.1.symm

theorem selectAdmittedRoute_rejects_forged_witness
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (inspection : CandidateInspection)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext) :
    (∀ (nextState : DynamicAdmissionState) (route : SelectedRoute) (forged : CandidateRoute),
      selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context = (nextState, .selected route) →
      (verifyCandidateRoute registrations availabilities demand expectations context.domainBound forged).isOk = false →
      route.steps.map SelectedStep.step ≠ forged.steps ∨ route.reachabilityWitness ≠ forged.reachabilityWitness) ∧
    ((∀ c ∈ inspection.candidates,
        (verifyCandidateRoute registrations availabilities demand expectations context.domainBound c).isOk = false) →
      ∃ res, selectAdmittedRoute registrations availabilities demand expectations costInputs inspection initialState context =
        (initialState, .residual res)) := by
  constructor
  · intro nextState route forged hsel hbad
    obtain ⟨cand, verified, _, hv, hw, _, hst, _, _, _, _, _, _⟩ :=
      selectAdmittedRoute_selected_valid registrations availabilities demand expectations costInputs inspection initialState context nextState route hsel
    by_cases h1 : route.steps.map SelectedStep.step = forged.steps
    · by_cases h2 : route.reachabilityWitness = forged.reachabilityWitness
      · have hceq : cand = forged := by
          cases cand; cases forged
          dsimp only at h1 h2 hw hst
          congr
          · exact hst.symm.trans h1
          · exact hw.symm.trans h2
        subst hceq
        rw [hv] at hbad
        simp [Except.isOk, Except.toBool] at hbad
      · exact Or.inr h2
    · exact Or.inl h1
  · intro hallBad
    unfold selectAdmittedRoute
    cases hdup : firstDuplicateInputRole demand with
    | some role =>
      exact ⟨_, rfl⟩
    | none =>
      have hnone :
          ((inspection.candidates.map (evaluateCandidate registrations availabilities demand expectations costInputs initialState context)).filterMap
            (fun r => match r with | .ok c => some c | .error _ => none)) = [] := by
        cases hlist : ((inspection.candidates.map (evaluateCandidate registrations availabilities demand expectations costInputs initialState context)).filterMap
            (fun r => match r with | .ok c => some c | .error _ => none)) with
        | nil => rfl
        | cons x xs =>
          have hmem : x ∈ ((inspection.candidates.map (evaluateCandidate registrations availabilities demand expectations costInputs initialState context)).filterMap
            (fun r => match r with | .ok c => some c | .error _ => none)) := by
            rw [hlist]; exact List.mem_cons_self
          rcases List.mem_filterMap.mp hmem with ⟨r, hrMem, hrOk⟩
          rcases List.mem_map.mp hrMem with ⟨c, hcMem, hcEval⟩
          have hcBad := hallBad c hcMem
          unfold evaluateCandidate at hcEval
          cases hv : verifyCandidateRoute registrations availabilities demand expectations context.domainBound c with
          | ok _ => rw [hv] at hcBad; simp [Except.isOk, Except.toBool] at hcBad
          | error _ =>
            simp only [hv] at hcEval
            rw [← hcEval] at hrOk
            simp at hrOk
      simp only [hnone, dedupEvaluatedByKey, pickBestCandidate]
      exact ⟨_, rfl⟩

theorem selectAdmittedRoute_rejects_invalid_certificate
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (inspection : CandidateInspection)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext) :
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
        (initialState, .residual res)) := by
  constructor
  · intro nextState route hsel s hs
    obtain ⟨_, _, _, _, _, _, _, _, _, hall, _, _, _⟩ :=
      selectAdmittedRoute_selected_valid registrations availabilities demand expectations costInputs inspection initialState context nextState route hsel
    obtain ⟨reg, exp, hreg, _, _, hexp, hadm⟩ := hall s hs
    exact ⟨reg, exp, hreg, hexp, hadm⟩
  · intro hallBad
    have hallVerBad : ∀ c ∈ inspection.candidates,
        (verifyCandidateRoute registrations availabilities demand expectations context.domainBound c).isOk = false := by
      intro c hc
      cases hv : verifyCandidateRoute registrations availabilities demand expectations context.domainBound c with
      | error _ => rfl
      | ok verified =>
        obtain ⟨step, hstepMem, hstepBad⟩ := hallBad c hc
        have hvCopy := hv
        unfold verifyCandidateRoute at hvCopy
        cases hdup : firstDuplicateInputRole demand with
        | some _ => simp [hdup] at hvCopy
        | none =>
          simp only [hdup] at hvCopy
          by_cases hempty : c.steps.isEmpty = true
          · simp [hempty] at hvCopy
          · by_cases hpath : (c.reachabilityWitness.path != c.steps.map stepTransitionId) = true
            · simp [hempty, hpath] at hvCopy
            · simp only [hempty, Bool.false_eq_true, ↓reduceIte, hpath] at hvCopy
              cases hvs : verifyStepsAux registrations availabilities demand expectations
                ((sortAvailableInputs demand.availableInputs).map fun inp => inputTarget inp.role inp.tokenIdentity) [] c.steps with
              | error _ => simp [hvs] at hvCopy
              | ok admSteps =>
                obtain ⟨hmap, hAllAdm, _⟩ := verifyStepsAux_sound hvs
                rw [← hmap] at hstepMem
                rcases List.mem_map.mp hstepMem with ⟨admStep, hadmStepMem, hadmStepEq⟩
                obtain ⟨reg, exp, hreg, _, _, hexp, hadmOk⟩ := hAllAdm admStep hadmStepMem
                rw [hadmStepEq] at hreg
                have hbad := hstepBad reg exp hreg hexp
                rw [hadmOk] at hbad
                simp [Except.isOk, Except.toBool] at hbad
    exact (selectAdmittedRoute_rejects_forged_witness registrations availabilities demand expectations costInputs inspection initialState context).2 hallVerBad

private theorem lookupUnique_perm {xs ys : List α} (hperm : xs.Perm ys) (pred : α → Bool) :
    lookupUnique xs pred = lookupUnique ys pred := by
  unfold lookupUnique
  have hf : (xs.filter pred).Perm (ys.filter pred) := hperm.filter pred
  cases hfx : xs.filter pred with
  | nil =>
    rw [hfx] at hf
    have hfy := List.Perm.nil_eq hf
    rw [← hfy]
  | cons a rest =>
    cases rest with
    | nil =>
      rw [hfx] at hf
      have hfy := List.Perm.singleton_eq hf
      rw [← hfy]
    | cons b rest2 =>
      rw [hfx] at hf
      have hlen := hf.length_eq
      cases hfy : ys.filter pred with
      | nil => rw [hfy] at hlen; simp at hlen
      | cons c r =>
        cases r with
        | nil => rw [hfy] at hlen; simp at hlen
        | cons d r2 => rfl

private theorem buildRouteSolverInput_perm
    {regs1 regs2 : List ProviderRegistration} (hperm : regs1.Perm regs2)
    (demand : RouteDemand) (domainBound : DomainBound) (candidate : CandidateRoute) :
    buildRouteSolverInput regs1 demand domainBound candidate =
      buildRouteSolverInput regs2 demand domainBound candidate := by
  unfold buildRouteSolverInput
  cases candidate.steps.reverse with
  | nil => rfl
  | cons _ _ =>
    have hfun : (fun step : CandidateStep =>
        match lookupUniqueRegistration regs1 step.registrationId with
        | .unique reg => lowerStep step reg
        | _ => none) =
      (fun step : CandidateStep =>
        match lookupUniqueRegistration regs2 step.registrationId with
        | .unique reg => lowerStep step reg
        | _ => none) := by
      funext step
      simp only [lookupUniqueRegistration, lookupUnique_perm hperm]
    simp only [hfun]

private theorem verifyStepRegistrationCommon_perm
    {regs1 regs2 : List ProviderRegistration} (hperm : regs1.Perm regs2)
    (availabilities : List ProviderAvailabilityEntry) (demand : RouteDemand) (regId : String) :
    verifyStepRegistrationCommon regs1 availabilities demand regId =
      verifyStepRegistrationCommon regs2 availabilities demand regId := by
  unfold verifyStepRegistrationCommon
  simp only [lookupUniqueRegistration, lookupUnique_perm hperm]

private theorem verifyStepsAux_perm
    {regs1 regs2 : List ProviderRegistration} (hperm : regs1.Perm regs2)
    (availabilities : List ProviderAvailabilityEntry) (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (knownTargets : List String) (projectionHistory : List (String × List String))
    (steps : List CandidateStep) :
    verifyStepsAux regs1 availabilities demand expectations knownTargets projectionHistory steps =
      verifyStepsAux regs2 availabilities demand expectations knownTargets projectionHistory steps := by
  induction steps generalizing knownTargets projectionHistory with
  | nil => rfl
  | cons head tail ih =>
    cases tail with
    | nil =>
      unfold verifyStepsAux
      simp only [verifyStepRegistrationCommon_perm hperm]
    | cons t2 rest2 =>
      unfold verifyStepsAux
      simp only [verifyStepRegistrationCommon_perm hperm]
      cases verifyStepRegistrationCommon regs2 availabilities demand head.registrationId with
      | error _ => rfl
      | ok reg =>
        simp only [ih]

private theorem verifyCandidateRoute_perm
    {regs1 regs2 : List ProviderRegistration} (hperm : regs1.Perm regs2)
    (availabilities : List ProviderAvailabilityEntry) (demand : RouteDemand)
    (expectations : List CertificateExpectation) (domainBound : DomainBound) (cand : CandidateRoute) :
    verifyCandidateRoute regs1 availabilities demand expectations domainBound cand =
      verifyCandidateRoute regs2 availabilities demand expectations domainBound cand := by
  unfold verifyCandidateRoute
  simp only [verifyStepsAux_perm hperm, buildRouteSolverInput_perm hperm]

private theorem evaluateCandidate_perm
    {regs1 regs2 : List ProviderRegistration} (hperm : regs1.Perm regs2)
    (availabilities : List ProviderAvailabilityEntry) (demand : RouteDemand)
    (expectations : List CertificateExpectation) (costInputs : List ProviderCostEntry)
    (initialState : DynamicAdmissionState) (context : RouteSelectionContext) (cand : CandidateRoute) :
    evaluateCandidate regs1 availabilities demand expectations costInputs initialState context cand =
      evaluateCandidate regs2 availabilities demand expectations costInputs initialState context cand := by
  unfold evaluateCandidate
  simp only [verifyCandidateRoute_perm hperm]

theorem selectAdmittedRoute_registration_permutation_invariant
    {regs1 regs2 : List ProviderRegistration} (hperm : regs1.Perm regs2)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (inspection : CandidateInspection)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext) :
    selectAdmittedRoute regs1 availabilities demand expectations costInputs inspection initialState context =
      selectAdmittedRoute regs2 availabilities demand expectations costInputs inspection initialState context := by
  unfold selectAdmittedRoute
  have hfun :
      evaluateCandidate regs1 availabilities demand expectations costInputs initialState context =
        evaluateCandidate regs2 availabilities demand expectations costInputs initialState context := by
    funext cand
    exact evaluateCandidate_perm hperm availabilities demand expectations costInputs initialState context cand
  simp only [hfun]

private def parseDigitsAcc (acc : Nat) : List Char → Nat
  | [] => acc
  | c :: rest => parseDigitsAcc (acc * 10 + (c.toNat - '0'.toNat)) rest

private theorem digitChar_sub_zero (d : Nat) (hd : d < 10) :
    (Nat.digitChar d).toNat - '0'.toNat = d := by
  match d with
  | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 => decide
  | n + 10 => omega

private theorem digitChar_bytes_lt_58 (d : Nat) (hd : d < 10) :
    ∀ b ∈ (String.singleton (Nat.digitChar d)).toByteArray.data.toList, b.toNat < 58 := by
  have helper : ∀ (s : List UInt8) (v : UInt8), s = [v] → v.toNat < 58 → ∀ b ∈ s, b.toNat < 58 := by
    intro s v hs hv b hb
    rw [hs] at hb
    have : b = v := by simpa using hb
    subst this
    exact hv
  match d with
  | 0 => exact helper _ 48 (by decide) (by decide)
  | 1 => exact helper _ 49 (by decide) (by decide)
  | 2 => exact helper _ 50 (by decide) (by decide)
  | 3 => exact helper _ 51 (by decide) (by decide)
  | 4 => exact helper _ 52 (by decide) (by decide)
  | 5 => exact helper _ 53 (by decide) (by decide)
  | 6 => exact helper _ 54 (by decide) (by decide)
  | 7 => exact helper _ 55 (by decide) (by decide)
  | 8 => exact helper _ 56 (by decide) (by decide)
  | 9 => exact helper _ 57 (by decide) (by decide)
  | n + 10 => omega

private theorem parseDigitsAcc_toDigitsCore :
    ∀ (fuel n : Nat) (acc : List Char), n < fuel →
      parseDigitsAcc 0 (Nat.toDigitsCore 10 fuel n acc) = parseDigitsAcc n acc
  | 0, _, _, h => by omega
  | fuel + 1, n, acc, h => by
    rw [Nat.toDigitsCore]
    by_cases hdiv : n / 10 = 0
    · simp only [hdiv, ↓reduceIte]
      have hmod : n % 10 = n := by omega
      have hlt : n % 10 < 10 := by omega
      change parseDigitsAcc (0 * 10 + ((Nat.digitChar (n % 10)).toNat - '0'.toNat)) acc = parseDigitsAcc n acc
      rw [digitChar_sub_zero _ hlt, hmod, Nat.zero_mul, Nat.zero_add]
    · simp only [hdiv, ↓reduceIte]
      have hltFuel : n / 10 < fuel := by omega
      rw [parseDigitsAcc_toDigitsCore fuel (n / 10) (Nat.digitChar (n % 10) :: acc) hltFuel]
      have hlt : n % 10 < 10 := by omega
      change parseDigitsAcc (n / 10 * 10 + ((Nat.digitChar (n % 10)).toNat - '0'.toNat)) acc = parseDigitsAcc n acc
      rw [digitChar_sub_zero _ hlt]
      have heq : n / 10 * 10 + n % 10 = n := by omega
      rw [heq]

private theorem toDigitsCore_isDigitChar :
    ∀ (fuel n : Nat) (acc : List Char), (∀ c ∈ acc, ∃ d < 10, c = Nat.digitChar d) →
      ∀ c ∈ Nat.toDigitsCore 10 fuel n acc, ∃ d < 10, c = Nat.digitChar d
  | 0, _, acc, hacc, c, hc => by
    rw [Nat.toDigitsCore] at hc
    exact hacc c hc
  | fuel + 1, n, acc, hacc, c, hc => by
    rw [Nat.toDigitsCore] at hc
    by_cases hdiv : n / 10 = 0
    · simp only [hdiv, ↓reduceIte] at hc
      rcases List.mem_cons.mp hc with rfl | hmem
      · exact ⟨n % 10, by omega, rfl⟩
      · exact hacc c hmem
    · simp only [hdiv, ↓reduceIte] at hc
      refine toDigitsCore_isDigitChar fuel (n / 10) (Nat.digitChar (n % 10) :: acc) ?_ c hc
      intro x hx
      rcases List.mem_cons.mp hx with rfl | hmem
      · exact ⟨n % 10, by omega, rfl⟩
      · exact hacc x hmem

private theorem nat_toString_injective {a b : Nat} (h : toString a = toString b) : a = b := by
  have hl : (Nat.toDigits 10 a) = (Nat.toDigits 10 b) := by
    have h1 : (Nat.repr a).toList = (Nat.repr b).toList := congrArg String.toList h
    simpa [Nat.repr, String.toList_ofList] using h1
  have ha : parseDigitsAcc 0 (Nat.toDigits 10 a) = a :=
    parseDigitsAcc_toDigitsCore (a + 1) a [] (Nat.lt_succ_self a)
  have hb : parseDigitsAcc 0 (Nat.toDigits 10 b) = b :=
    parseDigitsAcc_toDigitsCore (b + 1) b [] (Nat.lt_succ_self b)
  rw [← ha, ← hb, hl]

private theorem list_split_at_delim {α : Type} [DecidableEq α] (delim : α) :
    ∀ {p q r s : List α},
      (∀ x ∈ p, x ≠ delim) → (∀ x ∈ r, x ≠ delim) →
      p ++ delim :: q = r ++ delim :: s → p = r ∧ q = s
  | [], q, [], s, _, _, h => ⟨rfl, (List.cons.inj h).2⟩
  | [], _, c :: _, _, _, hr, h =>
    absurd (List.cons.inj h).1.symm (hr c List.mem_cons_self)
  | c :: _, _, [], _, hp, _, h =>
    absurd (List.cons.inj h).1 (hp c List.mem_cons_self)
  | c :: ps, q, d :: rs, s, hp, hr, h => by
    obtain ⟨hcd, htail⟩ := List.cons.inj h
    subst hcd
    have ⟨hpr, hqs⟩ := list_split_at_delim delim
      (fun x hx => hp x (List.mem_cons_of_mem c hx))
      (fun x hx => hr x (List.mem_cons_of_mem c hx))
      htail
    exact ⟨congrArg (List.cons c) hpr, hqs⟩

private theorem str_bytes_append (a b : String) :
    (a ++ b).toByteArray.data.toList = a.toByteArray.data.toList ++ b.toByteArray.data.toList := by
  rw [String.toByteArray_append, ByteArray.data_append, Array.toList_append]

private theorem str_bytes_inj {a b : String}
    (h : a.toByteArray.data.toList = b.toByteArray.data.toList) : a = b := by
  apply String.toByteArray_inj.mp
  cases hba : a.toByteArray with
  | mk da =>
    cases hbb : b.toByteArray with
    | mk db =>
      rw [hba, hbb] at h
      congr
      exact Array.ext' h

private theorem str_bytes_lt_58_of_digitChars {cs : List Char}
    (h : ∀ c ∈ cs, ∃ d < 10, c = Nat.digitChar d) :
    ∀ b ∈ (String.ofList cs).toByteArray.data.toList, b.toNat < 58 := by
  induction cs with
  | nil =>
    intro b hb
    have : (String.ofList []).toByteArray.data.toList = [] := by decide
    rw [this] at hb
    cases hb
  | cons c rest ih =>
    have hpush : String.ofList (c :: rest) = String.singleton c ++ String.ofList rest := by
      apply String.toList_inj.mp
      simp [String.toList_append, String.toList_ofList]
    rw [hpush, str_bytes_append]
    intro b hb
    rcases List.mem_append.mp hb with hb1 | hb2
    · obtain ⟨d, hd, rfl⟩ := h c List.mem_cons_self
      exact digitChar_bytes_lt_58 d hd b hb1
    · exact ih (fun x hx => h x (List.mem_cons_of_mem c hx)) b hb2

private theorem nat_toString_bytes_lt_58 (n : Nat) :
    ∀ b ∈ (toString n).toByteArray.data.toList, b.toNat < 58 := by
  change ∀ b ∈ (String.ofList (Nat.toDigits 10 n)).toByteArray.data.toList, b.toNat < 58
  apply str_bytes_lt_58_of_digitChars
  exact toDigitsCore_isDigitChar (n + 1) n [] (fun _ h => by cases h)

private theorem encodeStr_prefix_inj {a b r1 r2 : String}
    (h : encodeStr a ++ r1 = encodeStr b ++ r2) : a = b ∧ r1 = r2 := by
  have hb := congrArg (fun s => s.toByteArray.data.toList) h
  have hcolon : (":" : String).toByteArray.data.toList = [58] := by decide
  have hsemi : (";" : String).toByteArray.data.toList = [59] := by decide
  have hstr : ∀ s r : String,
      (encodeStr s ++ r).toByteArray.data.toList =
        (toString s.toUTF8.size).toByteArray.data.toList ++
        (58 :: (s.toByteArray.data.toList ++ (59 :: r.toByteArray.data.toList))) := by
    intro s r
    have hdef : encodeStr s = toString s.toUTF8.size ++ ":" ++ s ++ ";" := rfl
    rw [hdef, str_bytes_append, str_bytes_append, str_bytes_append, str_bytes_append, hcolon, hsemi]
    simp [List.append_assoc]
  rw [hstr a r1, hstr b r2] at hb
  have hno58 : ∀ n : Nat, ∀ x ∈ (toString n).toByteArray.data.toList, x ≠ 58 := by
    intro n x hx heq
    subst heq
    have hlt := nat_toString_bytes_lt_58 n 58 hx
    have h58 : (58 : UInt8).toNat = 58 := by decide
    omega
  obtain ⟨hlenBytes, hrest⟩ := list_split_at_delim (58 : UInt8)
    (hno58 a.toUTF8.size) (hno58 b.toUTF8.size) hb
  have hlenStr : toString a.toUTF8.size = toString b.toUTF8.size := str_bytes_inj hlenBytes
  have hlenEq : a.toByteArray.data.toList.length = b.toByteArray.data.toList.length := by
    have hn : a.toUTF8.size = b.toUTF8.size := nat_toString_injective hlenStr
    change a.toByteArray.data.size = b.toByteArray.data.size at hn
    simpa [Array.length_toList] using hn
  obtain ⟨haBytes, htail⟩ := List.append_inj hrest hlenEq
  have hrBytes : r1.toByteArray.data.toList = r2.toByteArray.data.toList := (List.cons.inj htail).2
  exact ⟨str_bytes_inj haBytes, str_bytes_inj hrBytes⟩

private theorem encodeOptStr_prefix_inj {a b : Option String} {r1 r2 : String}
    (h : encodeOptStr a ++ r1 = encodeOptStr b ++ r2) : a = b ∧ r1 = r2 := by
  cases a with
  | none =>
    cases b with
    | none =>
      have hl := congrArg String.toList h
      simp only [encodeOptStr, String.toList_append] at hl
      have hr : r1.toList = r2.toList := List.append_cancel_left hl
      exact ⟨rfl, String.toList_inj.mp hr⟩
    | some sb =>
      have hl := congrArg String.toList h
      simp [encodeOptStr, String.toList_append] at hl
  | some sa =>
    cases b with
    | none =>
      have hl := congrArg String.toList h
      simp [encodeOptStr, String.toList_append] at hl
    | some sb =>
      have hl := congrArg String.toList h
      simp only [encodeOptStr, String.toList_append, List.append_assoc] at hl
      have hmid : (encodeStr sa ++ r1).toList = (encodeStr sb ++ r2).toList := by
        simpa [String.toList_append] using List.append_cancel_left hl
      obtain ⟨hs, hr⟩ := encodeStr_prefix_inj (String.toList_inj.mp hmid)
      exact ⟨congrArg some hs, hr⟩

private theorem encodePair_prefix_inj {a b : String × String} {r1 r2 : String}
    (h : encodePair a ++ r1 = encodePair b ++ r2) : a = b ∧ r1 = r2 := by
  have hl := congrArg String.toList h
  simp only [encodePair, String.toList_append, List.append_assoc] at hl
  have h1 : (encodeStr a.1 ++ (encodeStr a.2 ++ (")" ++ r1))).toList =
      (encodeStr b.1 ++ (encodeStr b.2 ++ (")" ++ r2))).toList := by
    simpa [String.toList_append, List.append_assoc] using List.append_cancel_left hl
  obtain ⟨h1eq, hr1⟩ := encodeStr_prefix_inj (String.toList_inj.mp h1)
  obtain ⟨h2eq, hr2⟩ := encodeStr_prefix_inj hr1
  have hr2l := congrArg String.toList hr2
  simp only [String.toList_append] at hr2l
  have hr := String.toList_inj.mp (List.append_cancel_left hr2l)
  cases a; cases b
  simp only at h1eq h2eq
  subst h1eq; subst h2eq
  exact ⟨rfl, hr⟩

private theorem string_join_prefix_inj {α : Type} {f : α → String}
    (hf : ∀ {x y r1 r2}, f x ++ r1 = f y ++ r2 → x = y ∧ r1 = r2) :
    ∀ {xs ys : List α} {r1 r2 : String},
      xs.length = ys.length →
      String.join (xs.map f) ++ r1 = String.join (ys.map f) ++ r2 →
      xs = ys ∧ r1 = r2
  | [], [], _, _, _, h => by
    simpa [String.join] using h
  | x :: xs, y :: ys, r1, r2, hlen, h => by
    have h1 : f x ++ (String.join (xs.map f) ++ r1) = f y ++ (String.join (ys.map f) ++ r2) := by
      have hjoin : ∀ (s : String) (ss : List String), String.join (s :: ss) = s ++ String.join ss := by
        intro s ss
        simp [String.join, List.foldl]
        have hfold : ∀ (acc : String) (ts : List String),
            List.foldl (fun a b => a ++ b) acc ts = acc ++ List.foldl (fun a b => a ++ b) "" ts := by
          intro acc ts
          induction ts generalizing acc with
          | nil => simp
          | cons t ts' ih =>
            simp only [List.foldl, String.empty_append]
            rw [ih (acc ++ t), ih t, String.append_assoc]
        simpa [String.empty_append] using hfold s ss
      simpa [List.map_cons, hjoin, String.append_assoc] using h
    obtain ⟨hxy, hrest⟩ := hf h1
    have hlen' : xs.length = ys.length := by simpa using hlen
    obtain ⟨hxs, hr⟩ := string_join_prefix_inj hf hlen' hrest
    exact ⟨by subst hxy; subst hxs; rfl, hr⟩

private theorem encodeList_inj {α : Type} {f : α → String}
    (hf : ∀ {x y r1 r2}, f x ++ r1 = f y ++ r2 → x = y ∧ r1 = r2)
    {xs ys : List α} (h : encodeList f xs = encodeList f ys) : xs = ys := by
  have hb := congrArg (fun s => s.toByteArray.data.toList) h
  have hL : ("L" : String).toByteArray.data.toList = [76] := by decide
  have hLB : ("[" : String).toByteArray.data.toList = [91] := by decide
  have hdef : ∀ zs : List α,
      (encodeList f zs).toByteArray.data.toList =
        76 :: ((toString zs.length).toByteArray.data.toList ++
          (91 :: (String.join (zs.map f) ++ "]").toByteArray.data.toList)) := by
    intro zs
    have he : encodeList f zs = "L" ++ toString zs.length ++ "[" ++ (String.join (zs.map f) ++ "]") := by
      simp [encodeList, String.append_assoc]
    rw [he, str_bytes_append, str_bytes_append, str_bytes_append, hL, hLB]
    simp [List.append_assoc]
  rw [hdef xs, hdef ys] at hb
  have htail := (List.cons.inj hb).2
  have hno91 : ∀ n : Nat, ∀ x ∈ (toString n).toByteArray.data.toList, x ≠ 91 := by
    intro n x hx heq
    subst heq
    have hlt := nat_toString_bytes_lt_58 n 91 hx
    have h91 : (91 : UInt8).toNat = 91 := by decide
    omega
  obtain ⟨hlenBytes, hbodyBytes⟩ := list_split_at_delim (91 : UInt8)
    (hno91 xs.length) (hno91 ys.length) htail
  have hlenEq : xs.length = ys.length := nat_toString_injective (str_bytes_inj hlenBytes)
  have hbody : String.join (xs.map f) ++ "]" = String.join (ys.map f) ++ "]" :=
    str_bytes_inj hbodyBytes
  exact (string_join_prefix_inj hf hlenEq hbody).1

private theorem stepTransitionId_injective {s1 s2 : CandidateStep}
    (h : stepTransitionId s1 = stepTransitionId s2) : s1 = s2 := by
  have hl := congrArg String.toList h
  simp only [stepTransitionId, String.toList_append, List.append_assoc] at hl
  have h1 : (encodeStr s1.registrationId ++ (encodeOptStr s1.targetRole ++ encodeList encodePair s1.inputSources)).toList =
      (encodeStr s2.registrationId ++ (encodeOptStr s2.targetRole ++ encodeList encodePair s2.inputSources)).toList := by
    simpa [String.toList_append, List.append_assoc] using List.append_cancel_left hl
  obtain ⟨hreg, hr1⟩ := encodeStr_prefix_inj (String.toList_inj.mp h1)
  obtain ⟨hrole, hr2⟩ := encodeOptStr_prefix_inj hr1
  have hsrcs : s1.inputSources = s2.inputSources := encodeList_inj encodePair_prefix_inj hr2
  cases s1; cases s2
  simp only at hreg hrole hsrcs
  subst hreg; subst hrole; subst hsrcs
  rfl

private theorem list_map_inj {α β : Type} {f : α → β} (hf : ∀ {x y}, f x = f y → x = y) :
    ∀ {xs ys : List α}, xs.map f = ys.map f → xs = ys
  | [], [], _ => rfl
  | x :: xs, y :: ys, h => by
    have hxy := List.cons.inj h
    have hhead : x = y := hf hxy.1
    subst hhead
    exact congrArg (List.cons x) (list_map_inj hf hxy.2)

private theorem reachabilityWitness_ext {w1 w2 : ReachabilityWitness}
    (h1 : w1.path = w2.path) (h2 : w1.finalMarking = w2.finalMarking) : w1 = w2 := by
  cases w1; cases w2; simp_all

private theorem buildRouteSolverInput_steps_eq
    (registrations : List ProviderRegistration) (demand : RouteDemand) (domainBound : DomainBound)
    {c1 c2 : CandidateRoute} (hsteps : c1.steps = c2.steps) :
    buildRouteSolverInput registrations demand domainBound c1 =
      buildRouteSolverInput registrations demand domainBound c2 := by
  unfold buildRouteSolverInput
  rw [hsteps]

private theorem stepTransitionId_injective_witness
    {registrations : List ProviderRegistration}
    {availabilities : List ProviderAvailabilityEntry}
    {demand : RouteDemand}
    {expectations : List CertificateExpectation}
    {domainBound : DomainBound}
    {c1 c2 : CandidateRoute}
    {v1 v2 : VerifiedCandidateRoute}
    (h1 : verifyCandidateRoute registrations availabilities demand expectations domainBound c1 = .ok v1)
    (h2 : verifyCandidateRoute registrations availabilities demand expectations domainBound c2 = .ok v2)
    (hpath : v1.reachabilityWitness.path = v2.reachabilityWitness.path) :
    v1.reachabilityWitness = v2.reachabilityWitness ∧
    v1.steps.map AdmittedCandidateStep.step = v2.steps.map AdmittedCandidateStep.step := by
  have hv1 := h1; have hv2 := h2
  unfold verifyCandidateRoute at hv1 hv2
  cases hdup : firstDuplicateInputRole demand with
  | some _ => simp [hdup] at hv1
  | none =>
    simp only [hdup] at hv1 hv2
    by_cases he1 : c1.steps.isEmpty = true
    · simp [he1] at hv1
    · by_cases hp1 : (c1.reachabilityWitness.path != c1.steps.map stepTransitionId) = true
      · simp [he1, hp1] at hv1
      · by_cases he2 : c2.steps.isEmpty = true
        · simp [he2] at hv2
        · by_cases hp2 : (c2.reachabilityWitness.path != c2.steps.map stepTransitionId) = true
          · simp [he2, hp2] at hv2
          · simp only [he1, he2, hp1, hp2, Bool.false_eq_true, ↓reduceIte] at hv1 hv2
            cases hvs1 : verifyStepsAux registrations availabilities demand expectations
              ((sortAvailableInputs demand.availableInputs).map fun inp => inputTarget inp.role inp.tokenIdentity) [] c1.steps with
            | error _ => simp [hvs1] at hv1
            | ok adm1 =>
              cases hvs2 : verifyStepsAux registrations availabilities demand expectations
                ((sortAvailableInputs demand.availableInputs).map fun inp => inputTarget inp.role inp.tokenIdentity) [] c2.steps with
              | error _ => simp [hvs2] at hv2
              | ok adm2 =>
                simp only [hvs1] at hv1; simp only [hvs2] at hv2
                cases hri1 : buildRouteSolverInput registrations demand domainBound c1 with
                | none => simp [hri1] at hv1
                | some ri1 =>
                  cases hri2 : buildRouteSolverInput registrations demand domainBound c2 with
                  | none => simp [hri2] at hv2
                  | some ri2 =>
                    simp only [hri1] at hv1; simp only [hri2] at hv2
                    cases hwr1 : verifyReachabilityWitness ri1 c1.reachabilityWitness with
                    | error _ => simp [hwr1] at hv1
                    | ok chk1 =>
                      cases hwr2 : verifyReachabilityWitness ri2 c2.reachabilityWitness with
                      | error _ => simp [hwr2] at hv2
                      | ok chk2 =>
                        simp only [hwr1, Except.ok.injEq] at hv1
                        simp only [hwr2, Except.ok.injEq] at hv2
                        subst hv1; subst hv2
                        have hsteps1 : c1.reachabilityWitness.path = c1.steps.map stepTransitionId := by
                          simpa [bne_iff_ne] using hp1
                        have hsteps2 : c2.reachabilityWitness.path = c2.steps.map stepTransitionId := by
                          simpa [bne_iff_ne] using hp2
                        have hmapEq : c1.steps.map stepTransitionId = c2.steps.map stepTransitionId :=
                          hsteps1.symm.trans (hpath.trans hsteps2)
                        have hcstepsEq : c1.steps = c2.steps := list_map_inj stepTransitionId_injective hmapEq
                        have hriEq : ri1 = ri2 := by
                          have hbeq := buildRouteSolverInput_steps_eq registrations demand domainBound hcstepsEq
                          rw [hri1, hri2] at hbeq
                          exact Option.some.inj hbeq
                        subst hriEq
                        have hrep1 := chk1.replay
                        have hrep2 := chk2.replay
                        rw [hpath] at hrep1
                        rw [hrep1] at hrep2
                        have hfm : c1.reachabilityWitness.finalMarking = c2.reachabilityWitness.finalMarking :=
                          Option.some.inj hrep2
                        have hwEq : c1.reachabilityWitness = c2.reachabilityWitness :=
                          reachabilityWitness_ext hpath hfm
                        obtain ⟨hm1, _, _⟩ := verifyStepsAux_sound hvs1
                        obtain ⟨hm2, _, _⟩ := verifyStepsAux_sound hvs2
                        exact ⟨hwEq, hm1.trans (hcstepsEq.trans hm2.symm)⟩

theorem selectAdmittedRoute_candidate_permutation_invariant
    (registrations : List ProviderRegistration)
    (availabilities : List ProviderAvailabilityEntry)
    (demand : RouteDemand)
    (expectations : List CertificateExpectation)
    (costInputs : List ProviderCostEntry)
    (status : InspectionStatus)
    (residuals1 residuals2 : List CandidateResidual)
    {cands1 cands2 : List CandidateRoute}
    (hperm : cands1.Perm cands2)
    (initialState : DynamicAdmissionState)
    (context : RouteSelectionContext) :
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
    | _, _ => False := by
  unfold selectAdmittedRoute
  cases hdup : firstDuplicateInputRole demand with
  | some _ => exact ⟨rfl, rfl⟩
  | none =>
    dsimp only
    let eval := evaluateCandidate registrations availabilities demand expectations costInputs initialState context
    let ext : Except CandidateResidual EvaluatedCandidate → Option EvaluatedCandidate :=
      fun r => match r with | .ok c => some c | .error _ => none
    let adm1 := (cands1.map eval).filterMap ext
    let adm2 := (cands2.map eval).filterMap ext
    have hpermAdm : adm1.Perm adm2 := (hperm.map eval).filterMap ext
    let u1 := dedupEvaluatedByKey adm1
    let u2 := dedupEvaluatedByKey adm2
    change match
      ((match pickBestCandidate u1 with | some winner => _ | none => _) : DynamicAdmissionState × RouteSelectionOutcome),
      ((match pickBestCandidate u2 with | some winner => _ | none => _) : DynamicAdmissionState × RouteSelectionOutcome) with
      | (_, RouteSelectionOutcome.selected r1), (_, RouteSelectionOutcome.selected r2) => _
      | (s1, RouteSelectionOutcome.residual _), (s2, RouteSelectionOutcome.residual _) => _
      | _, _ => False
    cases hb1 : pickBestCandidate u1 with
    | none =>
      have hu1Nil : u1 = [] := (pickBestCandidate_none_iff u1).mp hb1
      have hadm1Nil : adm1 = [] := by
        cases h : adm1 with
        | nil => rfl
        | cons x xs =>
          have hx : ∃ c ∈ u1, c.key = x.key := (dedupEvaluatedByKey_mem_iff adm1 x.key).mpr ⟨x, by rw [h]; exact List.mem_cons_self, rfl⟩
          rw [hu1Nil] at hx; rcases hx with ⟨_, hc, _⟩; cases hc
      have hadm2Nil : adm2 = [] := by
        rw [hadm1Nil] at hpermAdm
        exact (List.Perm.nil_eq hpermAdm).symm
      have hu2Nil : u2 = [] := by simp [u2, hadm2Nil, dedupEvaluatedByKey]
      have hb2 : pickBestCandidate u2 = none := (pickBestCandidate_none_iff u2).mpr hu2Nil
      rw [hb2]
      exact ⟨rfl, rfl⟩
    | some w1 =>
      obtain ⟨hw1Mem, hw1Min⟩ := pickBestCandidate_mem_and_min hb1
      have hw1Adm1 : w1 ∈ adm1 := dedupEvaluatedByKey_subset adm1 hw1Mem
      have hw1Adm2 : w1 ∈ adm2 := hpermAdm.subset hw1Adm1
      obtain ⟨w1', hw1'U2, hw1'Key⟩ := (dedupEvaluatedByKey_mem_iff adm2 w1.key).mpr ⟨w1, hw1Adm2, rfl⟩
      cases hb2 : pickBestCandidate u2 with
      | none =>
        have hu2Nil : dedupEvaluatedByKey adm2 = [] := (pickBestCandidate_none_iff u2).mp hb2
        rw [hu2Nil] at hw1'U2; cases hw1'U2
      | some w2 =>
        obtain ⟨hw2Mem, hw2Min⟩ := pickBestCandidate_mem_and_min hb2
        have hw2Adm2 : w2 ∈ adm2 := dedupEvaluatedByKey_subset adm2 hw2Mem
        have hw2Adm1 : w2 ∈ adm1 := hpermAdm.symm.subset hw2Adm2
        obtain ⟨w2', hw2'U1, hw2'Key⟩ := (dedupEvaluatedByKey_mem_iff adm1 w2.key).mpr ⟨w2, hw2Adm1, rfl⟩
        have hle12 : selectionKeyLe w1.key w2.key = true := by
          have := hw1Min w2' hw2'U1; rwa [hw2'Key] at this
        have hle21 : selectionKeyLe w2.key w1.key = true := by
          have := hw2Min w1' hw1'U2; rwa [hw1'Key] at this
        have hkeyEq : w1.key = w2.key := selectionKeyLe_antisymm hle12 hle21
        have hreg : w1.key.registrationPath = w2.key.registrationPath := congrArg SelectionKey.registrationPath hkeyEq
        have hcost : w1.key.totalEstimatedCost = w2.key.totalEstimatedCost := congrArg SelectionKey.totalEstimatedCost hkeyEq
        have hpend : w1.key.pending = w2.key.pending := congrArg SelectionKey.pending hkeyEq
        have hinf : w1.key.inFlight = w2.key.inFlight := congrArg SelectionKey.inFlight hkeyEq
        have hconc : w1.key.concurrent = w2.key.concurrent := congrArg SelectionKey.concurrent hkeyEq
        have hwpath : w1.key.witnessPath = w2.key.witnessPath := congrArg SelectionKey.witnessPath hkeyEq
        have unpackEval : ∀ {w : EvaluatedCandidate} {cs : List CandidateRoute},
            w ∈ (cs.map eval).filterMap ext →
            ∃ c,
              verifyCandidateRoute registrations availabilities demand expectations context.domainBound c = .ok w.verified ∧
              w.steps.map SelectedStep.step = w.verified.steps.map AdmittedCandidateStep.step ∧
              w.key = selectionKeyOf w.steps w.verified.reachabilityWitness := by
          intro w cs hw
          rcases List.mem_filterMap.mp hw with ⟨r, hrMem, hrOk⟩
          rcases List.mem_map.mp hrMem with ⟨c, _, hcEval⟩
          cases r with
          | error _ => simp [ext] at hrOk
          | ok ev =>
            simp only [ext, Option.some.injEq] at hrOk; subst hrOk
            unfold eval evaluateCandidate at hcEval
            cases hv : verifyCandidateRoute registrations availabilities demand expectations context.domainBound c with
            | error _ => simp [hv] at hcEval
            | ok v =>
              simp only [hv] at hcEval
              cases hrc : resolveStepCosts costInputs v.steps with
              | error _ => simp [hrc] at hcEval
              | ok ss =>
                simp only [hrc] at hcEval
                cases hdyn : admitDynamicRequest
                  { state := initialState
                    request :=
                      { identity := context.requestIdentity
                        footprint := context.footprint
                        demand := accumulateDemand (ss.map SelectedStep.resourceDemand)
                        permission := context.permission }
                    environmentSpecification := context.environmentSpecification
                    capacityObservation := context.capacityObservation
                    observedAt := context.observedAt
                    start := costSelectionOf context (ss.map SelectedStep.costInput) } with
                | rejected _ => simp [hdyn] at hcEval
                | conflicted e => nomatch e
                | boundaryFailed e => nomatch e
                | applied _ =>
                  simp only [hdyn, Except.ok.injEq] at hcEval; subst hcEval
                  have hm := resolveStepCosts_steps_map hrc
                  refine ⟨c, hv, ?_, rfl⟩
                  rw [← hm, List.map_map]; rfl
        obtain ⟨c1, hv1, hst1, hw1KeyDef⟩ := unpackEval hw1Adm1
        obtain ⟨c2, hv2, hst2, hw2KeyDef⟩ := unpackEval hw2Adm2
        rw [hw1KeyDef, hw2KeyDef] at hreg hcost hpend hinf hconc hwpath
        obtain ⟨hwEq, hvStepsEq⟩ := stepTransitionId_injective_witness hv1 hv2 hwpath
        refine ⟨hreg, hst1.trans (hvStepsEq.trans hst2.symm), hcost, ?_, hwEq⟩
        change accumulateDemand (w1.steps.map SelectedStep.resourceDemand) =
          accumulateDemand (w2.steps.map SelectedStep.resourceDemand)
        cases hd1 : accumulateDemand (w1.steps.map SelectedStep.resourceDemand)
        cases hd2 : accumulateDemand (w2.steps.map SelectedStep.resourceDemand)
        simp only [selectionKeyOf, hd1, hd2] at hpend hinf hconc
        congr

end Necoherence.ProviderRoute
