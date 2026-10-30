//! Stage 4 — Orchestration & Decision-Making Engine for `APK:Yo`.
//!
//! Owns the decision between *calling a tool* and *answering directly*, and the ordering of
//! the steps that decision implies. Input is the Stage 2 `ProcessedIntent`, the Stage 3
//! `AugmentedContext`, and a `ToolRegistry`; output is an `OrchestrationSequencePlan` —
//! an ordered `Vec<ExecutionPlan>` that Stage 5 walks.
//!
//! Constraints this module must hold:
//! - It **executes nothing**. Every `ExecuteTool` step is a description handed to Stage 5
//!   (`tool_execution_integration::execute_tool`); no I/O, no MQTT, no audio happens here.
//! - A tool step is **never terminal**. Every sequence ends in `GenerateResponse` or
//!   `RequestClarification`, so a tool result always gets narrated by Stage 6 rather than
//!   returned raw to the user.
//! - A `handler` is one of two vocabularies. Most are the crate's existing `CMD_*`
//!   command-action ids (`src/chat_engine.rs`): `CMD_BIG_ALARM` and `CMD_SAY` are dispatched by
//!   `src/main.rs`, `CMD_DB_QUERY` is declared here and dispatched nowhere yet. ONE row is a
//!   Stage 5 tool by its own dotted name: `CEPO Rack Control` hands `cepo.command` to Stage 5,
//!   whose publication `src/main.rs::publish_all` sends (LOOSE-control-yocontrol-apkyo-is-not —
//!   until then no row reached Stage 5, so a tool's bus traffic was never produced at all).
//! - **A `CMD_*` id is NOT a Stage 5 `TOOLS` name, and handing one to
//!   `tool_execution_integration::execute_tool` is a defect, not a lookup** (`PLAN-1059.01`).
//!   The ruling and the reason live in Stage 5's header, which owns the whitelist; a caller
//!   threading a step from here into there asks `tool_execution_integration::route` first, and
//!   `tool_execution_integration::COMMAND_ACTIONS` is the list that must keep naming every
//!   `handler` below. The two vocabularies stay separate because `src/chat_engine.rs` emits
//!   the same `CMD_*` ids without this stage involved, so renaming them here would not remove
//!   the other dispatcher — it would only stop it firing.
//! - Required parameters are checked *before* a tool step is emitted. A tool whose parameters
//!   are missing yields `RequestClarification`, never a half-formed call.

use crate::context_assembly_rag::AugmentedContext;
use crate::preprocessing_nlp::ProcessedIntent;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// One step of an orchestration sequence. Also the return type of the single-decision
/// `orchestrate_task` entry point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExecutionPlan {
    /// Hand this tool and these parameters to Stage 5.
    ExecuteTool {
        tool_name: String,
        parameters: HashMap<String, String>,
    },
    /// Route straight to Stage 6 with the assembled context.
    GenerateResponse { context: AugmentedContext },
    /// A tool matched the intent but its required parameters were not extracted. Ask, do not
    /// guess — a half-formed rack or database call is worse than a question.
    RequestClarification {
        tool_name: String,
        missing_parameters: Vec<String>,
    },
}

/// A tool the orchestrator is allowed to route to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDescriptor {
    /// Human name, as it appears in the crate's MQTT `service` fields.
    pub name: String,
    /// Dispatch id — the `CMD_*` command action `src/main.rs` matches on.
    pub handler: String,
    /// Stage 2 intents that resolve to this tool.
    pub intents: Vec<String>,
    /// Parameters that must be present before a call is formed. Read off
    /// `ProcessedIntent::entities` under the key `parameter_sources` names, else their own.
    pub required_parameters: Vec<String>,
    /// Parameters passed when present and never asked for.
    #[serde(default)]
    pub optional_parameters: Vec<String>,
    /// `parameter -> Stage 2 entity key`, for a tool whose parameter names are not Stage 2's
    /// entity names (`cepo.command` takes `unit`; Stage 2 says `device_id`). A parameter not
    /// listed is read under its own name.
    #[serde(default)]
    pub parameter_sources: HashMap<String, String>,
}

