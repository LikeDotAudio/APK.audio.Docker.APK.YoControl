# Architecture — CONTROL.YoControl

## Use it

- Run: `PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh CONTROL.YoControl` (or `docker compose -f PODS/POD.THIN/CONTROL.YoControl/Docker/docker-compose.yml up -d --build`); the compose file's `name: apk-audio` is what makes it a DockTor stack
  (host network; needs a broker at `MQTT_HOST:MQTT_PORT`). Or `cargo run` in `SRC/`.
- Talk to it: a WebSocket on `ws://<host>:8150` (`{"room","sender","message"}`), a line on
  `APK.audio/Gui/Chat/Message`, or on `APK.audio/Yo/chat/input/<room>`. Slash commands: `/yo /ping /say /time
  /alarm /help /status /room /history /clear`.
- Debug page: `http://<host>:8150/` (compiled in from `SRC/www/`).
- Liveness: `APK.audio/System/Protocols/yo/incoming/state` (retained) and `APK.audio/Yo/status` (every 10 s).
- Topic table: [CONTRACTS.md](../CONTRACTS.md). Stage specification: [000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md](../000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md).

## Inside

```
main (SRC/src/main.rs)
  env MQTT_HOST/PORT, WS_PORT (8150), MQTT_CLIENT_ID
  bind WS_PORT ──fail──▶ exit 1
  MQTT: credentials, Last Will yo/incoming/state=unavailable, 4 MiB packets
  task: WebSocket server ── frame → YoChatEngine::process_message → WS broadcast + Global Chat
  task: heartbeat → Yo/status every 10 s
  event loop:
    ConnAck  → subscribe INGEST_TOPICS + WATCH_TOPICS; state=listening, detail; presence seat
    Presence/+   → connected-devices map
    Discovery/#  → connected-devices map
    SOS/#        → new live call: siren; stood down: forget; none left: clear Yo/alarm
    voice/capture → transcript? answer : detail "no speech recognizer"
    Gui/Chat/Message, Yo/chat/input/<room> → normalize (stage 1) → answer()
answer(): process_message → publish_all(publications)
  CMD_BIG_ALARM   → siren (Yo/alarm retained, Yo/speech/audio), SOS/YO_BIG_ALARM retained
  CMD_BUS_YO_ECHO → Yo/echo + device list reply
  else            → tone WAV on Yo/speech/audio, Yo/speech/say, Yo/announce
  reply on Gui/Chat/Message + WS
YoChatEngine (src/chat_engine.rs): slash commands, alert words, "yo" → itself; else run_pipeline
run_pipeline: 000 inputs → 010 NLP → 020 context (5 turns) → 030 plan → 040 tools (skip CMD_*) → 050 reply
```

| Path (under `SRC/`) | Owns |
|---|---|
| `src/main.rs` | transport: MQTT, WebSocket, mailbox, dispatch, `run_pipeline` |
| `src/chat_engine.rs` | rooms, history, literal command matcher |
| `src/voice_hub.rs` | `ToneWavSynthesizer`: a tone WAV whose length follows the text, and the siren |
| `src/web_ui.rs`, `www/` | the debug page |
| `000_inputs/` … `050_core_reasoning_and_response_llm/`, `100_outputs/` | the stages, `#[path]`-mounted; each has a README |
| `config.ini` | a description for readers; nothing reads it |
