# 🦀 APK:Yo - Pure Rust Architecture: `000_Input` & `100_Outputs` Specification

**Location:** `PODS/POD.THIN/CONTROL.YoControl/DOCS/000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md`  
**Source Path:** `PODS/POD.THIN/CONTROL.YoControl/SRC`  
**Engine Implementation:** 100% Native Rust (`tokio`, `tokio-tungstenite`, `rumqttc`, `serde_json`)  
**Audit Date:** 2026-09-13  

---

## 1. Executive Architecture Overview

`APK:Yo` is the containerized control agent and messaging hub for **APK.audio**. The entire runtime codebase in `APK:Yo/SRC` is written in **Rust** for performance, deterministic concurrency, and memory safety.

The control engine is structured as a pipeline bounded by **Input Collection (`000_Input`)** and **Output Dispatch (`100_Outputs`)**:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│  000_inputs (Input Collection: Chat Frames & Voice Capture Buffers)         │
└──────────────────────────────────────┬──────────────────────────────────────┘
                                       │ StructuredRequest
┌──────────────────────────────────────▼──────────────────────────────────────┐
│  010_preprocessing_and_nlp          (Intent Classification & PII Scrub)    │
├─────────────────────────────────────────────────────────────────────────────┤
│  020_context_assembly_and_rag       (Conversation History & Knowledge RAG)  │
├─────────────────────────────────────────────────────────────────────────────┤
│  030_orchestration_and_decision_engine (Tool Registry & Sequence Planning)  │
├─────────────────────────────────────────────────────────────────────────────┤
│  040_tool_execution_and_integration (voice.*, cepo.*, bus.broadcast)        │
├─────────────────────────────────────────────────────────────────────────────┤
│  050_core_reasoning_and_response_llm (Placeholder Response Generator)       │
└──────────────────────────────────────┬──────────────────────────────────────┘
                                       │ ChatResponse / Execution Outcome
┌──────────────────────────────────────▼──────────────────────────────────────┐
│  100_outputs (Output Dispatch: WS Broadcast, Text MQTT & Tone WAV Buffers)  │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Input Stage: `000_inputs` (Chat & Voice Ingestion)

The `000_inputs` stage (`SRC/000_inputs/mod.rs`) acts as the ingestion boundary. It accepts inputs from both text and audio modalities:

### 2.1 Input Modalities
1. **Chat Ingestion (Text)**:
   - **WebSocket Server (`ws://0.0.0.0:8080`)**: Accepts JSON text frames (`{"room":"studio-a","sender":"SPOG-1","message":"Yo!"}`) or raw string frames from touch panels and WebPortal interfaces.
   - **MQTT Data Bus**: Subscribes to `APK.audio/Gui/Chat/Message` and per-room topics `APK.audio/Yo/chat/input/#`.
2. **Voice Capture (Audio) — carried, not transcribed**:
   - **Voice Capture Topic**: Subscribes to `APK.audio/Yo/voice/capture`.
   - **Voice Capture Payload**: Ingests Base64-encoded PCM audio streams (`audio_pcm_base64`) along with declared sample rate (`audio_sample_rate`), channel count (`audio_channels`), and audio format metadata (`AudioFormat::Declared`, `AudioFormat::Partial`, or `AudioFormat::Undeclared`).

### 2.2 Ingestion Data Contract (`StructuredRequest`)
All incoming inputs are normalized into the canonical Rust struct:

```rust
pub struct StructuredRequest {
    pub request: UserRequest,
    pub channel: IngestChannel,       // Bus, WebSocket, Voice, or Api
    pub client_id: Option<String>,
    pub user_name: Option<String>,
    pub scope: String,                 // Studio Room / Session ID
    pub topic: Option<String>,
    pub audio_pcm_base64: Option<String>,
    pub audio_sample_rate: Option<u32>,
    pub audio_channels: Option<u16>,
    pub attachments: Vec<Attachment>,
}
```