impl ToolDescriptor {
    /// The entity key `parameter` is read from.
    pub fn source_of<'a>(&'a self, parameter: &'a str) -> &'a str {
        self.parameter_sources.get(parameter).map(String::as_str).unwrap_or(parameter)
    }
}

/// The set of tools available to the orchestrator, indexed for intent resolution.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolRegistry {
    tools: Vec<ToolDescriptor>,
}

impl ToolRegistry {
    pub fn new(tools: Vec<ToolDescriptor>) -> Self {
        Self { tools }
    }

    /// The four system tool handlers this stage was carved for.
    ///
    /// `audio_control` and `alarm` are intents Stage 2's `predict_intent` actually emits today
    /// (`audio_control` reaches Stage 5's `cepo.command` once a unit and a control are named);
    /// `voice_synth` and `database_query` are not, so those two rows are reachable only through
    /// a registry the caller supplies or a widened Stage 2. That gap is recorded, not hidden.
    pub fn default_registry() -> Self {
        Self::new(vec![
            ToolDescriptor {
                name: "Voice Synth".to_string(),
                handler: "CMD_SAY".to_string(),
                intents: vec!["voice_synth".to_string(), "speak".to_string()],
                required_parameters: vec!["text".to_string()],
                optional_parameters: Vec::new(),
                parameter_sources: HashMap::new(),
            },
            ToolDescriptor {
                name: "CEPO Rack Control".to_string(),
                // Stage 5's own tool name: "mute Rack-12" becomes
                // `APK.audio/Cepo/Rack-12/mute/Set` on the bus.
                handler: "cepo.command".to_string(),
                intents: vec!["audio_control".to_string(), "rack_control".to_string()],
                required_parameters: vec!["unit".to_string(), "command".to_string()],
                optional_parameters: vec!["value".to_string()],
                parameter_sources: HashMap::from([
                    ("unit".to_string(), "device_id".to_string()),
                    ("command".to_string(), "control".to_string()),
                    ("value".to_string(), "gain_db".to_string()),
                ]),
            },
            ToolDescriptor {
                name: "Big Alarm".to_string(),
                handler: "CMD_BIG_ALARM".to_string(),
                intents: vec!["alarm".to_string(), "sos".to_string()],
                required_parameters: Vec::new(),
                optional_parameters: Vec::new(),
                parameter_sources: HashMap::new(),
            },
            ToolDescriptor {
                name: "Database Query".to_string(),
                handler: "CMD_DB_QUERY".to_string(),
                intents: vec!["database_query".to_string(), "lookup".to_string()],
                required_parameters: vec!["query".to_string()],
                optional_parameters: Vec::new(),
                parameter_sources: HashMap::new(),
            },
        ])
    }

    /// First tool declaring `intent`, or `None` when the intent is conversational.
    pub fn resolve(&self, intent: &str) -> Option<&ToolDescriptor> {
        self.tools
            .iter()
            .find(|t| t.intents.iter().any(|i| i == intent))
    }

    pub fn tools(&self) -> &[ToolDescriptor] {
        &self.tools
    }

    /// A flat `intent -> handler` view, for callers still holding the old map-shaped registry.
    pub fn as_intent_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for tool in &self.tools {
            for intent in &tool.intents {
                map.insert(intent.clone(), tool.handler.clone());
            }
        }
        map
    }
}

/// The ordered sequence Stage 5 walks. `steps` is never empty.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationSequencePlan {
    /// The Stage 2 intent this sequence was planned from.
    pub intent: String,
    /// Human name of the resolved tool, when one resolved.
    pub resolved_tool: Option<String>,
    /// Ordered steps. Always terminates in `GenerateResponse` or `RequestClarification`.
    pub steps: Vec<ExecutionPlan>,
}

impl OrchestrationSequencePlan {
    /// True when the sequence hands work to Stage 5 before Stage 6 sees it.
    pub fn invokes_tool(&self) -> bool {
        self.steps
            .iter()
            .any(|s| matches!(s, ExecutionPlan::ExecuteTool { .. }))
    }

    /// The first step, which is what a caller that only wants the decision reads.
    pub fn first_step(&self) -> &ExecutionPlan {
        &self.steps[0]
    }
}

