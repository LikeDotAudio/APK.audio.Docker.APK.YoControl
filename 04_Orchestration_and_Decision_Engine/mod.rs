use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionStep {
    pub step_id: usize,
    pub target_tool: String,
    pub arguments: std::collections::HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationSequencePlan {
    pub plan_id: String,
    pub steps: Vec<ExecutionStep>,
    pub direct_route_to_llm: bool,
}
