//! Stage 100 — Outputs.
//!
//! Owns the formatting and dispatching of all pipeline outputs from APK:Yo to the outside world.
//! Handles both:
//! 1. Text Outputs: MQTT Global Chat broadcasts, WebSocket room streaming, presence announcements, status heartbeats.
//! 2. Audio Outputs: Voice Synthesis (TTS / Talkback WAV generation via `VoiceSynthPluginHub`), Big Alarm siren audio buffers, speech payloads for bus announcers.

use crate::voice_hub::{SynthesizedAudioBuffer, VoiceSynthPluginHub};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Global Chat and the presence seats: stage 1's constants, the crate's one
/// spelling of the Gui/Chat family (tested against the contract there).
pub use crate::user_interface_input::{GLOBAL_CHAT_TOPIC, PRESENCE_PREFIX};
/// Voice speech say topic for TTS clients
pub const SPEECH_SAY_TOPIC: &str = "APK.audio/Yo/speech/say";
/// Voice speech audio topic for raw PCM/WAV audio buffers
pub const SPEECH_AUDIO_TOPIC: &str = "APK.audio/Yo/speech/audio";
/// Yo voice announcement topic
pub const ANNOUNCE_TOPIC: &str = "APK.audio/Yo/announce";
/// Big Alarm siren topic
pub const ALARM_TOPIC: &str = "APK.audio/Yo/alarm";
/// System status topic
pub const STATUS_TOPIC: &str = "APK.audio/Yo/status";
/// The ECHO broadcast, when a chat line asks Yo to echo the bench.
pub const ECHO_TOPIC: &str = "APK.audio/Yo/echo";
/// YO's own standing SOS call, retained until a person stands it down in the
/// Chat window (an empty retained payload), exactly like any other caller's.
pub const SOS_YO_TOPIC: &str = "APK.audio/Gui/Chat/SOS/YO_BIG_ALARM";
/// The token of YO's module mailbox, `System/Protocols/yo/incoming/{state,detail}`.
pub const MODULE: &str = "yo";

/// Standard payload structure for Global Chat message publication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatOutputMessage {
    pub kind: String,
    #[serde(rename = "clientId")]
    pub client_id: String,
    pub from: ChatFromIdentity,
    pub text: String,
    pub at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatFromIdentity {
    pub id: String,
    pub name: String,
    pub service: String,
    pub admin: bool,
}

/// Speech output payload for WebSpeech API and bus announcers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechOutputPayload {
    pub speaker: String,
    pub text: String,
    pub is_alert: bool,
    pub voice: String,
    pub pitch: f32,
    pub rate: f32,
    pub timestamp_ms: u64,
}

/// Structured container representing all output artifacts for a single turn
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineTurnOutputs {
    pub text_reply: String,
    pub global_chat_json: String,
    pub speech_say_json: String,
    pub is_alert: bool,
    pub command_action: Option<String>,
    pub timestamp_ms: u64,
}

/// Format a text reply into a Global Chat JSON string payload
pub fn format_global_chat_reply(text: &str, service_name: &str, at_ms: u64) -> String {
    let payload = ChatOutputMessage {
        kind: "said".to_string(),
        client_id: "apk-yo-chat-engine".to_string(),
        from: ChatFromIdentity {
            id: "YO".to_string(),
            name: "YO".to_string(),
            service: service_name.to_string(),
            admin: true,
        },
        text: text.to_string(),
        at: if at_ms == 0 { current_time_ms() } else { at_ms },
    };
    serde_json::to_string(&payload).unwrap_or_default()
}

/// A Global Chat reply to a WebSocket frame: the [`format_global_chat_reply`]
/// shape plus the voice buffer and the command the turn carried, for the
/// WebSocket clients that play it. The OS chat ignores the extra keys.
pub fn format_ws_chat_reply(
    text: &str,
    is_alert: bool,
    command_action: Option<&str>,
    audio_pcm_base64: Option<&str>,
    at_ms: u64,
) -> String {
    let service = if is_alert { "Big Alarm" } else { "Voice Synth" };
    let mut v: serde_json::Value = serde_json::from_str(&format_global_chat_reply(text, service, at_ms)).unwrap_or_default();
    if let Some(o) = v.as_object_mut() {
        o.insert("audio_pcm_base64".into(), serde_json::json!(audio_pcm_base64));
        o.insert("command_action".into(), serde_json::json!(command_action));
        o.insert("is_alert".into(), serde_json::json!(is_alert));
    }
    v.to_string()
}