/// Plan the full step sequence for one turn.
///
/// Three outcomes: a tool call followed by response generation, a clarification request, or
/// response generation alone.
pub fn orchestrate_sequence(
    processed_intent: &ProcessedIntent,
    augmented_context: &AugmentedContext,
    tool_registry: &ToolRegistry,
) -> OrchestrationSequencePlan {
    let intent = processed_intent.intent.clone();

    let Some(tool) = tool_registry.resolve(&intent) else {
        return OrchestrationSequencePlan {
            intent,
            resolved_tool: None,
            steps: vec![ExecutionPlan::GenerateResponse {
                context: augmented_context.clone(),
            }],
        };
    };

    let missing = missing_parameters(tool, &processed_intent.entities);
    if !missing.is_empty() {
        return OrchestrationSequencePlan {
            intent,
            resolved_tool: Some(tool.name.clone()),
            steps: vec![ExecutionPlan::RequestClarification {
                tool_name: tool.name.clone(),
                missing_parameters: missing,
            }],
        };
    }

    OrchestrationSequencePlan {
        intent,
        resolved_tool: Some(tool.name.clone()),
        steps: vec![
            ExecutionPlan::ExecuteTool {
                tool_name: tool.handler.clone(),
                parameters: extract_params(tool, &processed_intent.entities),
            },
            // A tool result is narrated by Stage 6, never returned raw.
            ExecutionPlan::GenerateResponse {
                context: augmented_context.clone(),
            },
        ],
    }
}

/// Single-decision entry point: the first step of the sequence the same inputs would plan.
pub fn orchestrate_task(
    processed_intent: &ProcessedIntent,
    augmented_context: &AugmentedContext,
    tool_registry: &ToolRegistry,
) -> ExecutionPlan {
    orchestrate_sequence(processed_intent, augmented_context, tool_registry)
        .first_step()
        .clone()
}

/// Required parameter keys the entity extractor did not supply, in declaration order.
fn missing_parameters(
    tool: &ToolDescriptor,
    entities: &HashMap<String, String>,
) -> Vec<String> {
    tool.required_parameters
        .iter()
        .filter(|key| {
            entities
                .get(tool.source_of(key))
                .map(|v| v.trim().is_empty())
                .unwrap_or(true)
        })
        .cloned()
        .collect()
}

