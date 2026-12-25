# APK:Yo — YoControl

`apk-yo` is the **YO** chat agent for **APK.audio**: a seat in the Global Chat on the MQTT bus
(and, on a bench that opts in with `WS_PORT`, a WebSocket chat hub), a small six-stage request pipeline,
and the Big Alarm siren. Touch panels, SPOG dashboards and browsers join rooms
over WebSocket; GUI seats talk to it through `APK.audio/Gui/Chat/Message`.

| | |
|---|---|
| **Recipe** | `Docker/Dockerfile` (multi-stage, `rust:1.94-bookworm` → `debian:bookworm-slim`, `cargo build --release --locked`, context = this repository; the runner's `apk-plugin-health` probe is built from the same lock) and `Docker/docker-compose.yml` — service `apk-yo`, container `apk-yo`, `network_mode: host`, `restart: unless-stopped`, healthcheck `apk-plugin-health`, logs on the external `apk-audio-logs` volume, room histories on its own `apk-yo-state` volume |
| **Source** | `SRC/` (this repository — https://github.com/LikeDotAudio/APK.audio.Docker.APK.YoControl.git) — crate `apk-yo`, edition 2024, its own `Cargo.lock`; not a member of any workspace; takes `apkaudio-contracts` and `apk-plugin-runner` from APK.plugin.SDK by tag `sdk-v0.7`, like the plugins |
| **Serves** | **no port by default** (no port per plugin; AES67 is the one exception). With `WS_PORT` set (by convention **8150** — not 8080, which is Storage-Portal's on the same host) one TCP port: a WebSocket upgrade is a chat client; a plain `GET` / `HEAD` gets the debug page (`/`, `/style.css`, `/app.js` from `SRC/www/`, compiled in by `SRC/src/web_ui.rs`) |
| **Talks to** | the broker (`MQTT_HOST` / `MQTT_PORT`, default `127.0.0.1:1883`; client id `MQTT_CLIENT_ID`) |
| **Config** | environment: `MQTT_HOST`, `MQTT_PORT`, `WS_PORT`, `MQTT_CLIENT_ID`, `APK_MQTT_USERNAME` / `APK_MQTT_PASSWORD` (broker auth, passed through by the compose; unset = anonymous), `APK_YO_HISTORY_DIR` (room transcripts; unset = memory only), `RUST_LOG`, and the runner's `APK_PLUGIN_STALL_SECS`. `SRC/config.ini` is compiled in and published by the runner (`System/Protocols/yo/config`, `incoming/api`); no setting is read from it |
| **Docs** | `Documentation/000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md` (the pipeline), `Documentation/CONTRACTS.md` (older page; the full list is in Documentation/🤝Standards and Protocols/CONTRACTS.md), `Documentation/YO-CONTROL-TALKBACK-AUDIT.md` (the VB.NET prototype it descends from); each stage folder in `SRC/` has its own `README.md` |

**Documents**: [Manual](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/MANUAL.md) · [Contracts](Documentation/%F0%9F%A4%9DStandards%20and%20Protocols/CONTRACTS.md) · [Character](Documentation/%F0%9F%8F%9BPhilosophy/CHARACTER.md) · [Ideas](Documentation/%F0%9F%92%A1Notes%20and%20Ideas/DEVELOPMENT-IDEAS.md)

## Run, build, test

```bash
docker compose -f PODS/POD.THIN/CONTROL.YoControl/Docker/docker-compose.yml up -d --build

cd PODS/POD.THIN/CONTROL.YoControl/SRC
cargo test --locked   # 85 tests, no broker needed (CI: .github/workflows/ci.yml)
cargo run             # needs a broker at MQTT_HOST:MQTT_PORT; WS_PORT=8150 cargo run adds the WebSocket
```

With `WS_PORT=8150`, connect a client to `ws://<host>:8150` and send:

```json
{ "room": "studio-a", "sender": "TouchPanel-1", "message": "Yo! Setting master gain to +3dB" }
```

Replies are broadcast to every WebSocket client and said in the Global Chat.
Slash commands are answered by `SRC/src/chat_engine.rs`: `/yo`, `/ping`, `/say`,
`/time`, `/alarm`, `/help`, `/status`, `/room`, `/history`, `/clear`.

## What it does with a message

1. `chat_engine.rs` answers slash commands, alert keywords and the bare "yo" greeting itself.
2. Free text runs the pipeline in `src/main.rs::run_pipeline`, through the stage folders
   `#[path]`-mounted into the crate:
   - `000_inputs` — builds one `StructuredRequest` from a WebSocket frame, a bus message or a voice buffer;
   - `010_preprocessing_and_nlp` — intent (`alarm`, `audio_control`, `system_status`, `greeting`, `general_query`), entities, PII masking;
   - `020_context_assembly_and_rag` — the last five turns of the room plus a built-in knowledge base;
   - `030_orchestration_and_decision_engine` — maps the intent to a `CMD_*` step;
   - `040_tool_execution_and_integration` — a whitelist of tools (`voice.*`, `cepo.*`, `bus.broadcast`) that return the publications they want sent;
   - `050_core_reasoning_and_response_llm` — the reply. **There is no model call**: `llm_generate` is a deterministic placeholder, and the prompt is built for the day one replaces it.
3. `CMD_BIG_ALARM` sounds the siren and raises the SOS; `CMD_BUS_YO_ECHO` publishes an echo.

## On the bus

| Topic | Direction | Kept? | What |
|---|---|---|---|
| `APK.audio/Gui/Chat/Message` | in + out | no | the Global Chat; YO answers here |
| `APK.audio/Gui/Chat/Presence/+` | in | — | who is seated |
| `APK.audio/Gui/Chat/Presence/{MQTT_CLIENT_ID}` | out | retained | YO's own seat |
| `APK.audio/Gui/Chat/SOS/#` | in | — | a call raised live sounds the siren once; a retained one (already standing when YO subscribed) does not; when the last call is stood down `Yo/alarm` is cleared |
| `APK.audio/Gui/Chat/SOS/YO_BIG_ALARM` | out | retained | the SOS YO raises on `CMD_BIG_ALARM`, in the Chat window's shape; it stands until a person stands it down |
| `APK.audio/Discovery/#` | in | — | remembered as connected devices for the echo; an empty payload forgets one |
| `APK.audio/Yo/voice/capture` | in | — | answered when it carries a `transcript`/`text`; PCM alone is not answered (below) |
| `APK.audio/Yo/chat/input/<room>` | in | — | a chat line in `<room>`, answered like the Global Chat |
| `APK.audio/System/Protocols/yo/incoming/state` | out | retained | `listening` on connect; Last Will `unavailable` |
| `APK.audio/System/Protocols/yo/incoming/detail` | out | retained | the port and chat topics; or why a voice capture went unanswered |
| `APK.audio/Yo/speech/say`, `APK.audio/Yo/announce` | out | no | text for a client-side speech engine |
| `APK.audio/Yo/speech/audio` | out | no | base64 WAV from the voice hub |
| `APK.audio/Yo/alarm` | out | retained | the siren buffer |
| `APK.audio/Yo/echo` | out | no | `CMD_BUS_YO_ECHO` |
| `APK.audio/Yo/status` | out | no | every 10 s: agent, role, `ONLINE`, port (`null` when off), client count, uptime |

Every topic is a constant in `SRC/000_inputs/mod.rs` (`INGEST_TOPICS`, `WATCH_TOPICS`) or
`SRC/100_outputs/mod.rs` (the Gui/Chat ones only in `000_inputs`), each tested against `apkaudio_contracts::topics`; `src/main.rs` subscribes
against those two lists on every (re)connect and publishes with those constants only.

## What is not there

- **No speech-to-text.** A buffer on `Yo/voice/capture` with no `transcript`/`text` is not answered;
  `incoming/detail` says why. (A fake recognizer that answered "Yo read all meters" for any long buffer
  was removed.)
- **No speech synthesis.** `ToneWavSynthesizer` (`SRC/src/voice_hub.rs`) renders a warbling tone whose
  length follows the text; spoken words come from whichever client renders `Yo/speech/say`.
- **No LLM** (above). One Stage 4 row reaches Stage 5: `CEPO Rack Control` names `cepo.command`, so a
  sentence naming a unit and a control ("mute Rack-12") publishes `APK.audio/Cepo/Rack-12/mute/Set` through
  `publish_all`. Nothing in this tree consumes `Cepo/` yet.

## When something goes wrong

- The broker connection erroring is logged and polled again after 2 s; the process keeps serving WebSocket
  clients meanwhile.
- The chat loop is `apk-plugin-runner`'s one agent: it returning, or going `APK_PLUGIN_STALL_SECS` (120) without
  a poll of the event loop, exits the process so `restart: unless-stopped` restarts it; SIGTERM exits 143.
- A failed WebSocket handshake drops that one client.
- An unknown tool is an error that reaches the user as one; a `CMD_*` step owned by the command dispatcher is
  skipped rather than refused, so the user is never told "unknown tool" while the siren is sounding
  (`040_tool_execution_and_integration`, PLAN-1059.01).
- Failing to bind a set `WS_PORT` ends the process with the reason (`main` binds before anything else), so
  `restart: unless-stopped` acts on it.
- A reconnect re-subscribes, restates `incoming/state` and the seat (`ConnAck` arm); the Last Will says
  `unavailable` when the process dies.
- A WAV over rumqttc's 10 KiB default used to kill the session; the packet ceiling is 4 MiB (`MAX_PACKET`).

## Philosophy

- **Stages are contracts, each with one owner.** Stage 1 builds the request and interprets nothing; stage 2
  owns meaning; stage 5 never touches the network and returns what it wants published
  (`SRC/000_inputs/mod.rs`, `SRC/040_tool_execution_and_integration/mod.rs` headers).
- **Deterministic before clever.** The response generator is a placeholder on purpose, so the dispatch around it
  is testable (`SRC/050_core_reasoning_and_response_llm/mod.rs`).
- **An unknown is an error, not a success** — the tool whitelist refuses what it does not name
  (`TOOLS`, `route`).
- **One place decides a format.** A history turn is rendered only by `chat_engine::render_history_turn`.
- **A declared key nothing reads is a false statement.** `config.ini` keeps no topic keys because nothing reads
  them; the `[yo]` section is what the runner and the self test look for (`SRC/config.ini`, `SRC/src/self_test.rs`).
- **The build is the lock.** `--locked` with the committed `Cargo.lock`, the SDK by tag, and no dummy dependency-cache layer
  (`Docker/Dockerfile`).
- **No port of its own unless asked.** The chat is the bus; `WS_PORT` opts a bench into the WebSocket.

It keeps the module mailbox for its liveness (`System/Protocols/yo/incoming/{state,detail}`, Last Will
`unavailable`) and its own declared `APK.audio/Yo/…` tree for chat and speech. Through `apk-plugin-runner` it
answers `outgoing/selftest` / `selftest_run` / `api_get` and keeps `incoming/api` retained, so the Protocols
window can self-test it — see `Documentation/CONTRACTS.md`.

## Wiki

Principles, architecture and delivery: [Documentation/README.md](Documentation/README.md).

## Plans

Plans live only in `Documentation/🛣Roadmap/roadmap.htm` at the root of APK.audio.

<!-- wiki:smoke -->
**Smoke test** — ✅ PASS 2/2 since 2026-11-12 00:15 EST — [results](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/SMOKE.md)
<!-- /wiki:smoke -->
