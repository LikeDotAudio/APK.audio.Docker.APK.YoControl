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

/// Topic for Global Chat response publication
pub const GLOBAL_CHAT_TOPIC: &str = "APK.audio/Gui/Chat/Message";
/// Retained presence topic prefix
pub const PRESENCE_PREFIX: &str = "APK.audio/Gui/Chat/Presence/";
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

    #[test]
    fn format_global_chat_reply_produces_valid_json() {
        let json_str = format_global_chat_reply("Yo! Ready.", "Chat Agent", 1000);
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(parsed["kind"], "said");
        assert_eq!(parsed["from"]["id"], "YO");
        assert_eq!(parsed["text"], "Yo! Ready.");
        assert_eq!(parsed["at"], 1000);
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
