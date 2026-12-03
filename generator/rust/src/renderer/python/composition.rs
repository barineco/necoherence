// SPDX-FileCopyrightText: 2026 barineco
// SPDX-License-Identifier: AGPL-3.0-only

use super::syntax::{field_attributes, text_literal};
use super::{field, invalid, list, required, tag, text, Result, StubEmitter};
use serde_json::Value;

fn source_tag(item: &Value) -> Option<&str> {
    item.get("source")
        .and_then(|source| source.get("tag"))
        .and_then(Value::as_str)
}

impl StubEmitter<'_> {
    pub(super) fn emit_composition_types(&mut self, composition: &Value) -> Result<()> {
        let problem = field(composition, "problem")?;
        let initial: Vec<Value> = list(problem, "initial_inputs")?
            .iter()
            .filter(|item| source_tag(item) == Some("Argument"))
            .cloned()
            .collect();
        let signatures: &[Value] = match problem.get("signatures") {
            Some(value) => value
                .as_array()
                .map(Vec::as_slice)
                .ok_or_else(|| invalid("generated signatures"))?,
            None => &[],
        };
        let goal = field(problem, "goal")?;
        let outputs = list(goal, "outputs")?;
        let failures = list(goal, "failures")?;

        let mut provider_types: Vec<(usize, String)> = Vec::new();
        for (index, signature) in signatures.iter().enumerate() {
            let arg_name = format!("ProviderArguments{index}");
            self.emit_port_protocol(&arg_name, list(signature, "inputs")?, None)?;
            let mut outcome_names = Vec::new();
            for (arm, outcome) in list(signature, "outcomes")?.iter().enumerate() {
                let oname = format!("Outcome{index}K{arm}");
                let oid = text(outcome, "id")?;
                self.emit_port_protocol(&oname, list(outcome, "value_ports")?, Some(oid))?;
                outcome_names.push(oname);
            }
            let alias = format!("Outcome{index}");
            let union = if outcome_names.is_empty() {
                "_values.Uninhabited".to_owned()
            } else {
                outcome_names.join(" | ")
            };
            self.push(format!("{alias}: TypeAlias = {union}"));
            self.push("");
            let ann = if tag(field(signature, "effect")?)? == "HttpRequestResponse" {
                format!("_execution.NetworkBinding[{arg_name}, {alias}]")
            } else {
                format!("Callable[[{arg_name}], {alias} | _execution.ExecutionFailure]")
            };
            provider_types.push((index, ann));
        }

        self.push("class Providers(Protocol):");
        if provider_types.is_empty() {
            self.push("    pass");
        } else {
            for (index, ann) in provider_types {
                self.push("    @property");
                self.push(format!("    def call{index}(self) -> {ann}: ..."));
            }
        }
        self.push("");

        self.emit_port_protocol("Arguments", &initial, None)?;
        let out_ids: Vec<&str> = outputs
            .iter()
            .map(|p| text(p, "id"))
            .collect::<Result<Vec<_>>>()?;
        let out_mapped = field_attributes(&out_ids);
        self.push("class ResultSuccess(Protocol):");
        self.push("    @property");
        self.push("    def type_id(self) -> Literal['ResultSuccess']: ...");
        self.push("    @property");
        self.push("    def outcome_id(self) -> None: ...");
        for (i, (_, attr)) in out_mapped.iter().enumerate() {
            let port = outputs.get(i).ok_or_else(|| invalid("goal output"))?;
            let ty = self.slot_type(field(port, "contract")?)?;
            self.push("    @property");
            self.push(format!("    def {attr}(self) -> {ty}: ..."));
        }
        self.push("");
        let mut result_members = vec!["ResultSuccess".to_owned()];
        for (index, failure) in failures.iter().enumerate() {
            let fname = format!("ResultFailure{index}");
            let fid = text(failure, "id")?;
            let ty = self.slot_type(field(failure, "contract")?)?;
            self.push(format!("class {fname}(Protocol):"));
            self.push("    @property");
            self.push(format!(
                "    def type_id(self) -> Literal[{}]: ...",
                text_literal(&fname)
            ));
            self.push("    @property");
            self.push(format!(
                "    def outcome_id(self) -> Literal[{}]: ...",
                text_literal(fid)
            ));
            self.push("    @property");
            self.push(format!("    def value(self) -> {ty}: ..."));
            self.push("");
            result_members.push(fname);
        }
        self.push(format!(
            "Result: TypeAlias = {}",
            result_members.join(" | ")
        ));
        self.push("class RunCompleted(Protocol):");
        self.push("    @property");
        self.push("    def result(self) -> Result: ...");
        self.push("    @property");
        self.push("    def network(self) -> _network.NetworkState: ...");
        self.push("RunProgress: TypeAlias = RunCompleted | _gr.RunPending");
        self.push("");
        Ok(())
    }

    pub(super) fn emit_composition_runtime_methods(&mut self, composition: &Value) -> Result<()> {
        let problem = field(composition, "problem")?;
        let initial: Vec<Value> = list(problem, "initial_inputs")?
            .iter()
            .filter(|item| source_tag(item) == Some("Argument"))
            .cloned()
            .collect();
        let arg_ids: Vec<&str> = initial
            .iter()
            .map(|p| text(p, "id"))
            .collect::<Result<Vec<_>>>()?;
        let arg_mapped = field_attributes(&arg_ids);
        let mut arg_params = Vec::new();
        for (i, (_, attr)) in arg_mapped.iter().enumerate() {
            let contract = field(initial.get(i).ok_or_else(|| invalid("arg"))?, "contract")?;
            let ty = self.slot_type(contract)?;
            if required(contract)? {
                arg_params.push(format!("{attr}: {ty}"));
            } else {
                arg_params.push(format!("{attr}: {ty} = ..."));
            }
        }
        let arg_kw = if arg_params.is_empty() {
            String::new()
        } else {
            format!(", *, {}", arg_params.join(", "))
        };
        self.push(format!(
            "    def arguments(__self, /{arg_kw}) -> Arguments: ..."
        ));

        let signatures: &[Value] = match problem.get("signatures") {
            Some(value) => value
                .as_array()
                .map(Vec::as_slice)
                .ok_or_else(|| invalid("generated signatures"))?,
            None => &[],
        };
        let mut outcome_sigs = Vec::new();
        for (index, signature) in signatures.iter().enumerate() {
            for (arm, outcome) in list(signature, "outcomes")?.iter().enumerate() {
                let oid = text(outcome, "id")?;
                let vports = list(outcome, "value_ports")?;
                let pids: Vec<&str> = vports
                    .iter()
                    .map(|p| text(p, "id"))
                    .collect::<Result<Vec<_>>>()?;
                let mapped = field_attributes(&pids);
                let mut params = Vec::new();
                for (i, (_, attr)) in mapped.iter().enumerate() {
                    let contract =
                        field(vports.get(i).ok_or_else(|| invalid("port"))?, "contract")?;
                    let ty = self.slot_type(contract)?;
                    if required(contract)? {
                        params.push(format!("{attr}: {ty}"));
                    } else {
                        params.push(format!("{attr}: {ty} = ..."));
                    }
                }
                let kw = if params.is_empty() {
                    String::new()
                } else {
                    format!(", *, {}", params.join(", "))
                };
                outcome_sigs.push(format!(
                    "    def outcome(__self, __signature_index: Literal[{index}], __outcome_id: Literal[{}], /{kw}) -> Outcome{index}K{arm}: ...",
                    text_literal(oid)
                ));
            }
        }
        let multi = outcome_sigs.len() >= 2;
        for sig in outcome_sigs {
            if multi {
                self.push("    @overload");
            }
            self.push(sig);
        }
        self.push(
            "    def run(__self, providers: Providers, arguments: Arguments, network: _network.NetworkState) -> RunCompleted | _gr.RunPending | _gr.StartExecution: ...",
        );
        self.push(
            "    def resume(__self, execution: _execution.Execution, observation: _execution.ExecutionObservation) -> RunCompleted | _gr.RunPending | _execution.RunFailure: ...",
        );
        Ok(())
    }
}
