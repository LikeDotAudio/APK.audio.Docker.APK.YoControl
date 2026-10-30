# 04. Orchestration & Decision-Making Engine

## Description
Decides between calling a tool and answering directly, and orders the steps that decision
implies. It **executes nothing** — every tool step is a description handed to Stage 5.

## Input
The Stage 2 `ProcessedIntent`, the Stage 3 `AugmentedContext`, and a `ToolRegistry`.

## Output
An `OrchestrationSequencePlan` — `{ intent, resolved_tool, steps }` — whose `steps` is an
ordered, never-empty list of `ExecutionPlan` values.

## The tool registry

`ToolRegistry::default_registry()` declares the four system tool handlers. `handler` is the
crate's existing `CMD_*` command-action vocabulary from `src/chat_engine.rs`, not a new name.

| Tool | Handler | Intents | Required parameters |
|---|---|---|---|
| Voice Synth | `CMD_SAY` | `voice_synth`, `speak` | `text` |
| CEPO Rack Control | `CMD_CEPO_RACK` | `audio_control`, `rack_control` | `target`, `value` |
| Big Alarm | `CMD_BIG_ALARM` | `alarm`, `sos` | — |
| Database Query | `CMD_DB_QUERY` | `database_query`, `lookup` | `query` |

Stage 2's `predict_intent` emits four intents today — `greeting`, `alarm`, `audio_control`,
`general_query` — so only Big Alarm and CEPO Rack Control resolve from the built-in NLP.
`src/main.rs` dispatches `CMD_BIG_ALARM` and `CMD_SAY`; `CMD_CEPO_RACK` and `CMD_DB_QUERY` are
declared here and dispatched nowhere yet.

## Routing rules

1. **No tool resolves the intent** → a single `GenerateResponse` step. Conversation goes
   straight to Stage 6.
2. **A tool resolves but its required parameters are absent or blank** → a single
   `RequestClarification` step naming the tool and the missing keys. Ask, do not guess: a
   half-formed rack or database call is worse than a question.
3. **A tool resolves with its parameters met** → `ExecuteTool` followed by `GenerateResponse`.
   A tool step is never terminal — the result is narrated by Stage 6, never returned raw.

A tool receives only the parameters it declared; the entity bag is user-derived and Stage 5
forwards it outward.

## Verify

```bash
cd PODS/POD.THIN/CONTROL.YoControl/SRC && cargo test
```

`mod.rs` is the only implementation; the Python mirror (`handler.py`) is gone.