/// Narrow the entity bag to the parameters the tool declared, under the tool's own names. A
/// tool never receives keys it did not ask for — the bag is user-derived and Stage 5 forwards
/// it outward.
fn extract_params(
    tool: &ToolDescriptor,
    entities: &HashMap<String, String>,
) -> HashMap<String, String> {
    tool.required_parameters
        .iter()
        .chain(&tool.optional_parameters)
        .filter_map(|key| {
            entities
                .get(tool.source_of(key))
                .filter(|v| !v.trim().is_empty())
                .map(|v| (key.clone(), v.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> AugmentedContext {
        AugmentedContext {
            history: vec!["Yo".to_string()],
            knowledge_snippets: Vec::new(),
        }
    }

    fn intent(name: &str, entities: &[(&str, &str)]) -> ProcessedIntent {
        ProcessedIntent {
            intent: name.to_string(),
            entities: entities
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            clean_text: String::new(),
        }
    }

    #[test]
    fn registry_declares_the_four_system_tools() {
        let registry = ToolRegistry::default_registry();
        let names: Vec<&str> = registry.tools().iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Voice Synth",
                "CEPO Rack Control",
                "Big Alarm",
                "Database Query"
            ]
        );
    }

    #[test]
    fn a_conversational_intent_routes_straight_to_response_generation() {
        let plan = orchestrate_sequence(
            &intent("general_query", &[]),
            &context(),
            &ToolRegistry::default_registry(),
        );
        assert!(!plan.invokes_tool());
        assert_eq!(plan.resolved_tool, None);
        assert_eq!(plan.steps.len(), 1);
        assert!(matches!(
            plan.first_step(),
            ExecutionPlan::GenerateResponse { .. }
        ));
    }

    #[test]
    fn a_parameterless_tool_plans_execute_then_generate() {
        let plan = orchestrate_sequence(
            &intent("alarm", &[]),
            &context(),
            &ToolRegistry::default_registry(),
        );
        assert_eq!(plan.resolved_tool.as_deref(), Some("Big Alarm"));
        assert_eq!(plan.steps.len(), 2);
        match plan.first_step() {
            ExecutionPlan::ExecuteTool {
                tool_name,
                parameters,
            } => {
                assert_eq!(tool_name, "CMD_BIG_ALARM");
                assert!(parameters.is_empty());
            }
            other => panic!("expected ExecuteTool, got {other:?}"),
        }
        assert!(matches!(
            plan.steps[1],
            ExecutionPlan::GenerateResponse { .. }
        ));
    }

    #[test]
    fn a_tool_with_unmet_parameters_asks_instead_of_guessing() {
        let plan = orchestrate_sequence(
            &intent("audio_control", &[("device_id", "Rack-12")]),
            &context(),
            &ToolRegistry::default_registry(),
        );
        assert!(!plan.invokes_tool());
        match plan.first_step() {
            ExecutionPlan::RequestClarification {
                tool_name,
                missing_parameters,
            } => {
                assert_eq!(tool_name, "CEPO Rack Control");
                assert_eq!(missing_parameters, &vec!["command".to_string()]);
            }
            other => panic!("expected RequestClarification, got {other:?}"),
        }
    }

    #[test]
    fn a_blank_parameter_counts_as_missing() {
        let plan = orchestrate_sequence(
            &intent("database_query", &[("query", "   ")]),
            &context(),
            &ToolRegistry::default_registry(),
        );
        assert!(matches!(
            plan.first_step(),
            ExecutionPlan::RequestClarification { .. }
        ));
    }

    #[test]
    fn a_tool_receives_only_the_parameters_it_declared() {
        let plan = orchestrate_sequence(
            &intent(
                "audio_control",
                &[
                    ("device_id", "Rack-12"),
                    ("control", "gain"),
                    ("gain_db", "+3"),
                    ("session_token", "s3cret"),
                ],
            ),
            &context(),
            &ToolRegistry::default_registry(),
        );
        match plan.first_step() {
            ExecutionPlan::ExecuteTool { tool_name, parameters } => {
                // Stage 5's tool, under Stage 5's parameter names.
                assert_eq!(tool_name, "cepo.command");
                assert_eq!(parameters.len(), 3);
                assert_eq!(parameters.get("unit").map(String::as_str), Some("Rack-12"));
                assert_eq!(parameters.get("command").map(String::as_str), Some("gain"));
                assert_eq!(parameters.get("value").map(String::as_str), Some("+3"));
                assert!(!parameters.contains_key("session_token"));
            }
            other => panic!("expected ExecuteTool, got {other:?}"),
        }
    }

    #[test]
    fn every_sequence_ends_in_a_terminal_step() {
        let registry = ToolRegistry::default_registry();
        for name in ["general_query", "alarm", "audio_control", "database_query"] {
            let plan = orchestrate_sequence(&intent(name, &[]), &context(), &registry);
            assert!(!plan.steps.is_empty(), "{name} planned no steps");
            assert!(
                matches!(
                    plan.steps.last(),
                    Some(ExecutionPlan::GenerateResponse { .. })
                        | Some(ExecutionPlan::RequestClarification { .. })
                ),
                "{name} ended on a tool step"
            );
        }
    }

    #[test]
    fn orchestrate_task_agrees_with_the_sequence_it_summarises() {
        let registry = ToolRegistry::default_registry();
        let parsed = intent("alarm", &[]);
        let ctx = context();
        let step = orchestrate_task(&parsed, &ctx, &registry);
        let sequence = orchestrate_sequence(&parsed, &ctx, &registry);
        assert_eq!(
            serde_json::to_string(&step).unwrap(),
            serde_json::to_string(sequence.first_step()).unwrap()
        );
    }

    #[test]
    fn the_flat_intent_map_covers_every_declared_intent() {
        let registry = ToolRegistry::default_registry();
        let map = registry.as_intent_map();
        assert_eq!(map.get("alarm").map(String::as_str), Some("CMD_BIG_ALARM"));
        assert_eq!(map.len(), 8);
    }
}
