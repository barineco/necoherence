// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use super::{field, flag, list, tag, text, Graph, Result};
use serde_json::Value;

fn slot_type(graph: &Graph, slot: &Value) -> Result<String> {
    let name = graph.name_of_id(text(slot, "type_id")?)?;
    Ok(match (flag(slot, "required")?, flag(slot, "nullable")?) {
        (true, false) => name,
        (false, true) => format!("Presence<{name}>"),
        _ => format!("Option<{name}>"),
    })
}

fn tuple_type(types: &[String]) -> String {
    match types {
        [] => "void".to_owned(),
        [only] => only.clone(),
        _ => format!("readonly [{}]", types.join(", ")),
    }
}

fn source_tag(input: &Value) -> Option<&str> {
    input
        .get("source")
        .and_then(|source| source.get("tag"))
        .and_then(Value::as_str)
}

pub(super) fn render_dts(out: &mut String, graph: &Graph, problem: &Value) -> Result<()> {
    let signatures = list(problem, "signatures")?;
    let initial = list(problem, "initial_inputs")?;
    let goal = field(problem, "goal")?;
    let outputs = list(goal, "outputs")?;
    let failures = list(goal, "failures")?;
    let arguments: Vec<&Value> = initial
        .iter()
        .filter(|input| source_tag(input) == Some("Argument"))
        .collect();

    for (index, signature) in signatures.iter().enumerate() {
        let outcomes = list(signature, "outcomes")?;
        let mut variants = Vec::with_capacity(outcomes.len());
        for (arm, outcome) in outcomes.iter().enumerate() {
            let types = list(outcome, "value_ports")?
                .iter()
                .map(|port| slot_type(graph, field(port, "contract")?))
                .collect::<Result<Vec<_>>>()?;
            variants.push(format!(
                "{{ readonly tag: \"K{arm}\"; readonly values: readonly [{}] }}",
                types.join(", ")
            ));
        }
        let body = if variants.is_empty() {
            "never".to_owned()
        } else {
            variants.join(" | ")
        };
        out.push_str(&format!("export type Outcome{index} = {body};\n"));
    }

    out.push_str("export interface Providers {\n");
    for (index, signature) in signatures.iter().enumerate() {
        let input_types = list(signature, "inputs")?
            .iter()
            .map(|port| slot_type(graph, field(port, "contract")?))
            .collect::<Result<Vec<_>>>()?;
        let provider = if tag(field(signature, "effect")?)? == "HttpRequestResponse" {
            format!(
                "S.NetworkBinding<{}, Outcome{index}>",
                tuple_type(&input_types)
            )
        } else {
            format!(
                "(arguments_: {}) => E.Result<Outcome{index}>",
                tuple_type(&input_types)
            )
        };
        out.push_str(&format!("  readonly call{index}: {provider};\n"));
    }
    out.push_str("}\n");

    out.push_str("export interface Arguments {\n");
    for (index, argument) in arguments.iter().enumerate() {
        out.push_str(&format!(
            "  readonly argument{index}: {};\n",
            slot_type(graph, field(argument, "contract")?)?
        ));
    }
    out.push_str("}\n");

    let goal_types = outputs
        .iter()
        .map(|goal_port| slot_type(graph, field(goal_port, "contract")?))
        .collect::<Result<Vec<_>>>()?;
    let mut result_arms = vec![format!(
        "{{ readonly tag: \"Success\"; readonly values: {} }}",
        tuple_type(&goal_types)
    )];
    for (index, failure) in failures.iter().enumerate() {
        result_arms.push(format!(
            "{{ readonly tag: \"Failure{index}\"; readonly value: {} }}",
            slot_type(graph, field(failure, "contract")?)?
        ));
    }
    out.push_str(&format!(
        "export type Result = {};\n\
         export type RunProgress =\n\
           | {{ readonly tag: \"Completed\"; readonly result: Result; readonly network: N.NetworkState }}\n\
           | {{ readonly tag: \"Pending\"; readonly execution: E.Execution; readonly instruction: E.NetworkInstruction }};\n\
         export type RunResult =\n\
           | {{ readonly tag: \"Ok\"; readonly value: RunProgress }}\n\
           | {{ readonly tag: \"Failed\"; readonly failure: E.RunFailure }};\n",
        result_arms.join(" | ")
    ));
    Ok(())
}
