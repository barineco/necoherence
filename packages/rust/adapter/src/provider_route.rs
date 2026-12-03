// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: MIT

use std::fmt;
use std::sync::OnceLock;

use neco_quotient_certificate::{
    admit, Certificate, CheckResult, Checked, ConditionFailure, DigestChecks, DigestScope,
    DuplicateRule, Expected, Mismatch, Origin, Prerequisite, ProjectionDigest, ProjectionDigests,
    ProjectionResult, ResidualSet, Rule, RuleTable, SourceRef,
};
use neco_quotient_retention::{MissingInput, RetentionReason};
use sha2::{Digest, Sha256};

use crate::core::Nat;
use crate::dynamic_admission::{
    admit_dynamic_request, CapacityObservation, DynamicAdmissionFailure, DynamicAdmissionInput,
    DynamicAdmissionResult, DynamicAdmissionState, EffectiveBudget, EnvironmentSpecification,
    ErasureRetention, Outcome2, ProvenanceObservation,
};
use crate::request_progression::{
    ConfiguredSafetyLimit, CostSelection, EvidenceVersion, MeaningPermission, PermissionDenial,
    RequestFootprint, RequestIdentity, RequestInput, ResourceBudget, ResourceDemand,
    StartDecisionFailure, SubmitFailure,
};
use crate::resource_witness::{verify_reachability_witness, CheckedReachability};
use crate::semantic_composition::{
    InclusionFailure, ProducerRef, ProjectionFailure, TypeObligation, TypeObligationReason,
    TypePair, ValueRef, WitnessFailure,
};
use crate::semantic_types::{
    OccurrenceRef, PathStep, ProfileRef, SemanticObligation, SemanticReason, SlotContract,
    SourceRef as SemanticSourceRef, TypeRef, ValuePath,
};
use crate::typed_mapping::{
    BindingMode, ClosureWitness, ColoredToken, DeclarationGraph, DomainBound, GoalPredicate,
    InputBinding, InvalidReason, Marking, ReachabilityWitness, SolverInput, TokenKind, TypedPlace,
    TypedTransition, UnknownReason,
};

