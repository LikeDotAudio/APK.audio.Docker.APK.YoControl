use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub status: String, // "success" or "error"
    pub data: Option<serde_json::Value>,
    pub message: Option<String>,
}

pub fn execute_tool(tool_name: &str, _params: &HashMap<String, String>) -> ToolResult {
    ToolResult {
        status: "success".to_string(),
        data: Some(serde_json::json!({
            "tool": tool_name,
            "result": "executed_successfully"
        })),
        message: None,
    }
}
