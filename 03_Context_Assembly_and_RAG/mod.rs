use serde::{Deserialize, Serialize};
use crate::user_interface_input::UserRequest;
use crate::preprocessing_nlp::ProcessedIntent;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AugmentedContext {
    pub history: Vec<String>,
    pub knowledge_snippets: Vec<String>,
}

pub fn assemble_context(
    _request_object: &UserRequest,
    _processed_intent: &ProcessedIntent,
    history: Vec<String>,
    rag_snippets: Vec<String>,
) -> AugmentedContext {
    AugmentedContext {
        history,
        knowledge_snippets: rag_snippets,
    }
}
