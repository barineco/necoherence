// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use necoherence::semantic_exchange::decode_expected_signature_basis;
use necoherence_generator::boundary_failure::generator_failure_value;
use necoherence_generator::materialization::MaterializationDemand;
use necoherence_generator::renderer::{
    render_signature_exchange, JavaTarget, RenderOptions, Target,
};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

struct Options {
    target: Target,
    expected: String,
    input: String,
    output: String,
    demand: Option<String>,
    graph_asset: Option<String>,
    stub_output: Option<String>,
}

fn failed(reason: &str) -> Value {
    json!({"result": "failed", "failure": {"kind": "request", "reason": reason}})
}

fn parse(arguments: Vec<String>) -> Result<Options, &'static str> {
    let mut target = None;
    let mut expected = None;
    let mut input = None;
    let mut output = None;
    let mut demand = None;
    let mut graph_asset = None;
    let mut stub_output = None;
    let mut runtime = None;
    let mut java_package = None;
    let mut java_class = None;
    let mut values = arguments.into_iter();
    while let Some(flag) = values.next() {
        let value = values.next().ok_or("argument")?;
        match flag.as_str() {
            "--target" => target = Some(value),
            "--expected" => expected = Some(value),
            "--input" => input = Some(value),
            "--output" => output = Some(value),
            "--demand" => demand = Some(value),
            "--graph-asset" => graph_asset = Some(value),
            "--stub-output" => stub_output = Some(value),
            "--runtime" => runtime = Some(value),
            "--java-package" => java_package = Some(value),
            "--java-class" => java_class = Some(value),
            _ => return Err("argument"),
        }
    }
    let target = match target.as_deref() {
        Some("rust") => Target::Rust,
        Some("python") => Target::Python,
        Some("typescript") => Target::TypeScript {
            runtime_module: runtime.unwrap_or_else(|| "necoherence".to_owned()),
        },
        Some("java") => Target::Java(JavaTarget {
            package_name: java_package.ok_or("java_package")?,
            class_name: java_class.ok_or("java_class")?,
        }),
        Some("gleam") => Target::Gleam,
        _ => return Err("target"),
    };
    Ok(Options {
        target,
        expected: expected.ok_or("expected")?,
        input: input.ok_or("input")?,
        output: output.ok_or("output")?,
        demand,
        graph_asset,
        stub_output,
    })
}

fn normalize_path(path: &Path) -> Vec<Component<'_>> {
    let mut parts = Vec::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(parts.last(), Some(Component::Normal(_))) {
                    let _ = parts.pop();
                } else if !matches!(parts.last(), Some(Component::RootDir)) {
                    parts.push(comp);
                }
            }
            other => parts.push(other),
        }
    }
    parts
}

fn posix_relative_asset_name(output_path: &Path, asset_path: &Path) -> String {
    let base_dir = output_path.parent().unwrap_or_else(|| Path::new(""));
    let base_norm = normalize_path(base_dir);
    let target_norm = normalize_path(asset_path);
    let same_root = base_norm
        .first()
        .map(|c| matches!(c, Component::RootDir | Component::Prefix(_)))
        == target_norm
            .first()
            .map(|c| matches!(c, Component::RootDir | Component::Prefix(_)));
    if !same_root {
        return asset_path
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                Component::ParentDir => Some("..".to_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/");
    }
    let mut common = 0usize;
    while common < base_norm.len()
        && common < target_norm.len()
        && base_norm.get(common) == target_norm.get(common)
    {
        common += 1;
    }
    let mut rel_parts: Vec<String> = Vec::new();
    for _ in common..base_norm.len() {
        rel_parts.push("..".to_owned());
    }
    for comp in target_norm.iter().skip(common) {
        match comp {
            Component::Normal(s) => rel_parts.push(s.to_string_lossy().into_owned()),
            Component::ParentDir => rel_parts.push("..".to_owned()),
            _ => {}
        }
    }
    if rel_parts.is_empty() {
        asset_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "graph.json.gz".to_owned())
    } else {
        rel_parts.join("/")
    }
}

fn default_with_suffix(output_path: &Path, suffix: &str) -> PathBuf {
    let stem = output_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "generated".to_owned());
    let file_name = format!("{stem}{suffix}");
    match output_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(file_name),
        _ => PathBuf::from(file_name),
    }
}

fn run() -> Result<(), Value> {
    let options = parse(std::env::args().skip(1).collect()).map_err(failed)?;
    let output_path = Path::new(&options.output);
    let stub_path: Option<PathBuf> = match &options.target {
        Target::TypeScript { .. } => {
            let ext = output_path.extension().and_then(|e| e.to_str());
            let default_stub_suffix = match ext {
                Some("js") => ".d.ts",
                Some("mjs") => ".d.mts",
                _ => return Err(failed("output_extension")),
            };
            Some(match &options.stub_output {
                Some(path) => PathBuf::from(path),
                None => default_with_suffix(output_path, default_stub_suffix),
            })
        }
        Target::Python => Some(match &options.stub_output {
            Some(path) => PathBuf::from(path),
            None => default_with_suffix(output_path, ".pyi"),
        }),
        Target::Rust | Target::Java(_) | Target::Gleam => {
            if options.stub_output.is_some() {
                return Err(failed("stub_unsupported"));
            }
            None
        }
    };
    let asset_path: PathBuf = match &options.graph_asset {
        Some(path) => PathBuf::from(path),
        None => default_with_suffix(output_path, ".graph.json.gz"),
    };
    let graph_asset_name = posix_relative_asset_name(output_path, &asset_path);

    let expected_text =
        std::fs::read_to_string(&options.expected).map_err(|_| failed("expected_file"))?;
    let expected =
        decode_expected_signature_basis(&expected_text).map_err(|_| failed("expected_basis"))?;
    let input_text = std::fs::read_to_string(&options.input).map_err(|_| failed("input_file"))?;
    let demand = match &options.demand {
        None => None,
        Some(path) => {
            let demand_text = std::fs::read_to_string(path).map_err(|_| failed("demand_file"))?;
            Some(MaterializationDemand::decode_json(&demand_text).map_err(failed)?)
        }
    };
    let render_options = RenderOptions {
        demand,
        graph_asset_name,
    };
    let rendered =
        render_signature_exchange(&options.target, &expected, &input_text, &render_options)
            .map_err(
                |failure| json!({"result": "failed", "failure": generator_failure_value(&failure)}),
            )?;
    std::fs::write(&options.output, &rendered.primary_source).map_err(|_| failed("output_file"))?;
    if let (Some(stub_dest), Some(stub_content)) = (stub_path, rendered.type_stub.as_ref()) {
        std::fs::write(stub_dest, stub_content).map_err(|_| failed("stub_file"))?;
    }
    std::fs::write(&asset_path, &rendered.compressed_graph)
        .map_err(|_| failed("graph_asset_file"))?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(value) => {
            let _ = writeln!(std::io::stderr(), "{value}");
            ExitCode::FAILURE
        }
    }
}
