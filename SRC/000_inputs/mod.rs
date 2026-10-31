//! Stage 1 — User Interface & Input Collection.
//!
//! Owns the boundary between the outside world and the APK:Yo pipeline: every
//! request stages 2–6 read is built here and nowhere else.
//!
//! Contract:
//! - Input  — one raw payload off one ingest channel (an MQTT bus topic, a
//!   WebSocket text frame, a voice capture buffer, or an API/file post),
//!   together with whatever session metadata the transport carried.
//! - Output — one `StructuredRequest`, the canonical object stage 2 consumes.
//! - This module does NOT interpret content. Intent, entities and PII redaction
//!   belong to stage 2; a normaliser that guesses meaning puts one decision in
//!   two places and the two drift.
//! - `StructuredRequest` WRAPS `UserRequest`, it does not replace or extend it.
//!   Stages 2, 3 and 6 take `&UserRequest` by that name and one of them builds
//!   one with a struct literal, so a field added to `UserRequest` breaks a
//!   downstream module that this stage does not own. The ingest metadata lives
//!   on the wrapper and `.request` hands the core object downstream unchanged.
//! - Wrapper fields carry `#[serde(default)]`: a payload written by an older
//!   client must still deserialize.

use serde::{Deserialize, Serialize};

/// Prefix of the per-room chat input topics. Wildcarded as `.../#` on subscribe.
pub const CHAT_INPUT_PREFIX: &str = "APK.audio/Yo/chat/input/";
/// The one global chat topic every GUI seat publishes into.
///
/// THE CRATE'S ONE SPELLING of every `Gui/Chat/` topic is here (message,
/// presence, SOS); stage 100 and stage 050 re-export these, they do not
/// repeat them. Each is held to `apkaudio_contracts::topics`' own Gui/Chat
/// builders (`gui_chat_message`, `gui_chat_presence`, `gui_chat_sos`, sdk-v0.7)
/// by `gui_chat_topics_are_the_contracts` below.
pub const GLOBAL_CHAT_TOPIC: &str = "APK.audio/Gui/Chat/Message";
/// Raw voice capture buffers handed to YO for processing.
pub const VOICE_CAPTURE_TOPIC: &str = "APK.audio/Yo/voice/capture";

/// The MQTT topics stage 1 collects requests from, in subscribe form.
///
/// This is the list, and the subscriptions in `main.rs` are made against it —
/// a topic that is ingested but not named here is a channel nothing owns.
pub const INGEST_TOPICS: &[&str] = &[
    "APK.audio/Yo/chat/input/#",
    GLOBAL_CHAT_TOPIC,
    VOICE_CAPTURE_TOPIC,
];

/// Retained seats in the Global Chat room, one per client.
pub const PRESENCE_PREFIX: &str = "APK.audio/Gui/Chat/Presence/";
/// Device presence documents, `Discovery/<protocol>/<device>`.
pub const DISCOVERY_PREFIX: &str = "APK.audio/Discovery/";
/// Standing SOS calls, `Gui/Chat/SOS/<caller>`, retained until stood down
/// (PODS/POD.THIN/OS/Apps/Chat/sos/raise-sos.js).
pub const SOS_PREFIX: &str = "APK.audio/Gui/Chat/SOS/";

/// BUS STATE `main.rs` WATCHES — not requests. Who is in the room, which
/// devices are present, and which SOS calls stand. Subscribed beside
/// `INGEST_TOPICS`, and nothing else is: a subscription with no handler is a
/// channel nothing owns (`Executive/#` was one, and is gone).
pub const WATCH_TOPICS: &[&str] = &[
    "APK.audio/Gui/Chat/Presence/+",
    "APK.audio/Discovery/#",
    "APK.audio/Gui/Chat/SOS/#",
];

