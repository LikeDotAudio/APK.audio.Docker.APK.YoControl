# 🦀 APK:Yo - Pure Rust Architecture: `000_Input` & `100_Outputs` Specification

**Target Location:** `APK:DOCKERS/APK:Yo/DOCS/000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md`  
**Source Path:** `APK:DOCKERS/APK:Yo/SRC`  
**Engine Implementation:** 100% Native Rust (`tokio`, `tokio-tungstenite`, `rumqttc`, `serde_json`)  
**Audit Date:** 2026-09-13  

---

## 1. Executive Architecture Overview

`APK:Yo` is the containerized control agent and messaging hub for **APK.audio**. The entire runtime codebase in `APK:Yo/SRC` is written in **Rust** for performance, deterministic concurrency, and memory safety.

The control engine is structured as a pipeline bounded by **Input Collection (`000_Input`)** and **Output Dispatch (`100_Outputs`)**:

```
┌─────────────────────────────────────────────────────────────────────────────┐
│  000_Input (Input Collection: Chat Frames & STT Voice Capture Buffers)      │
└──────────────────────────────────────┬──────────────────────────────────────┘
                                       │ StructuredRequest
┌──────────────────────────────────────▼──────────────────────────────────────┐
│  002_Preprocessing_and_NLP          (Intent Classification & PII Scrub)    │
├─────────────────────────────────────────────────────────────────────────────┤
│  003_Context_Assembly_and_RAG       (Conversation History & Knowledge RAG)  │
├─────────────────────────────────────────────────────────────────────────────┤
│  004_Orchestration_Decision_Engine  (Tool Registry & Sequence Planning)     │
├─────────────────────────────────────────────────────────────────────────────┤
│  005_Tool_Execution_Integration     (CEPO Rack, DMM, Scope, PSU, Hardware)  │
├─────────────────────────────────────────────────────────────────────────────┤
│  006_Core_Reasoning_Response_LLM    (Response Synthesis & Command Payload)  │
└──────────────────────────────────────┬──────────────────────────────────────┘
                                       │ ChatResponse / Execution Outcome
┌──────────────────────────────────────▼──────────────────────────────────────┐
│  100_Outputs (Output Dispatch: WS Broadcast, Text MQTT & TTS Audio Buffers) │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Input Stage: `000_Input` (Chat & Voice Recognition Ingestion)

The `000_Input` stage (`01_User_Interface_and_Input_Collection/mod.rs`) acts as the ingestion boundary. It accepts inputs from both text and audio modalities:

### 2.1 Input Modalities
1. **Chat Ingestion (Text)**:
   - **WebSocket Server (`ws://0.0.0.0:8080`)**: Accepts JSON text frames (`{"room":"studio-a","sender":"SPOG-1","message":"Yo!"}`) or raw string frames from touch panels and WebPortal interfaces.
   - **MQTT Data Bus**: Subscribes to `APK.audio/Gui/Chat/Message` and per-room topics `APK.audio/Yo/chat/input/#`.
2. **Voice Recognition / STT Ingestion (Audio)**:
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

## 3. Core Processing Pipeline (Stages 002 – 006)

Between `000_Input` and `100_Outputs`, the request flows through five Rust processing stages:

- **Stage 002 (`02_Preprocessing_and_NLP`)**: Normalizes whitespace, detects SOS/Alarm triggers, scrubs PII, and extracts intent entities.
- **Stage 003 (`03_Context_Assembly_and_RAG`)**: Assembles per-room chat history (`YoChatEngine` 5-turn sliding window) and retrieves knowledge vectors.
- **Stage 004 (`04_Orchestration_and_Decision_Engine`)**: Matches intent to executable tools (`CMD_BIG_ALARM`, `CMD_CEPO_RACK`, `CMD_BUS_YO_ECHO`, `CMD_DB_QUERY`) and generates sequence plans.
- **Stage 005 (`05_Tool_Execution_and_Integration`)**: Executes hardware dispatch commands against test & measurement instruments (Multimeters, Scopes, Power Supplies, CEPO Racks).
- **Stage 006 (`06_Core_Reasoning_and_Response_LLM`)**: Synthesizes final text responses, formats alerts, and binds metadata for output dispatch.

---

## 4. Output Stage: `100_Outputs` (Text & Voice Synthesis TTS)

The `100_Outputs` stage (managed by `src/main.rs`, `src/chat_engine.rs`, and `src/voice_hub.rs`) handles multi-surface response dispatch across both text and synthesized audio:

### 4.1 Dual Output Surfaces

#### 1. Text Outputs (`100_Outputs_Text`)
- **WebSocket Broadcast**: Pushes JSON chat objects to all active WebSocket clients connected on `ws://0.0.0.0:8080`.
- **Global Chat MQTT Topic**: Publishes response payloads to `APK.audio/Gui/Chat/Message`.
- **Room Reply MQTT Topic**: Publishes targeted responses to `APK.audio/Yo/chat/reply`.

#### 2. Audio Outputs / Voice Synthesis TTS (`100_Outputs_Audio`)
- **Voice Plugin Hub (`VoiceSynthPluginHub`)**: Invokes registered TTS engine plugins (such as `ToneWavSynthesizer`) to synthesize PCM/WAV speech buffers from text responses.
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

## 5. Verification & Parity Matrix

The `APK:Yo/SRC` codebase maintains 100% Rust execution and 1:1 specification parity:

- **Cargo Test Suite**: 69 Rust unit tests passing (`cargo test`).
- **Cargo Compiler**: 0 errors, 0 warnings (`cargo check`).
- **Specification Parity**: `python3 stage_parity.py --self-tests` verifies constant and behavior parity across all stages.
