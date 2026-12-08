// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use necoherence::semantic_types::{BranchSelector, EffectPoint, MemberTest};
use necoherence::signature_admission::CheckedSignatureGeneration;
use necoherence::type_signatures::{
    CheckedLibrary, OperationContract, OutcomeCause, Shape, SignatureDefinitionShape,
    SignatureGenerationInput, SignaturePort, TypeSignatureLibrary,
};

#[derive(Debug)]
pub enum RenderFailure {
    Generation(Box<necoherence::semantic_exchange::GenerationFailure>),
    Admission(Box<necoherence::signature_admission::AdmissionFailure>),
    InvalidLibrary(necoherence::type_signatures::LibraryCheckFailure),
    UndefinedType(String),
    UndefinedMeaning(necoherence::semantic_types::MeaningFailure),
    InvalidCheckedPlan(String),
    IntegerEncodingFailure(String),
    InvalidJavaTarget,
    JavaEmission(String),
    IdentifierCollision {
        namespace: String,
        name: String,
        first: String,
        second: String,
    },
    InvalidDemand {
        kind: crate::materialization::DemandFailureKind,
        id: String,
    },
    InvalidAssetName,
}
impl std::fmt::Display for RenderFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}
impl std::error::Error for RenderFailure {}

fn is_rust_keyword(value: &str) -> bool {
    matches!(
        value,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
    )
}
fn raw_identifier(value: &str) -> String {
    let mut result = value.replace(|character: char| !character.is_ascii_alphanumeric(), "_");
    if result.is_empty()
        || result
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit())
    {
        result.insert(0, '_');
    }
    result
}
fn name(value: &str) -> String {
    let result = raw_identifier(value);
    if is_rust_keyword(&result) {
        format!("Type_{result}")
    } else {
        result
    }
}
fn field_name(value: &str) -> String {
    let candidate = raw_identifier(value);
    if is_rust_keyword(&candidate) {
        format!("field_{candidate}")
    } else {
        candidate
    }
}
fn product_field_name(value: &str, allow_extras: bool) -> String {
    let candidate = field_name(value);
    if allow_extras && candidate == "extras" {
        "field_extras".to_owned()
    } else {
        candidate
    }
}
fn pascal(value: &str) -> String {
    let mut result: String = value
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut characters = part.chars();
            characters.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + characters.as_str()
            })
        })
        .collect();
    if result.is_empty() {
        return "Operation".to_owned();
    }
    if result
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_digit())
    {
        result.insert(0, 'N');
    }
    result
}
fn snake(value: &str) -> String {
    name(value).to_ascii_lowercase()
}
fn selector_code(selector: &BranchSelector) -> String {
    match selector {
        BranchSelector::InternalTag => {
            "necoherence::semantic_types::BranchSelector::InternalTag".into()
        }
        BranchSelector::Otherwise => {
            "necoherence::semantic_types::BranchSelector::Otherwise".into()
        }
        BranchSelector::Kind(kind) => format!(
            "necoherence::semantic_types::BranchSelector::Kind(necoherence::semantic_types::ValueKind::{kind:?})"
        ),
        BranchSelector::MemberShape(tests) => {
            let entries = tests
                .iter()
                .map(|(key, test)| match test {
                    MemberTest::Absent => format!(
                        "({key:?}.into(),necoherence::semantic_types::MemberTest::Absent)"
                    ),
                    MemberTest::Format(format) => format!(
                        "({key:?}.into(),necoherence::semantic_types::MemberTest::Format({format:?}.into()))"
                    ),
                })
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "necoherence::semantic_types::BranchSelector::MemberShape(vec![{entries}])"
            )
        }
    }
}

mod composition;
mod gleam;
mod java;
mod python;
mod typescript;

pub(crate) fn generated_header_lines(comment: &str) -> [String; 3] {
    [
        format!("{comment} SPDX\u{2d}FileCopyrightText: 2026 barineco"),
        format!("{comment} SPDX\u{2d}License-Identifier: MIT"),
        format!(
            "{comment} Generated by Necoherence {} ({})",
            env!("CARGO_PKG_VERSION"),
            env!("CARGO_PKG_REPOSITORY")
        ),
    ]
}

pub(crate) fn generated_header(comment: &str) -> String {
    generated_header_lines(comment)
        .iter()
        .map(|line| format!("{line}\n"))
        .collect()
}