/// The port a bench uses when it opts into the WebSocket / debug page with
/// `WS_PORT=8150`. Not 8080: with host networking that is Storage-Portal's
/// published port, and the second to bind it loses.
///
/// OFF UNLESS ASKED (house rule: no port per plugin; AES67 is the one standing
/// exception). The chat is the bus — `Gui/Chat/Message`, `Yo/chat/input/<room>`
/// — and the OS chat app speaks only that. [`ws_port_from`] reads `WS_PORT`:
/// unset, empty, `0` or `off` binds nothing.
pub const WS_PORT_DEFAULT: u16 = 8150;
/// The WebSocket bind for an opted-in port.
pub const WS_BIND_DEFAULT: &str = "0.0.0.0:8150";

/// `WS_PORT` as read: `Ok(None)` = no WebSocket / debug page (the default),
/// `Ok(Some(p))` = bind `0.0.0.0:p`, `Err` = a value that is not a port.
pub fn ws_port_from(value: Option<&str>) -> Result<Option<u16>, String> {
    match value.map(str::trim) {
        None | Some("") | Some("0") => Ok(None),
        Some(v) if v.eq_ignore_ascii_case("off") => Ok(None),
        Some(v) => v.parse::<u16>().map(Some).map_err(|e| format!("WS_PORT={v:?}: {e}")),
    }
}

/// Session scope used when the payload names no room.
pub const DEFAULT_SCOPE: &str = "Global";

/// Which door a request came through. Kept on the request because stage 4 routes
/// a voice request differently from a typed one, and by then the topic is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngestChannel {
    /// An MQTT topic: chat input, or the global chat topic.
    #[default]
    Bus,
    /// A text frame off the WebSocket chat server.
    WebSocket,
    /// A capture buffer on `APK.audio/Yo/voice/capture`.
    Voice,
    /// An API post, which is the channel that carries file arrays.
    Api,
}

/// One file carried alongside a request. Stage 1 does not decode the bytes —
/// it records that they arrived and what they claim to be.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    #[serde(default)]
    pub mime: Option<String>,
    /// base64 exactly as it arrived on the wire.
    #[serde(default)]
    pub bytes_base64: Option<String>,
}

/// Who asked, from where, and when — bound to the request before it leaves stage 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMetadata {
    pub client_id: Option<String>,
    pub user_id: String,
    pub user_name: Option<String>,
    pub session_id: String,
    pub scope: String,
    pub timestamp: u64,
}

/// The core request object every later stage reads.
///
/// Four fields, and it stays four: stages 2, 3 and 6 all name this type and one
/// of them builds it with a struct literal. Ingest metadata goes on
/// `StructuredRequest`, which wraps this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserRequest {
    pub user_id: String,
    pub session_id: String,
    pub content: String,
    pub timestamp: u64,
}

/// What stage 1 actually emits: the core request plus everything the transport
/// knew about it that the core object has no room for.
///
/// It serializes flat — `{"user_id":…,"channel":…}` — so a bus payload is one
/// object rather than a request nested inside an envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredRequest {
    #[serde(flatten)]
    pub request: UserRequest,
    #[serde(default)]
    pub channel: IngestChannel,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(default = "default_scope")]
    pub scope: String,
    /// The bus topic it arrived on, when it arrived on one.
    #[serde(default)]
    pub topic: Option<String>,
    /// base64 PCM for a voice request. Stage 1 carries it; stage 2 transcribes.
    #[serde(default)]
    pub audio_pcm_base64: Option<String>,
    /// What the payload SAID the samples are — never what stage 1 guessed.
    ///
    /// The samples used to arrive with no statement of their format at all:
    /// stage 1 kept the base64 and dropped everything describing it, so a
    /// transcriber downstream had base64 and a choice between guessing and
    /// giving up. 16 kHz mono is the Voice Hub's OUTPUT rate
    /// (`ToneWavSynthesizer`), not a promise about what a microphone on this
    /// bench sends in, and a wrong rate does not fail loudly — it transcribes
    /// something that sounds like speech at the wrong speed. `Option`, because
    /// an older payload that says nothing must still deserialize, and because
    /// "not stated" is the fact worth carrying. PLAN-934.01.
    #[serde(default)]
    pub audio_sample_rate: Option<u32>,
    /// Channel count as declared by the payload. See `audio_sample_rate`.
    #[serde(default)]
    pub audio_channels: Option<u16>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

