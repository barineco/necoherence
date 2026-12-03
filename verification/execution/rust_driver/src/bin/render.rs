// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use necoherence::semantic_exchange::decode_signature_generation;
use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut exchange = String::new();
    io::stdin().read_to_string(&mut exchange)?;
    let input = decode_signature_generation(&exchange)?;
    let expected = necoherence::type_signatures::ExpectedSignatureBasis::of_input(&input);
    let asset_path = std::env::args().nth(1);
    let asset_name = asset_path
        .as_deref()
        .and_then(|p| std::path::Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("generated.graph.json.gz")
        .to_owned();
    let artifacts = necoherence_generator::renderer::render_signature_exchange(
        &necoherence_generator::renderer::Target::Rust,
        &expected,
        &exchange,
        &necoherence_generator::renderer::RenderOptions {
            demand: None,
            graph_asset_name: asset_name,
        },
    )?;
    if let Some(path) = asset_path {
        std::fs::write(path, &artifacts.compressed_graph)?;
    }
    io::stdout().write_all(artifacts.primary_source.as_bytes())?;
    Ok(())
}