pub use java::JavaTarget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Rust,
    TypeScript { runtime_module: String },
    Python,
    Java(JavaTarget),
    Gleam,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderOptions {
    pub demand: Option<crate::materialization::MaterializationDemand>,
    pub graph_asset_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedArtifacts {
    pub primary_source: String,
    pub type_stub: Option<String>,
    pub compressed_graph: Vec<u8>,
    pub compressed_graph_sha256: String,
    pub graph_asset_name: String,
}

pub fn render_signature_exchange(
    target: &Target,
    expected: &necoherence::type_signatures::ExpectedSignatureBasis,
    text: &str,
    options: &RenderOptions,
) -> Result<RenderedArtifacts, RenderFailure> {
    if options.graph_asset_name.is_empty() {
        return Err(RenderFailure::InvalidAssetName);
    }
    if let Target::Java(java_target) = target {
        java::validate(java_target)?;
    }
    let input = necoherence::semantic_exchange::decode_signature_generation(text)
        .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?;
    let checked = necoherence::signature_admission::admit_signature_generation(expected, input)
        .map_err(|failure| RenderFailure::Admission(Box::new(failure)))?;
    let scope = crate::materialization::build_materialization_scope(
        &checked.input().signatures,
        &checked.input().entrypoints,
        checked.composition().map(|comp| &comp.problem),
        options.demand.as_ref(),
    )?;
    let canonical_exchange =
        necoherence::semantic_exchange::encode_signature_generation(checked.input())
            .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?;
    let (compressed_graph, compressed_graph_sha256) =
        crate::compressed_asset::compress_graph_asset(&canonical_exchange);
    let (primary_source, type_stub) = match target {
        Target::Rust => (
            render_generation(
                &checked,
                expected,
                &scope,
                &options.graph_asset_name,
                &compressed_graph_sha256,
            )?,
            None,
        ),
        Target::TypeScript { runtime_module } => {
            let (js_src, dts_src) = typescript::render_generation(
                &checked,
                expected,
                &canonical_exchange,
                runtime_module,
                &scope,
                &options.graph_asset_name,
                &compressed_graph_sha256,
            )?;
            (js_src, Some(dts_src))
        }
        Target::Python => {
            let (py_src, pyi_src) = python::render_generation(
                &checked,
                expected,
                &canonical_exchange,
                &scope,
                &options.graph_asset_name,
                &compressed_graph_sha256,
            )?;
            (py_src, Some(pyi_src))
        }
        Target::Java(java_target) => (
            java::render(
                &checked,
                expected,
                &canonical_exchange,
                java_target,
                &scope,
                &options.graph_asset_name,
                &compressed_graph_sha256,
            )?,
            None,
        ),
        Target::Gleam => (
            gleam::render_generation(
                &checked,
                expected,
                &canonical_exchange,
                &scope,
                &options.graph_asset_name,
                &compressed_graph_sha256,
            )?,
            None,
        ),
    };
    Ok(RenderedArtifacts {
        primary_source,
        type_stub,
        compressed_graph,
        compressed_graph_sha256,
        graph_asset_name: options.graph_asset_name.clone(),
    })
}

fn check_meaning(graph: &necoherence::semantic_types::SemanticGraph) -> Result<(), RenderFailure> {
    for node in &graph.nodes {
        necoherence::semantic_validation::check_meaning_defined(
            graph,
            std::slice::from_ref(&node.reference),
        )
        .map_err(RenderFailure::UndefinedMeaning)?;
    }
    Ok(())
}

pub fn render_library(library: &TypeSignatureLibrary) -> Result<String, RenderFailure> {
    let checked = necoherence::type_signatures::check_library(library)
        .map_err(RenderFailure::InvalidLibrary)?;
    render_checked(&checked)
}
pub(crate) fn render_generation(
    checked: &CheckedSignatureGeneration,
    expected: &necoherence::type_signatures::ExpectedSignatureBasis,
    scope: &crate::materialization::MaterializationScope,
    graph_asset_name: &str,
    graph_asset_sha256: &str,
) -> Result<String, RenderFailure> {
    let input = checked.input();
    let checked_library = necoherence::type_signatures::check_library(&input.signatures)
        .map_err(RenderFailure::InvalidLibrary)?;
    if checked.composition().is_none() {
        check_meaning(
            &necoherence::signature_admission::check_type_signatures(checked_library.library())
                .map_err(|failure| RenderFailure::Admission(Box::new(failure)))?,
        )?;
    }
    let table = crate::skeleton::build_skeleton_table_for_public_roots(
        checked_library.library(),
        scope.materialized_public_types.clone(),
    )?;
    let mut output = render_declarations_with_table(&checked_library, &table, true)?;
    render_generation_metadata(
        &mut output,
        input,
        expected,
        scope,
        graph_asset_name,
        graph_asset_sha256,
    )?;
    render_operations(&mut output, input, scope, &table)?;
    if checked.composition().is_some() {
        composition::render(&mut output, checked)?;
    }
    Ok(output)
}

fn render_generation_metadata(
    output: &mut String,
    input: &SignatureGenerationInput,
    expected: &necoherence::type_signatures::ExpectedSignatureBasis,
    scope: &crate::materialization::MaterializationScope,
    graph_asset_name: &str,
    graph_asset_sha256: &str,
) -> Result<(), RenderFailure> {
    let expected_basis = necoherence::semantic_exchange::encode_expected_signature_basis(expected)
        .map_err(|failure| RenderFailure::Generation(Box::new(failure)))?;
    let defs_lit = scope
        .manifest
        .definitions
        .iter()
        .map(|s| format!("{s:?}.to_owned()"))
        .collect::<Vec<_>>()
        .join(",");
    let entries_lit = scope
        .manifest
        .entrypoints
        .iter()
        .map(|s| format!("{s:?}.to_owned()"))
        .collect::<Vec<_>>()
        .join(",");
    let pub_types_lit = scope
        .manifest
        .public_types
        .iter()
        .map(|s| format!("{s:?}.to_owned()"))
        .collect::<Vec<_>>()
        .join(",");
    let types_lit = scope
        .manifest
        .types
        .iter()
        .map(|s| format!("{s:?}.to_owned()"))
        .collect::<Vec<_>>()
        .join(",");
    let mut mat_type_arms = String::new();
    for node in &input.signatures.nodes {
        if scope.is_type_materialized(&node.id) {
            let type_name = name(&node.id);
            mat_type_arms.push_str(&format!("{:?}=>Some({type_name:?}),", node.id));
        }
    }
    let mut mat_def_arms = String::new();
    let mut unmat_def_arms = String::new();
    for def in &input.signatures.definitions {
        let kind = match &def.shape {
            SignatureDefinitionShape::Value(_) => "rt::DefinitionKind::Value",
            SignatureDefinitionShape::Message(_) => "rt::DefinitionKind::Message",
            SignatureDefinitionShape::Operation(_) => "rt::DefinitionKind::Operation",
            SignatureDefinitionShape::Symbol(_) => "rt::DefinitionKind::Symbol",
        };
        if scope.is_definition_materialized(&def.id) {
            mat_def_arms.push_str(&format!(
                "{:?}=>rt::MaterializationLookup::Materialized(rt::MaterializedDefinition{{definition_id:{:?}.to_owned(),wire_identity:{:?}.to_owned(),kind:{kind}}}),",
                def.id, def.id, def.wire_identity
            ));
        } else {
            unmat_def_arms.push_str(&format!(
                "{:?}=>rt::MaterializationLookup::NotMaterialized(rt::NotMaterialized{{target_ref:target_id.to_owned(),materialized_scope_digest:MATERIALIZED_SCOPE_DIGEST.to_owned()}}),",
                def.id
            ));
        }
    }
    let basis = &input.basis;
    let problem_lit = match &basis.problem_sha256 {
        Some(v) => format!("Some({v:?}.to_owned())"),
        None => "None".to_owned(),
    };
    let obs_lit = match &basis.observations_sha256 {
        Some(v) => format!("Some({v:?}.to_owned())"),
        None => "None".to_owned(),
    };
    output.push_str(&format!(
        "pub const SIGNATURE_GENERATION_BASIS:&str={expected_basis:?};\n\
         pub const GRAPH_ASSET_FILE:&str={graph_asset_name:?};\n\
         pub const GRAPH_ASSET_SHA256:&str={graph_asset_sha256:?};\n\
         pub const MATERIALIZED_SCOPE_DIGEST:&str={scope_digest:?};\n\
         pub fn materialization_manifest()->rt::MaterializationManifest{{rt::MaterializationManifest{{definitions:vec![{defs_lit}],entrypoints:vec![{entries_lit}],public_types:vec![{pub_types_lit}],types:vec![{types_lit}]}}}}\n\
         pub fn materialization_requirement()->rt::MaterializationRequirement{{\
         rt::MaterializationRequirement{{basis:necoherence::type_signatures::SignatureGenerationBasis{{\
         signature_schema:{sig_schema:?}.to_owned(),library_identity:{lib_id:?}.to_owned(),library_revision:{lib_rev:?}.to_owned(),\
         profile:necoherence::semantic_types::ProfileRef{{identity:{prof_id:?}.to_owned(),revision:{prof_rev:?}.to_owned(),content_digest:{prof_dig:?}.to_owned()}},\
         graph_sha256:{graph_sha:?}.to_owned(),provenance_sha256:{prov_sha:?}.to_owned(),metadata_sha256:{meta_sha:?}.to_owned(),\
         problem_sha256:{problem_lit},observations_sha256:{obs_lit},entrypoints_sha256:{entry_sha:?}.to_owned()}},materialized_scope_digest:MATERIALIZED_SCOPE_DIGEST.to_owned()}}}}\n\
         pub fn initialize_from_bytes(compressed_bytes:&[u8])->Result<necoherence::signature_admission::CheckedSignatureGeneration,rt::CompressedGraphFailure>{{\
         initialize_from_bytes_with_limit(compressed_bytes,rt::DEFAULT_MAX_DECOMPRESSED_BYTES)}}\n\
         pub fn initialize_from_bytes_with_limit(compressed_bytes:&[u8],max_bytes:usize)->Result<necoherence::signature_admission::CheckedSignatureGeneration,rt::CompressedGraphFailure>{{\
         let expected=necoherence::semantic_exchange::decode_expected_signature_basis(SIGNATURE_GENERATION_BASIS).map_err(rt::CompressedGraphFailure::Generation)?;\
         rt::admit_compressed_signature_generation_with_limit(&expected,GRAPH_ASSET_SHA256,compressed_bytes,max_bytes)}}\n\
         pub fn initialize(checked:&necoherence::signature_admission::CheckedSignatureGeneration)->Result<Context<'_>,rt::GenerationBasisMismatch>{{\
         let required=materialization_requirement().basis;\
         if checked.input().basis!=required{{return Err(rt::GenerationBasisMismatch{{held:checked.input().basis.clone(),required}});}}\
         Ok(Context::from_graph(checked.graph()))}}\n\
         pub fn initialize_with_requirement(checked:&necoherence::signature_admission::CheckedSignatureGeneration,expected:&rt::MaterializationRequirement)->Result<rt::CheckedMaterializationScope,rt::MaterializationAdmissionFailure>{{\
         let held=materialization_requirement();\
         rt::admit_materialization_requirement(checked,&held,materialization_manifest(),expected)}}\n\
         pub fn lookup_type(cx:&Context<'_>,target_id:&str)->rt::MaterializationLookup<rt::MaterializedType>{{\
         let materialized_name:Option<&str>=match target_id{{{mat_type_arms}_=>None}};\
         let found=cx.type_ref(target_id);\
         match (found,materialized_name){{\
         (Some(reference),Some(rust_type))=>rt::MaterializationLookup::Materialized(rt::MaterializedType{{type_id:target_id.to_owned(),rust_type:rust_type.to_owned(),type_ref:reference.clone()}}),\
         (Some(_),None)=>rt::MaterializationLookup::NotMaterialized(rt::NotMaterialized{{target_ref:target_id.to_owned(),materialized_scope_digest:MATERIALIZED_SCOPE_DIGEST.to_owned()}}),\
         (None,_)=>rt::MaterializationLookup::UnknownTarget(rt::UnknownTarget{{target_ref:target_id.to_owned()}})\
         }}}}\n\
         pub fn lookup_definition(target_id:&str)->rt::MaterializationLookup<rt::MaterializedDefinition>{{\
         match target_id{{{mat_def_arms}{unmat_def_arms}_=>rt::MaterializationLookup::UnknownTarget(rt::UnknownTarget{{target_ref:target_id.to_owned()}})}}}}\n\
         pub fn graph(context:&necoherence::signature_admission::CheckedSignatureGeneration)->&necoherence::semantic_types::SemanticGraph{{context.graph()}}\n\
         pub fn annotations(context:&necoherence::signature_admission::CheckedSignatureGeneration)->&[necoherence::type_signatures::Annotation]{{&context.input().signatures.annotations}}\n",
        scope_digest = scope.scope_digest,
        sig_schema = basis.signature_schema,
        lib_id = basis.library_identity,
        lib_rev = basis.library_revision,
        prof_id = basis.profile.identity,
        prof_rev = basis.profile.revision,
        prof_dig = basis.profile.content_digest,
        graph_sha = basis.graph_sha256,
        prov_sha = basis.provenance_sha256,
        meta_sha = basis.metadata_sha256,
        entry_sha = basis.entrypoints_sha256,
    ));
    Ok(())
}

fn unique_identifier(used: &mut std::collections::HashSet<String>, base: String) -> String {
    if used.insert(base.clone()) {
        return base;
    }
    let mut index = 1usize;
    loop {
        let candidate = format!("{base}_{index}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        index += 1;
    }
}

enum ProjectedType {
    PublicNamed {
        rust_type: String,
    },
    AnonComposite {
        rust_type: String,
    },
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
    Sealed {
        tag: String,
    },
    Array {
        nullable: bool,
        item: Box<ProjectedType>,
    },
}

impl ProjectedType {
    fn rust_type(&self) -> String {
        match self {
            Self::PublicNamed { rust_type } | Self::AnonComposite { rust_type } => {
                rust_type.clone()
            }
            Self::Boolean => "bool".to_owned(),
            Self::Integer { .. } => "rt::BigInt".to_owned(),
            Self::Decimal | Self::String { .. } => "String".to_owned(),
            Self::Bytes => "rt::Bytes".to_owned(),
            Self::Unit => "()".to_owned(),
            Self::Unknown | Self::Sealed { .. } => "rt::JsonValue".to_owned(),
            Self::Array { nullable, item } => {
                let inner = item.rust_type();
                if *nullable {
                    format!("Vec<rt::Nullable<{inner}>>")
                } else {
                    format!("Vec<{inner}>")
                }
            }
        }
    }

    fn read_expr(&self, val: &str) -> String {
        match self {
            Self::PublicNamed { rust_type } => {
                format!("<{rust_type} as WireValue>::read_wire(cx,Checked({val}))")
            }
            Self::AnonComposite { rust_type } => {
                format!("{rust_type}::_read_wire_internal(cx,{val})")
            }
            Self::Boolean => format!("_skel_read_bool({val})"),
            Self::Integer { domain } => {
                format!("_skel_read_int(cx,{:?},{val})", domain.as_deref())
            }
            Self::Decimal => format!("_skel_read_dec({val})"),
            Self::String { wrapper } => {
                format!("_skel_read_str(cx,{:?},{val})", wrapper.as_deref())
            }
            Self::Bytes => format!("rt::bytes_decode(cx.profile,{val})"),
            Self::Unit => format!("_skel_read_unit({val})"),
            Self::Unknown | Self::Sealed { .. } => format!("Ok({val})"),
            Self::Array { nullable, item } => {
                if *nullable {
                    format!(
                        "_skel_read_array_with({val},|v|_skel_read_nullable(v,|v|{}))",
                        item.read_expr("v")
                    )
                } else {
                    format!("_skel_read_array_with({val},|v|{})", item.read_expr("v"))
                }
            }
        }
    }

    fn write_expr(&self, val: &str) -> String {
        match self {
            Self::PublicNamed { .. } => format!("WireValue::write_wire({val},cx)"),
            Self::AnonComposite { rust_type } => {
                format!("{rust_type}::_write_wire_internal({val},cx)")
            }
            Self::Boolean => format!("Ok(rt::JsonValue::Bool(*({val})))"),
            Self::Integer { domain } => {
                format!(
                    "rt::integer_encode(cx.profile,{:?},{val})",
                    domain.as_deref()
                )
            }
            Self::Decimal => format!("Ok(rt::JsonValue::Dec(({val}).clone()))"),
            Self::String { wrapper } => {
                format!("_skel_write_str(cx,{:?},{val})", wrapper.as_deref())
            }
            Self::Bytes => format!("rt::bytes_encode(cx.profile,{val})"),
            Self::Unit => format!("{{let _={val};Ok(rt::JsonValue::Null)}}"),
            Self::Unknown => format!("Ok(({val}).clone())"),
            Self::Sealed { tag } => {
                format!("_skel_write_tagged(cx,{tag:?},({val}).clone())")
            }
            Self::Array { nullable, item } => {
                if *nullable {
                    format!(
                        "_skel_write_array_with({val},|v|_skel_write_nullable(v,|v|{}))",
                        item.write_expr("v")
                    )
                } else {
                    format!("_skel_write_array_with({val},|v|{})", item.write_expr("v"))
                }
            }
        }
    }

    fn slot_type(&self, required: bool, nullable: bool, boxed: bool) -> String {
        let base = self.rust_type();
        let boxed_ty = if boxed { format!("Box<{base}>") } else { base };
        let nullable_ty = if nullable {
            format!("rt::Nullable<{boxed_ty}>")
        } else {
            boxed_ty
        };
        if required {
            nullable_ty
        } else {
            format!("Option<{nullable_ty}>")
        }
    }

    fn slot_read_expr(
        &self,
        slot_expr: &str,
        required: bool,
        nullable: bool,
        boxed: bool,
    ) -> String {
        let item_read = if boxed {
            format!("{}.map(Box::new)", self.read_expr("v"))
        } else {
            self.read_expr("v")
        };
        let inner_read = if nullable {
            format!("_skel_read_nullable(v,|v|{item_read})")
        } else {
            item_read
        };
        if required {
            format!("_skel_read_required({slot_expr},|v|{inner_read})")
        } else {
            format!("_skel_read_optional({slot_expr},|v|{inner_read})")
        }
    }

    fn slot_write_expr(
        &self,
        field_expr: &str,
        required: bool,
        nullable: bool,
        boxed: bool,
    ) -> String {
        let val_arg = if boxed { "v.as_ref()" } else { "v" };
        match (required, nullable) {
            (true, false) => {
                let direct = if boxed {
                    format!("{field_expr}.as_ref()")
                } else {
                    format!("&{field_expr}")
                };
                format!("{}.map(Some)", self.write_expr(&direct))
            }
            (true, true) => {
                format!(
                    "_skel_write_nullable(&{field_expr},|v|{}).map(Some)",
                    self.write_expr(val_arg)
                )
            }
            (false, false) => {
                format!(
                    "_skel_write_optional(&{field_expr},|v|{})",
                    self.write_expr(val_arg)
                )
            }
            (false, true) => {
                format!(
                    "_skel_write_optional(&{field_expr},|v|_skel_write_nullable(v,|v|{}))",
                    self.write_expr(val_arg)
                )
            }
        }
    }
}

fn resolve_raw_type<'a>(
    raw_id: &'a str,
    table: &'a crate::skeleton::SkeletonTable,
    node_by_id: &std::collections::HashMap<
        &'a str,
        &'a necoherence::type_signatures::TypeNodeInput,
    >,
    type_prefix: &str,
    visiting: &mut std::collections::HashSet<&'a str>,
) -> Result<ProjectedType, RenderFailure> {
    if table.surface.is_public(raw_id) {
        return Ok(ProjectedType::PublicNamed {
            rust_type: format!("{type_prefix}{}", name(raw_id)),
        });
    }
    let resolved = table.surface.resolve_alias(raw_id);
    if table.surface.is_public(resolved) {
        return Ok(ProjectedType::PublicNamed {
            rust_type: format!("{type_prefix}{}", name(resolved)),
        });
    }
    if table.surface.is_non_alias_anon_composite(resolved) {
        return Ok(ProjectedType::AnonComposite {
            rust_type: format!("{type_prefix}{}", name(resolved)),
        });
    }
    if !visiting.insert(resolved) {
        return Err(RenderFailure::InvalidCheckedPlan(format!(
            "cyclic inline expansion on {resolved}"
        )));
    }
    let node = node_by_id
        .get(resolved)
        .copied()
        .ok_or_else(|| RenderFailure::UndefinedType(resolved.to_owned()))?;
    let projected = match &node.shape {
        Shape::Boolean(_) => ProjectedType::Boolean,
        Shape::Integer(spec) => ProjectedType::Integer {
            domain: spec.domain.clone(),
        },
        Shape::Decimal(_) => ProjectedType::Decimal,
        Shape::String(spec) => ProjectedType::String {
            wrapper: spec.wrapper.clone(),
        },
        Shape::Bytes(_) | Shape::RawBody { .. } => ProjectedType::Bytes,
        Shape::Unit => ProjectedType::Unit,
        Shape::Unknown(_) => ProjectedType::Unknown,
        Shape::Sealed { tag, .. } => ProjectedType::Sealed { tag: tag.clone() },
        Shape::Array(spec) => {
            let item =
                resolve_raw_type(&spec.item.type_id, table, node_by_id, type_prefix, visiting)?;
            ProjectedType::Array {
                nullable: spec.item.nullable,
                item: Box::new(item),
            }
        }
        Shape::Opaque { .. } | Shape::Never | Shape::Product(_) | Shape::TaggedUnion(_) => {
            visiting.remove(resolved);
            return Err(RenderFailure::UndefinedType(node.id.clone()));
        }
        Shape::Alias { .. } => {
            visiting.remove(resolved);
            return Err(RenderFailure::InvalidCheckedPlan(format!(
                "unresolved alias {resolved}"
            )));
        }
    };
    visiting.remove(resolved);
    Ok(projected)
}

fn render_port_record(
    output: &mut String,
    record_name: &str,
    ports: &[SignaturePort],
    table: &crate::skeleton::SkeletonTable,
    node_by_id: &std::collections::HashMap<&str, &necoherence::type_signatures::TypeNodeInput>,
) -> Result<(), RenderFailure> {
    output.push_str(&format!(
        "#[derive(Debug,Clone,PartialEq)] pub struct {record_name} {{"
    ));
    let mut used = std::collections::HashSet::new();
    for port in ports {
        let native = unique_identifier(&mut used, field_name(&port.id));
        let projected = resolve_raw_type(
            &port.contract.type_id,
            table,
            node_by_id,
            "super::",
            &mut std::collections::HashSet::new(),
        )?;
        let slot_ty = projected.slot_type(port.contract.required, port.contract.nullable, false);
        output.push_str(&format!("pub {native}:{slot_ty},"));
    }
    output.push_str("}\n");
    Ok(())
}
fn operation_completion_predicate(operation: &OperationContract) -> String {
    operation
        .outcomes
        .iter()
        .filter(|outcome| {
            matches!(outcome.cause, OutcomeCause::ExternalCondition { .. })
                && outcome.form == necoherence::type_signatures::OutcomeForm::DeclaredFailure
        })
        .map(|outcome| format!("outcome.0=={:?}", outcome.id))
        .chain(std::iter::once("false".to_owned()))
        .collect::<Vec<_>>()
        .join("||")
}
fn render_operations(
    output: &mut String,
    input: &SignatureGenerationInput,
    scope: &crate::materialization::MaterializationScope,
    table: &crate::skeleton::SkeletonTable,
) -> Result<(), RenderFailure> {
    let node_by_id: std::collections::HashMap<&str, &necoherence::type_signatures::TypeNodeInput> =
        input
            .signatures
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
    output.push_str("pub mod signature_operations {\nuse super::*;\n");
    for definition in &input.signatures.definitions {
        if !scope.is_definition_materialized(&definition.id) {
            continue;
        }
        let SignatureDefinitionShape::Operation(operation) = &definition.shape else {
            continue;
        };
        let type_name = pascal(&definition.wire_identity);
        render_port_record(
            output,
            &format!("{type_name}Input"),
            &operation.inputs,
            table,
            &node_by_id,
        )?;
        for (index, outcome) in operation.outcomes.iter().enumerate() {
            render_port_record(
                output,
                &format!("{type_name}Outcome{index}"),
                &outcome.value_ports,
                table,
                &node_by_id,
            )?;
        }
        output.push_str(&format!(
            "#[derive(Debug,Clone,PartialEq)] pub enum {type_name}Result {{"
        ));
        for index in 0..operation.outcomes.len() {
            output.push_str(&format!("Outcome{index}({type_name}Outcome{index}),"));
        }
        output.push_str("}\n");
        output.push_str(&format!(
            "impl {type_name}Result {{ pub fn outcome_id(&self)->&'static str{{match {} {{",
            if operation.outcomes.is_empty() {
                "*self"
            } else {
                "self"
            }
        ));
        for (index, outcome) in operation.outcomes.iter().enumerate() {
            output.push_str(&format!("Self::Outcome{index}(..)=>{:?},", outcome.id));
        }
        output.push_str("}}}\n");
        if operation.effect == EffectPoint::HttpRequestResponse {
            let function = snake(&definition.wire_identity);
            let external = operation_completion_predicate(operation);
            output.push_str(&format!(
                "pub fn {function}_prepare(binding:necoherence::semantic_execution::NetworkBinding<{type_name}Input,{type_name}Result>,input:{type_name}Input)->Result<necoherence::semantic_execution::BindingPreparedCall<{type_name}Result>,necoherence::semantic_execution::ExecutionFailure>{{\
                   necoherence::semantic_execution::prepare_call(&binding,&input,|outcome|necoherence::semantic_composition::OutcomeId(outcome.outcome_id().into()),|outcome|{external})\
                 }}\n"
            ));
        }
    }
    output.push_str("}\npub use signature_operations::*;\n");
    Ok(())
}

pub fn render_checked(checked: &CheckedLibrary) -> Result<String, RenderFailure> {
    render_checked_with_composition(checked, &[])
}

fn render_checked_with_composition(
    checked: &CheckedLibrary,
    composition_ids: &[String],
) -> Result<String, RenderFailure> {
    check_meaning(
        &necoherence::signature_admission::check_type_signatures(checked.library())
            .map_err(|failure| RenderFailure::Admission(Box::new(failure)))?,
    )?;
    render_declarations(checked, composition_ids)
}

fn render_rust_skeleton_helpers(output: &mut String) {
    output.push_str(
        "#[allow(dead_code)] fn _skel_read_unit(value:rt::JsonValue)->Result<(),rt::RuntimeFailure>{match value{rt::JsonValue::Null=>Ok(()),_=>Err(rt::representation(\"unit\"))}}
#[allow(dead_code)] fn _skel_read_bool(value:rt::JsonValue)->Result<bool,rt::RuntimeFailure>{match value{rt::JsonValue::Bool(v)=>Ok(v),_=>Err(rt::representation(\"boolean\"))}}
#[allow(dead_code)] fn _skel_write_int(cx:&Context<'_>,index:usize,domain:Option<&str>,value:&rt::BigInt)->Result<rt::JsonValue,rt::RuntimeFailure>{let raw=rt::integer_encode(cx.profile,domain,value)?;cx.validate(index,&raw)?;Ok(raw)}
#[allow(dead_code)] fn _skel_read_int(cx:&Context<'_>,domain:Option<&str>,value:rt::JsonValue)->Result<rt::BigInt,rt::RuntimeFailure>{rt::integer_decode(cx.profile,domain,value)}
#[allow(dead_code)] fn _skel_read_dec(mut value:rt::JsonValue)->Result<String,rt::RuntimeFailure>{match value{rt::JsonValue::Dec(ref mut v)=>Ok(std::mem::take(v)),_=>Err(rt::representation(\"decimal\"))}}
#[allow(dead_code)] fn _skel_write_str(cx:&Context<'_>,wrapper:Option<&str>,value:&str)->Result<rt::JsonValue,rt::RuntimeFailure>{match wrapper{Some(name)=>rt::wrap_encode(cx.profile,name,value.to_owned()),None=>Ok(rt::JsonValue::Str(value.to_owned()))}}
#[allow(dead_code)] fn _skel_read_str(cx:&Context<'_>,wrapper:Option<&str>,mut value:rt::JsonValue)->Result<String,rt::RuntimeFailure>{match wrapper{Some(name)=>rt::wrap_decode(cx.profile,name,value),None=>match value{rt::JsonValue::Str(ref mut v)=>Ok(std::mem::take(v)),_=>Err(rt::representation(\"string\"))}}}
#[allow(dead_code)] fn _skel_read_array_with<T,F:FnMut(rt::JsonValue)->Result<T,rt::RuntimeFailure>>(mut value:rt::JsonValue,mut f:F)->Result<Vec<T>,rt::RuntimeFailure>{match value{rt::JsonValue::Arr(ref mut items)=>{let mut out=Vec::with_capacity(items.len());for item in std::mem::take(items){out.push(f(item)?);}Ok(out)},_=>Err(rt::representation(\"array\"))}}
#[allow(dead_code)] fn _skel_write_array_with<T,F:FnMut(&T)->Result<rt::JsonValue,rt::RuntimeFailure>>(items:&[T],mut f:F)->Result<rt::JsonValue,rt::RuntimeFailure>{let mut out=Vec::with_capacity(items.len());for item in items{out.push(f(item)?);}Ok(rt::JsonValue::Arr(out))}
#[allow(dead_code)] fn _skel_read_nullable<T,F:FnOnce(rt::JsonValue)->Result<T,rt::RuntimeFailure>>(value:rt::JsonValue,f:F)->Result<rt::Nullable<T>,rt::RuntimeFailure>{match value{rt::JsonValue::Null=>Ok(rt::Nullable::Null),other=>f(other).map(rt::Nullable::Value)}}
#[allow(dead_code)] fn _skel_write_nullable<T,F:FnOnce(&T)->Result<rt::JsonValue,rt::RuntimeFailure>>(value:&rt::Nullable<T>,f:F)->Result<rt::JsonValue,rt::RuntimeFailure>{match value{rt::Nullable::Null=>Ok(rt::JsonValue::Null),rt::Nullable::Value(inner)=>f(inner)}}
#[allow(dead_code)] fn _skel_read_required<T,F:FnOnce(rt::JsonValue)->Result<T,rt::RuntimeFailure>>(slot:Option<rt::JsonValue>,f:F)->Result<T,rt::RuntimeFailure>{match slot{Some(v)=>f(v),None=>Err(rt::representation(\"missing required field\"))}}
#[allow(dead_code)] fn _skel_read_optional<T,F:FnOnce(rt::JsonValue)->Result<T,rt::RuntimeFailure>>(slot:Option<rt::JsonValue>,f:F)->Result<Option<T>,rt::RuntimeFailure>{match slot{Some(v)=>f(v).map(Some),None=>Ok(None)}}
#[allow(dead_code)] fn _skel_write_optional<T,F:FnOnce(&T)->Result<rt::JsonValue,rt::RuntimeFailure>>(value:&Option<T>,f:F)->Result<Option<rt::JsonValue>,rt::RuntimeFailure>{match value{Some(v)=>f(v).map(Some),None=>Ok(None)}}
#[allow(dead_code)] fn _skel_write_product(fields:Vec<(&str,Option<rt::JsonValue>)>,extras:Option<&[(String,rt::JsonValue)]>)->Result<rt::JsonValue,rt::RuntimeFailure>{let mut members=Vec::new();if let Some(extra)=extras{members.extend(extra.iter().cloned());}for (key,slot) in fields{if let Some(val)=slot{members.push((key.into(),val));}}Ok(rt::JsonValue::Obj(members))}
#[allow(dead_code)] fn _skel_read_product(value:rt::JsonValue,keys:&[&str],allow_extras:bool,tag_key:Option<&str>)->Result<(Vec<Option<rt::JsonValue>>,Vec<(String,rt::JsonValue)>),rt::RuntimeFailure>{let mut members=rt::object(value)?;let mut slots=Vec::with_capacity(keys.len());for key in keys{let found=match members.iter().position(|member|member.0==*key){Some(pos)=>Some(members.remove(pos).1),None=>None};slots.push(found);}if !allow_extras{if let Some(tag)=tag_key{if !keys.contains(&tag){members.retain(|member|member.0!=tag);}}if !members.is_empty(){return Err(rt::representation(\"unexpected member\"));}}Ok((slots,members))}
#[allow(dead_code)] fn _skel_write_tagged(cx:&Context<'_>,tag:&str,value:rt::JsonValue)->Result<rt::JsonValue,rt::RuntimeFailure>{rt::with_member(&cx.profile.tag.as_ref().ok_or_else(||rt::representation(\"tag model\"))?.key,tag,value)}
#[allow(dead_code)] fn _skel_select_branch(cx:&Context<'_>,branches:&[(necoherence::semantic_types::BranchSelector,&str)],value:&rt::JsonValue)->Result<usize,rt::RuntimeFailure>{for (pos,(selector,wire_tag)) in branches.iter().enumerate(){if rt::branch_selector_matches(cx.prepared().metadata(),selector,wire_tag,value){return Ok(pos);}}Err(rt::representation(\"union branch\"))}
",
    );
}

#[derive(Clone, Copy)]
enum CompositeEmitMode {
    Public { index: usize },
    Internal,
}

fn emit_composite_impl(
    output: &mut String,
    type_name: &str,
    mode: CompositeEmitMode,
    write_body: &str,
    read_body: &str,
    emit_read_index: bool,
) {
    match mode {
        CompositeEmitMode::Public { index } => {
            output.push_str(&format!(
                "impl WireValue for {type_name} {{ fn write_wire(&self,cx:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{let _=cx;{write_body}}} fn read_wire(cx:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{let _=cx;let value=value.into_value();{read_body}}}"
            ));
            if emit_read_index {
                output.push_str(&format!(" fn read_index()->Option<usize>{{Some({index})}}"));
            }
            output.push_str(" }\n");
        }
        CompositeEmitMode::Internal => {
            output.push_str(&format!(
                "impl {type_name} {{ #[allow(dead_code)] fn _write_wire_internal(&self,cx:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{let _=cx;{write_body}}} #[allow(dead_code)] fn _read_wire_internal(cx:&Context<'_>,value:rt::JsonValue)->Result<Self,rt::RuntimeFailure>{{let _=cx;{read_body}}} }}\n"
            ));
        }
    }
}

struct RustRenderContext<'a> {
    table: &'a crate::skeleton::SkeletonTable,
    node_by_id: std::collections::HashMap<&'a str, &'a necoherence::type_signatures::TypeNodeInput>,
    tag_key: Option<&'a str>,
}