/// YO's own standing SOS, retained on [`SOS_YO_TOPIC`], in the shape the Chat
/// window draws (`OS/Apps/Chat/sos/raise-sos.js`): `callerId`, who raised it
/// (`id`/`name`/`service`/`admin`), `caller`, `level`, `text`, `at`.
pub fn format_yo_sos(caller: &str, at_ms: u64) -> String {
    serde_json::json!({
        "callerId": "YO_BIG_ALARM",
        "id": "YO",
        "name": "YO",
        "service": "Big Alarm",
        "admin": true,
        "caller": caller,
        "level": "BIG_ALARM",
        "text": format!("Big Alarm raised by {caller}"),
        "at": at_ms
    })
    .to_string()
}

/// YO's retained seat in the Global Chat roster, `Gui/Chat/Presence/<clientId>`
/// — the fields `OS/Apps/Chat/room/chat-room.js` keeps for a seat (`clientId`,
/// `id`, `name`, `service`, `admin`, `state` "here"/"gone", `at`).
pub fn format_presence_seat(client_id: &str, at_ms: u64) -> String {
    serde_json::json!({
        "clientId": client_id, "id": "YO", "name": "YO", "service": "Chat Agent",
        "admin": true, "state": "here", "at": if at_ms == 0 { current_time_ms() } else { at_ms }
    })
    .to_string()
}

/// Format a speech speech/say JSON payload for TTS clients
pub fn format_speech_say_payload(text: &str, is_alert: bool, at_ms: u64) -> String {
    let payload = SpeechOutputPayload {
        speaker: "YO".to_string(),
        text: text.to_string(),
        is_alert,
        voice: "en-US".to_string(),
        pitch: 1.0,
        rate: 1.0,
        timestamp_ms: if at_ms == 0 { current_time_ms() } else { at_ms },
    };
    serde_json::to_string(&payload).unwrap_or_default()
}

/// Synthesize audio output (WAV/PCM buffer) via the Voice Hub for talkback
pub fn synthesize_audio_output(
    voice_hub: &VoiceSynthPluginHub,
    text: &str,
) -> Result<SynthesizedAudioBuffer> {
    voice_hub.synthesize_speech(text)
}

/// Generate Big Alarm siren audio output via the Voice Hub
pub fn generate_alarm_audio_output(
    voice_hub: &VoiceSynthPluginHub,
    duration_secs: f32,
) -> Result<SynthesizedAudioBuffer> {
    voice_hub.generate_big_alarm_siren(duration_secs)
}

/// Build full turn output container holding both text and audio metadata
pub fn assemble_turn_outputs(
    text_reply: &str,
    command_action: Option<String>,
    is_alert: bool,
    now_ms: u64,
) -> PipelineTurnOutputs {
    let service = if is_alert { "Big Alarm" } else { "Voice Synth" };
    let global_chat_json = format_global_chat_reply(text_reply, service, now_ms);
    let speech_say_json = format_speech_say_payload(text_reply, is_alert, now_ms);

    PipelineTurnOutputs {
        text_reply: text_reply.to_string(),
        global_chat_json,
        speech_say_json,
        is_alert,
        command_action,
        timestamp_ms: if now_ms == 0 { current_time_ms() } else { now_ms },
    }
}

fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every Yo/ topic here is the one `apkaudio_contracts::topics` spells.
    #[test]
    fn output_topics_are_the_contracts_yo_family() {
        use apkaudio_contracts::topics;
        assert_eq!(SPEECH_SAY_TOPIC, topics::yo_speech("say").unwrap());
        assert_eq!(SPEECH_AUDIO_TOPIC, topics::yo_speech("audio").unwrap());
        assert_eq!(ANNOUNCE_TOPIC, topics::yo_announce());
        assert_eq!(ALARM_TOPIC, topics::yo_alarm());
        assert_eq!(STATUS_TOPIC, topics::yo_status());
        assert_eq!(ECHO_TOPIC, topics::yo_echo());
        assert_eq!(SOS_YO_TOPIC, topics::gui_seat(&["Chat"], "SOS", "YO_BIG_ALARM").unwrap());
        assert!(SOS_YO_TOPIC.starts_with(crate::user_interface_input::SOS_PREFIX));
    }

    #[test]
    fn the_module_mailbox_is_the_contracts() {
        let (state, retain) = apkaudio_contracts::baremetal_io::module_incoming(MODULE, "state").unwrap();
        assert_eq!(state, "APK.audio/System/Protocols/yo/incoming/state");
        assert!(retain);
    }

    #[test]
    fn format_global_chat_reply_produces_valid_json() {
        let json_str = format_global_chat_reply("Yo! Ready.", "Chat Agent", 1000);
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed["kind"], "said");
        assert_eq!(parsed["from"]["id"], "YO");
        assert_eq!(parsed["text"], "Yo! Ready.");
        assert_eq!(parsed["at"], 1000);
    }

    /// THE SHAPE THE OS CHAT READS (`OS/Apps/Chat/room/chat-room.js`,
    /// `chatIngest` / `chatReceive`): a message is an object with `kind` (one of
    /// `OS.CHAT_KINDS` = system/sos/standdown, else drawn as "said"), a string
    /// `clientId` that is not the reader's own, `from` {id, name, service,
    /// admin}, a string `text` and a numeric `at` (ms). Pinned here so a field
    /// rename on this side fails a test instead of blanking a name in the room.
    #[test]
    fn a_chat_reply_has_the_fields_the_os_chat_reads() {
        let v: serde_json::Value = serde_json::from_str(&format_global_chat_reply("hi", "Chat Agent", 5)).unwrap();
        let o = v.as_object().unwrap();
        let kind = o["kind"].as_str().unwrap();
        assert!(["said", "system", "sos", "standdown"].contains(&kind));
        assert!(o["clientId"].as_str().is_some_and(|c| !c.is_empty()));
        for f in ["id", "name", "service"] {
            assert!(o["from"][f].is_string(), "from.{f}");
        }
        assert!(o["from"]["admin"].is_boolean());
        assert!(o["text"].is_string());
        assert!(o["at"].is_u64());
    }

    #[test]
    fn a_websocket_reply_is_a_chat_reply_plus_its_audio() {
        let v: serde_json::Value =
            serde_json::from_str(&format_ws_chat_reply("x", true, Some("CMD_BIG_ALARM"), Some("AAA"), 9)).unwrap();
        assert_eq!(v["kind"], "said");
        assert_eq!(v["from"]["service"], "Big Alarm");
        assert_eq!(v["audio_pcm_base64"], "AAA");
        assert_eq!(v["command_action"], "CMD_BIG_ALARM");
        assert_eq!(v["at"], 9);
    }

    #[test]
    fn yo_sos_names_its_caller() {
        let v: serde_json::Value = serde_json::from_str(&format_yo_sos("panel-1", 3)).unwrap();
        assert_eq!(v["callerId"], "YO_BIG_ALARM");
        assert_eq!(v["caller"], "panel-1");
        assert!(v["text"].as_str().unwrap().contains("panel-1"));
    }

    /// A seat as `chat-room.js` keeps it in `OS.chatRoster` and paints it:
    /// `clientId`, `name`, `service`, `admin`, and `state` — "gone" deletes it.
    #[test]
    fn a_presence_seat_has_the_fields_the_os_roster_reads() {
        let v: serde_json::Value = serde_json::from_str(&format_presence_seat("apk-yo-1", 7)).unwrap();
        assert_eq!(v["clientId"], "apk-yo-1");
        assert!(v["id"].is_string() && v["name"].is_string() && v["service"].is_string());
        assert!(v["admin"].is_boolean());
        assert_eq!(v["state"], "here");
        assert_eq!(v["at"], 7);
    }

    #[test]
    fn format_speech_say_payload_produces_speech_object() {
        let json_str = format_speech_say_payload("Alert test", true, 2000);
        let parsed: SpeechOutputPayload = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed.speaker, "YO");
        assert_eq!(parsed.text, "Alert test");
        assert!(parsed.is_alert);
        assert_eq!(parsed.timestamp_ms, 2000);
    }

    #[test]
    fn assemble_turn_outputs_packages_both_text_and_speech() {
        let turn = assemble_turn_outputs("Meter 1 open", Some("CMD_OPEN_METER".to_string()), false, 3000);
        assert_eq!(turn.text_reply, "Meter 1 open");
        assert_eq!(turn.command_action.as_deref(), Some("CMD_OPEN_METER"));
        assert!(!turn.is_alert);
        assert!(turn.global_chat_json.contains("Meter 1 open"));
    }
}
