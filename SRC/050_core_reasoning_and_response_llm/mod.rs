//! Stage 6 — Core Reasoning & Response Generation (LLM).
//!
//! Owns three things and nothing else:
//!   1. synthesising ONE generation context out of the prompt, the assembled
//!      context chunks (Stage 3) and any tool payload (Stage 5);
//!   2. producing the response — prose, a summary, or structured JSON;
//!   3. naming every surface that response is owed to, as `DispatchEnvelope`s.
//!
//! It does NOT own transport. The MQTT client, the WebSocket broadcast channel
//! and the TTS engine all live in `src/main.rs`; a stage that published for
//! itself would need a live client handle and could not be unit-tested at all.
//! So dispatch here means *addressing*, and `src/main.rs` does the sending.
//!
//! `generate_response` keeps the argument list Stage 5 already calls it with —
//! request, context, optional tool result — so widening the output type does
//! not reach into a sibling stage.

use serde::{Deserialize, Serialize};

use crate::context_assembly_rag::AugmentedContext;
use crate::tool_execution_integration::ToolResult;
use crate::user_interface_input::{IngestChannel, StructuredRequest};

// The dispatch topics are the crate's one spelling of each: Global Chat from
// stage 1 (`Gui/Chat/Message`), the Voice Synth / TTS say topic from stage 100
// (`Yo/speech/say`, read by WebSpeech and the plugin hub). Both are tested
// against `apkaudio_contracts::topics` where they are declared.
use crate::outputs_100::SPEECH_SAY_TOPIC as TOPIC_SPEECH_SAY;
use crate::user_interface_input::GLOBAL_CHAT_TOPIC as TOPIC_GLOBAL_CHAT;

/// How the reasoning step chose to answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseFormat {
    /// Free prose, no tool payload behind it.
    NaturalLanguage,
    /// Prose over a tool payload that is also carried verbatim.
    Structured,
    /// Prose rolled up from retrieved context rather than from a tool.
    Summary,
}

/// The unified generation context — step 1 of the stage.
///
/// Everything the generator is allowed to read is on this struct. Nothing
/// downstream reaches back past it into the request or the RAG store.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationContext {
    pub user_id: String,
    pub session_id: String,
    pub prompt: String,
    /// Conversation turns carried forward by Stage 3.
    pub history: Vec<String>,
    /// Retrieved knowledge chunks carried forward by Stage 3.
    pub knowledge_snippets: Vec<String>,
    /// Stage 5's payload, present only when a tool actually ran.
    pub tool_payload: Option<serde_json::Value>,
    /// Set when Stage 5 reported `status != "success"`.
    pub tool_error: Option<String>,
    /// WHICH ROOM ASKED — PLAN-923.02, and the reason this stage now reads
    /// `StructuredRequest` rather than the four-field `UserRequest`. Stage 1
    /// resolves it off `room`, `scope` or the `<room>` tail of the ingest topic
    /// and defaults it to `Global`; without it on this struct, `dispatch_envelopes`
    /// had nothing to address with and every reply went to every seat in the
    /// building regardless of where the question was asked.
    pub scope: String,
    /// WHICH DOOR IT CAME THROUGH. Carried for the same reason stage 1 keeps it:
    /// by this point the topic is gone, and a voice request is owed a different
    /// answer from a typed one. Nothing here branches on it YET -- see the note
    /// on `dispatch_envelopes` -- but a stage that cannot see the channel cannot
    /// be asked to, and re-widening the type later is what this plan was.
    pub channel: IngestChannel,
    pub timestamp: u64,
}

/// One surface the response is owed to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DispatchChannel {
    /// MQTT Global Chat room.
    GlobalChat,
    /// The local `ws://0.0.0.0:8150` broadcast channel — no topic.
    WebSocket,
    /// Voice Synth TTS engines.
    VoiceSynth,
}

/// An addressed, serialised response awaiting a transport.
///
/// `topic` is `None` for `WebSocket`, which is a broadcast channel and has no
/// topic to publish on — that is why the field is optional rather than a
/// placeholder string.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchEnvelope {
    pub channel: DispatchChannel,
    pub topic: Option<String>,
    pub payload: serde_json::Value,
}