pub const PROVIDER_ROUTE_CERTIFICATE_RULE: &str = "necoherence-provider-route-certificate@1";
pub const PROVIDER_ROUTE_CERTIFICATE_PROVENANCE: &str = "admit_provider_route_certificate";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepresentationType {
    pub identity: String,
    pub revision: Nat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputSlot {
    pub role: String,
    pub representation: RepresentationType,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionEntry {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationKindTag {
    Operation,
    Projection,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistrationKind {
    Operation {
        provided_guarantees: Vec<ConditionEntry>,
    },
    Projection,
}

impl RegistrationKind {
    pub fn tag(&self) -> RegistrationKindTag {
        match self {
            Self::Operation { .. } => RegistrationKindTag::Operation,
            Self::Projection => RegistrationKindTag::Projection,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCertificateRef {
    pub rule_revision: String,
    pub source_identity: String,
    pub source_revision: String,
    pub owner_rule_revision: String,
    pub owner_certificate_digest: String,
    pub owner_artifact_ref: String,
    pub declared_digest: String,
    pub residuals: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRegistration {
    pub registration_id: String,
    pub kind: RegistrationKind,
    pub operation_identity: String,
    pub provider_identity: String,
    pub provider_revision: Nat,
    pub input_slots: Vec<InputSlot>,
    pub output_type: RepresentationType,
    pub certificate: ProviderCertificateRef,
    pub required_conditions: Vec<ConditionEntry>,
    pub resource_demand: ResourceDemand,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderAvailability {
    Available,
    Unavailable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderAvailabilityEntry {
    pub registration_id: String,
    pub availability: ProviderAvailability,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteCostInput {
    pub evidence: EvidenceVersion,
    pub estimated_cost: Nat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCostEntry {
    pub registration_id: String,
    pub cost_input: RouteCostInput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvailableInput {
    pub role: String,
    pub representation: RepresentationType,
    pub token_identity: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteDemand {
    pub operation_identity: String,
    pub available_inputs: Vec<AvailableInput>,
    pub required_output: RepresentationType,
    pub environment_conditions: Vec<ConditionEntry>,
    pub required_guarantees: Vec<ConditionEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertificateExpectation {
    pub registration_id: String,
    pub expected_source_identity: String,
    pub expected_source_revision: String,
    pub expected_owner_rule_revision: String,
    pub expected_owner_certificate_digest: String,
    pub expected_owner_artifact_ref: String,
    pub expected_operation_identity: String,
    pub expected_kind_tag: RegistrationKindTag,
    pub expected_provider_identity: String,
    pub expected_provider_revision: Nat,
    pub expected_declared_digest: String,
    pub expected_residuals: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteStartMode {
    SubmitOnly,
    ExecuteNow,
    RemainPending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteSelectionContext {
    pub request_identity: RequestIdentity,
    pub domain_bound: DomainBound,
    pub environment_specification: EnvironmentSpecification,
    pub capacity_observation: CapacityObservation,
    pub observed_at: Nat,
    pub footprint: RequestFootprint,
    pub permission: MeaningPermission,
    pub start_mode: RouteStartMode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateStep {
    pub registration_id: String,
    pub target_role: Option<String>,
    pub input_sources: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRoute {
    pub steps: Vec<CandidateStep>,
    pub reachability_witness: ReachabilityWitness,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProviderCertificateCoordinate {
    pub registration_id: String,
    pub kind_tag: RegistrationKindTag,
    pub operation_identity: String,
    pub provider_identity: String,
    pub provider_revision: Nat,
    pub owner_rule_revision: String,
    pub owner_certificate_digest: String,
    pub owner_artifact_ref: String,
    pub declared_digest: String,
}

impl fmt::Debug for ProviderCertificateCoordinate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&encode_coordinate(self))
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProviderResidualLabel {
    pub value: String,
}

impl fmt::Debug for ProviderResidualLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&encode_str(&self.value))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderCertificateEvidence {
    pub registration: ProviderRegistration,
}

pub type ProviderCertificateAdmission = Checked<
    String,
    String,
    ProviderCertificateCoordinate,
    (),
    ProviderResidualLabel,
    ProviderCertificateEvidence,
    String,
>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderCertificateFailure {
    Certificate(Mismatch<String>),
    RuleTable(DuplicateRule),
}

impl fmt::Display for ProviderCertificateFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ProviderCertificateFailure {}

#[derive(Clone, Debug, PartialEq)]
pub enum CandidateValidationFailure {
    DemandDuplicateInputRole(String),
    EmptySteps,
    WitnessPathMismatch,
    DuplicateRegistrationId(String),
    UnknownRegistration(String),
    DuplicateInputSlotRole {
        registration_id: String,
        role: String,
    },
    InvalidProjection {
        registration_id: String,
        reason: String,
    },
    AvailabilityMissing(String),
    DuplicateAvailability(String),
    ProviderUnavailable {
        registration_id: String,
        reason: String,
    },
    ApplicabilityUnsatisfied {
        registration_id: String,
        missing: Vec<ConditionEntry>,
    },
    InvalidStepKindOrRole(String),
    OperationMismatch(String),
    OutputTypeMismatch(String),
    GuaranteeUnsatisfied {
        registration_id: String,
        missing: Vec<ConditionEntry>,
    },
    InputSourcesMismatch(String),
    UnknownUpstreamSource {
        registration_id: String,
        source_target: String,
    },
    DeadProjectionStep(String),
    CyclicProjectionChain {
        registration_id: String,
        role: String,
    },
    CertificateExpectationMissing(String),
    DuplicateCertificateExpectation(String),
    CertificateRejected {
        registration_id: String,
        failure: ProviderCertificateFailure,
    },
    ReachabilityWitnessRejected(WitnessFailure),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CandidateResidual {
    DuplicateRegistrationId(String),
    DuplicateInputSlotRole {
        registration_id: String,
        role: String,
    },
    InvalidProjection {
        registration_id: String,
        reason: String,
    },
    AvailabilityMissing(String),
    DuplicateAvailability(String),
    ProviderUnavailable {
        registration_id: String,
        reason: String,
    },
    ApplicabilityUnsatisfied {
        registration_id: String,
        missing: Vec<ConditionEntry>,
    },
    GuaranteeUnsatisfied {
        registration_id: String,
        missing: Vec<ConditionEntry>,
    },
    CertificateExpectationMissing(String),
    DuplicateCertificateExpectation(String),
    CertificateRejected {
        registration_id: String,
        failure: ProviderCertificateFailure,
    },
    TypeOrRevisionRejected {
        registration_id: String,
        reason: InvalidReason,
    },
    OutputRevisionMismatch {
        registration_id: String,
        expected: Nat,
        actual: Nat,
    },
    CandidateValidationRejected {
        registration_path: Vec<String>,
        failure: CandidateValidationFailure,
    },
    CostInputMissing(String),
    DuplicateCostInput(String),
    ResourceRejected {
        registration_path: Vec<String>,
        failure: DynamicAdmissionFailure,
    },
    OutrankedByCost {
        registration_path: Vec<String>,
        estimated_cost: Nat,
        selected_path: Vec<String>,
        selected_cost: Nat,
    },
    SearchBoundTruncated(UnknownReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InspectionStatus {
    CandidatesFound,
    NoRegistrations,
    DemandInvalid(String),
    NoEligibleProviders,
    Invalid(InvalidReason),
    Unreachable(ClosureWitness),
    BoundExhausted(UnknownReason),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CandidateInspection {
    pub status: InspectionStatus,
    pub candidates: Vec<CandidateRoute>,
    pub residuals: Vec<CandidateResidual>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteResidualKind {
    NoRegistrations,
    DemandInvalid(String),
    NoMatchingProviders,
    ProviderUnavailable,
    ApplicabilityOrGuaranteeUnsatisfied,
    CertificateRejected,
    OutputRevisionMismatch,
    TypeOrRevisionInvalid(InvalidReason),
    Unreachable(ClosureWitness),
    SearchBoundExhausted(UnknownReason),
    WitnessVerificationFailed,
    CostInputRejected,
    ResourceAdmissionRejected,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RouteResidual {
    pub kind: RouteResidualKind,
    pub candidate_residuals: Vec<CandidateResidual>,
}

#[derive(Debug)]
pub struct AdmittedCandidateStep {
    step: CandidateStep,
    admitted_certificate: ProviderCertificateAdmission,
}

impl AdmittedCandidateStep {
    pub fn step(&self) -> &CandidateStep {
        &self.step
    }

    pub fn admitted_certificate(&self) -> &ProviderCertificateAdmission {
        &self.admitted_certificate
    }

    pub fn registration(&self) -> &ProviderRegistration {
        &self
            .admitted_certificate
            .certificate()
            .evidence
            .registration
    }
}

#[derive(Debug)]
pub struct VerifiedCandidateRoute {
    steps: Vec<AdmittedCandidateStep>,
    route_input: SolverInput,
    reachability_witness: ReachabilityWitness,
}

impl VerifiedCandidateRoute {
    pub fn steps(&self) -> &[AdmittedCandidateStep] {
        &self.steps
    }

    pub fn route_input(&self) -> &SolverInput {
        &self.route_input
    }

    pub fn reachability_witness(&self) -> &ReachabilityWitness {
        &self.reachability_witness
    }

    pub fn checked_reachability(&self) -> Result<CheckedReachability<'_>, WitnessFailure> {
        verify_reachability_witness(&self.route_input, &self.reachability_witness)
    }
}

#[derive(Debug)]
pub struct SelectedStep {
    step: CandidateStep,
    admitted_certificate: ProviderCertificateAdmission,
    cost_input: RouteCostInput,
}

impl SelectedStep {
    pub fn step(&self) -> &CandidateStep {
        &self.step
    }

    pub fn admitted_certificate(&self) -> &ProviderCertificateAdmission {
        &self.admitted_certificate
    }

    pub fn registration(&self) -> &ProviderRegistration {
        &self
            .admitted_certificate
            .certificate()
            .evidence
            .registration
    }

    pub fn registration_id(&self) -> &str {
        &self.registration().registration_id
    }

    pub fn resource_demand(&self) -> &ResourceDemand {
        &self.registration().resource_demand
    }

    pub fn cost_input(&self) -> &RouteCostInput {
        &self.cost_input
    }
}

#[derive(Debug)]
pub struct SelectedRoute {
    steps: Vec<SelectedStep>,
    reachability_witness: ReachabilityWitness,
    admission_result: DynamicAdmissionResult,
    residuals: Vec<CandidateResidual>,
}

impl SelectedRoute {
    pub fn steps(&self) -> &[SelectedStep] {
        &self.steps
    }

    pub fn reachability_witness(&self) -> &ReachabilityWitness {
        &self.reachability_witness
    }

    pub fn admission_result(&self) -> &DynamicAdmissionResult {
        &self.admission_result
    }

    pub fn effective_budget(&self) -> &EffectiveBudget {
        &self.admission_result.effective_budget
    }

    pub fn residuals(&self) -> &[CandidateResidual] {
        &self.residuals
    }

    pub fn registration_path(&self) -> Vec<String> {
        self.steps
            .iter()
            .map(|s| s.registration_id().to_owned())
            .collect()
    }

    pub fn total_demand(&self) -> ResourceDemand {
        accumulate_demand(self.steps.iter().map(SelectedStep::resource_demand))
    }

    pub fn total_estimated_cost(&self) -> Nat {
        sum_estimated_cost(self.steps.iter().map(SelectedStep::cost_input))
    }
}

#[derive(Debug)]
pub enum RouteSelectionOutcome {
    Selected(SelectedRoute),
    Residual(RouteResidual),
}

pub fn encode_str(s: &str) -> String {
    format!("{}:{s};", s.len())
}

pub fn encode_nat(n: &Nat) -> String {
    format!("N{n};")
}

pub fn encode_opt_str(s: Option<&str>) -> String {
    match s {
        None => "0;".to_owned(),
        Some(v) => format!("1:{}", encode_str(v)),
    }
}

pub fn encode_pair(pair: &(String, String)) -> String {
    format!("P({}{})", encode_str(&pair.0), encode_str(&pair.1))
}

pub fn encode_list<T, F>(items: &[T], f: F) -> String
where
    F: Fn(&T) -> String,
{
    let mut out = format!("L{}[", items.len());
    for item in items {
        out.push_str(&f(item));
    }
    out.push(']');
    out
}

pub fn encode_rep(r: &RepresentationType) -> String {
    format!("R({}{})", encode_str(&r.identity), encode_nat(&r.revision))
}

pub fn encode_slot(s: &InputSlot) -> String {
    format!(
        "S({}{})",
        encode_str(&s.role),
        encode_rep(&s.representation)
    )
}

pub fn encode_cond(c: &ConditionEntry) -> String {
    format!("C({}{})", encode_str(&c.key), encode_str(&c.value))
}

pub fn encode_kind(kind: &RegistrationKind) -> String {
    match kind {
        RegistrationKind::Operation {
            provided_guarantees,
        } => format!("op:{}", encode_list(provided_guarantees, encode_cond)),
        RegistrationKind::Projection => "proj;".to_owned(),
    }
}

pub fn encode_kind_tag(tag: RegistrationKindTag) -> String {
    match tag {
        RegistrationKindTag::Operation => "op;".to_owned(),
        RegistrationKindTag::Projection => "proj;".to_owned(),
    }
}

pub fn encode_coordinate(c: &ProviderCertificateCoordinate) -> String {
    format!(
        "COORD({}{}{}{}{}{}{}{}{})",
        encode_str(&c.registration_id),
        encode_kind_tag(c.kind_tag),
        encode_str(&c.operation_identity),
        encode_str(&c.provider_identity),
        encode_nat(&c.provider_revision),
        encode_str(&c.owner_rule_revision),
        encode_str(&c.owner_certificate_digest),
        encode_str(&c.owner_artifact_ref),
        encode_str(&c.declared_digest),
    )
}

pub fn encode_demand(d: &ResourceDemand) -> String {
    format!(
        "D({}{}{})",
        encode_nat(&d.pending),
        encode_nat(&d.in_flight),
        encode_nat(&d.concurrent)
    )
}

pub fn encode_evidence(e: &EvidenceVersion) -> String {
    format!(
        "E({}{}{})",
        encode_str(&e.identifier),
        encode_str(&e.digest),
        encode_str(&e.artifact_path)
    )
}

pub fn sort_unique_strings(xs: &[String]) -> Vec<String> {
    let mut out = xs.to_vec();
    out.sort();
    out.dedup();
    out
}

pub fn sort_unique_conds(xs: &[ConditionEntry]) -> Vec<ConditionEntry> {
    let mut out = xs.to_vec();
    out.sort_by(|a, b| a.key.cmp(&b.key).then_with(|| a.value.cmp(&b.value)));
    out.dedup();
    out
}

pub fn missing_conditions(
    required: &[ConditionEntry],
    provided: &[ConditionEntry],
) -> Vec<ConditionEntry> {
    let missing: Vec<ConditionEntry> = required
        .iter()
        .filter(|c| !provided.contains(c))
        .cloned()
        .collect();
    sort_unique_conds(&missing)
}

fn sha256_hex(input: &str) -> String {
    format!("{:x}", Sha256::digest(input.as_bytes()))
}

pub fn registration_binding_payload(reg: &ProviderRegistration) -> String {
    let sorted_residuals = sort_unique_strings(&reg.certificate.residuals);
    format!(
        "necoherence-provider-route-v1|{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}",
        encode_str(&reg.registration_id),
        encode_kind(&reg.kind),
        encode_str(&reg.operation_identity),
        encode_str(&reg.provider_identity),
        encode_nat(&reg.provider_revision),
        encode_str(&reg.certificate.source_identity),
        encode_str(&reg.certificate.source_revision),
        encode_str(&reg.certificate.owner_rule_revision),
        encode_str(&reg.certificate.owner_certificate_digest),
        encode_str(&reg.certificate.owner_artifact_ref),
        encode_list(&reg.input_slots, encode_slot),
        encode_rep(&reg.output_type),
        encode_list(&reg.required_conditions, encode_cond),
        encode_demand(&reg.resource_demand),
        encode_list(&sorted_residuals, |s| encode_str(s)),
    )
}

pub fn registration_binding_digest(reg: &ProviderRegistration) -> String {
    sha256_hex(&registration_binding_payload(reg))
}

#[allow(clippy::too_many_arguments)]
pub fn build_provider_certificate_ref(
    registration_id: &str,
    kind: &RegistrationKind,
    operation_identity: &str,
    provider_identity: &str,
    provider_revision: &Nat,
    source_identity: &str,
    source_revision: &str,
    owner_rule_revision: &str,
    owner_certificate_digest: &str,
    owner_artifact_ref: &str,
    input_slots: &[InputSlot],
    output_type: &RepresentationType,
    required_conditions: &[ConditionEntry],
    resource_demand: &ResourceDemand,
    residuals: &[String],
) -> ProviderCertificateRef {
    let provisional = ProviderCertificateRef {
        rule_revision: PROVIDER_ROUTE_CERTIFICATE_RULE.to_owned(),
        source_identity: source_identity.to_owned(),
        source_revision: source_revision.to_owned(),
        owner_rule_revision: owner_rule_revision.to_owned(),
        owner_certificate_digest: owner_certificate_digest.to_owned(),
        owner_artifact_ref: owner_artifact_ref.to_owned(),
        declared_digest: String::new(),
        residuals: sort_unique_strings(residuals),
    };
    let reg = ProviderRegistration {
        registration_id: registration_id.to_owned(),
        kind: kind.clone(),
        operation_identity: operation_identity.to_owned(),
        provider_identity: provider_identity.to_owned(),
        provider_revision: provider_revision.clone(),
        input_slots: input_slots.to_vec(),
        output_type: output_type.clone(),
        certificate: provisional.clone(),
        required_conditions: required_conditions.to_vec(),
        resource_demand: resource_demand.clone(),
    };
    ProviderCertificateRef {
        declared_digest: registration_binding_digest(&reg),
        ..provisional
    }
}

pub fn expect_registration(reg: &ProviderRegistration) -> CertificateExpectation {
    CertificateExpectation {
        registration_id: reg.registration_id.clone(),
        expected_source_identity: reg.certificate.source_identity.clone(),
        expected_source_revision: reg.certificate.source_revision.clone(),
        expected_owner_rule_revision: reg.certificate.owner_rule_revision.clone(),
        expected_owner_certificate_digest: reg.certificate.owner_certificate_digest.clone(),
        expected_owner_artifact_ref: reg.certificate.owner_artifact_ref.clone(),
        expected_operation_identity: reg.operation_identity.clone(),
        expected_kind_tag: reg.kind.tag(),
        expected_provider_identity: reg.provider_identity.clone(),
        expected_provider_revision: reg.provider_revision.clone(),
        expected_declared_digest: reg.certificate.declared_digest.clone(),
        expected_residuals: sort_unique_strings(&reg.certificate.residuals),
    }
}

fn scoped_sha256_digest(digest: String) -> ProjectionDigest {
    ProjectionDigest {
        digest,
        scope: DigestScope::CrossLanguage("sha256".to_owned()),
    }
}

fn registration_projection_digests(digest: String) -> ProjectionDigests {
    let mut digests = ProjectionDigests::new();
    digests.insert(
        "registration_binding".to_owned(),
        scoped_sha256_digest(digest),
    );
    digests
}

pub fn registration_coordinate(reg: &ProviderRegistration) -> ProviderCertificateCoordinate {
    ProviderCertificateCoordinate {
        registration_id: reg.registration_id.clone(),
        kind_tag: reg.kind.tag(),
        operation_identity: reg.operation_identity.clone(),
        provider_identity: reg.provider_identity.clone(),
        provider_revision: reg.provider_revision.clone(),
        owner_rule_revision: reg.certificate.owner_rule_revision.clone(),
        owner_certificate_digest: reg.certificate.owner_certificate_digest.clone(),
        owner_artifact_ref: reg.certificate.owner_artifact_ref.clone(),
        declared_digest: reg.certificate.declared_digest.clone(),
    }
}

pub fn expected_certificate_coordinate(
    exp: &CertificateExpectation,
) -> ProviderCertificateCoordinate {
    ProviderCertificateCoordinate {
        registration_id: exp.registration_id.clone(),
        kind_tag: exp.expected_kind_tag,
        operation_identity: exp.expected_operation_identity.clone(),
        provider_identity: exp.expected_provider_identity.clone(),
        provider_revision: exp.expected_provider_revision.clone(),
        owner_rule_revision: exp.expected_owner_rule_revision.clone(),
        owner_certificate_digest: exp.expected_owner_certificate_digest.clone(),
        owner_artifact_ref: exp.expected_owner_artifact_ref.clone(),
        declared_digest: exp.expected_declared_digest.clone(),
    }
}

struct ProviderRouteCertificateRule;

impl Rule<String, String, ProviderCertificateCoordinate, (), ProviderCertificateEvidence>
    for ProviderRouteCertificateRule
{
    fn recompute(
        &self,
        _source: &SourceRef<String, String>,
        _coordinate: &ProviderCertificateCoordinate,
        _observations: &(),
        evidence: &ProviderCertificateEvidence,
    ) -> ProjectionDigests {
        registration_projection_digests(registration_binding_digest(&evidence.registration))
    }
}

type ProviderRouteRuleTable =
    RuleTable<String, String, ProviderCertificateCoordinate, (), ProviderCertificateEvidence>;

static PROVIDER_ROUTE_RULE_TABLE: OnceLock<ProviderRouteRuleTable> = OnceLock::new();

fn provider_route_rule_table() -> Result<&'static ProviderRouteRuleTable, DuplicateRule> {
    if let Some(table) = PROVIDER_ROUTE_RULE_TABLE.get() {
        return Ok(table);
    }
    let rule: Box<
        dyn Rule<String, String, ProviderCertificateCoordinate, (), ProviderCertificateEvidence>
            + Send
            + Sync,
    > = Box::new(ProviderRouteCertificateRule);
    let table = RuleTable::new(vec![(PROVIDER_ROUTE_CERTIFICATE_RULE.to_owned(), rule)])?;
    Ok(PROVIDER_ROUTE_RULE_TABLE.get_or_init(|| table))
}

pub fn admit_provider_certificate(
    reg: &ProviderRegistration,
    exp: &CertificateExpectation,
) -> Result<ProviderCertificateAdmission, ProviderCertificateFailure> {
    let table = provider_route_rule_table().map_err(ProviderCertificateFailure::RuleTable)?;
    let cert = Certificate {
        rule_revision: reg.certificate.rule_revision.clone(),
        source: SourceRef {
            identity: reg.certificate.source_identity.clone(),
            revision: reg.certificate.source_revision.clone(),
        },
        coordinate: registration_coordinate(reg),
        digests: registration_projection_digests(reg.certificate.declared_digest.clone()),
        residuals: ResidualSet::new(
            sort_unique_strings(&reg.certificate.residuals)
                .into_iter()
                .map(|value| ProviderResidualLabel { value }),
        ),
        observations: (),
        evidence: ProviderCertificateEvidence {
            registration: reg.clone(),
        },
    };
    let expected = Expected {
        rule_revision: PROVIDER_ROUTE_CERTIFICATE_RULE.to_owned(),
        source: SourceRef {
            identity: exp.expected_source_identity.clone(),
            revision: exp.expected_source_revision.clone(),
        },
        coordinate: expected_certificate_coordinate(exp),
        observations: (),
        residuals: ResidualSet::new(
            sort_unique_strings(&exp.expected_residuals)
                .into_iter()
                .map(|value| ProviderResidualLabel { value }),
        ),
    };
    admit(
        table,
        cert,
        expected,
        PROVIDER_ROUTE_CERTIFICATE_PROVENANCE.to_owned(),
    )
    .map_err(ProviderCertificateFailure::Certificate)
}

fn encode_origin(o: &Origin) -> String {
    format!(
        "O({}{}{})",
        encode_str(&o.rule_revision),
        encode_str(&o.source_identity),
        encode_str(&o.source_revision)
    )
}

fn normalize_residual_debug(raw: &str) -> &str {
    raw.strip_prefix("ResidualSet { values: ")
        .and_then(|s| s.strip_suffix(" }"))
        .unwrap_or(raw)
}

fn encode_condition_failure<St>(stage_tag: &str, f: &ConditionFailure<St, String>) -> String {
    let expected = if stage_tag == "residual;" {
        normalize_residual_debug(&f.expected)
    } else {
        f.expected.as_str()
    };
    let actual = if stage_tag == "residual;" {
        normalize_residual_debug(&f.actual)
    } else {
        f.actual.as_str()
    };
    format!(
        "CF({stage_tag}{}{}{}{}{})",
        encode_str(f.operation),
        encode_str(expected),
        encode_str(actual),
        encode_origin(&f.origin),
        encode_str(&f.provenance)
    )
}

fn encode_check_result<St>(
    stage_tag: &str,
    r: &CheckResult<ConditionFailure<St, String>>,
) -> String {
    match r {
        CheckResult::Matched => "M;".to_owned(),
        CheckResult::Mismatched(f) => format!("X({})", encode_condition_failure(stage_tag, f)),
    }
}

fn encode_digest_scope(scope: &DigestScope) -> String {
    match scope {
        DigestScope::WithinRuntime(rt) => format!("within:{}", encode_str(rt)),
        DigestScope::CrossLanguage(algo) => format!("cross:{}", encode_str(algo)),
    }
}

fn encode_projection_digest(d: &ProjectionDigest) -> String {
    format!(
        "PD({}{})",
        encode_str(&d.digest),
        encode_digest_scope(&d.scope)
    )
}

fn encode_projection_result(r: &ProjectionResult) -> String {
    match r {
        ProjectionResult::Matched(d) => format!("PM({})", encode_projection_digest(d)),
        ProjectionResult::CertificateOnly(d) => format!("PC({})", encode_projection_digest(d)),
        ProjectionResult::RecomputedOnly(d) => format!("PR({})", encode_projection_digest(d)),
        ProjectionResult::Different { expected, actual } => format!(
            "PDiff({}{})",
            encode_projection_digest(expected),
            encode_projection_digest(actual)
        ),
    }
}

fn encode_digest_checks(d: &DigestChecks) -> String {
    let entries: Vec<(&String, &ProjectionResult)> = d.iter().collect();
    encode_list(&entries, |(k, v)| {
        format!("DC({}{})", encode_str(k), encode_projection_result(v))
    })
}

fn encode_mismatch(m: &Mismatch<String>) -> String {
    let c = m.checks();
    let dec = match c.decode() {
        Prerequisite::Failed(f) => format!("F({})", encode_condition_failure("decode;", f)),
        Prerequisite::Established(d) => format!("E({})", encode_digest_checks(d)),
    };
    let src = match c.source() {
        Prerequisite::Failed(f) => format!("F({})", encode_condition_failure("source;", f)),
        Prerequisite::Established(s) => format!(
            "E({}{}{})",
            encode_check_result("coordinate;", s.coordinate()),
            encode_check_result("observations;", s.observations()),
            encode_check_result("residual;", s.residual())
        ),
    };
    format!(
        "MM({}{}{}{})",
        encode_origin(c.origin()),
        encode_str(c.provenance()),
        dec,
        src
    )
}

fn encode_certificate_failure(f: &ProviderCertificateFailure) -> String {
    match f {
        ProviderCertificateFailure::Certificate(m) => format!("C({})", encode_mismatch(m)),
        ProviderCertificateFailure::RuleTable(d) => format!("RT({})", encode_str(&d.rule_revision)),
    }
}

fn encode_invalid_reason(r: &InvalidReason) -> String {
    match r {
        InvalidReason::UnknownPlace(p) => format!("00:{}", encode_str(p)),
        InvalidReason::UnknownTransition(t) => format!("01:{}", encode_str(t)),
        InvalidReason::UnknownInputPlace {
            transition_id,
            place,
        } => format!("02:{}{}", encode_str(transition_id), encode_str(place)),
        InvalidReason::MissingInputBinding {
            transition_id,
            place,
        } => format!("03:{}{}", encode_str(transition_id), encode_str(place)),
        InvalidReason::DuplicateTransitionIdentity(t) => format!("04:{}", encode_str(t)),
        InvalidReason::TypeMismatch {
            place,
            expected,
            actual,
        } => format!(
            "05:{}{}{}",
            encode_str(place),
            encode_str(expected),
            encode_str(actual)
        ),
        InvalidReason::MultiplicityMismatch {
            transition_id,
            name,
            expected,
            actual,
        } => format!(
            "06:{}{}{}{}",
            encode_str(transition_id),
            encode_str(name),
            encode_nat(expected),
            encode_nat(actual)
        ),
        InvalidReason::RevisionMismatch {
            transition_id,
            name,
            expected,
            actual,
        } => format!(
            "07:{}{}{}{}",
            encode_str(transition_id),
            encode_str(name),
            encode_nat(expected),
            encode_nat(actual)
        ),
        InvalidReason::IdentityMismatch {
            transition_id,
            name,
        } => format!("08:{}{}", encode_str(transition_id), encode_str(name)),
        InvalidReason::DependencyMismatch {
            transition_id,
            place,
        } => format!("09:{}{}", encode_str(transition_id), encode_str(place)),
    }
}

fn encode_unknown_reason(r: &UnknownReason) -> String {
    match r {
        UnknownReason::BindingBoundExhausted(n) => format!("00:{}", encode_nat(n)),
        UnknownReason::SearchStepBoundExhausted(n) => format!("01:{}", encode_nat(n)),
    }
}

fn encode_request_identity(id: &RequestIdentity) -> String {
    format!(
        "RI({}{}{})",
        encode_str(&id.kind),
        encode_str(&id.provenance),
        encode_nat(&id.revision)
    )
}

fn encode_configured_limit(l: &ConfiguredSafetyLimit) -> String {
    format!("CL({}{})", encode_str(&l.resource), encode_nat(&l.maximum))
}

fn encode_budget(b: &ResourceBudget) -> String {
    format!(
        "RB({}{}{})",
        encode_configured_limit(&b.pending_maximum),
        encode_configured_limit(&b.in_flight_maximum),
        encode_configured_limit(&b.concurrent_maximum)
    )
}

fn encode_permission_denial(d: &PermissionDenial) -> String {
    match d {
        PermissionDenial::Denial(s) => format!("DN({})", encode_str(s)),
    }
}

fn encode_submit_failure(f: &SubmitFailure) -> String {
    match f {
        SubmitFailure::DuplicateIdentity(id) => format!("00:{}", encode_request_identity(id)),
        SubmitFailure::PendingLimitExceeded(d, b) => {
            format!("01:{}{}", encode_demand(d), encode_budget(b))
        }
    }
}

fn encode_start_decision_failure(f: &StartDecisionFailure) -> String {
    match f {
        StartDecisionFailure::UnknownRequest(id) => format!("00:{}", encode_request_identity(id)),
        StartDecisionFailure::RequestNotPending(id) => {
            format!("01:{}", encode_request_identity(id))
        }
        StartDecisionFailure::PolicyOrderBlocked(id) => {
            format!("02:{}", encode_request_identity(id))
        }
        StartDecisionFailure::PermissionDenied(id, d) => format!(
            "03:{}{}",
            encode_request_identity(id),
            encode_permission_denial(d)
        ),
        StartDecisionFailure::PermissionIdentityMismatch(a, b) => format!(
            "04:{}{}",
            encode_request_identity(a),
            encode_request_identity(b)
        ),
        StartDecisionFailure::PermissionNotOrdered(id) => {
            format!("05:{}", encode_request_identity(id))
        }
        StartDecisionFailure::CostSelectionIdentityMismatch(a, b) => format!(
            "06:{}{}",
            encode_request_identity(a),
            encode_request_identity(b)
        ),
        StartDecisionFailure::InFlightLimitExceeded(d, b) => {
            format!("07:{}{}", encode_demand(d), encode_budget(b))
        }
        StartDecisionFailure::ConcurrentLimitExceeded(d, b) => {
            format!("08:{}{}", encode_demand(d), encode_budget(b))
        }
    }
}

fn encode_missing_input(m: &MissingInput) -> String {
    match m {
        MissingInput::RemovedObservationsUndeclared => "00;".to_owned(),
        MissingInput::RecoverabilityUnknown => "01;".to_owned(),
    }
}

fn encode_provenance_observation(o: &ProvenanceObservation) -> String {
    match o {
        ProvenanceObservation::Footprint => "00;".to_owned(),
        ProvenanceObservation::Evidence => "01;".to_owned(),
    }
}

fn encode_erasure_retention(r: &ErasureRetention) -> String {
    match r {
        RetentionReason::ActiveBasis(()) => "00;".to_owned(),
        RetentionReason::BranchRoot(id) => format!("01:{}", encode_request_identity(id)),
        RetentionReason::FutureUse(id) => format!("02:{}", encode_request_identity(id)),
        RetentionReason::OutstandingEffect(id) => format!("03:{}", encode_request_identity(id)),
        RetentionReason::OutstandingSignal(id) => format!("04:{}", encode_request_identity(id)),
        RetentionReason::ExternalReobservation => "05;".to_owned(),
        RetentionReason::ObservationNotPreserved(obs) => {
            format!("06:{}", encode_provenance_observation(obs))
        }
    }
}

fn encode_dynamic_admission_failure(f: &DynamicAdmissionFailure) -> String {
    match f {
        DynamicAdmissionFailure::CapacityObservationUnavailable(a, m) => {
            format!("00:{}{}", encode_nat(a), encode_nat(m))
        }
        DynamicAdmissionFailure::ResourceCoordinateMismatch(c, o) => {
            format!("01:{}{}", encode_str(c), encode_str(o))
        }
        DynamicAdmissionFailure::ConfiguredSafetyLimitExceeded(r, o, a) => {
            format!("02:{}{}{}", encode_str(r), encode_nat(o), encode_nat(a))
        }
        DynamicAdmissionFailure::MeaningDenied(id, d) => format!(
            "03:{}{}",
            encode_request_identity(id),
            encode_permission_denial(d)
        ),
        DynamicAdmissionFailure::PermissionIdentityMismatch(a, b) => format!(
            "04:{}{}",
            encode_request_identity(a),
            encode_request_identity(b)
        ),
        DynamicAdmissionFailure::AdapterBindingUnavailable(id) => {
            format!("05:{}", encode_request_identity(id))
        }
        DynamicAdmissionFailure::BindingSelectionMismatch(id) => {
            format!("06:{}", encode_request_identity(id))
        }
        DynamicAdmissionFailure::ProgressionSubmitFailure(sf) => {
            format!("07:{}", encode_submit_failure(sf))
        }
        DynamicAdmissionFailure::ProgressionStartFailure(sf) => {
            format!("08:{}", encode_start_decision_failure(sf))
        }
        DynamicAdmissionFailure::ProvenanceRetentionRequired(id, rs) => format!(
            "09:{}{}",
            encode_request_identity(id),
            encode_list(rs, encode_erasure_retention)
        ),
        DynamicAdmissionFailure::ErasureInputIncomplete(id, m) => format!(
            "10:{}{}",
            encode_request_identity(id),
            encode_missing_input(m)
        ),
        DynamicAdmissionFailure::UnknownRequest(id) => {
            format!("11:{}", encode_request_identity(id))
        }
        DynamicAdmissionFailure::RequestNotTerminal(id) => {
            format!("12:{}", encode_request_identity(id))
        }
    }
}

fn encode_bool(b: bool) -> &'static str {
    if b {
        "1;"
    } else {
        "0;"
    }
}

fn encode_opt_int(i: Option<&num_bigint::BigInt>) -> String {
    match i {
        None => "0;".to_owned(),
        Some(v) => format!("1:I{v};"),
    }
}

fn encode_source_ref(sr: &SemanticSourceRef) -> String {
    format!(
        "SR({}{}{}{}{}{})",
        encode_str(&sr.repository),
        encode_str(&sr.revision),
        encode_str(&sr.path),
        encode_str(&sr.content_digest),
        encode_str(&sr.document_id),
        encode_opt_int(sr.declared_revision.as_ref()),
    )
}

fn encode_profile_ref(pr: &ProfileRef) -> String {
    format!(
        "PR({}{}{})",
        encode_str(&pr.identity),
        encode_str(&pr.revision),
        encode_str(&pr.content_digest),
    )
}

fn encode_type_ref(tr: &TypeRef) -> String {
    format!(
        "TR({}{}{})",
        encode_source_ref(&tr.source),
        encode_str(&tr.definition_name),
        encode_list(&tr.pointer, |s| encode_str(s)),
    )
}

fn encode_occurrence_ref(orf: &OccurrenceRef) -> String {
    format!(
        "OR({}{})",
        encode_source_ref(&orf.source),
        encode_list(&orf.pointer, |s| encode_str(s)),
    )
}

fn encode_path_step(step: &PathStep) -> String {
    match step {
        PathStep::Field(w) => format!("F:{}", encode_str(w)),
        PathStep::Index(n) => format!("I:{}", encode_nat(n)),
        PathStep::Variant(t) => format!("V:{}", encode_str(t)),
    }
}

fn encode_value_path(vp: &ValuePath) -> String {
    encode_list(vp, encode_path_step)
}

fn encode_slot_contract(sc: &SlotContract) -> String {
    format!(
        "SC({}{}{})",
        encode_type_ref(&sc.type_ref),
        encode_bool(sc.required),
        encode_bool(sc.nullable),
    )
}

fn encode_type_pair(tp: &TypePair) -> String {
    format!(
        "TP({}{}{})",
        encode_slot_contract(&tp.source),
        encode_slot_contract(&tp.destination),
        encode_opt_str(tp.source_tag.as_deref()),
    )
}

fn encode_semantic_reason(r: &SemanticReason) -> String {
    match r {
        SemanticReason::UnknownFormat(name) => format!("00:{}", encode_str(name)),
        SemanticReason::MissingGraphemeRules => "01;".to_owned(),
        SemanticReason::MissingBytesPolicy => "02;".to_owned(),
        SemanticReason::UnknownIntegerDomain(name) => format!("03:{}", encode_str(name)),
        SemanticReason::UnknownWrapper(name) => format!("04:{}", encode_str(name)),
        SemanticReason::WrapperPayload(name) => format!("05:{}", encode_str(name)),
        SemanticReason::UnknownSealedTag(tag) => format!("06:{}", encode_str(tag)),
        SemanticReason::DecimalNotAdmitted => "07;".to_owned(),
        SemanticReason::IntegerBound => "08;".to_owned(),
        SemanticReason::OpaqueType(name) => format!("09:{}", encode_str(name)),
        SemanticReason::MissingTagModel => "10;".to_owned(),
        SemanticReason::UninterpretedExtension(key) => format!("11:{}", encode_str(key)),
        SemanticReason::UnresolvedType => "12;".to_owned(),
        SemanticReason::InvalidProfile(c) => format!("13:{}", encode_str(c)),
        SemanticReason::MembershipBound => "14;".to_owned(),
        SemanticReason::CertificateMismatch(c) => format!("15:{}", encode_str(c)),
        SemanticReason::ProjectionUnavailable(c) => format!("16:{}", encode_str(c)),
    }
}

fn encode_semantic_obligation(ob: &SemanticObligation) -> String {
    format!(
        "SO({}{}{}{}{})",
        encode_type_ref(&ob.type_ref),
        encode_occurrence_ref(&ob.origin),
        encode_value_path(&ob.value_path),
        encode_profile_ref(&ob.profile),
        encode_semantic_reason(&ob.reason),
    )
}

fn encode_type_obligation_reason(r: &TypeObligationReason) -> String {
    match r {
        TypeObligationReason::Meaning(obs) => {
            format!("00:{}", encode_list(obs, encode_semantic_obligation))
        }
        TypeObligationReason::ConstraintImplication => "01;".to_owned(),
        TypeObligationReason::Presence => "02;".to_owned(),
        TypeObligationReason::UnionRemainder => "03;".to_owned(),
        TypeObligationReason::ExtraField(name) => format!("04:{}", encode_str(name)),
        TypeObligationReason::Inhabitation => "05;".to_owned(),
        TypeObligationReason::ObligationBoundExhausted => "06;".to_owned(),
    }
}

fn encode_type_obligation(o: &TypeObligation) -> String {
    format!(
        "TO({}{}{})",
        encode_type_pair(&o.pair),
        encode_value_path(&o.path),
        encode_type_obligation_reason(&o.reason),
    )
}

fn encode_producer_ref(p: &ProducerRef) -> String {
    match p {
        ProducerRef::Initial(id) => format!("0:{}", encode_str(&id.0)),
        ProducerRef::InvocationOutcome {
            site,
            outcome,
            port,
        } => format!(
            "1:{}{}{}",
            encode_str(&site.0),
            encode_str(&outcome.0),
            encode_str(&port.0)
        ),
    }
}

fn encode_value_ref(vr: &ValueRef) -> String {
    format!(
        "VR({}{})",
        encode_producer_ref(&vr.producer),
        encode_value_path(&vr.path),
    )
}

fn encode_projection_failure(f: &ProjectionFailure) -> String {
    match f {
        ProjectionFailure::WrongShape { type_ref, path } => {
            format!(
                "00:{}{}",
                encode_type_ref(type_ref),
                encode_value_path(path)
            )
        }
        ProjectionFailure::MissingField { type_ref, name } => {
            format!("01:{}{}", encode_type_ref(type_ref), encode_str(name))
        }
        ProjectionFailure::MissingVariant { type_ref, tag } => {
            format!("02:{}{}", encode_type_ref(type_ref), encode_str(tag))
        }
        ProjectionFailure::BranchAssumptionRequired { path, tag } => {
            format!("03:{}{}", encode_value_path(path), encode_str(tag))
        }
        ProjectionFailure::VariantSelectionUndetermined { path, tag } => {
            format!("04:{}{}", encode_value_path(path), encode_str(tag))
        }
        ProjectionFailure::Unresolved(obs) => {
            format!("05:{}", encode_list(obs, encode_semantic_obligation))
        }
        ProjectionFailure::CertificateMismatch(c) => format!("06:{}", encode_str(c)),
    }
}

fn encode_inclusion_failure(f: &InclusionFailure) -> String {
    match f {
        InclusionFailure::BasisMismatch => "00;".to_owned(),
        InclusionFailure::ContractMismatch => "01;".to_owned(),
        InclusionFailure::UndefinedMeaning(obs) => {
            format!("02:{}", encode_list(obs, encode_semantic_obligation))
        }
        InclusionFailure::MissingPair => "03;".to_owned(),
        InclusionFailure::PairMismatch(idx) => format!("04:{}", encode_nat(&Nat::from(*idx))),
        InclusionFailure::RuleMismatch(idx) => format!("05:{}", encode_nat(&Nat::from(*idx))),
        InclusionFailure::ChildCoverage(idx) => format!("06:{}", encode_nat(&Nat::from(*idx))),
        InclusionFailure::ForgedEmptiness => "07;".to_owned(),
        InclusionFailure::CounterexampleMismatch => "08;".to_owned(),
        InclusionFailure::Unresolved(ob) => format!("09:{}", encode_type_obligation(ob)),
    }
}

fn encode_witness_failure(f: &WitnessFailure) -> String {
    match f {
        WitnessFailure::InputRevisionMismatch => "00;".to_owned(),
        WitnessFailure::InitialMembership(id) => format!("01:{}", encode_str(&id.0)),
        WitnessFailure::ProducerMismatch(r) => format!("02:{}", encode_value_ref(r)),
        WitnessFailure::ProjectionMismatch(pf) => format!("03:{}", encode_projection_failure(pf)),
        WitnessFailure::SourceConstraintMismatch(r) => format!("04:{}", encode_value_ref(r)),
        WitnessFailure::Inclusion(inf) => format!("05:{}", encode_inclusion_failure(inf)),
        WitnessFailure::SuppliedValueMismatch(r) => format!("06:{}", encode_value_ref(r)),
        WitnessFailure::ConstructionMismatch(tr) => format!("07:{}", encode_type_ref(tr)),
        WitnessFailure::MissingBinding(id) => format!("08:{}", encode_str(id)),
        WitnessFailure::SignatureMismatch(site) => format!("09:{}", encode_str(&site.0)),
        WitnessFailure::GuardNotDominating(r) => format!("10:{}", encode_value_ref(r)),
        WitnessFailure::IncompleteBranchCoverage(id) => format!("11:{}", encode_str(id)),
        WitnessFailure::FailureEmbeddingMismatch(id) => format!("12:{}", encode_str(&id.0)),
        WitnessFailure::GoalMismatch => "13;".to_owned(),
        WitnessFailure::RankViolation => "14;".to_owned(),
        WitnessFailure::ResourceLoweringMismatch(reason) => format!("15:{}", encode_str(reason)),
        WitnessFailure::ResourceReplayMismatch(reason) => format!("16:{}", encode_str(reason)),
        WitnessFailure::ForgedClosure(reason) => format!("17:{}", encode_str(reason)),
        WitnessFailure::ForgedAcyclicity(reason) => format!("18:{}", encode_str(reason)),
        WitnessFailure::MissingEvidence(reason) => format!("19:{}", encode_str(reason)),
    }
}

fn encode_candidate_validation_failure(f: &CandidateValidationFailure) -> String {
    match f {
        CandidateValidationFailure::DemandDuplicateInputRole(role) => {
            format!("00:{}", encode_str(role))
        }
        CandidateValidationFailure::EmptySteps => "01;".to_owned(),
        CandidateValidationFailure::WitnessPathMismatch => "02;".to_owned(),
        CandidateValidationFailure::DuplicateRegistrationId(id) => format!("03:{}", encode_str(id)),
        CandidateValidationFailure::UnknownRegistration(id) => format!("04:{}", encode_str(id)),
        CandidateValidationFailure::DuplicateInputSlotRole {
            registration_id,
            role,
        } => format!("05:{}{}", encode_str(registration_id), encode_str(role)),
        CandidateValidationFailure::InvalidProjection {
            registration_id,
            reason,
        } => format!("06:{}{}", encode_str(registration_id), encode_str(reason)),
        CandidateValidationFailure::AvailabilityMissing(id) => format!("07:{}", encode_str(id)),
        CandidateValidationFailure::DuplicateAvailability(id) => format!("08:{}", encode_str(id)),
        CandidateValidationFailure::ProviderUnavailable {
            registration_id,
            reason,
        } => format!("09:{}{}", encode_str(registration_id), encode_str(reason)),
        CandidateValidationFailure::ApplicabilityUnsatisfied {
            registration_id,
            missing,
        } => format!(
            "10:{}{}",
            encode_str(registration_id),
            encode_list(&sort_unique_conds(missing), encode_cond)
        ),
        CandidateValidationFailure::InvalidStepKindOrRole(id) => format!("11:{}", encode_str(id)),
        CandidateValidationFailure::OperationMismatch(id) => format!("12:{}", encode_str(id)),
        CandidateValidationFailure::OutputTypeMismatch(id) => format!("13:{}", encode_str(id)),
        CandidateValidationFailure::GuaranteeUnsatisfied {
            registration_id,
            missing,
        } => format!(
            "14:{}{}",
            encode_str(registration_id),
            encode_list(&sort_unique_conds(missing), encode_cond)
        ),
        CandidateValidationFailure::InputSourcesMismatch(id) => format!("15:{}", encode_str(id)),
        CandidateValidationFailure::UnknownUpstreamSource {
            registration_id,
            source_target,
        } => format!(
            "16:{}{}",
            encode_str(registration_id),
            encode_str(source_target)
        ),
        CandidateValidationFailure::DeadProjectionStep(id) => format!("17:{}", encode_str(id)),
        CandidateValidationFailure::CyclicProjectionChain {
            registration_id,
            role,
        } => format!("18:{}{}", encode_str(registration_id), encode_str(role)),
        CandidateValidationFailure::CertificateExpectationMissing(id) => {
            format!("19:{}", encode_str(id))
        }
        CandidateValidationFailure::DuplicateCertificateExpectation(id) => {
            format!("20:{}", encode_str(id))
        }
        CandidateValidationFailure::CertificateRejected {
            registration_id,
            failure,
        } => format!(
            "21:{}{}",
            encode_str(registration_id),
            encode_certificate_failure(failure)
        ),
        CandidateValidationFailure::ReachabilityWitnessRejected(wf) => {
            format!("22:{}", encode_witness_failure(wf))
        }
    }
}

pub fn canonical_residual_key(r: &CandidateResidual) -> String {
    match r {
        CandidateResidual::DuplicateRegistrationId(id) => format!("00:{}", encode_str(id)),
        CandidateResidual::DuplicateInputSlotRole {
            registration_id,
            role,
        } => format!("01:{}{}", encode_str(registration_id), encode_str(role)),
        CandidateResidual::InvalidProjection {
            registration_id,
            reason,
        } => format!("02:{}{}", encode_str(registration_id), encode_str(reason)),
        CandidateResidual::AvailabilityMissing(id) => format!("03:{}", encode_str(id)),
        CandidateResidual::DuplicateAvailability(id) => format!("04:{}", encode_str(id)),
        CandidateResidual::ProviderUnavailable {
            registration_id,
            reason,
        } => format!("05:{}{}", encode_str(registration_id), encode_str(reason)),
        CandidateResidual::ApplicabilityUnsatisfied {
            registration_id,
            missing,
        } => format!(
            "06:{}{}",
            encode_str(registration_id),
            encode_list(&sort_unique_conds(missing), encode_cond)
        ),
        CandidateResidual::GuaranteeUnsatisfied {
            registration_id,
            missing,
        } => format!(
            "07:{}{}",
            encode_str(registration_id),
            encode_list(&sort_unique_conds(missing), encode_cond)
        ),
        CandidateResidual::CertificateExpectationMissing(id) => format!("08:{}", encode_str(id)),
        CandidateResidual::DuplicateCertificateExpectation(id) => format!("09:{}", encode_str(id)),
        CandidateResidual::CertificateRejected {
            registration_id,
            failure,
        } => format!(
            "10:{}{}",
            encode_str(registration_id),
            encode_certificate_failure(failure)
        ),
        CandidateResidual::TypeOrRevisionRejected {
            registration_id,
            reason,
        } => format!(
            "11:{}{}",
            encode_str(registration_id),
            encode_invalid_reason(reason)
        ),
        CandidateResidual::OutputRevisionMismatch {
            registration_id,
            expected,
            actual,
        } => format!(
            "12:{}{}{}",
            encode_str(registration_id),
            encode_nat(expected),
            encode_nat(actual)
        ),
        CandidateResidual::CandidateValidationRejected {
            registration_path,
            failure,
        } => format!(
            "13:{}{}",
            encode_list(registration_path, |s| encode_str(s)),
            encode_candidate_validation_failure(failure)
        ),
        CandidateResidual::CostInputMissing(id) => format!("14:{}", encode_str(id)),
        CandidateResidual::DuplicateCostInput(id) => format!("15:{}", encode_str(id)),
        CandidateResidual::ResourceRejected {
            registration_path,
            failure,
        } => format!(
            "16:{}{}",
            encode_list(registration_path, |s| encode_str(s)),
            encode_dynamic_admission_failure(failure)
        ),
        CandidateResidual::OutrankedByCost {
            registration_path,
            estimated_cost,
            selected_path,
            selected_cost,
        } => format!(
            "17:{}{}{}{}",
            encode_list(registration_path, |s| encode_str(s)),
            encode_nat(estimated_cost),
            encode_list(selected_path, |s| encode_str(s)),
            encode_nat(selected_cost)
        ),
        CandidateResidual::SearchBoundTruncated(reason) => {
            format!("18:{}", encode_unknown_reason(reason))
        }
    }
}

pub fn normalize_residuals(xs: Vec<CandidateResidual>) -> Vec<CandidateResidual> {
    let mut keyed: Vec<(String, CandidateResidual)> = xs
        .into_iter()
        .map(|r| (canonical_residual_key(&r), r))
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Vec::with_capacity(keyed.len());
    let mut prev_key: Option<String> = None;
    for (k, r) in keyed {
        if prev_key.as_deref() != Some(k.as_str()) {
            prev_key = Some(k);
            out.push(r);
        }
    }
    out
}

pub fn arg_place(role: &str, rep_id: &str) -> String {
    format!("arg:{}{}", encode_str(role), encode_str(rep_id))
}

pub fn result_place(rep_id: &str) -> String {
    format!("result:{}", encode_str(rep_id))
}

pub fn input_target(role: &str, token_id: &str) -> String {
    format!("in:{}{}", encode_str(role), encode_str(token_id))
}

pub fn step_transition_id(step: &CandidateStep) -> String {
    format!(
        "step:{}{}{}",
        encode_str(&step.registration_id),
        encode_opt_str(step.target_role.as_deref()),
        encode_list(&step.input_sources, encode_pair)
    )
}

pub fn route_goal(demand: &RouteDemand, term_transition_id: &str) -> GoalPredicate {
    GoalPredicate::PlaceHasToken {
        place: result_place(&demand.required_output.identity),
        target: term_transition_id.to_owned(),
        index: Nat::from(0u8),
        revision: demand.required_output.revision.clone(),
    }
}

pub fn disjoin_route_goals(demand: &RouteDemand, term_ids: &[String]) -> GoalPredicate {
    let mut iter = term_ids.iter().rev();
    let Some(last) = iter.next() else {
        return GoalPredicate::PlaceHasAtLeast {
            place: result_place(&demand.required_output.identity),
            count: Nat::from(1u8),
        };
    };
    let mut acc = route_goal(demand, last);
    for tid in iter {
        acc = GoalPredicate::Or(Box::new(route_goal(demand, tid)), Box::new(acc));
    }
    acc
}

pub fn sort_available_inputs(xs: &[AvailableInput]) -> Vec<AvailableInput> {
    let mut out = xs.to_vec();
    out.sort_by(|a, b| {
        a.role
            .cmp(&b.role)
            .then_with(|| a.representation.identity.cmp(&b.representation.identity))
            .then_with(|| a.token_identity.cmp(&b.token_identity))
            .then_with(|| a.representation.revision.cmp(&b.representation.revision))
    });
    out
}

pub fn initial_marking(demand: &RouteDemand) -> Marking {
    let sorted = sort_available_inputs(&demand.available_inputs);
    Marking {
        places: sorted
            .into_iter()
            .map(|inp| {
                (
                    arg_place(&inp.role, &inp.representation.identity),
                    vec![ColoredToken {
                        target: input_target(&inp.role, &inp.token_identity),
                        index: Nat::from(0u8),
                        revision: inp.representation.revision,
                        kind: TokenKind::Input,
                    }],
                )
            })
            .collect(),
    }
}

fn first_duplicate_str(xs: &[&str]) -> Option<String> {
    for (idx, item) in xs.iter().enumerate() {
        if let Some(rest) = xs.get(idx + 1..) {
            if rest.contains(item) {
                return Some((*item).to_owned());
            }
        }
    }
    None
}

pub fn first_duplicate_input_role(demand: &RouteDemand) -> Option<String> {
    let sorted = sort_available_inputs(&demand.available_inputs);
    let roles: Vec<&str> = sorted.iter().map(|inp| inp.role.as_str()).collect();
    first_duplicate_str(&roles)
}

pub fn first_duplicate_slot_role(reg: &ProviderRegistration) -> Option<String> {
    let roles: Vec<&str> = reg.input_slots.iter().map(|s| s.role.as_str()).collect();
    first_duplicate_str(&roles)
}

pub fn sort_unique_places(xs: Vec<TypedPlace>) -> Vec<TypedPlace> {
    let mut out = xs;
    out.sort_by(|a, b| a.identity.cmp(&b.identity));
    out.dedup_by(|a, b| a.identity == b.identity);
    out
}

pub fn lower_step(
    step: &CandidateStep,
    reg: &ProviderRegistration,
) -> Option<(Vec<TypedPlace>, TypedTransition, Vec<InputBinding>)> {
    let tid = step_transition_id(step);
    match (&reg.kind, &step.target_role) {
        (RegistrationKind::Projection, Some(role)) => {
            let [slot0] = reg.input_slots.as_slice() else {
                return None;
            };
            let [(src_role, src_target)] = step.input_sources.as_slice() else {
                return None;
            };
            if src_role != &slot0.role {
                return None;
            }
            let in_place = arg_place(role, &slot0.representation.identity);
            let out_place = arg_place(role, &reg.output_type.identity);
            let places = vec![
                TypedPlace {
                    identity: in_place.clone(),
                    token_type: slot0.representation.identity.clone(),
                    revision: Nat::from(0u8),
                },
                TypedPlace {
                    identity: out_place.clone(),
                    token_type: reg.output_type.identity.clone(),
                    revision: Nat::from(0u8),
                },
            ];
            let tr = TypedTransition {
                identity: tid.clone(),
                input_places: vec![in_place.clone()],
                output_places: vec![out_place],
                failure_places: Vec::new(),
                revision: reg.output_type.revision.clone(),
            };
            let binding = InputBinding {
                transition_id: tid,
                name: slot0.role.clone(),
                place: in_place,
                token_type: slot0.representation.identity.clone(),
                identity: src_target.clone(),
                provenance: reg.registration_id.clone(),
                multiplicity: Nat::from(1u8),
                mode: BindingMode::Consume,
                required_revision: slot0.representation.revision.clone(),
            };
            Some((places, tr, vec![binding]))
        }
        (RegistrationKind::Operation { .. }, None) => {
            if step.input_sources.len() != reg.input_slots.len()
                || step
                    .input_sources
                    .iter()
                    .zip(reg.input_slots.iter())
                    .any(|((src_role, _), slot)| src_role != &slot.role)
            {
                return None;
            }
            let in_places: Vec<String> = reg
                .input_slots
                .iter()
                .map(|s| arg_place(&s.role, &s.representation.identity))
                .collect();
            let out_place = result_place(&reg.output_type.identity);
            let mut places: Vec<TypedPlace> = reg
                .input_slots
                .iter()
                .map(|s| TypedPlace {
                    identity: arg_place(&s.role, &s.representation.identity),
                    token_type: s.representation.identity.clone(),
                    revision: Nat::from(0u8),
                })
                .collect();
            places.push(TypedPlace {
                identity: out_place.clone(),
                token_type: reg.output_type.identity.clone(),
                revision: Nat::from(0u8),
            });
            let tr = TypedTransition {
                identity: tid.clone(),
                input_places: in_places,
                output_places: vec![out_place],
                failure_places: Vec::new(),
                revision: reg.output_type.revision.clone(),
            };
            let bindings: Vec<InputBinding> = reg
                .input_slots
                .iter()
                .zip(step.input_sources.iter())
                .map(|(slot, (_, src_target))| InputBinding {
                    transition_id: tid.clone(),
                    name: slot.role.clone(),
                    place: arg_place(&slot.role, &slot.representation.identity),
                    token_type: slot.representation.identity.clone(),
                    identity: src_target.clone(),
                    provenance: reg.registration_id.clone(),
                    multiplicity: Nat::from(1u8),
                    mode: BindingMode::Consume,
                    required_revision: slot.representation.revision.clone(),
                })
                .collect();
            Some((places, tr, bindings))
        }
        _ => None,
    }
}

pub fn transition_edges(t: &TypedTransition) -> Vec<(String, String)> {
    let mut edges = Vec::with_capacity(t.input_places.len() + t.output_places.len());
    for p in &t.input_places {
        edges.push((p.clone(), t.identity.clone()));
    }
    for p in &t.output_places {
        edges.push((t.identity.clone(), p.clone()));
    }
    edges
}

pub fn build_declaration_graph(
    places: &[TypedPlace],
    transitions: &[TypedTransition],
) -> DeclarationGraph {
    DeclarationGraph {
        places: places.iter().map(|p| p.identity.clone()).collect(),
        transitions: transitions.iter().map(|t| t.identity.clone()).collect(),
        edges: transitions.iter().flat_map(transition_edges).collect(),
        revision: Nat::from(0u8),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UniqueLookupResult<'a, T> {
    Missing,
    Duplicate,
    Unique(&'a T),
}

pub fn lookup_unique<'a, T, F>(items: &'a [T], pred: F) -> UniqueLookupResult<'a, T>
where
    F: Fn(&T) -> bool,
{
    let mut found: Option<&'a T> = None;
    for item in items {
        if pred(item) {
            if found.is_some() {
                return UniqueLookupResult::Duplicate;
            }
            found = Some(item);
        }
    }
    match found {
        None => UniqueLookupResult::Missing,
        Some(v) => UniqueLookupResult::Unique(v),
    }
}

pub fn lookup_unique_registration<'a>(
    regs: &'a [ProviderRegistration],
    reg_id: &str,
) -> UniqueLookupResult<'a, ProviderRegistration> {
    lookup_unique(regs, |r| r.registration_id == reg_id)
}

pub fn lookup_unique_availability<'a>(
    avails: &'a [ProviderAvailabilityEntry],
    reg_id: &str,
) -> UniqueLookupResult<'a, ProviderAvailabilityEntry> {
    lookup_unique(avails, |a| a.registration_id == reg_id)
}

pub fn lookup_unique_expectation<'a>(
    exps: &'a [CertificateExpectation],
    reg_id: &str,
) -> UniqueLookupResult<'a, CertificateExpectation> {
    lookup_unique(exps, |e| e.registration_id == reg_id)
}

pub fn lookup_unique_cost_input<'a>(
    costs: &'a [ProviderCostEntry],
    reg_id: &str,
) -> UniqueLookupResult<'a, ProviderCostEntry> {
    lookup_unique(costs, |c| c.registration_id == reg_id)
}

pub fn build_route_solver_input(
    registrations: &[ProviderRegistration],
    demand: &RouteDemand,
    domain_bound: &DomainBound,
    candidate: &CandidateRoute,
) -> Option<SolverInput> {
    let term_step = candidate.steps.last()?;
    let mut places: Vec<TypedPlace> = sort_available_inputs(&demand.available_inputs)
        .into_iter()
        .map(|inp| TypedPlace {
            identity: arg_place(&inp.role, &inp.representation.identity),
            token_type: inp.representation.identity,
            revision: Nat::from(0u8),
        })
        .collect();
    let mut transitions = Vec::with_capacity(candidate.steps.len());
    let mut bindings = Vec::new();
    for step in &candidate.steps {
        let UniqueLookupResult::Unique(reg) =
            lookup_unique_registration(registrations, &step.registration_id)
        else {
            return None;
        };
        let (step_places, tr, step_bindings) = lower_step(step, reg)?;
        places.extend(step_places);
        transitions.push(tr);
        bindings.extend(step_bindings);
    }
    let places = sort_unique_places(places);
    let graph = build_declaration_graph(&places, &transitions);
    Some(SolverInput {
        places,
        transitions,
        bindings,
        goal: route_goal(demand, &step_transition_id(term_step)),
        graph,
        marking: initial_marking(demand),
        bound: domain_bound.clone(),
    })
}

fn check_projection_validity(reg: &ProviderRegistration) -> Option<&'static str> {
    match &reg.kind {
        RegistrationKind::Projection => match reg.input_slots.as_slice() {
            [slot0] => {
                if slot0.representation == reg.output_type {
                    Some("trivial projection")
                } else {
                    None
                }
            }
            _ => Some("projection must have exactly one input slot"),
        },
        RegistrationKind::Operation { .. } => None,
    }
}

fn verify_step_registration_common<'a>(
    registrations: &'a [ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    reg_id: &str,
) -> Result<&'a ProviderRegistration, CandidateValidationFailure> {
    let reg = match lookup_unique_registration(registrations, reg_id) {
        UniqueLookupResult::Missing => {
            return Err(CandidateValidationFailure::UnknownRegistration(
                reg_id.to_owned(),
            ));
        }
        UniqueLookupResult::Duplicate => {
            return Err(CandidateValidationFailure::DuplicateRegistrationId(
                reg_id.to_owned(),
            ));
        }
        UniqueLookupResult::Unique(r) => r,
    };
    if let Some(role) = first_duplicate_slot_role(reg) {
        return Err(CandidateValidationFailure::DuplicateInputSlotRole {
            registration_id: reg.registration_id.clone(),
            role,
        });
    }
    if let Some(reason) = check_projection_validity(reg) {
        return Err(CandidateValidationFailure::InvalidProjection {
            registration_id: reg.registration_id.clone(),
            reason: reason.to_owned(),
        });
    }
    match lookup_unique_availability(availabilities, &reg.registration_id) {
        UniqueLookupResult::Missing => {
            return Err(CandidateValidationFailure::AvailabilityMissing(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Duplicate => {
            return Err(CandidateValidationFailure::DuplicateAvailability(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Unique(entry) => match &entry.availability {
            ProviderAvailability::Available => {}
            ProviderAvailability::Unavailable(reason) => {
                return Err(CandidateValidationFailure::ProviderUnavailable {
                    registration_id: reg.registration_id.clone(),
                    reason: reason.clone(),
                });
            }
        },
    }
    let missing_cond = missing_conditions(&reg.required_conditions, &demand.environment_conditions);
    if !missing_cond.is_empty() {
        return Err(CandidateValidationFailure::ApplicabilityUnsatisfied {
            registration_id: reg.registration_id.clone(),
            missing: missing_cond,
        });
    }
    Ok(reg)
}

fn verify_step_certificate(
    expectations: &[CertificateExpectation],
    reg: &ProviderRegistration,
) -> Result<ProviderCertificateAdmission, CandidateValidationFailure> {
    let exp = match lookup_unique_expectation(expectations, &reg.registration_id) {
        UniqueLookupResult::Missing => {
            return Err(CandidateValidationFailure::CertificateExpectationMissing(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Duplicate => {
            return Err(CandidateValidationFailure::DuplicateCertificateExpectation(
                reg.registration_id.clone(),
            ));
        }
        UniqueLookupResult::Unique(e) => e,
    };
    admit_provider_certificate(reg, exp).map_err(|failure| {
        CandidateValidationFailure::CertificateRejected {
            registration_id: reg.registration_id.clone(),
            failure,
        }
    })
}

pub fn verify_candidate_route(
    registrations: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
    domain_bound: &DomainBound,
    candidate: &CandidateRoute,
) -> Result<VerifiedCandidateRoute, CandidateValidationFailure> {
    if let Some(role) = first_duplicate_input_role(demand) {
        return Err(CandidateValidationFailure::DemandDuplicateInputRole(role));
    }
    if candidate.steps.is_empty() {
        return Err(CandidateValidationFailure::EmptySteps);
    }
    let expected_path: Vec<String> = candidate.steps.iter().map(step_transition_id).collect();
    if candidate.reachability_witness.path != expected_path {
        return Err(CandidateValidationFailure::WitnessPathMismatch);
    }
    let mut known_targets: Vec<String> = sort_available_inputs(&demand.available_inputs)
        .into_iter()
        .map(|inp| input_target(&inp.role, &inp.token_identity))
        .collect();
    let mut projection_history: Vec<(String, Vec<String>)> = Vec::new();
    let mut admitted_steps = Vec::with_capacity(candidate.steps.len());

    let Some((term_step, prefix_steps)) = candidate.steps.split_last() else {
        return Err(CandidateValidationFailure::EmptySteps);
    };

    for (idx, step) in prefix_steps.iter().enumerate() {
        let reg = verify_step_registration_common(
            registrations,
            availabilities,
            demand,
            &step.registration_id,
        )?;
        let (role, slot0) = match (&reg.kind, &step.target_role, reg.input_slots.as_slice()) {
            (RegistrationKind::Projection, Some(r), [s0]) => (r.as_str(), s0),
            _ => {
                return Err(CandidateValidationFailure::InvalidStepKindOrRole(
                    reg.registration_id.clone(),
                ));
            }
        };
        let src_target = match step.input_sources.as_slice() {
            [(src_role, src_tgt)] if src_role == &slot0.role => src_tgt.as_str(),
            _ => {
                return Err(CandidateValidationFailure::InputSourcesMismatch(
                    reg.registration_id.clone(),
                ));
            }
        };
        if !known_targets.iter().any(|t| t == src_target) {
            return Err(CandidateValidationFailure::UnknownUpstreamSource {
                registration_id: reg.registration_id.clone(),
                source_target: src_target.to_owned(),
            });
        }
        let used_on_src: Vec<String> = projection_history
            .iter()
            .rev()
            .find(|(k, _)| k == src_target)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        if used_on_src.iter().any(|id| id == &reg.registration_id) {
            return Err(CandidateValidationFailure::CyclicProjectionChain {
                registration_id: reg.registration_id.clone(),
                role: role.to_owned(),
            });
        }
        let tid = step_transition_id(step);
        let later_slice = candidate.steps.get(idx + 1..).unwrap_or(&[]);
        let consumed_later = later_slice
            .iter()
            .any(|later| later.input_sources.iter().any(|(_, target)| target == &tid));
        if !consumed_later {
            return Err(CandidateValidationFailure::DeadProjectionStep(
                reg.registration_id.clone(),
            ));
        }
        let admitted = verify_step_certificate(expectations, reg)?;
        admitted_steps.push(AdmittedCandidateStep {
            step: step.clone(),
            admitted_certificate: admitted,
        });
        known_targets.push(tid.clone());
        let mut next_used = Vec::with_capacity(used_on_src.len() + 1);
        next_used.push(reg.registration_id.clone());
        next_used.extend(used_on_src);
        projection_history.push((tid, next_used));
    }

    let term_reg = verify_step_registration_common(
        registrations,
        availabilities,
        demand,
        &term_step.registration_id,
    )?;
    let guarantees = match (&term_reg.kind, &term_step.target_role) {
        (
            RegistrationKind::Operation {
                provided_guarantees,
            },
            None,
        ) => provided_guarantees,
        _ => {
            return Err(CandidateValidationFailure::InvalidStepKindOrRole(
                term_reg.registration_id.clone(),
            ));
        }
    };
    if term_reg.operation_identity != demand.operation_identity {
        return Err(CandidateValidationFailure::OperationMismatch(
            term_reg.registration_id.clone(),
        ));
    }
    if term_reg.output_type != demand.required_output {
        return Err(CandidateValidationFailure::OutputTypeMismatch(
            term_reg.registration_id.clone(),
        ));
    }
    let missing_guar = missing_conditions(&demand.required_guarantees, guarantees);
    if !missing_guar.is_empty() {
        return Err(CandidateValidationFailure::GuaranteeUnsatisfied {
            registration_id: term_reg.registration_id.clone(),
            missing: missing_guar,
        });
    }
    if term_step.input_sources.len() != term_reg.input_slots.len()
        || term_step
            .input_sources
            .iter()
            .zip(term_reg.input_slots.iter())
            .any(|((src_role, _), slot)| src_role != &slot.role)
    {
        return Err(CandidateValidationFailure::InputSourcesMismatch(
            term_reg.registration_id.clone(),
        ));
    }
    for (_, src_target) in &term_step.input_sources {
        if !known_targets.iter().any(|t| t == src_target) {
            return Err(CandidateValidationFailure::UnknownUpstreamSource {
                registration_id: term_reg.registration_id.clone(),
                source_target: src_target.clone(),
            });
        }
    }
    let term_admitted = verify_step_certificate(expectations, term_reg)?;
    admitted_steps.push(AdmittedCandidateStep {
        step: term_step.clone(),
        admitted_certificate: term_admitted,
    });

    let Some(route_input) =
        build_route_solver_input(registrations, demand, domain_bound, candidate)
    else {
        return Err(CandidateValidationFailure::EmptySteps);
    };
    let _checked = verify_reachability_witness(&route_input, &candidate.reachability_witness)
        .map_err(CandidateValidationFailure::ReachabilityWitnessRejected)?;

    Ok(VerifiedCandidateRoute {
        steps: admitted_steps,
        route_input,
        reachability_witness: candidate.reachability_witness.clone(),
    })
}

pub fn accumulate_demand<'a, I>(demands: I) -> ResourceDemand
where
    I: IntoIterator<Item = &'a ResourceDemand>,
{
    let mut pending = Nat::from(0u8);
    let mut in_flight = Nat::from(0u8);
    let mut concurrent = Nat::from(0u8);
    for d in demands {
        pending += &d.pending;
        in_flight += &d.in_flight;
        concurrent += &d.concurrent;
    }
    ResourceDemand {
        pending,
        in_flight,
        concurrent,
    }
}

pub fn sum_estimated_cost<'a, I>(costs: I) -> Nat
where
    I: IntoIterator<Item = &'a RouteCostInput>,
{
    let mut total = Nat::from(0u8);
    for c in costs {
        total += &c.estimated_cost;
    }
    total
}

pub fn aggregate_cost_evidence(costs: &[RouteCostInput]) -> EvidenceVersion {
    match costs {
        [] => EvidenceVersion {
            identifier: "route-cost:empty".to_owned(),
            digest: sha256_hex("necoherence-route-cost-v1|L0[]"),
            artifact_path: String::new(),
        },
        [single] => single.evidence.clone(),
        many => {
            let evidences: Vec<EvidenceVersion> = many.iter().map(|c| c.evidence.clone()).collect();
            let payload = format!(
                "necoherence-route-cost-v1|{}",
                encode_list(&evidences, encode_evidence)
            );
            let digest = sha256_hex(&payload);
            let prefix: String = digest.chars().take(16).collect();
            let last_path = evidences
                .last()
                .map(|e| e.artifact_path.clone())
                .unwrap_or_default();
            EvidenceVersion {
                identifier: format!("route-cost:{prefix}"),
                digest,
                artifact_path: last_path,
            }
        }
    }
}

pub fn cost_selection_of(
    context: &RouteSelectionContext,
    costs: &[RouteCostInput],
) -> Option<CostSelection> {
    let evidence = aggregate_cost_evidence(costs);
    let total_cost = sum_estimated_cost(costs.iter());
    match context.start_mode {
        RouteStartMode::SubmitOnly => None,
        RouteStartMode::ExecuteNow => Some(CostSelection::ExecuteNow(
            context.request_identity.clone(),
            evidence,
            total_cost,
        )),
        RouteStartMode::RemainPending => Some(CostSelection::RemainPending(
            context.request_identity.clone(),
            evidence,
            total_cost,
        )),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SelectionKey {
    total_estimated_cost: Nat,
    step_count: usize,
    pending: Nat,
    in_flight: Nat,
    concurrent: Nat,
    registration_path: Vec<String>,
    witness_path: Vec<String>,
}

fn selection_key_of(steps: &[SelectedStep], witness: &ReachabilityWitness) -> SelectionKey {
    let demand = accumulate_demand(steps.iter().map(SelectedStep::resource_demand));
    SelectionKey {
        total_estimated_cost: sum_estimated_cost(steps.iter().map(SelectedStep::cost_input)),
        step_count: steps.len(),
        pending: demand.pending,
        in_flight: demand.in_flight,
        concurrent: demand.concurrent,
        registration_path: steps
            .iter()
            .map(|s| s.registration_id().to_owned())
            .collect(),
        witness_path: witness.path.clone(),
    }
}

struct EvaluatedCandidate {
    steps: Vec<SelectedStep>,
    reachability_witness: ReachabilityWitness,
    admission_result: DynamicAdmissionResult,
    next_state: DynamicAdmissionState,
    key: SelectionKey,
}

fn resolve_step_costs(
    cost_inputs: &[ProviderCostEntry],
    admitted: Vec<AdmittedCandidateStep>,
) -> Result<Vec<SelectedStep>, CandidateResidual> {
    let mut selected = Vec::with_capacity(admitted.len());
    for s in admitted {
        match lookup_unique_cost_input(cost_inputs, &s.step.registration_id) {
            UniqueLookupResult::Missing => {
                return Err(CandidateResidual::CostInputMissing(s.step.registration_id));
            }
            UniqueLookupResult::Duplicate => {
                return Err(CandidateResidual::DuplicateCostInput(
                    s.step.registration_id,
                ));
            }
            UniqueLookupResult::Unique(entry) => {
                selected.push(SelectedStep {
                    step: s.step,
                    admitted_certificate: s.admitted_certificate,
                    cost_input: entry.cost_input.clone(),
                });
            }
        }
    }
    Ok(selected)
}

#[allow(clippy::too_many_arguments)]
fn evaluate_candidate(
    registrations: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
    cost_inputs: &[ProviderCostEntry],
    initial_state: &DynamicAdmissionState,
    context: &RouteSelectionContext,
    candidate: &CandidateRoute,
) -> Result<EvaluatedCandidate, CandidateResidual> {
    let reg_path: Vec<String> = candidate
        .steps
        .iter()
        .map(|s| s.registration_id.clone())
        .collect();
    let verified = verify_candidate_route(
        registrations,
        availabilities,
        demand,
        expectations,
        &context.domain_bound,
        candidate,
    )
    .map_err(|failure| CandidateResidual::CandidateValidationRejected {
        registration_path: reg_path.clone(),
        failure,
    })?;
    let reachability_witness = verified.reachability_witness;
    let selected_steps = resolve_step_costs(cost_inputs, verified.steps)?;
    let total_demand = accumulate_demand(selected_steps.iter().map(SelectedStep::resource_demand));
    let costs: Vec<RouteCostInput> = selected_steps
        .iter()
        .map(|s| s.cost_input.clone())
        .collect();
    let dyn_input = DynamicAdmissionInput {
        request: RequestInput {
            identity: context.request_identity.clone(),
            footprint: context.footprint.clone(),
            demand: total_demand,
            permission: context.permission.clone(),
        },
        environment_specification: context.environment_specification.clone(),
        capacity_observation: context.capacity_observation.clone(),
        observed_at: context.observed_at.clone(),
        start: cost_selection_of(context, &costs),
    };
    let (next_state, outcome) = admit_dynamic_request(initial_state.clone(), &dyn_input);
    match outcome {
        Outcome2::Applied(res) => {
            let key = selection_key_of(&selected_steps, &reachability_witness);
            Ok(EvaluatedCandidate {
                steps: selected_steps,
                reachability_witness,
                admission_result: res,
                next_state,
                key,
            })
        }
        Outcome2::Rejected(failure) => Err(CandidateResidual::ResourceRejected {
            registration_path: reg_path,
            failure,
        }),
    }
}

pub fn classify_route_residual_kind(
    status: &InspectionStatus,
    residuals: &[CandidateResidual],
) -> RouteResidualKind {
    match status {
        InspectionStatus::NoRegistrations => RouteResidualKind::NoRegistrations,
        InspectionStatus::DemandInvalid(reason) => RouteResidualKind::DemandInvalid(reason.clone()),
        InspectionStatus::Invalid(reason) => {
            RouteResidualKind::TypeOrRevisionInvalid(reason.clone())
        }
        InspectionStatus::Unreachable(closure) => RouteResidualKind::Unreachable(closure.clone()),
        InspectionStatus::BoundExhausted(reason) => {
            RouteResidualKind::SearchBoundExhausted(reason.clone())
        }
        InspectionStatus::CandidatesFound | InspectionStatus::NoEligibleProviders => {
            if residuals
                .iter()
                .any(|r| matches!(r, CandidateResidual::ResourceRejected { .. }))
            {
                RouteResidualKind::ResourceAdmissionRejected
            } else if residuals.iter().any(|r| {
                matches!(
                    r,
                    CandidateResidual::CostInputMissing(_)
                        | CandidateResidual::DuplicateCostInput(_)
                )
            }) {
                RouteResidualKind::CostInputRejected
            } else if residuals
                .iter()
                .any(|r| matches!(r, CandidateResidual::CandidateValidationRejected { .. }))
            {
                RouteResidualKind::WitnessVerificationFailed
            } else if residuals.iter().any(|r| {
                matches!(
                    r,
                    CandidateResidual::CertificateRejected { .. }
                        | CandidateResidual::CertificateExpectationMissing(_)
                        | CandidateResidual::DuplicateCertificateExpectation(_)
                )
            }) {
                RouteResidualKind::CertificateRejected
            } else if residuals
                .iter()
                .any(|r| matches!(r, CandidateResidual::OutputRevisionMismatch { .. }))
            {
                RouteResidualKind::OutputRevisionMismatch
            } else if let Some(reason) = residuals.iter().find_map(|r| match r {
                CandidateResidual::TypeOrRevisionRejected { reason, .. } => Some(reason.clone()),
                _ => None,
            }) {
                RouteResidualKind::TypeOrRevisionInvalid(reason)
            } else if residuals.iter().any(|r| {
                matches!(
                    r,
                    CandidateResidual::ApplicabilityUnsatisfied { .. }
                        | CandidateResidual::GuaranteeUnsatisfied { .. }
                )
            }) {
                RouteResidualKind::ApplicabilityOrGuaranteeUnsatisfied
            } else if residuals.iter().any(|r| {
                matches!(
                    r,
                    CandidateResidual::ProviderUnavailable { .. }
                        | CandidateResidual::AvailabilityMissing(_)
                        | CandidateResidual::DuplicateAvailability(_)
                )
            }) {
                RouteResidualKind::ProviderUnavailable
            } else {
                RouteResidualKind::NoMatchingProviders
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn select_admitted_route(
    registrations: &[ProviderRegistration],
    availabilities: &[ProviderAvailabilityEntry],
    demand: &RouteDemand,
    expectations: &[CertificateExpectation],
    cost_inputs: &[ProviderCostEntry],
    inspection: &CandidateInspection,
    initial_state: DynamicAdmissionState,
    context: &RouteSelectionContext,
) -> (DynamicAdmissionState, RouteSelectionOutcome) {
    if let Some(role) = first_duplicate_input_role(demand) {
        let mut combined = inspection.residuals.clone();
        combined.push(CandidateResidual::CandidateValidationRejected {
            registration_path: Vec::new(),
            failure: CandidateValidationFailure::DemandDuplicateInputRole(role.clone()),
        });
        return (
            initial_state,
            RouteSelectionOutcome::Residual(RouteResidual {
                kind: RouteResidualKind::DemandInvalid(format!("duplicate input role: {role}")),
                candidate_residuals: normalize_residuals(combined),
            }),
        );
    }

    let mut admitted: Vec<EvaluatedCandidate> = Vec::new();
    let mut eval_residuals: Vec<CandidateResidual> = Vec::new();
    for cand in &inspection.candidates {
        match evaluate_candidate(
            registrations,
            availabilities,
            demand,
            expectations,
            cost_inputs,
            &initial_state,
            context,
            cand,
        ) {
            Ok(ev) => admitted.push(ev),
            Err(res) => eval_residuals.push(res),
        }
    }

    let mut unique_admitted: Vec<EvaluatedCandidate> = Vec::new();
    for ev in admitted {
        if !unique_admitted.iter().any(|other| other.key == ev.key) {
            unique_admitted.push(ev);
        }
    }

    let mut best_idx: Option<usize> = None;
    for (idx, ev) in unique_admitted.iter().enumerate() {
        let replace = match best_idx.and_then(|b| unique_admitted.get(b)) {
            None => true,
            Some(best) => ev.key < best.key,
        };
        if replace {
            best_idx = Some(idx);
        }
    }

    match best_idx {
        Some(winner_idx) => {
            let mut outranked: Vec<CandidateResidual> = Vec::new();
            let winner_key_opt = unique_admitted.get(winner_idx).map(|w| w.key.clone());
            if let Some(winner_key) = winner_key_opt {
                for other in &unique_admitted {
                    if winner_key < other.key {
                        outranked.push(CandidateResidual::OutrankedByCost {
                            registration_path: other.key.registration_path.clone(),
                            estimated_cost: other.key.total_estimated_cost.clone(),
                            selected_path: winner_key.registration_path.clone(),
                            selected_cost: winner_key.total_estimated_cost.clone(),
                        });
                    }
                }
            }
            let winner = unique_admitted.swap_remove(winner_idx);
            let mut all_residuals = inspection.residuals.clone();
            all_residuals.extend(eval_residuals);
            all_residuals.extend(outranked);
            let normalized = normalize_residuals(all_residuals);
            (
                winner.next_state,
                RouteSelectionOutcome::Selected(SelectedRoute {
                    steps: winner.steps,
                    reachability_witness: winner.reachability_witness,
                    admission_result: winner.admission_result,
                    residuals: normalized,
                }),
            )
        }
        None => {
            let mut all_residuals = inspection.residuals.clone();
            all_residuals.extend(eval_residuals);
            let normalized = normalize_residuals(all_residuals);
            let kind = classify_route_residual_kind(&inspection.status, &normalized);
            (
                initial_state,
                RouteSelectionOutcome::Residual(RouteResidual {
                    kind,
                    candidate_residuals: normalized,
                }),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamic_admission::{admission_state_of, AdmissionProvenance};
    use crate::request_progression::{empty, RequestEffectClass, RequestPolicy};
    use crate::typed_mapping::path_replay;

    struct RegSpec<'a> {
        reg_id: &'a str,
        kind: RegistrationKind,
        op_id: &'a str,
        prov_id: &'a str,
        prov_rev: u64,
        slots: Vec<InputSlot>,
        out_type: RepresentationType,
        conds: Vec<ConditionEntry>,
        demand: ResourceDemand,
    }

    fn mk_reg(spec: RegSpec<'_>) -> ProviderRegistration {
        let cert = build_provider_certificate_ref(
            spec.reg_id,
            &spec.kind,
            spec.op_id,
            spec.prov_id,
            &Nat::from(spec.prov_rev),
            &format!("src:{}", spec.prov_id),
            &format!("v{}", spec.prov_rev),
            "owner-rule@1",
            &format!("owner-digest:{}", spec.reg_id),
            &format!("artifact:{}", spec.reg_id),
            &spec.slots,
            &spec.out_type,
            &spec.conds,
            &spec.demand,
            &[],
        );
        ProviderRegistration {
            registration_id: spec.reg_id.to_owned(),
            kind: spec.kind,
            operation_identity: spec.op_id.to_owned(),
            provider_identity: spec.prov_id.to_owned(),
            provider_revision: Nat::from(spec.prov_rev),
            input_slots: spec.slots,
            output_type: spec.out_type,
            certificate: cert,
            required_conditions: spec.conds,
            resource_demand: spec.demand,
        }
    }

    fn budget(limit: u64) -> ResourceBudget {
        ResourceBudget {
            pending_maximum: ConfiguredSafetyLimit {
                resource: "pending".to_owned(),
                maximum: Nat::from(limit),
            },
            in_flight_maximum: ConfiguredSafetyLimit {
                resource: "in_flight".to_owned(),
                maximum: Nat::from(limit),
            },
            concurrent_maximum: ConfiguredSafetyLimit {
                resource: "concurrent".to_owned(),
                maximum: Nat::from(limit),
            },
        }
    }

    #[test]
    fn registration_binding_digest_changes_on_any_bound_field() {
        let rep_a = RepresentationType {
            identity: "rep:a".to_owned(),
            revision: Nat::from(1u8),
        };
        let rep_out = RepresentationType {
            identity: "rep:out".to_owned(),
            revision: Nat::from(2u8),
        };
        let reg = mk_reg(RegSpec {
            reg_id: "reg-1",
            kind: RegistrationKind::Operation {
                provided_guarantees: vec![ConditionEntry {
                    key: "g".to_owned(),
                    value: "v".to_owned(),
                }],
            },
            op_id: "op:run",
            prov_id: "prov-1",
            prov_rev: 1,
            slots: vec![InputSlot {
                role: "lhs".to_owned(),
                representation: rep_a,
            }],
            out_type: rep_out,
            conds: vec![ConditionEntry {
                key: "env".to_owned(),
                value: "ok".to_owned(),
            }],
            demand: ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(1u8),
                concurrent: Nat::from(1u8),
            },
        });
        let exp = expect_registration(&reg);
        assert!(admit_provider_certificate(&reg, &exp).is_ok());

        let mut tampered_demand = reg.clone();
        tampered_demand.resource_demand.pending = Nat::from(2u8);
        assert!(admit_provider_certificate(&tampered_demand, &exp).is_err());

        let mut tampered_owner = reg.clone();
        tampered_owner.certificate.owner_certificate_digest = "tampered".to_owned();
        assert!(admit_provider_certificate(&tampered_owner, &exp).is_err());

        let mut tampered_source = reg;
        tampered_source.certificate.source_identity = "other".to_owned();
        assert!(admit_provider_certificate(&tampered_source, &exp).is_err());
    }

    #[test]
    fn verified_route_exposes_checked_reachability_and_selects_lowest_cost() {
        let rep_a = RepresentationType {
            identity: "rep:a".to_owned(),
            revision: Nat::from(1u8),
        };
        let rep_b = RepresentationType {
            identity: "rep:b".to_owned(),
            revision: Nat::from(1u8),
        };
        let rep_out = RepresentationType {
            identity: "rep:out".to_owned(),
            revision: Nat::from(2u8),
        };
        let reg_direct = mk_reg(RegSpec {
            reg_id: "reg-direct",
            kind: RegistrationKind::Operation {
                provided_guarantees: vec![ConditionEntry {
                    key: "g".to_owned(),
                    value: "exact".to_owned(),
                }],
            },
            op_id: "op:eval",
            prov_id: "prov-d",
            prov_rev: 1,
            slots: vec![InputSlot {
                role: "lhs".to_owned(),
                representation: rep_a.clone(),
            }],
            out_type: rep_out.clone(),
            conds: vec![],
            demand: ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(1u8),
                concurrent: Nat::from(1u8),
            },
        });
        let reg_proj = mk_reg(RegSpec {
            reg_id: "reg-proj",
            kind: RegistrationKind::Projection,
            op_id: "op:proj",
            prov_id: "prov-p",
            prov_rev: 1,
            slots: vec![InputSlot {
                role: "src".to_owned(),
                representation: rep_a.clone(),
            }],
            out_type: rep_b.clone(),
            conds: vec![],
            demand: ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(0u8),
                concurrent: Nat::from(0u8),
            },
        });
        let reg_via_b = mk_reg(RegSpec {
            reg_id: "reg-via-b",
            kind: RegistrationKind::Operation {
                provided_guarantees: vec![ConditionEntry {
                    key: "g".to_owned(),
                    value: "exact".to_owned(),
                }],
            },
            op_id: "op:eval",
            prov_id: "prov-b",
            prov_rev: 1,
            slots: vec![InputSlot {
                role: "lhs".to_owned(),
                representation: rep_b,
            }],
            out_type: rep_out.clone(),
            conds: vec![],
            demand: ResourceDemand {
                pending: Nat::from(1u8),
                in_flight: Nat::from(1u8),
                concurrent: Nat::from(1u8),
            },
        });
        let regs = vec![reg_direct, reg_proj, reg_via_b];
        let avails: Vec<ProviderAvailabilityEntry> = regs
            .iter()
            .map(|r| ProviderAvailabilityEntry {
                registration_id: r.registration_id.clone(),
                availability: ProviderAvailability::Available,
            })
            .collect();
        let exps: Vec<CertificateExpectation> = regs.iter().map(expect_registration).collect();
        let demand = RouteDemand {
            operation_identity: "op:eval".to_owned(),
            available_inputs: vec![AvailableInput {
                role: "lhs".to_owned(),
                representation: rep_a,
                token_identity: "tok-0".to_owned(),
            }],
            required_output: rep_out,
            environment_conditions: vec![],
            required_guarantees: vec![ConditionEntry {
                key: "g".to_owned(),
                value: "exact".to_owned(),
            }],
        };
        let bound = DomainBound {
            target_identity: "test:unit".to_owned(),
            index: Nat::from(0u8),
            revision: Nat::from(1u8),
            max_bindings: Nat::from(16u8),
            max_search_steps: Nat::from(16u8),
        };
        let step_direct = CandidateStep {
            registration_id: "reg-direct".to_owned(),
            target_role: None,
            input_sources: vec![("lhs".to_owned(), input_target("lhs", "tok-0"))],
        };
        let step_proj = CandidateStep {
            registration_id: "reg-proj".to_owned(),
            target_role: Some("lhs".to_owned()),
            input_sources: vec![("src".to_owned(), input_target("lhs", "tok-0"))],
        };
        let step_via_b = CandidateStep {
            registration_id: "reg-via-b".to_owned(),
            target_role: None,
            input_sources: vec![("lhs".to_owned(), step_transition_id(&step_proj))],
        };
        let mk_cand = |steps: Vec<CandidateStep>| -> CandidateRoute {
            let path: Vec<String> = steps.iter().map(step_transition_id).collect();
            let draft = CandidateRoute {
                steps: steps.clone(),
                reachability_witness: ReachabilityWitness {
                    path: path.clone(),
                    final_marking: Marking { places: vec![] },
                },
            };
            let fm = build_route_solver_input(&regs, &demand, &bound, &draft)
                .and_then(|ri| path_replay(&ri, &ri.marking, &path))
                .unwrap_or(Marking { places: vec![] });
            CandidateRoute {
                steps,
                reachability_witness: ReachabilityWitness {
                    path,
                    final_marking: fm,
                },
            }
        };
        let c1 = mk_cand(vec![step_direct]);
        let c2 = mk_cand(vec![step_proj, step_via_b]);
        let verified = verify_candidate_route(&regs, &avails, &demand, &exps, &bound, &c2);
        assert!(verified.is_ok());
        if let Ok(v) = verified {
            assert!(v.checked_reachability().is_ok());
        }
        let costs = vec![
            ProviderCostEntry {
                registration_id: "reg-direct".to_owned(),
                cost_input: RouteCostInput {
                    evidence: EvidenceVersion {
                        identifier: "c1".to_owned(),
                        digest: "d1".to_owned(),
                        artifact_path: "a1".to_owned(),
                    },
                    estimated_cost: Nat::from(40u8),
                },
            },
            ProviderCostEntry {
                registration_id: "reg-proj".to_owned(),
                cost_input: RouteCostInput {
                    evidence: EvidenceVersion {
                        identifier: "c2".to_owned(),
                        digest: "d2".to_owned(),
                        artifact_path: "a2".to_owned(),
                    },
                    estimated_cost: Nat::from(5u8),
                },
            },
            ProviderCostEntry {
                registration_id: "reg-via-b".to_owned(),
                cost_input: RouteCostInput {
                    evidence: EvidenceVersion {
                        identifier: "c3".to_owned(),
                        digest: "d3".to_owned(),
                        artifact_path: "a3".to_owned(),
                    },
                    estimated_cost: Nat::from(10u8),
                },
            },
        ];
        let req_id = RequestIdentity {
            kind: "route".to_owned(),
            provenance: "unit".to_owned(),
            revision: Nat::from(1u8),
        };
        let ctx = RouteSelectionContext {
            request_identity: req_id.clone(),
            domain_bound: bound,
            environment_specification: EnvironmentSpecification {
                max_observation_age: Nat::from(5u8),
            },
            capacity_observation: CapacityObservation {
                observed: budget(8),
                observed_at: Nat::from(10u8),
            },
            observed_at: Nat::from(12u8),
            footprint: RequestFootprint {
                reads: vec!["lhs".to_owned()],
                writes: vec!["out".to_owned()],
                effect_class: RequestEffectClass::Pure,
            },
            permission: MeaningPermission::Permitted(req_id, vec![]),
            start_mode: RouteStartMode::ExecuteNow,
        };
        let initial = admission_state_of(
            empty(RequestPolicy::Fifo, budget(10)),
            budget(10),
            AdmissionProvenance {
                future_uses: vec![],
                outstanding_signals: vec![],
            },
        );
        let inspection = CandidateInspection {
            status: InspectionStatus::CandidatesFound,
            candidates: vec![c1, c2],
            residuals: vec![],
        };
        let (_next, outcome) = select_admitted_route(
            &regs,
            &avails,
            &demand,
            &exps,
            &costs,
            &inspection,
            initial,
            &ctx,
        );
        match outcome {
            RouteSelectionOutcome::Selected(route) => {
                assert_eq!(route.registration_path(), vec!["reg-proj", "reg-via-b"]);
                assert_eq!(route.total_estimated_cost(), Nat::from(15u8));
                assert_eq!(route.total_demand().pending, Nat::from(2u8));
            }
            RouteSelectionOutcome::Residual(r) => {
                assert_eq!(format!("{r:?}"), "expected selected route");
            }
        }
    }
}
