use serde::{Deserialize, Serialize};
use crate::user_interface_input::UserRequest;
use crate::context_assembly_rag::AugmentedContext;
use crate::tool_execution_integration::ToolResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedResponse {
    pub content: String,
    pub timestamp: u64,
}

pub fn generate_response(
    request_object: &UserRequest,
    _augmented_context: &AugmentedContext,
    tool_result: Option<&ToolResult>,
) -> GeneratedResponse {
    let final_text = match tool_result {
        Some(tr) => format!(
            "Yo! Processed request \"{}\" with tool result status '{}'.",
            request_object.content, tr.status
        ),
        None => format!("Yo! Responding to prompt: \"{}\"", request_object.content),
    };

    GeneratedResponse {
        content: final_text,
        timestamp: request_object.timestamp,
    }
}