/// The stage output. `content` is what a human reads; `structured` is the tool
/// payload preserved unflattened for machine consumers; `dispatch` is every
/// surface it goes to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreReasoningOutput {
    pub content: String,
    pub format: ResponseFormat,
    /// The exact string a real model call would be handed, kept on the output so
    /// the seam is observable: swapping the placeholder generator for a model is
    /// then one call site, and a wrong answer can be read back against the prompt
    /// that produced it rather than reconstructed from logs.
    pub generation_prompt: String,
    pub structured: Option<serde_json::Value>,
    pub dispatch: Vec<DispatchEnvelope>,
    pub timestamp: u64,
}

/// Step 1 — Prompt & Context Synthesis.
///
/// Reads `StructuredRequest` and not `UserRequest`: the room that asked and the
/// door it came through live on the wrapper, and `UserRequest`'s own header
/// rules that it stays four fields. PLAN-923.02.
pub fn synthesize_context(
    request_object: &StructuredRequest,
    augmented_context: &AugmentedContext,
    tool_result: Option<&ToolResult>,
) -> GenerationContext {
    let (tool_payload, tool_error) = match tool_result {
        Some(tr) if tr.status == "success" => (tr.data.clone(), None),
        Some(tr) => (
            tr.data.clone(),
            Some(
                tr.message
                    .clone()
                    .unwrap_or_else(|| format!("tool reported status '{}'", tr.status)),
            ),
        ),
        None => (None, None),
    };

    let core = request_object.as_user_request();
    GenerationContext {
        user_id: core.user_id.clone(),
        session_id: core.session_id.clone(),
        prompt: core.content.clone(),
        history: augmented_context.history.clone(),
        knowledge_snippets: augmented_context.knowledge_snippets.clone(),
        tool_payload,
        tool_error,
        scope: request_object.scope.clone(),
        channel: request_object.channel,
        timestamp: core.timestamp,
    }
}

/// Render the generation context as one flat prompt string.
///
/// This is the seam an actual LLM call replaces: everything above it is
/// assembly, everything below it is dispatch, and the placeholder generator is
/// the only thing between them.
pub fn build_llm_prompt(context: &GenerationContext) -> String {
    let mut parts = vec![format!("PROMPT: {}", context.prompt)];

    if !context.history.is_empty() {
        parts.push(format!("HISTORY: {}", context.history.join(" | ")));
    }
    if !context.knowledge_snippets.is_empty() {
        parts.push(format!(
            "KNOWLEDGE: {}",
            context.knowledge_snippets.join(" | ")
        ));
    }
    if let Some(ref payload) = context.tool_payload {
        parts.push(format!("TOOL: {}", payload));
    }
    if let Some(ref err) = context.tool_error {
        parts.push(format!("TOOL_ERROR: {}", err));
    }

    parts.join("\n")
}

/// Step 2 — Natural Language Generation.
///
/// Placeholder generator standing in for the LLM call. It is deterministic on
/// purpose: the dispatch surface below it is what this stage is here to prove,
/// and a stochastic generator makes that untestable.
fn llm_generate(context: &GenerationContext) -> (String, ResponseFormat) {
    if let Some(ref err) = context.tool_error {
        return (
            format!(
                "Yo — I could not finish \"{}\": {}",
                context.prompt, err
            ),
            ResponseFormat::NaturalLanguage,
        );
    }

    if let Some(ref payload) = context.tool_payload {
        return (
            format!(
                "Yo! Handled \"{}\" — tool returned {}.",
                context.prompt, payload
            ),
            ResponseFormat::Structured,
        );
    }

    if !context.knowledge_snippets.is_empty() {
        return (
            format!(
                "Yo! On \"{}\": {}",
                context.prompt,
                context.knowledge_snippets.join(" "),
            ),
            ResponseFormat::Summary,
        );
    }

    (
        format!("Yo! Responding to prompt: \"{}\"", context.prompt),
        ResponseFormat::NaturalLanguage,
    )
}

