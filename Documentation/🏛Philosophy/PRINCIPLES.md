# Principles — CONTROL.YoControl

What `apk-yo` keeps, each with the code that keeps it. Ecosystem rules are the root's
([Doctrine](../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Doctrine.md), [Refusal over fabrication](../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Refusal%20over%20fabrication.md));
cited, not copied. Paths under `SRC/`.

| Principle | Kept by |
|---|---|
| **Stages are contracts, each with one owner.** Stage 1 builds the request and interprets nothing; stage 2 owns meaning; stage 4 executes nothing; stage 5 never touches the network and returns what it wants published. | headers of `000_inputs/mod.rs`, `030_orchestration_and_decision_engine/mod.rs`, `040_tool_execution_and_integration/mod.rs` |
| **Say what you cannot do; never fabricate it.** No speech recognizer: a voice capture without its own transcript is not answered, and `incoming/detail` says why. No model: `llm_generate` is a deterministic placeholder and says so. | `src/main.rs` voice-capture arm; `050_core_reasoning_and_response_llm/mod.rs:185` |
| **Every topic is the contract's.** Stage constants only; tests hold each to `apkaudio_contracts::topics`. | `000_inputs/mod.rs` `INGEST_TOPICS`/`WATCH_TOPICS`, `100_outputs/mod.rs`; tests `ingest_topics_are_the_contracts_yo_family`, `output_topics_are_the_contracts_yo_family` |
| **Dead is said, even when killed.** Module mailbox `System/Protocols/yo/incoming/state`, Last Will `unavailable`, restated on every connect. | `Mailbox` (`src/main.rs:105`), `set_last_will` (`:275`), `ConnAck` arm (`:415`) |
| **A standing call stands until a person ends it** — and is not re-sounded by a reconnect. | SOS arm, `publish.retain` check (`src/main.rs:474`); `Yo/alarm` cleared when the last call is stood down |
| **A failure that leaves nothing served ends the process.** The WebSocket port is bound first. | `TcpListener::bind` with `?` (`src/main.rs:246`) |
| **An unknown is an error, not a success** — and a `CMD_*` step owned by another dispatcher is skipped, not narrated as "unknown tool". | `TOOLS` (`040_…/mod.rs:61`), `route` (`:103`), `run_pipeline` (`src/main.rs:562`) |
| **A tool's side effect happens or it is not claimed.** The full `ToolExecutionResult` is kept and its `publications` published. | `run_pipeline`, `publish_all` (`src/main.rs:123`), `ChatResponse::publications` |
| **One place decides a format.** A history turn is rendered only by `render_history_turn`; the prompt window is five turns. | `src/chat_engine.rs:17`, `:31` |
| **A declared key nothing reads is a false statement.** `config.ini` carries no topic keys and says nothing reads it. | `config.ini` |
| **The build is the lock.** `--locked` with the committed `Cargo.lock`; no dummy cache layer. | `Docker/Dockerfile` |

## Where the code bends a rule

- **No `outgoing/*`.** It answers no `selftest_run` and publishes no `incoming/api`: it is not on
  `apk-plugin-runner`, so the Protocols window cannot test it.
- **Its own `Yo/` tree** sits outside `System/Protocols/` — declared in the contracts, but a second root.
- **Chat history is memory only** (`MAX_HISTORY_PER_ROOM`, `src/chat_engine.rs`); a restart forgets every room.
- **No Stage 4 handler reaches a Stage 5 tool yet**: the default registry is all `CMD_*` ids, so
  `publications` are empty in practice.