---

## 3. Core Processing Pipeline (`010` – `050`)

Between `000_Input` and `100_Outputs`, the request flows through five Rust processing stages:

- **`010_preprocessing_and_nlp`**: Normalizes whitespace, detects SOS/Alarm triggers, scrubs PII, and extracts intent entities.
- **`020_context_assembly_and_rag`**: Assembles per-room chat history (`YoChatEngine` 5-turn sliding window) and retrieves chunks from a built-in knowledge base (`KnowledgeBase::builtin()`).
- **`030_orchestration_and_decision_engine`**: Matches intent to executable tools (`CMD_BIG_ALARM`, `CMD_CEPO_RACK`, `CMD_BUS_YO_ECHO`, `CMD_DB_QUERY`) and generates sequence plans.
- **`040_tool_execution_and_integration`**: Admits the whitelisted tools `voice.speak`, `voice.alarm_siren`, `voice.select_plugin`, `cepo.command`, `cepo.status`, `bus.broadcast` and returns the MQTT publications each wants sent. `src/main.rs` does not publish them, so no tool reaches hardware today; `CMD_*` steps are left to the command dispatcher in `main.rs`.
- **`050_core_reasoning_and_response_llm`**: Builds the LLM prompt and produces the reply with `llm_generate`, a deterministic placeholder — no model is called.

---

## 4. Output Stage: `100_outputs` (Text & Tone Audio)

The `100_outputs` stage (managed by `src/main.rs`, `src/chat_engine.rs`, and `src/voice_hub.rs`) handles multi-surface response dispatch across both text and synthesized audio:

### 4.1 Dual Output Surfaces

#### 1. Text Outputs (`100_Outputs_Text`)
- **WebSocket Broadcast**: Pushes JSON chat objects to all active WebSocket clients connected on `ws://0.0.0.0:8080`.
- **Global Chat MQTT Topic**: Publishes response payloads to `APK.audio/Gui/Chat/Message`.

#### 2. Audio Outputs / Voice Synthesis TTS (`100_Outputs_Audio`)
- **Voice Plugin Hub (`VoiceSynthPluginHub`)**: Invokes the registered plugin — today only `ToneWavSynthesizer`, which renders a 16 kHz warbling tone whose length follows the text, not speech.
- **Speech Audio Topic (`APK.audio/Yo/speech/audio`)**: Publishes Base64-encoded WAV PCM buffers (`SynthesizedAudioBuffer`) for direct speaker playback on hardware nodes.
- **Speech Announcement Topics (`APK.audio/Yo/speech/say` & `APK.audio/Yo/announce`)**: Publishes `YoSpeechPayload` structured JSON metadata (text, speaker, voice pitch, rate, alert status) for WebSpeech and client-side TTS engines.
- **Big Alarm Siren Beacon (`APK.audio/Yo/alarm`)**: Generates sweeping dual-tone 440Hz–880Hz audio siren buffers during SOS emergency triggers.

### 4.2 Output Data Contract (`SynthesizedAudioBuffer` & `YoSpeechPayload`)

```rust
/// Base64 PCM / WAV Audio Output Buffer
pub struct SynthesizedAudioBuffer {
    pub plugin_id: String,
    pub text: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_ms: u64,
    pub pcm_base64: String,
    pub timestamp_ms: u64,
}

/// Structured Voice Synthesis Payload
pub struct YoSpeechPayload {
    pub speaker: String,
    pub text: String,
    pub is_alert: bool,
    pub voice: String,
    pub pitch: f32,
    pub rate: f32,
    pub timestamp_ms: u64,
}
```

---

## 5. Verification

- **Cargo Test Suite**: 72 Rust tests passing (`cargo test` in `SRC/`, 2026-10-30).
- There is no Python half and no `stage_parity.py` any more; the stage contracts are the Rust module headers and each stage folder's `README.md`.