/// Step 3 — Multi-Modal Dispatch (addressing only; `src/main.rs` publishes).
///
/// Every response goes to all three surfaces. The Global Chat and WebSocket
/// payloads are the same object because the shell renders one chat log out of
/// both; the Voice Synth payload is a different shape because the TTS clients
/// read `text`/`voice`/`rate`, not `kind`/`from`.
///
/// `room` IS ON THE TWO CHAT PAYLOADS AND NOT ON THE SPEECH ONE — PLAN-923.02.
/// `GenericChatPayload` in `src/main.rs` already declares `room: Option<String>`
/// and the WebSocket ingress already reads it, so this was a field the system
/// took in and dropped on the way out: the reply to a question asked in
/// `studio-a` was broadcast to every connected seat. The TTS clients read
/// `text`/`voice`/`rate` and have no room concept, so a key there would be a
/// field nothing can act on.
///
/// ALL THREE SURFACES ARE STILL ADDRESSED UNCONDITIONALLY, including for a
/// `IngestChannel::Voice` request. That is deliberate and it is not settled:
/// speech is owed to a voice request whether or not anybody has a chat log
/// open, and the converse — whether a typed question should speak — is a
/// product decision nobody has taken. `GenerationContext::channel` is what a
/// future rule would read.
pub fn dispatch_envelopes(
    content: &str,
    is_alert: bool,
    timestamp: u64,
    scope: &str,
) -> Vec<DispatchEnvelope> {
    let chat_payload = serde_json::json!({
        "kind": "said",
        "clientId": "apk-yo-chat-engine",
        "room": scope,
        "from": {
            "id": "YO",
            "name": "YO",
            "service": "Core Reasoning",
            "admin": true
        },
        "text": content,
        "at": timestamp
    });

    let speech_payload = serde_json::json!({
        "speaker": "YO",
        "text": content,
        "is_alert": is_alert,
        "voice": "en-US",
        "pitch": 1.0,
        "rate": 1.0,
        "timestamp_ms": timestamp
    });

    vec![
        DispatchEnvelope {
            channel: DispatchChannel::GlobalChat,
            topic: Some(TOPIC_GLOBAL_CHAT.to_string()),
            payload: chat_payload.clone(),
        },
        DispatchEnvelope {
            channel: DispatchChannel::WebSocket,
            topic: None,
            payload: chat_payload,
        },
        DispatchEnvelope {
            channel: DispatchChannel::VoiceSynth,
            topic: Some(TOPIC_SPEECH_SAY.to_string()),
            payload: speech_payload,
        },
    ]
}

