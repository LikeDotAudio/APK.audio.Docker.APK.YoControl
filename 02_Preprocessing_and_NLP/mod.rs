use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::user_interface_input::UserRequest;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessedIntent {
    pub intent: String,
    pub entities: HashMap<String, String>,
    pub clean_text: String,
}

pub fn process_nlp(request_object: &UserRequest) -> ProcessedIntent {
    let sanitized_text = redact_pii(&request_object.content);
    let intent = predict_intent(&sanitized_text);
    let entities = extract_entities(&sanitized_text);

    ProcessedIntent {
        intent,
        entities,
        clean_text: sanitized_text,
    }
}

fn redact_pii(text: &str) -> String {
    text.to_string()
}

fn predict_intent(text: &str) -> String {
    let lower = text.to_lowercase();
    if lower.contains("yo") || lower.contains("hi") || lower.contains("hello") {
        "greeting".to_string()
    } else if lower.contains("alarm") || lower.contains("sos") || lower.contains("alert") {
        "alarm".to_string()
    } else if lower.contains("audio") || lower.contains("fader") || lower.contains("mute") {
        "audio_control".to_string()
    } else {
        "general_query".to_string()
    }
}

fn extract_entities(_text: &str) -> HashMap<String, String> {
    HashMap::new()
}
