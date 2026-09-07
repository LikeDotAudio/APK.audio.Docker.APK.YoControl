use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecutionResult {
    pub step_id: usize,
    pub tool_name: String,
    pub status: String, // "SUCCESS", "FAILED"
    pub payload: serde_json::Value,
    pub execution_time_ms: u64,
}