/// What is known about a voice capture's format, with "nothing" as its own answer.
///
/// A transcriber handed PCM must be able to tell a DECLARED format from an
/// absent one without reading two `Option`s and inventing a rule of its own.
/// `Undeclared` is deliberately not "16 kHz mono": whatever a consumer decides
/// to do about it — refuse, or say out loud what it is assuming — it has to
/// decide, and it cannot decide a fact it was never told. PLAN-934.01.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioFormat {
    /// No PCM in this request at all.
    NoAudio,
    /// PCM arrived and the payload said nothing about its format.
    Undeclared,
    /// The payload declared one of the two and not the other.
    Partial {
        sample_rate: Option<u32>,
        channels: Option<u16>,
    },
    /// The payload declared both.
    Declared { sample_rate: u32, channels: u16 },
}

impl StructuredRequest {
    /// The core object, for handing to stage 2 and onward.
    pub fn as_user_request(&self) -> &UserRequest {
        &self.request
    }

    /// True when the request is a voice buffer awaiting transcription rather
    /// than words. Stage 2 decides what to do about it; stage 1 only reports it.
    pub fn is_untranscribed_voice(&self) -> bool {
        self.request.content.trim().is_empty() && self.audio_pcm_base64.is_some()
    }

    /// What this request says its samples are. Never a guess. PLAN-934.01.
    pub fn audio_format(&self) -> AudioFormat {
        if self.audio_pcm_base64.is_none() {
            return AudioFormat::NoAudio;
        }
        match (self.audio_sample_rate, self.audio_channels) {
            (Some(sample_rate), Some(channels)) => AudioFormat::Declared { sample_rate, channels },
            (None, None) => AudioFormat::Undeclared,
            (sample_rate, channels) => AudioFormat::Partial { sample_rate, channels },
        }
    }
}

fn default_scope() -> String {
    DEFAULT_SCOPE.to_string()
}

/// Why a payload produced no request. Returned rather than logged, so the caller
/// decides whether a malformed frame is worth a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IngestFault {
    /// No ingest channel claims this topic.
    UnknownTopic,
    /// The payload was blank, or blank once trimmed.
    EmptyPayload,
    /// Parsed, but carried no text, no audio and no files — nothing to act on.
    NoContent,
}

impl std::fmt::Display for IngestFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            IngestFault::UnknownTopic => "no ingest channel claims this topic",
            IngestFault::EmptyPayload => "payload was empty",
            IngestFault::NoContent => "payload carried no text, audio or files",
        };
        f.write_str(text)
    }
}

/// Which channel owns a bus topic, or `None` when nothing does.
pub fn channel_for_topic(topic: &str) -> Option<IngestChannel> {
    if topic == VOICE_CAPTURE_TOPIC {
        Some(IngestChannel::Voice)
    } else if topic == GLOBAL_CHAT_TOPIC || topic.starts_with(CHAT_INPUT_PREFIX) {
        Some(IngestChannel::Bus)
    } else {
        None
    }
}

/// Read the first string present at any of `keys`, non-blank, from a JSON object.
fn first_string(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|found| !found.is_empty())
            .map(str::to_string)
    })
}

/// The first of `keys` the payload carries as a positive whole number.
///
/// A rate can arrive as a JSON number or as the string a form field produces,
/// and both are the same statement — but neither `0` nor a negative is, so they
/// are refused rather than carried as a declaration of nonsense.
fn first_u64(value: &serde_json::Value, keys: &[&str]) -> Option<u64> {
    keys.iter().find_map(|key| {
        let found = value.get(*key)?;
        let n = found
            .as_u64()
            .or_else(|| found.as_str().and_then(|s| s.trim().parse::<u64>().ok()))?;
        (n > 0).then_some(n)
    })
}

