# Architecture — CONTROL.YoControl

## Use it

- Run: `PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh CONTROL.YoControl` (or `docker compose -f PODS/POD.THIN/CONTROL.YoControl/Docker/docker-compose.yml up -d --build`); the compose file's `name: apk-audio` is what makes it a DockTor stack
  (host network; needs a broker at `MQTT_HOST:MQTT_PORT`). Or `cargo run` in `SRC/`.
- Talk to it: a line on `APK.audio/Gui/Chat/Message` or on `APK.audio/Yo/chat/input/<room>`; on a bench that set
  `WS_PORT=8150`, also a WebSocket on `ws://<host>:8150` (`{"room","sender","message"}`). Slash commands: `/yo /ping /say /time
  /alarm /help /status /room /history /clear`.
- Debug page (only with `WS_PORT` set): `http://<host>:8150/` (compiled in from `SRC/www/`). Off by default: no port per plugin.
- Liveness: `APK.audio/System/Protocols/yo/incoming/state` (retained), `incoming/telemetry` (runner, 15 s) and `APK.audio/Yo/status` (every 10 s).
- Self test: publish `engaged` to `APK.audio/System/Protocols/yo/outgoing/selftest`, then `self` to `outgoing/selftest_run`; the report lands on `incoming/selftest_report`. The retained description is `incoming/api`.
- Topic table: [CONTRACTS.md](../CONTRACTS.md). Stage specification: [000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md](../000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md).

## Inside

```
main (SRC/src/main.rs) → apk_plugin_runner::serve(token yo, config.ini, self_test::self_test_json)
  runner: config + incoming/api retained, selftest door, telemetry + health file, watchdog, SIGTERM
  agent "chat" = run_chat → tokio runtime → chat_main:
  env MQTT_HOST/PORT, WS_PORT (unset = no port; 8150 by convention), MQTT_CLIENT_ID, APK_YO_HISTORY_DIR
  WS_PORT set? bind it ──fail──▶ agent returns ──▶ runner exits 70
  MQTT: credentials, Last Will yo/incoming/state=unavailable, 4 MiB packets
  task (only with WS_PORT): WebSocket server ── frame → YoChatEngine::process_message → WS broadcast + Global Chat
  task: heartbeat → Yo/status every 10 s
  event loop (every poll ticks the runner's stall clock):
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
run_pipeline: 000 inputs → 010 NLP → 020 context (5 turns) → 030 plan → 040 tools (skip CMD_*; cepo.command runs) → 050 reply
```

| Path (under `SRC/`) | Owns |
|---|---|
| `src/main.rs` | transport: MQTT, WebSocket, mailbox, dispatch, `run_pipeline` (payloads come from `100_outputs`) |
| `src/chat_engine.rs` | rooms, history (kept per room in `APK_YO_HISTORY_DIR`), literal command matcher |
| `src/self_test.rs` | the self test the runner answers `selftest_run` with |
| `src/voice_hub.rs` | `ToneWavSynthesizer`: a tone WAV whose length follows the text, and the siren |
| `src/web_ui.rs`, `www/` | the debug page |
| `000_inputs/` … `050_core_reasoning_and_response_llm/`, `100_outputs/` | the stages, `#[path]`-mounted; each has a README |
| `config.ini` | compiled in; published by the runner, `[yo]` names the module |
