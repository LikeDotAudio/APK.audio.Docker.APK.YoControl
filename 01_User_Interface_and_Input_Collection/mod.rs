use serde::{Deserialize, Serialize};

/// Standardized request object for system processing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRequest {
    pub user_id: String,
    pub session_id: String,
    pub content: String,
    pub timestamp: u64,
}

/// Handle raw user input and convert into standardized UserRequest object.
pub fn handle_user_input(
    user_id: &str,
    session_id: &str,
    raw_text: &str,
    timestamp: u64,
) -> UserRequest {
    UserRequest {
        user_id: user_id.to_string(),
        session_id: session_id.to_string(),
        content: raw_text.trim().to_string(),
        timestamp,
    }
}
