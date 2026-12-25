# Principles — CONTROL.YoControl

What `apk-yo` keeps, each with the code that keeps it. Ecosystem rules are the root's
([Doctrine](../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Doctrine.md), [Refusal over fabrication](../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Refusal%20over%20fabrication.md));
cited, not copied. Paths under `SRC/`.

| Principle | Kept by |
|---|---|
| **Stages are contracts, each with one owner.** Stage 1 builds the request and interprets nothing; stage 2 owns meaning; stage 4 executes nothing; stage 5 never touches the network and returns what it wants published. | headers of `000_inputs/mod.rs`, `030_orchestration_and_decision_engine/mod.rs`, `040_tool_execution_and_integration/mod.rs` |
| **Say what you cannot do; never fabricate it.** No speech recognizer: a voice capture without its own transcript is not answered, and `incoming/detail` says why. No model: `llm_generate` is a deterministic placeholder and says so. | `src/main.rs` voice-capture arm; `050_core_reasoning_and_response_llm/mod.rs:185` |
| **Every topic is the contract's, spelled once.** Stage 1 owns the Gui/Chat constants, stage 100 the Yo/ ones; the others import them. Tests hold each to `apkaudio_contracts::topics`. | `000_inputs/mod.rs` `INGEST_TOPICS`/`WATCH_TOPICS`, `100_outputs/mod.rs`; tests `ingest_topics_are_the_contracts_yo_family`, `gui_chat_topics_are_the_contracts`, `output_topics_are_the_contracts_yo_family` |
| **Payloads are built where outputs live.** Every chat, seat and SOS document comes from stage 100, and its shape is pinned to what the OS chat reads. | `100_outputs/mod.rs` `format_*`; tests `a_chat_reply_has_the_fields_the_os_chat_reads`, `a_presence_seat_has_the_fields_the_os_roster_reads` |
| **Dead is said, even when killed.** Module mailbox `System/Protocols/yo/incoming/state`, Last Will `unavailable`, restated on every connect. | `Mailbox` (`src/main.rs:107`), `set_last_will` (`:327`), `ConnAck` arm (`:464`) |
| **A standing call stands until a person ends it** — and is not re-sounded by a reconnect. | SOS arm, `publish.retain` check (`src/main.rs:523`); `Yo/alarm` cleared when the last call is stood down |
| **No port of its own unless a bench asks.** House rule: no port per plugin, AES67 the one deliberate exception. The chat is the bus (`Gui/Chat/Message`, `Yo/chat/input/<room>`), which is all the OS chat app speaks; the WebSocket / debug page binds only when `WS_PORT` is set (8150 by convention). | `000_inputs::ws_port_from`, test `the_websocket_port_is_off_unless_asked`; compose `WS_PORT=${WS_PORT:-}` |
| **A failure that leaves nothing served ends the process.** An opted-in WebSocket port is bound first. | `TcpListener::bind` with `?` (`src/main.rs`, `chat_main`) |
| **An unknown is an error, not a success** — and a `CMD_*` step owned by another dispatcher is skipped, not narrated as "unknown tool". | `TOOLS` (`040_…/mod.rs:61`), `route` (`:104`), `run_pipeline` (`src/main.rs:615`) |
| **A tool's side effect happens or it is not claimed.** The full `ToolExecutionResult` is kept and its `publications` published. | `run_pipeline`, `publish_all` (`src/main.rs:131`), `ChatResponse::publications` |
| **One place decides a format.** A history turn is rendered only by `render_history_turn`; the prompt window is five turns. | `src/chat_engine.rs:18`, `:32` |
| **A declared key nothing reads is a false statement.** `config.ini` carries no topic keys; it is published by the runner and read for nothing but the `[yo]` section the self test checks. | `config.ini`, `src/self_test.rs` |
| **Tested like any plugin.** `apk-plugin-runner` owns the config publish, `incoming/api`, the `selftest_run` door and the watchdog; the self test runs this binary's own pipeline, Stage 4 → 5 seam and voice hub. | `main` (`src/main.rs`), `src/self_test.rs` |
| **The build is the lock, and the repository is the context.** `--locked` with the committed `Cargo.lock`; runner and contracts from APK.plugin.SDK by tag; nothing copied from another repository. | `SRC/Cargo.toml`, `Docker/Dockerfile` |

## Where the code bends a rule

- **The WebSocket path is not the chat path.** A `/alarm` over the WebSocket answers the clients and the Global Chat, but
  raises no `SOS/YO_BIG_ALARM` and publishes no `Yo/alarm` (`src/main.rs`, WebSocket task).
- **The debug page states more than it knows.** A fixed "Docker Container Online" badge and a browser-side
  pipeline panel (`www/index.html`, `www/app.js`).

- **Its own `Yo/` tree** sits outside `System/Protocols/` — declared in the contracts, but a second root.
- **Two dispatch vocabularies.** Stage 4's rows are `CMD_*` command actions except `CEPO Rack Control`, which
  names Stage 5's `cepo.command`; `route` tells them apart. Nothing in this tree consumes `APK.audio/Cepo/` yet.
- **Chat history is a file per room** in `APK_YO_HISTORY_DIR` (`with_store`, `src/chat_engine.rs`); unset, it is
  memory only and a restart forgets every room.