fn render_composite_node(
    output: &mut String,
    parent_raw_id: &str,
    type_name: &str,
    effective_node: &necoherence::type_signatures::TypeNodeInput,
    ctx: &RustRenderContext<'_>,
    mode: CompositeEmitMode,
) -> Result<(), RenderFailure> {
    let table = ctx.table;
    let node_by_id = &ctx.node_by_id;
    let tag_key = ctx.tag_key;
    match &effective_node.shape {
        Shape::Product(spec) => {
            let allow_extras = !matches!(
                spec.extras,
                necoherence::type_signatures::SignatureExtraMembers::Reject
            );
            let mut used_fields = std::collections::HashSet::new();
            if allow_extras {
                used_fields.insert("extras".to_owned());
            }
            let field_names: Vec<String> = spec
                .fields
                .iter()
                .map(|field| {
                    unique_identifier(
                        &mut used_fields,
                        product_field_name(&field.wire_name, allow_extras),
                    )
                })
                .collect();
            let wire_keys: Vec<String> = spec
                .fields
                .iter()
                .map(|field| format!("{:?}", field.wire_name))
                .collect();
            output.push_str(&format!(
                "#[derive(Debug,Clone,PartialEq)] pub struct {type_name} {{"
            ));
            let mut write_pairs = Vec::with_capacity(spec.fields.len());
            let mut read_fields = Vec::with_capacity(spec.fields.len());
            for (field, native) in spec.fields.iter().zip(&field_names) {
                let boxed = table.needs_box(parent_raw_id, &field.slot.type_id);
                let projected = resolve_raw_type(
                    &field.slot.type_id,
                    table,
                    node_by_id,
                    "",
                    &mut std::collections::HashSet::new(),
                )?;
                let slot_ty = projected.slot_type(field.slot.required, field.slot.nullable, boxed);
                output.push_str(&format!("pub {native}:{slot_ty},"));
                let write_expr = projected.slot_write_expr(
                    &format!("self.{native}"),
                    field.slot.required,
                    field.slot.nullable,
                    boxed,
                );
                write_pairs.push(format!("({:?},{write_expr}?)", field.wire_name));
                let read_expr = projected.slot_read_expr(
                    "iter.next().flatten()",
                    field.slot.required,
                    field.slot.nullable,
                    boxed,
                );
                read_fields.push(format!("{native}:{read_expr}?,"));
            }
            if allow_extras {
                output.push_str("pub extras:Vec<(String,rt::JsonValue)>");
            }
            output.push_str("}\n");
            let extras_arg = if allow_extras {
                "Some(self.extras.as_slice())"
            } else {
                "None"
            };
            let write_body = format!(
                "_skel_write_product(vec![{}],{extras_arg})",
                write_pairs.join(",")
            );
            let members_binding = if allow_extras { "members" } else { "_members" };
            let slots_binding = if spec.fields.is_empty() {
                "_slots"
            } else {
                "slots"
            };
            let mut read_body = format!(
                "let ({slots_binding},{members_binding})=_skel_read_product(value,&[{}],{allow_extras},{tag_key:?})?;",
                wire_keys.join(",")
            );
            if !spec.fields.is_empty() {
                read_body.push_str("let mut iter=slots.into_iter();");
            }
            read_body.push_str("Ok(Self{");
            for field_init in read_fields {
                read_body.push_str(&field_init);
            }
            if allow_extras {
                read_body.push_str("extras:members,");
            }
            read_body.push_str("})");
            emit_composite_impl(output, type_name, mode, &write_body, &read_body, true);
        }
        Shape::Array(spec) => {
            let item = resolve_raw_type(
                &spec.item.type_id,
                table,
                node_by_id,
                "",
                &mut std::collections::HashSet::new(),
            )?;
            let item_ty = item.rust_type();
            let elem_ty = if spec.item.nullable {
                format!("rt::Nullable<{item_ty}>")
            } else {
                item_ty
            };
            output.push_str(&format!(
                "#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub Vec<{elem_ty}>);\n"
            ));
            let write_body = if spec.item.nullable {
                format!(
                    "_skel_write_array_with(&self.0,|v|_skel_write_nullable(v,|v|{}))",
                    item.write_expr("v")
                )
            } else {
                format!(
                    "_skel_write_array_with(&self.0,|v|{})",
                    item.write_expr("v")
                )
            };
            let read_body = if spec.item.nullable {
                format!(
                    "_skel_read_array_with(value,|v|_skel_read_nullable(v,|v|{})).map(Self)",
                    item.read_expr("v")
                )
            } else {
                format!(
                    "_skel_read_array_with(value,|v|{}).map(Self)",
                    item.read_expr("v")
                )
            };
            emit_composite_impl(output, type_name, mode, &write_body, &read_body, true);
        }
        Shape::TaggedUnion(spec) => {
            let mut used_variants = std::collections::HashSet::new();
            let variant_names: Vec<String> = spec
                .branches
                .iter()
                .map(|branch| unique_identifier(&mut used_variants, name(&branch.wire_tag)))
                .collect();
            output.push_str(&format!(
                "#[derive(Debug,Clone,PartialEq)] pub enum {type_name} {{"
            ));
            let mut write_arms = Vec::with_capacity(spec.branches.len());
            let mut read_arms = Vec::with_capacity(spec.branches.len());
            for (pos, (branch, variant)) in spec.branches.iter().zip(&variant_names).enumerate() {
                let boxed = table.needs_box(parent_raw_id, &branch.target);
                let projected = resolve_raw_type(
                    &branch.target,
                    table,
                    node_by_id,
                    "",
                    &mut std::collections::HashSet::new(),
                )?;
                let payload_ty = if boxed {
                    format!("Box<{}>", projected.rust_type())
                } else {
                    projected.rust_type()
                };
                output.push_str(&format!("{variant}({payload_ty}),"));
                let val_arg = if boxed { "value.as_ref()" } else { "value" };
                let raw_expr = projected.write_expr(val_arg);
                if branch.selector == BranchSelector::InternalTag {
                    write_arms.push(format!(
                        "Self::{variant}(value)=>_skel_write_tagged(cx,{:?},{raw_expr}?),",
                        branch.wire_tag
                    ));
                } else {
                    write_arms.push(format!("Self::{variant}(value)=>{raw_expr},"));
                }
                let read_expr = projected.read_expr("value");
                if boxed {
                    read_arms.push(format!(
                        "{pos}=>Ok(Self::{variant}(Box::new({read_expr}?))),",
                    ));
                } else {
                    read_arms.push(format!("{pos}=>Ok(Self::{variant}({read_expr}?)),"));
                }
            }
            output.push_str("}\n");
            if spec.branches.is_empty() {
                emit_composite_impl(
                    output,
                    type_name,
                    mode,
                    "match *self{}",
                    "let _=value;Err(rt::representation(\"union branch\"))",
                    true,
                );
            } else {
                let write_body = format!("match self{{{}}}", write_arms.join(""));
                let branch_entries: Vec<String> = spec
                    .branches
                    .iter()
                    .map(|branch| {
                        format!(
                            "({},{:?})",
                            selector_code(&branch.selector),
                            branch.wire_tag
                        )
                    })
                    .collect();
                let read_body = format!(
                    "match _skel_select_branch(cx,&[{}],&value)?{{{}_=>Err(rt::representation(\"union branch\"))}}",
                    branch_entries.join(","),
                    read_arms.join("")
                );
                emit_composite_impl(output, type_name, mode, &write_body, &read_body, true);
            }
        }
        Shape::Never => {
            output.push_str(&format!(
                "#[derive(Debug,Clone,PartialEq)] pub enum {type_name} {{}}\n"
            ));
            emit_composite_impl(
                output,
                type_name,
                mode,
                "match *self{}",
                "let _=value;Err(rt::representation(\"never\"))",
                false,
            );
        }
        _ => {
            return Err(RenderFailure::InvalidCheckedPlan(format!(
                "non-composite node {} passed to composite renderer",
                effective_node.id
            )));
        }
    }
    Ok(())
}

