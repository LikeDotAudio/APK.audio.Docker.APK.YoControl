use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreReasoningOutput {
    pub session_id: String,
    pub natural_language_response: String,
    pub structured_data: Option<serde_json::Value>,
    pub timestamp_ms: u64,
}