/// Bind session metadata off a parsed payload.
///
/// Three payload shapes reach this agent and each spells identity differently:
/// the GUI global chat message (`from.id` / `from.name` / `clientId` / `at`), the
/// generic WebSocket frame (`room` / `sender`), and the plain API object
/// (`user_id` / `session_id` / `timestamp`). Reading all three here is the whole
/// reason stage 1 exists — every downstream stage sees one spelling.
pub fn bind_session(
    value: &serde_json::Value,
    topic: Option<&str>,
    now_ms: u64,
) -> SessionMetadata {
    let from = value.get("from");

    let user_id = from
        .and_then(|f| first_string(f, &["id"]))
        .or_else(|| first_string(value, &["user_id", "userId", "sender"]))
        .unwrap_or_else(|| "guest".to_string());

    let user_name = from
        .and_then(|f| first_string(f, &["name"]))
        .or_else(|| first_string(value, &["user_name", "sender"]));

    let client_id = first_string(value, &["clientId", "client_id"]);

    // `APK.audio/Yo/chat/input/<room>` names the room in the topic and not in the
    // body, so the topic is the second place scope is read from.
    let scope = first_string(value, &["room", "scope"])
        .or_else(|| {
            topic
                .and_then(|t| t.strip_prefix(CHAT_INPUT_PREFIX))
                .map(str::trim)
                .filter(|room| !room.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(default_scope);

    let session_id = first_string(value, &["session_id", "sessionId"])
        .or_else(|| client_id.clone())
        .unwrap_or_else(|| format!("{}:{}", scope, user_id));

    let timestamp = value
        .get("at")
        .or_else(|| value.get("timestamp"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(now_ms);

    SessionMetadata {
        client_id,
        user_id,
        user_name,
        session_id,
        scope,
        timestamp: if timestamp == 0 { now_ms } else { timestamp },
    }
}

/// Normalize one raw payload into a `StructuredRequest`.
///
/// A payload that does not parse as JSON is not an error on a text channel — the
/// WebSocket and chat topics both carry bare strings — so the raw text becomes
/// the content and the session falls back to defaults.
pub fn normalize(
    channel: IngestChannel,
    topic: Option<&str>,
    raw: &str,
    now_ms: u64,
) -> Result<StructuredRequest, IngestFault> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(IngestFault::EmptyPayload);
    }

    let value = serde_json::from_str::<serde_json::Value>(trimmed).unwrap_or_default();
    if !value.is_object() {
        // A bare string frame: everything except the words is a default.
        return Ok(StructuredRequest {
            request: UserRequest {
                user_id: "guest".to_string(),
                session_id: DEFAULT_SCOPE.to_string(),
                content: trimmed.to_string(),
                timestamp: now_ms,
            },
            channel,
            client_id: None,
            user_name: None,
            scope: default_scope(),
            topic: topic.map(str::to_string),
            audio_pcm_base64: None,
            audio_sample_rate: None,
            audio_channels: None,
            attachments: Vec::new(),
        });
    }

    let session = bind_session(&value, topic, now_ms);


    let content = first_string(&value, &["text", "message", "content", "transcript"])
        .unwrap_or_default();

    let audio_pcm_base64 = first_string(&value, &["audio_pcm_base64", "pcm", "audio"]);
    // The three spellings a capture uses for its own format, beside the three it
    // uses for its samples. Not `channel` — that word already names the ingest
    // channel on this struct and a payload saying `"channel":"voice"` would
    // otherwise be read as a channel COUNT.
    let audio_sample_rate = first_u64(&value, &["audio_sample_rate", "sample_rate", "sampleRate"])
        .and_then(|n| u32::try_from(n).ok());
    let audio_channels = first_u64(&value, &["audio_channels", "channels", "channel_count"])
        .and_then(|n| u16::try_from(n).ok());

    let attachments = value
        .get("files")
        .or_else(|| value.get("attachments"))
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    serde_json::from_value::<Attachment>(item.clone())
                        .ok()
                        .filter(|attachment| !attachment.name.trim().is_empty())
                })
                .collect::<Vec<Attachment>>()
        })
        .unwrap_or_default();

    if content.is_empty() && audio_pcm_base64.is_none() && attachments.is_empty() {
        return Err(IngestFault::NoContent);
    }

    Ok(StructuredRequest {
        request: UserRequest {
            user_id: session.user_id,
            session_id: session.session_id,
            content,
            timestamp: session.timestamp,
        },
        channel,
        client_id: session.client_id,
        user_name: session.user_name,
        scope: session.scope,
        topic: topic.map(str::to_string),
        audio_pcm_base64,
        audio_sample_rate,
        audio_channels,
        attachments,
    })
}

