# 🔍 Architecture audit — CONTROL.YoControl (2026-10-30)

Audited against the APK.audio multi-repo architecture standard: coupling, boundaries, duplication, contracts.
← [Audits](INDEX.md) · Improvements: [🛣Roadmap/IMPROVEMENTS.md](../%F0%9F%9B%A3Roadmap/IMPROVEMENTS.md)

## Bounded context
APK:Yo (`apk-yo`): the WebSocket device-to-device chat room and its MQTT bridge — ingests chat/voice requests, runs them through a seven-stage pipeline (inputs → NLP → context/RAG → orchestration → tools → response → outputs) and dispatches replies, speech, alarms and SOS onto the bus. Rust (~5.5 k lines, `SRC/src/` + seven `SRC/NNN_*/mod.rs` stages) plus a small debug SPA (`SRC/www/`), container `apk-yo` on host networking; WS/HTTP on 8150 only when a bench sets `WS_PORT` (off by default since the 2026-10-30 remediation). Sampled: Dockerfile, compose, `Cargo.toml`, `config.ini`, topic constants and their tests in `000_inputs` / `100_outputs`, publish/subscribe sites in `src/main.rs`, stage headers, `www/app.js`.

## Context map
| Talks to | How (topic / endpoint / file / import) | Relationship |
|---|---|---|
| `apkaudio-contracts` (APK.plugin.SDK) | `git = APK.plugin.SDK, tag = "sdk-v0.5"`; `topics::yo_*`, `topics::{GUI_ROOT, gui_seat}`, `baremetal_io::module_incoming`, broker creds | Shared Kernel by published tag |
| `apk-plugin-runner` (APK.plugin.SDK) | same tag; its `apk-plugin-health` binary built from the same lock (`cargo build -p apk-plugin-runner --bin apk-plugin-health`) | Shared Kernel by published tag |
| OS chat apps (`OS/Apps/Chat/room`, `…/sos/raise-sos.js`) | `APK.audio/Gui/Chat/Message`, `…/Gui/Chat/Presence/+`, `…/Gui/Chat/SOS/#`; payload shapes pinned by stage-100 tests | Published Language (shared topics) |
| Voice/TTS consumers | `APK.audio/Yo/speech/{say,audio}`, `Yo/announce`, `Yo/alarm` (retained), `Yo/status`, `Yo/echo` | Published Language (declared in `contracts/src/topics/tree.ts`) |
| Presence / discovery | subscribes `APK.audio/Discovery/#` | Customer (read-only) |
| Browsers | WebSocket + debug page on `WS_PORT` (opt-in, 8150 by convention; `src/web_ui.rs`) | off by default |
| DATABASE.volume.Log-STORAGE | `apk-audio-logs` external volume | shared volume (declared `external: true`) |

## Scorecard
| Category | Score (0–3) | Finding |
|---|---|---|
| Coupling & Cohesion | 3 | Build context is this repository; runner and contracts come from APK.plugin.SDK by tag `sdk-v0.5`, like the plugins; no cross-repo `COPY` or source path. |
| Boundary Integrity | 3 | Transport kept out of the stages; every chat payload is built in stage 100 (`format_global_chat_reply`, `format_ws_chat_reply`, `format_presence_seat`, `format_yo_sos`); no port unless a bench opts in. |
| Duplication Control | 3 | One in-crate spelling per topic (stage 1 owns Gui/Chat, stage 100 owns Yo/), each tested against `apkaudio_contracts::topics`. |
| Testing & Contracts | 3 | 85 unit tests incl. topic-vs-contract and OS-chat payload-shape tests; SDK `plugin-ci.yml@sdk-v0.5` workflow; local `cd SRC && cargo test --locked`. |
| Change management | 2 | `--locked` build, SDK pinned by tag. Crate `0.1.0`, no release tags of its own (tagging/pushing is the owner's). |
Score key: 3 meets the standard · 2 minor gaps · 1 significant gaps · 0 absent / violated.

## Findings
1. **Good — topics owned by the contract, and tested.** `100_outputs/mod.rs` asserts every Yo/ output equals `apkaudio_contracts::topics::yo_*`; `000_inputs/mod.rs` `gui_chat_topics_are_the_contracts` holds the one Gui/Chat spelling to `topics::{GUI_ROOT, gui_seat}`. `config.ini` explains why the old `[bus]` keys were deleted (they drifted: `Yo/chat/reply` was never published).
2. **Good — the pipeline stages are pure.** Stage 6 (`050_core_reasoning_and_response_llm/mod.rs` header) produces `DispatchEnvelope`s and leaves MQTT/WebSocket/TTS to `src/main.rs`, so every stage is unit-testable without a broker.
3. **Good — reproducible image.** `Docker/Dockerfile` pins `rust:1.94-bookworm` and builds `--locked`, with the reason written next to it.
4. **Retained alarms are deliberate and cleared.** `ALARM_TOPIC` and `SOS_YO_TOPIC` are published retained (`src/main.rs:142,183`) and cleared with an empty retained payload (`main.rs:510`) — consistent with the retain-policy rules.

Delivered items from this audit: [🌍Publishing/DELIVERY.md](../%F0%9F%8C%8DPublishing/DELIVERY.md#delivered-from-the-2026-10-30-audit).
