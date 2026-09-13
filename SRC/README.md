# APK:Yo - WebSocket Device-to-Device Chat Room Agent & Control System

`APK:Yo` is the container hosting the **WebSocket Device-to-Device Chat Room Agent**, MQTT Bus Bridge, and Voice Input/Output Control System for **APK.audio**.

It enables real-time device-to-device chat communication over WebSockets (`ws://<host>:8080`), allowing touch panels, SPOG dashboards, WebPortal browsers, and hardware nodes to join chat rooms, exchange real-time messages, and tie into the central MQTT bus (`APK.audio/Yo/chat/...`).

## Architecture & Features

- **100% Native Rust Pipeline Runtime**: The container runtime in `APK:Yo/SRC` is written entirely in Rust (`tokio`, `tokio-tungstenite`, `rumqttc`, `serde_json`, `tracing`).
- **`000_inputs` Stage (Chat Ingestion & Voice Recognition STT)**: Ingests WebSocket text frames, MQTT bus chat messages (`APK.audio/Yo/chat/input/#`), and raw Base64 PCM voice capture audio buffers (`APK.audio/Yo/voice/capture`). Includes Speech-To-Text (STT) and voice command slot recognition ("open meter 1", "read all meters", "yo big alarm").
- **Control System Pipeline**:
  - `010_preprocessing_and_nlp`: Intent classification (alarm, audio_control, system_status, greeting, general_query), PII redaction, entity extraction.
  - `020_context_assembly_and_rag`: Ring-buffer chat history, grounded context assembly, RAG corpus retrieval.
  - `030_orchestration_and_decision_engine`: Tool registry, sequence planning, parameter validation.
  - `040_tool_execution_and_integration`: Hardware & bench control dispatch (CEPO rack, Multimeter, Scope, PSU, SOS Big Alarm siren).
  - `050_core_reasoning_and_response_llm`: Response generation and reasoning synthesis.
- **`100_outputs` Stage (Text Broadcast & Voice Synthesis TTS)**:
  - **Text Outputs**: Broadcasts WebSocket text frames across rooms and publishes MQTT chat messages to `APK.audio/Gui/Chat/Message`.
  - **Audio / Voice Synthesis (TTS) Outputs**: Generates synthesized PCM WAV buffers (`VoiceSynthPluginHub`, `ToneWavSynthesizer`) published to `APK.audio/Yo/speech/audio`, `APK.audio/Yo/speech/say`, `APK.audio/Yo/announce`, and Big Alarm sirens (`APK.audio/Yo/alarm`).

## Connection

Connect any client or device over WebSockets:
```text
ws://localhost:8080
```

### JSON Message Format
```json
{
  "room": "studio-a",
  "sender": "TouchPanel-1",
  "message": "Yo! Setting master gain to +3dB"
}
```

## Running the Container

### Using Docker Compose
```bash
docker compose up -d --build
```

### Local Execution & Testing
```bash
cargo run
cargo test
```