/// Normalize a payload that arrived on a bus topic, resolving the channel from
/// the topic itself. `UnknownTopic` when nothing claims it.
pub fn normalize_from_topic(
    topic: &str,
    raw: &str,
    now_ms: u64,
) -> Result<StructuredRequest, IngestFault> {
    let channel = channel_for_topic(topic).ok_or(IngestFault::UnknownTopic)?;
    normalize(channel, Some(topic), raw, now_ms)
}

/// Handle raw user input and convert it into a standardized `UserRequest`.
///
/// The narrow entry point kept for callers that already have the four fields
/// broken out; everything else should come through `normalize`.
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

/// The same narrow entry point, wrapped, for a caller that wants the metadata
/// fields present and defaulted rather than absent.
///
/// `scope` IS A PARAMETER AND NOT A DEFAULT, and that is PLAN-923.02. It was
/// hard-wired to `DEFAULT_SCOPE` here, so the one caller that runs the six-stage
/// pipeline -- `run_pipeline` in `src/main.rs`, reached from the chat engine
/// with the room in hand -- had no way to say which room had asked, and stage 6
/// addressed every reply to `Global`. `normalize` reads a room off three payload
/// spellings for exactly this reason; a second constructor that could not was a
/// hole in the same contract. Empty falls back to `DEFAULT_SCOPE`, so a caller
/// with genuinely no room still gets the old behaviour by saying so.
pub fn handle_api_input(
    user_id: &str,
    session_id: &str,
    scope: &str,
    raw_text: &str,
    timestamp: u64,
) -> StructuredRequest {
    StructuredRequest {
        request: handle_user_input(user_id, session_id, raw_text, timestamp),
        channel: IngestChannel::Api,
        client_id: None,
        user_name: None,
        scope: if scope.trim().is_empty() { default_scope() } else { scope.trim().to_string() },
        topic: None,
        audio_pcm_base64: None,
        audio_sample_rate: None,
        audio_channels: None,
        attachments: Vec::new(),
    }
}

// NO SPEECH RECOGNIZER. There was a `recognize_voice_command` here that
// answered "Yo read all meters" for any buffer over 1000 characters — a
// transcript nobody spoke. A capture is answered only when it carries its own
// `transcript`/`text`; PCM alone is reported as untranscribed
// (`is_untranscribed_voice`) and `main.rs` says so on the module's `detail`.