fn render_declarations(
    checked: &CheckedLibrary,
    composition_ids: &[String],
) -> Result<String, RenderFailure> {
    let table = crate::skeleton::build_skeleton_table(checked.library(), composition_ids)?;
    render_declarations_with_table(checked, &table, false)
}

fn render_declarations_with_table(
    checked: &CheckedLibrary,
    table: &crate::skeleton::SkeletonTable,
    exchange_mode: bool,
) -> Result<String, RenderFailure> {
    let mut output = generated_header("//");
    let context_ctors = if exchange_mode {
        "fn from_graph(graph:&'a SemanticGraph)->Self{"
    } else {
        "pub fn new(generation:&'a necoherence::signature_admission::CheckedSignatureGeneration)->Self{Self::from_graph(generation.graph())}\
         pub fn from_graph(graph:&'a SemanticGraph)->Self{"
    };
    output.push_str(&format!(
        "use necoherence::semantic_codegen_runtime as rt;\n\
         use necoherence::semantic_types::{{SemanticGraph,VersionedSemanticProfile,ValueDecision}};\n\
         pub struct Checked(rt::JsonValue);\n\
         impl Checked{{fn into_value(self)->rt::JsonValue{{self.0}}}}\n\
         pub struct Context<'a>{{profile:&'a VersionedSemanticProfile,validator:necoherence::semantic_validation::PreparedValidator<'a>,references:Vec<Option<&'a necoherence::semantic_types::TypeRef>>,by_id:std::collections::HashMap<&'a str,&'a necoherence::semantic_types::TypeRef>}}\n\
         impl<'a> Context<'a>{{\
           {context_ctors}\
             let mut by_id=std::collections::HashMap::with_capacity(graph.nodes.len());\
             for node in &graph.nodes{{by_id.entry(node.reference.definition_name.as_ref()).or_insert(&node.reference);}}\
             let references=TYPE_IDS.iter().map(|id|by_id.get(id).copied()).collect();\
             let validator=necoherence::semantic_validation::PreparedValidator::new(graph,necoherence::semantic_validation::FormatWorkspace::empty());\
             Self{{profile:graph.profile(),validator,references,by_id}}\
           }}\
           fn prepared(&self)->&necoherence::semantic_validation::PreparedValidator<'a>{{&self.validator}}\
           pub fn type_ref(&self,target_id:&str)->Option<&'a necoherence::semantic_types::TypeRef>{{self.by_id.get(target_id).copied()}}\
           pub fn validate_value(&self,target_id:&str,value:&rt::JsonValue)->Result<(),rt::RuntimeFailure>{{let reference=self.type_ref(target_id).ok_or_else(||rt::representation(\"unknown target type\"))?;self.decide(reference,value)}}\
           fn decide(&self,reference:&necoherence::semantic_types::TypeRef,value:&rt::JsonValue)->Result<(),rt::RuntimeFailure>{{\
             let decision=self.prepared().with_empty_workspace().accepts_value(reference,value);\
             match decision{{ValueDecision::Accepted=>Ok(()),ValueDecision::Rejected(failure)=>Err(rt::RuntimeFailure::Validation(necoherence::semantic_validation::ValidationFailure::Value(failure))),ValueDecision::Unresolved(obligations)=>Err(rt::RuntimeFailure::Validation(necoherence::semantic_validation::ValidationFailure::Unresolved(obligations)))}}\
           }}\
           fn validate(&self,index:usize,value:&rt::JsonValue)->Result<(),rt::RuntimeFailure>{{\
             let reference=self.references.get(index).copied().flatten().ok_or_else(||rt::representation(\"generated type reference\"))?;\
             self.decide(reference,value)\
           }}\
           fn check<T:WireValue>(&self,reference:&necoherence::semantic_types::TypeRef,value:rt::JsonValue)->Result<Checked,rt::RuntimeFailure>{{self.decide(reference,&value)?;self.own::<T>(reference,&value)?;Ok(Checked(value))}}\
           fn own<T:WireValue>(&self,reference:&necoherence::semantic_types::TypeRef,value:&rt::JsonValue)->Result<(),rt::RuntimeFailure>{{match T::read_index(){{Some(index) if self.references.get(index).copied().flatten()!=Some(reference)=>self.validate(index,value),_=>Ok(())}}}}\
           fn checked_for<T:WireValue>(&self,value:rt::JsonValue)->Result<Checked,rt::RuntimeFailure>{{if let Some(index)=T::read_index(){{self.validate(index,&value)?;}}Ok(Checked(value))}}\
         }}\n\
         pub trait WireValue: Sized {{\
         fn write_wire(&self,cx:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>;\
         fn read_wire(cx:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>;\
         fn read_index()->Option<usize>{{None}}\
         }}\n\
         pub struct DefaultDecoded<T>{{typed_value:T,defaulted:necoherence::semantic_validation::DefaultedValue}}\n\
         impl<T> DefaultDecoded<T>{{\
           pub fn value(&self)->&T{{&self.typed_value}}\
           pub fn into_value(self)->T{{self.typed_value}}\
           pub fn applications(&self)->&[necoherence::semantic_validation::DefaultApplication]{{self.defaulted.applications()}}\
           pub fn write_wire(&self)->&rt::JsonValue{{self.defaulted.value()}}\
           pub fn encode(&self)->Result<String,rt::RuntimeFailure>{{rt::encode_json(self.defaulted.value())}}\
         }}\n\
         pub fn decode<T:WireValue>(cx:&Context<'_>,reference:&necoherence::semantic_types::TypeRef,wire_text:&str)->Result<T,rt::RuntimeFailure>{{\
           let value=rt::decode_json(wire_text)?;\
           let checked=cx.check::<T>(reference,value)?;T::read_wire(cx,checked)\
         }}\n\
         pub fn decode_with_defaults<T:WireValue>(cx:&Context<'_>,reference:&necoherence::semantic_types::TypeRef,wire_text:&str)->Result<DefaultDecoded<T>,rt::RuntimeFailure>{{\
           let defaulted=necoherence::semantic_validation::decode_with_defaults(cx.prepared(),reference,wire_text).map_err(rt::RuntimeFailure::Defaults)?;\
           cx.own::<T>(reference,defaulted.value())?;\
           let typed_value=T::read_wire(cx,Checked(defaulted.value().clone()))?;\
           Ok(DefaultDecoded{{typed_value,defaulted}})\
         }}\n",
    ));
    render_rust_skeleton_helpers(&mut output);
    let public_nodes: Vec<&necoherence::type_signatures::TypeNodeInput> = checked
        .library()
        .nodes
        .iter()
        .filter(|node| table.surface.is_public(&node.id))
        .collect();
    output.push_str("const TYPE_IDS:&[&str]=&[");
    for node in &public_nodes {
        output.push_str(&format!("{:?},", node.id));
    }
    output.push_str("];\n");
    let tag_key = checked
        .library()
        .profile
        .tag
        .as_ref()
        .map(|model| model.key.as_str());
    let ctx = RustRenderContext {
        table,
        node_by_id: checked
            .library()
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect(),
        tag_key,
    };
    for (index, node) in public_nodes.iter().enumerate() {
        let type_name = name(&node.id);
        let resolved_id = table.surface.resolve_alias(&node.id);
        if matches!(node.shape, Shape::Alias { .. })
            && table.surface.is_public(resolved_id)
            && resolved_id != node.id
        {
            output.push_str(&format!("pub type {type_name}={};\n", name(resolved_id)));
            continue;
        }
        let meta = table
            .meta(&node.id)
            .ok_or_else(|| RenderFailure::UndefinedType(node.id.clone()))?;
        let skeleton = table
            .shape(meta.closed_skeleton)
            .ok_or_else(|| RenderFailure::InvalidCheckedPlan("missing closed skeleton".into()))?;
        let effective_node = ctx
            .node_by_id
            .get(resolved_id)
            .copied()
            .ok_or_else(|| RenderFailure::UndefinedType(resolved_id.to_owned()))?;
        match skeleton {
            crate::skeleton::SkeletonShape::Unknown => output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub rt::JsonValue); impl WireValue for {type_name} {{ fn write_wire(&self,_:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{Ok(self.0.clone())}} fn read_wire(_:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{Ok(Self(value.into_value()))}} fn read_index()->Option<usize>{{Some({index})}} }}\n")),
            crate::skeleton::SkeletonShape::Unit => output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}; impl WireValue for {type_name} {{ fn write_wire(&self,_:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{Ok(rt::JsonValue::Null)}} fn read_wire(_:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{_skel_read_unit(value.into_value()).map(|()|Self)}} fn read_index()->Option<usize>{{Some({index})}} }}\n")),
            crate::skeleton::SkeletonShape::Boolean => output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub bool); impl WireValue for {type_name} {{ fn write_wire(&self,_:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{Ok(rt::JsonValue::Bool(self.0))}} fn read_wire(_:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{_skel_read_bool(value.into_value()).map(Self)}} fn read_index()->Option<usize>{{Some({index})}} }}\n")),
            crate::skeleton::SkeletonShape::Integer { domain } => {
                let domain_lit = format!("{:?}", domain.as_deref());
                output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub rt::BigInt); impl WireValue for {type_name} {{ fn write_wire(&self,cx:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{_skel_write_int(cx,{index},{domain_lit},&self.0)}} fn read_wire(cx:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{_skel_read_int(cx,{domain_lit},value.into_value()).map(Self)}} fn read_index()->Option<usize>{{Some({index})}} }}\n"));
            }
            crate::skeleton::SkeletonShape::Decimal => output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub String); impl WireValue for {type_name} {{ fn write_wire(&self,_:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{Ok(rt::JsonValue::Dec(self.0.clone()))}} fn read_wire(_:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{_skel_read_dec(value.into_value()).map(Self)}} fn read_index()->Option<usize>{{Some({index})}} }}\n")),
            crate::skeleton::SkeletonShape::String { wrapper } => {
                let wrapper_lit = format!("{:?}", wrapper.as_deref());
                output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub String); impl {type_name} {{ pub fn examples()->&'static[&'static str]{{&["));
                if let Shape::String(spec) = &effective_node.shape {
                    for example in &spec.examples {
                        output.push_str(&format!("{example:?},"));
                    }
                }
                output.push_str(&format!("]}} }} impl WireValue for {type_name} {{ fn write_wire(&self,cx:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{_skel_write_str(cx,{wrapper_lit},&self.0)}} fn read_wire(cx:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{_skel_read_str(cx,{wrapper_lit},value.into_value()).map(Self)}} fn read_index()->Option<usize>{{Some({index})}} }}\n"));
            }
            crate::skeleton::SkeletonShape::Bytes => output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub rt::Bytes); impl WireValue for {type_name} {{ fn write_wire(&self,cx:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{rt::bytes_encode(cx.profile,&self.0)}} fn read_wire(cx:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{rt::bytes_decode(cx.profile,value.into_value()).map(Self)}} fn read_index()->Option<usize>{{Some({index})}} }}\n")),
            crate::skeleton::SkeletonShape::Product { .. }
            | crate::skeleton::SkeletonShape::Array { .. }
            | crate::skeleton::SkeletonShape::TaggedUnion { .. }
            | crate::skeleton::SkeletonShape::Never => {
                render_composite_node(
                    &mut output,
                    &node.id,
                    &type_name,
                    effective_node,
                    &ctx,
                    CompositeEmitMode::Public { index },
                )?;
            }
            crate::skeleton::SkeletonShape::Sealed { tag, .. } => output.push_str(&format!("#[derive(Debug,Clone,PartialEq)] pub struct {type_name}(pub rt::JsonValue); impl WireValue for {type_name} {{ fn write_wire(&self,cx:&Context<'_>)->Result<rt::JsonValue,rt::RuntimeFailure>{{_skel_write_tagged(cx,{tag:?},self.0.clone())}} fn read_wire(_:&Context<'_>,value:Checked)->Result<Self,rt::RuntimeFailure>{{Ok(Self(value.into_value()))}} fn read_index()->Option<usize>{{Some({index})}} }}\n")),
            crate::skeleton::SkeletonShape::Recursive(_) => {
                return Err(RenderFailure::InvalidCheckedPlan(format!(
                    "open recursive skeleton on {}",
                    node.id
                )))
            }
        }
    }
    for node in &checked.library().nodes {
        if !table.surface.is_non_alias_anon_composite(&node.id) {
            continue;
        }
        let type_name = name(&node.id);
        render_composite_node(
            &mut output,
            &node.id,
            &type_name,
            node,
            &ctx,
            CompositeEmitMode::Internal,
        )?;
    }
    Ok(output)
}
