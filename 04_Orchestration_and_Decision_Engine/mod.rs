use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::preprocessing_nlp::ProcessedIntent;
use crate::context_assembly_rag::AugmentedContext;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExecutionPlan {
    ExecuteTool {
        tool_name: String,
        parameters: HashMap<String, String>,
    },
    GenerateResponse {
        context: AugmentedContext,
    },
}

pub fn orchestrate_task(
    processed_intent: &ProcessedIntent,
    augmented_context: &AugmentedContext,
    tool_registry: &HashMap<String, String>,
) -> ExecutionPlan {
    let intent = &processed_intent.intent;
    
    if let Some(tool_name) = tool_registry.get(intent) {
        ExecutionPlan::ExecuteTool {
            tool_name: tool_name.clone(),
            parameters: processed_intent.entities.clone(),
        }
    } else {
        ExecutionPlan::GenerateResponse {
            context: augmented_context.clone(),
        }
    }
}