#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_757_000_000_000;

    #[test]
    fn every_ingest_topic_resolves_to_a_channel() {
        for topic in INGEST_TOPICS {
            let concrete = topic.replace("/#", "/studio-a");
            assert!(
                channel_for_topic(&concrete).is_some(),
                "no channel claims {concrete}"
            );
        }
    }

    /// The stage's topic strings are the contract's, not a second spelling.
    #[test]
    fn ingest_topics_are_the_contracts_yo_family() {
        use apkaudio_contracts::topics;
        assert_eq!(VOICE_CAPTURE_TOPIC, topics::yo_voice_capture());
        assert_eq!(
            topics::yo_chat_input("studio-a").unwrap(),
            format!("{CHAT_INPUT_PREFIX}studio-a")
        );
        assert!(INGEST_TOPICS.contains(&format!("{CHAT_INPUT_PREFIX}#").as_str()));
    }

    /// The Gui/Chat topics are the contract's Gui family, not a private spelling.
    #[test]
    fn gui_chat_topics_are_the_contracts() {
        use apkaudio_contracts::topics::{gui_chat_message, gui_chat_presence, gui_chat_presence_wildcard, gui_chat_sos};
        assert_eq!(GLOBAL_CHAT_TOPIC, gui_chat_message());
        assert_eq!(format!("{PRESENCE_PREFIX}cgvx9d6lrzv"), gui_chat_presence("cgvx9d6lrzv").unwrap());
        assert_eq!(WATCH_TOPICS[0], gui_chat_presence_wildcard());
        assert_eq!(format!("{SOS_PREFIX}pump-3"), gui_chat_sos("pump-3").unwrap());
    }

    #[test]
    fn the_websocket_port_is_off_unless_asked() {
        assert_eq!(ws_port_from(None), Ok(None));
        assert_eq!(ws_port_from(Some("")), Ok(None));
        assert_eq!(ws_port_from(Some("0")), Ok(None));
        assert_eq!(ws_port_from(Some("OFF")), Ok(None));
        assert_eq!(ws_port_from(Some("8150")), Ok(Some(WS_PORT_DEFAULT)));
        assert!(ws_port_from(Some("eighty")).is_err());
    }

    #[test]
    fn watched_topics_are_the_prefixes_main_dispatches_on() {
        assert_eq!(WATCH_TOPICS[0], format!("{PRESENCE_PREFIX}+"));
        assert_eq!(WATCH_TOPICS[1], format!("{DISCOVERY_PREFIX}#"));
        assert_eq!(WATCH_TOPICS[2], format!("{SOS_PREFIX}#"));
        assert_eq!(WS_BIND_DEFAULT, format!("0.0.0.0:{WS_PORT_DEFAULT}"));
        assert_ne!(WS_PORT_DEFAULT, 8080, "8080 is Storage-Portal's");
    }

    #[test]
    fn voice_capture_is_its_own_channel() {
        assert_eq!(
            channel_for_topic(VOICE_CAPTURE_TOPIC),
            Some(IngestChannel::Voice)
        );
        assert_eq!(channel_for_topic("APK.audio/Yo/status"), None);
    }

    #[test]
    fn global_chat_message_binds_identity_from_the_from_object() {
        let raw = r#"{"kind":"said","clientId":"seat-7","from":{"id":"TouchPanel-1",
            "name":"Touch Panel","service":"TOUCH"},"text":" Yo! master gain +3dB ","at":42}"#;
        let request = normalize_from_topic(GLOBAL_CHAT_TOPIC, raw, NOW).unwrap();

        assert_eq!(request.request.user_id, "TouchPanel-1");
        assert_eq!(request.user_name.as_deref(), Some("Touch Panel"));
        assert_eq!(request.client_id.as_deref(), Some("seat-7"));
        assert_eq!(request.request.session_id, "seat-7");
        assert_eq!(request.request.content, "Yo! master gain +3dB");
        assert_eq!(request.request.timestamp, 42);
        assert_eq!(request.channel, IngestChannel::Bus);
        assert_eq!(request.scope, DEFAULT_SCOPE);
    }

    #[test]
    fn generic_websocket_frame_uses_room_as_scope_and_sender_as_identity() {
        let raw = r#"{"room":"studio-a","sender":"SPOG-2","message":"mute channel 4"}"#;
        let request = normalize(IngestChannel::WebSocket, None, raw, NOW).unwrap();

        assert_eq!(request.request.user_id, "SPOG-2");
        assert_eq!(request.scope, "studio-a");
        assert_eq!(request.request.session_id, "studio-a:SPOG-2");
        assert_eq!(request.request.timestamp, NOW);
        assert_eq!(request.topic, None);
    }

    #[test]
    fn a_chat_input_topic_names_the_room_the_body_omits() {
        let request = normalize_from_topic(
            "APK.audio/Yo/chat/input/studio-b",
            r#"{"sender":"KAD-3","text":"open the patch"}"#,
            NOW,
        )
        .unwrap();

        assert_eq!(request.scope, "studio-b");
        assert_eq!(request.request.session_id, "studio-b:KAD-3");
        assert_eq!(
            request.topic.as_deref(),
            Some("APK.audio/Yo/chat/input/studio-b")
        );
    }

    #[test]
    fn a_bare_string_frame_is_content_not_a_fault() {
        let request = normalize(IngestChannel::WebSocket, None, "  yo  ", NOW).unwrap();
        assert_eq!(request.request.content, "yo");
        assert_eq!(request.request.user_id, "guest");
    }

    #[test]
    fn voice_capture_carries_pcm_with_no_text() {
        let raw = r#"{"user_id":"mic-1","audio_pcm_base64":"AAECAw=="}"#;
        let request = normalize_from_topic(VOICE_CAPTURE_TOPIC, raw, NOW).unwrap();

        assert_eq!(request.channel, IngestChannel::Voice);
        assert_eq!(request.audio_pcm_base64.as_deref(), Some("AAECAw=="));
        assert!(request.request.content.is_empty());
    }

    #[test]
    fn file_arrays_survive_normalization_and_unnamed_ones_do_not() {
        let raw = r#"{"user_id":"api","files":[
            {"name":"kick.wav","mime":"audio/wav","bytes_base64":"UklG"},
            {"name":"  ","bytes_base64":"nope"}]}"#;
        let request = normalize(IngestChannel::Api, None, raw, NOW).unwrap();

        assert_eq!(request.attachments.len(), 1);
        assert_eq!(request.attachments[0].name, "kick.wav");
    }

    #[test]
    fn the_three_faults_are_distinguishable() {
        assert_eq!(
            normalize(IngestChannel::Bus, None, "   ", NOW),
            Err(IngestFault::EmptyPayload)
        );
        assert_eq!(
            normalize(IngestChannel::Bus, None, r#"{"room":"studio-a"}"#, NOW),
            Err(IngestFault::NoContent)
        );
        assert_eq!(
            normalize_from_topic("APK.audio/Yo/status", "{}", NOW),
            Err(IngestFault::UnknownTopic)
        );
    }

    #[test]
    fn an_older_payload_carrying_only_the_four_core_fields_still_deserializes() {
        let legacy = r#"{"user_id":"u","session_id":"s","content":"c","timestamp":1}"#;
        let request: StructuredRequest = serde_json::from_str(legacy).unwrap();

        assert_eq!(request.channel, IngestChannel::Bus);
        assert_eq!(request.scope, DEFAULT_SCOPE);
        assert!(request.attachments.is_empty());
        assert_eq!(request.request.content, "c");
    }

    #[test]
    fn a_structured_request_serializes_flat_not_nested() {
        let request = handle_api_input("u", "s", "", " hi ", 7);
        let json = serde_json::to_value(&request).unwrap();

        assert_eq!(json["user_id"], "u");
        assert_eq!(json["channel"], "api");
        assert!(json.get("request").is_none(), "the core must not nest");
    }

    #[test]
    fn the_wrapper_hands_stage_two_the_type_it_imports() {
        let request = handle_api_input("u", "s", "", " hi ", 7);
        // The compiler is the assertion: stage 2 takes exactly this reference.
        let core: &UserRequest = request.as_user_request();
        assert_eq!(core.content, "hi");
        assert!(!request.is_untranscribed_voice());
    }

    #[test]
    fn a_pcm_only_request_reports_itself_as_untranscribed_voice() {
        let request = normalize_from_topic(
            VOICE_CAPTURE_TOPIC,
            r#"{"user_id":"mic-1","pcm":"AAECAw=="}"#,
            NOW,
        )
        .unwrap();

        assert!(request.is_untranscribed_voice());
    }

    /// THE PLAN'S CLOSE CONDITION. A capture that declares 48 kHz is still
    /// saying 48 kHz by the time stage 2 is handed it.
    ///
    /// Stage 1 used to keep the samples and drop everything describing them, so
    /// this was unanswerable: the request reached stage 2 as base64 and nothing
    /// else. PLAN-934.01.
    #[test]
    fn a_capture_declaring_forty_eight_kilohertz_still_says_so_downstream() {
        let raw = r#"{"user_id":"mic-1","audio_pcm_base64":"AAECAw==",
                      "sample_rate":48000,"channels":2}"#;
        let request = normalize_from_topic(VOICE_CAPTURE_TOPIC, raw, NOW).unwrap();

        assert_eq!(request.audio_sample_rate, Some(48000));
        assert_eq!(request.audio_channels, Some(2));
        assert_eq!(
            request.audio_format(),
            AudioFormat::Declared { sample_rate: 48000, channels: 2 },
            "the declared format did not survive normalization"
        );

        // And it survives the wire on the way to stage 2, which reads this
        // object off the bus rather than out of a function call.
        let round_tripped: StructuredRequest =
            serde_json::from_str(&serde_json::to_string(&request).unwrap()).unwrap();
        assert_eq!(round_tripped.audio_format(), request.audio_format());
    }

    /// PCM with no format is `Undeclared`, and `Undeclared` is not 16 kHz mono.
    ///
    /// 16 kHz mono is the Voice Hub's own OUTPUT rate, not a promise about what
    /// a microphone sends in, and a wrong rate does not fail loudly — it
    /// transcribes something that sounds like speech at the wrong speed. So the
    /// absence is carried as a fact for a consumer to refuse or announce.
    #[test]
    fn pcm_with_no_declared_format_says_undeclared_rather_than_guessing() {
        let raw = r#"{"user_id":"mic-1","audio_pcm_base64":"AAECAw=="}"#;
        let request = normalize_from_topic(VOICE_CAPTURE_TOPIC, raw, NOW).unwrap();

        assert_eq!(request.audio_format(), AudioFormat::Undeclared);
        assert_eq!(request.audio_sample_rate, None);
        assert_eq!(request.audio_channels, None);
        assert!(request.is_untranscribed_voice());
    }

    /// Half a declaration is reported as half a declaration, not rounded up to
    /// a whole one and not thrown away.
    #[test]
    fn one_of_the_two_declared_is_partial_and_keeps_what_was_said() {
        let raw = r#"{"user_id":"mic-1","pcm":"AAECAw==","sampleRate":"44100"}"#;
        let request = normalize_from_topic(VOICE_CAPTURE_TOPIC, raw, NOW).unwrap();

        assert_eq!(
            request.audio_format(),
            AudioFormat::Partial { sample_rate: Some(44100), channels: None },
            "a rate that arrived as a form-field string was not read"
        );
    }

    /// A request with no audio is `NoAudio`, which is not the same answer as
    /// audio whose format nobody stated.
    #[test]
    fn a_request_with_no_audio_is_not_reported_as_an_undeclared_format() {
        let request = handle_api_input("u", "s", "", "hello", NOW);
        assert_eq!(request.audio_format(), AudioFormat::NoAudio);
    }

    /// `channel` is the ingest channel and never a channel COUNT, and a rate of
    /// zero is not a declaration.
    #[test]
    fn the_ingest_channel_word_is_not_mistaken_for_a_channel_count() {
        let raw = r#"{"user_id":"mic-1","pcm":"AAECAw==","channel":"voice","sample_rate":0}"#;
        let request = normalize_from_topic(VOICE_CAPTURE_TOPIC, raw, NOW).unwrap();

        assert_eq!(request.audio_format(), AudioFormat::Undeclared, "{request:?}");
    }
}