/// The stage entry point: synthesis, generation and dispatch in one act.
pub fn generate_response(
    request_object: &StructuredRequest,
    augmented_context: &AugmentedContext,
    tool_result: Option<&ToolResult>,
) -> CoreReasoningOutput {
    let context = synthesize_context(request_object, augmented_context, tool_result);
    let generation_prompt = build_llm_prompt(&context);
    let (content, format) = llm_generate(&context);
    let is_alert = context.tool_error.is_some();
    let dispatch = dispatch_envelopes(&content, is_alert, context.timestamp, &context.scope);

    CoreReasoningOutput {
        content,
        generation_prompt,
        structured: match format {
            ResponseFormat::Structured => context.tool_payload.clone(),
            _ => None,
        },
        format,
        dispatch,
        timestamp: context.timestamp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Built through stage 1's own constructor, never as a struct literal:
    // stage 1 was reshaping this type on 2026-09-07 when these were written, and
    // a literal here breaks every time it widens.
    fn request(text: &str) -> StructuredRequest {
        in_room("", text)
    }

    /// The same, asked in a named room.
    fn in_room(scope: &str, text: &str) -> StructuredRequest {
        crate::user_interface_input::handle_api_input("u1", "s1", scope, text, 1_700_000_000_000)
    }

    fn context(history: Vec<&str>, snippets: Vec<&str>) -> AugmentedContext {
        AugmentedContext {
            history: history.into_iter().map(String::from).collect(),
            knowledge_snippets: snippets.into_iter().map(String::from).collect(),
        }
    }

    #[test]
    fn synthesis_carries_history_and_knowledge() {
        let ctx = synthesize_context(
            &request("what is the master gain"),
            &context(vec!["earlier turn"], vec!["gain is +3dB"]),
            None,
        );
        assert_eq!(ctx.history, vec!["earlier turn".to_string()]);
        assert_eq!(ctx.knowledge_snippets, vec!["gain is +3dB".to_string()]);
        let prompt = build_llm_prompt(&ctx);
        assert!(prompt.contains("HISTORY: earlier turn"));
        assert!(prompt.contains("KNOWLEDGE: gain is +3dB"));
    }

    #[test]
    fn the_prompt_the_generator_saw_is_on_the_output() {
        let out = generate_response(
            &request("what is the master gain"),
            &context(vec!["earlier turn"], vec!["gain is +3dB"]),
            None,
        );
        assert!(out.generation_prompt.contains("PROMPT: what is the master gain"));
        assert!(out.generation_prompt.contains("KNOWLEDGE: gain is +3dB"));
    }

    #[test]
    fn a_failed_tool_becomes_an_alert_not_a_success_sentence() {
        let failed = ToolResult {
            status: "error".to_string(),
            data: None,
            message: Some("timeout".to_string()),
        };
        let out = generate_response(&request("mute channel 4"), &context(vec![], vec![]), Some(&failed));
        assert_eq!(out.format, ResponseFormat::NaturalLanguage);
        assert!(out.content.contains("timeout"));
        assert!(out.structured.is_none());
        let speech = out
            .dispatch
            .iter()
            .find(|e| e.channel == DispatchChannel::VoiceSynth)
            .expect("voice synth envelope");
        assert_eq!(speech.payload["is_alert"], serde_json::json!(true));
    }

    // A `ToolResult` literal, not `execute_tool`: which tool names stage 5's
    // registry accepts is stage 5's business, and this asserts what stage 6
    // does with a payload rather than which payloads stage 5 will produce.
    #[test]
    fn a_tool_payload_survives_unflattened() {
        let result = ToolResult {
            status: "success".to_string(),
            data: Some(serde_json::json!({ "tool": "fader", "gain_db": 3.0 })),
            message: None,
        };
        let out = generate_response(&request("set the fader"), &context(vec![], vec![]), Some(&result));
        assert_eq!(out.format, ResponseFormat::Structured);
        let structured = out.structured.as_ref().expect("tool payload carried through");
        assert_eq!(structured["tool"], "fader");
        // Unflattened: the number is still a number, not stringified into prose.
        assert_eq!(structured["gain_db"], serde_json::json!(3.0));
    }

    #[test]
    fn every_response_addresses_all_three_surfaces() {
        let out = generate_response(&request("yo"), &context(vec![], vec![]), None);
        let channels: Vec<&DispatchChannel> = out.dispatch.iter().map(|e| &e.channel).collect();
        assert_eq!(
            channels,
            vec![
                &DispatchChannel::GlobalChat,
                &DispatchChannel::WebSocket,
                &DispatchChannel::VoiceSynth
            ]
        );
        // The WebSocket channel is a broadcast, so it is the one with no topic.
        let ws = &out.dispatch[1];
        assert!(ws.topic.is_none());
        assert_eq!(
            out.dispatch[0].topic.as_deref(),
            Some(crate::user_interface_input::GLOBAL_CHAT_TOPIC)
        );
        assert_eq!(
            out.dispatch[2].topic.as_deref(),
            Some("APK.audio/Yo/speech/say")
        );
    }

    /// PLAN-923.02. The room the question was asked in reaches both chat
    /// surfaces and neither reaches the TTS payload, which has no room concept.
    #[test]
    fn a_reply_is_addressed_to_the_room_that_asked_and_speech_is_not() {
        let out = generate_response(&in_room("studio-a", "mute channel 4"), &context(vec![], vec![]), None);

        let chat = out
            .dispatch
            .iter()
            .find(|e| e.channel == DispatchChannel::GlobalChat)
            .expect("global chat envelope");
        assert_eq!(chat.payload["room"], serde_json::json!("studio-a"));

        let ws = out
            .dispatch
            .iter()
            .find(|e| e.channel == DispatchChannel::WebSocket)
            .expect("websocket envelope");
        assert_eq!(ws.payload["room"], serde_json::json!("studio-a"));

        let speech = out
            .dispatch
            .iter()
            .find(|e| e.channel == DispatchChannel::VoiceSynth)
            .expect("voice synth envelope");
        assert!(speech.payload.get("room").is_none(), "TTS clients have no room concept");
    }

    /// A request that names no room still says `Global` rather than nothing:
    /// stage 1 defaults it, and an absent key would read to the shell as a
    /// message belonging to no room at all.
    #[test]
    fn a_roomless_request_is_still_addressed_to_global() {
        let out = generate_response(&request("yo"), &context(vec![], vec![]), None);
        assert_eq!(out.dispatch[0].payload["room"], serde_json::json!("Global"));
        assert_eq!(out.dispatch[1].payload["room"], serde_json::json!("Global"));
    }
}
