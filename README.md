# APK:Yo — YoControl

`apk-yo` is the **YO** chat agent for **APK.audio**: a WebSocket chat hub, a
seat in the Global Chat on the MQTT bus, a small six-stage request pipeline,
and the Big Alarm siren. Touch panels, SPOG dashboards and browsers join rooms
over WebSocket; GUI seats talk to it through `APK.audio/Gui/Chat/Message`.

| | |
|---|---|
| **Recipe** | `Docker/Dockerfile` (multi-stage, `rust:1.94-bookworm` → `debian:bookworm-slim`, `cargo build --release --locked`) and `Docker/docker-compose.yml` — service `apk-yo`, container `apk-yo`, `network_mode: host`, `restart: unless-stopped`, logs on the external `apk-audio-logs` volume |
| **Source** | `SRC/` (this repository — https://github.com/LikeDotAudio/APK.audio.Docker.APK.YoControl.git) — crate `apk-yo`, edition 2024, its own `Cargo.lock`; not a member of any workspace |
| **Serves** | one TCP port, `WS_PORT` (default **8080**): a WebSocket upgrade is a chat client; a plain `GET` / `HEAD` gets the debug page (`/`, `/style.css`, `/app.js` from `SRC/www/`, compiled in by `SRC/src/web_ui.rs`) |
| **Talks to** | the broker (`MQTT_HOST` / `MQTT_PORT`, default `127.0.0.1:1883`; client id `MQTT_CLIENT_ID`) |
| **Config** | environment only: `MQTT_HOST`, `MQTT_PORT`, `WS_PORT`, `MQTT_CLIENT_ID`, `RUST_LOG`. Nothing reads `SRC/config.ini`; it describes the agent for a reader |
| **Docs** | `Documentation/000_INPUT_100_OUTPUT_RUST_ARCHITECTURE.md` (the pipeline), `Documentation/CONTRACTS.md` (the topics), `Documentation/YO-CONTROL-TALKBACK-AUDIT.md` (the VB.NET prototype it descends from); each stage folder in `SRC/` has its own `README.md` |

## Run, build, test

```bash
docker compose -f PODS/POD.THIN/CONTROL.YoControl/Docker/docker-compose.yml up -d --build

cd PODS/POD.THIN/CONTROL.YoControl/SRC
cargo test        # 72 tests, no broker needed
cargo run         # needs a broker at MQTT_HOST:MQTT_PORT; binds WS_PORT
```

Connect a client to `ws://<host>:8080` and send:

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
| `APK.audio/Gui/Chat/SOS/#` | in | — | any SOS sounds the siren |
| `APK.audio/Gui/Chat/SOS/YO_BIG_ALARM` | out | retained | the SOS YO raises |
| `APK.audio/Discovery/#` | in | — | remembered as connected devices for `/status` |
| `APK.audio/Yo/voice/capture` | in | — | a voice buffer — acknowledged, not transcribed (below) |
| `APK.audio/Yo/chat/input/#`, `APK.audio/Executive/#` | in | — | subscribed; no handler acts on them |
| `APK.audio/Yo/speech/say`, `APK.audio/Yo/announce` | out | no | text for a client-side speech engine |
| `APK.audio/Yo/speech/audio` | out | no | base64 WAV from the voice hub |
| `APK.audio/Yo/alarm` | out | retained | the siren buffer |
| `APK.audio/Yo/echo` | out | no | `CMD_BUS_YO_ECHO` |
| `APK.audio/Yo/status` | out | no | every 10 s: agent, role, `ONLINE`, port, client count, uptime |

The topic values are declared as constants in `SRC/000_inputs/mod.rs` and `SRC/100_outputs/mod.rs`
(and as the `yo*` families in the contracts' `topics/tree.ts`), but `src/main.rs` subscribes and
publishes with its own string literals.

## What is not there

- **No speech-to-text.** A buffer on `Yo/voice/capture` is answered as the fixed sentence
  "Voice command capture received"; its PCM is carried by stage 1 and read by nothing.
- **No speech synthesis.** `ToneWavSynthesizer` (`SRC/src/voice_hub.rs`) renders a warbling tone whose
  length follows the text; spoken words come from whichever client renders `Yo/speech/say`.
- **No LLM** (above), and **no hardware control**: stage 5's publications are returned but not published.

## When something goes wrong

- The broker connection erroring is logged and polled again after 2 s; the process keeps serving WebSocket
  clients meanwhile.
- A failed WebSocket handshake drops that one client.
- An unknown tool is an error that reaches the user as one; a `CMD_*` step owned by the command dispatcher is
  skipped rather than refused, so the user is never told "unknown tool" while the siren is sounding
  (`040_tool_execution_and_integration`, PLAN-1059.01).
- Failing to bind `WS_PORT` logs an error and ends the WebSocket task only: the process stays up on the bus with
  no WebSocket and no debug page, and `restart: unless-stopped` does not fire. With host networking, 8080 is
  also the port of other services on the node.
- Subscribing fails the process at startup (`main` returns the error) and Docker restarts it.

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
  them (`SRC/config.ini`, `Docker/Dockerfile`).
- **The build is the lock.** `--locked` with the committed `Cargo.lock`, and no dummy dependency-cache layer
  (`Docker/Dockerfile`).

This app does not follow the bus mailbox contract (`…/System/Protocols/<module>/incoming|outgoing/…`): it
publishes no `incoming/state`, has no last will, and keeps its own `APK.audio/Yo/…` tree — see `Documentation/CONTRACTS.md`.

## Plans

Plans live only in `Documentation/🛣Roadmap/roadmap.htm` at the root of APK.audio.

<!-- wiki:smoke -->
**Smoke test** — ❌ FAIL 1/2 since 2026-10-30 12:51 EDT — [results](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/SMOKE.md)
<!-- /wiki:smoke -->
