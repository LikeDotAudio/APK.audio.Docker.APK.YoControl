# 06. Core Reasoning & Response Generation (LLM)

## Description
Generates a natural language response, a summary, or a structured data output, and
names every surface that response is owed to.

## Input
The original user prompt (`UserRequest`, stage 1), the assembled context
(`AugmentedContext`, stage 3 — history and retrieved knowledge chunks) and the
optional tool payload (`ToolResult`, stage 5).

## Output
`CoreReasoningOutput` — the response text, the tool payload preserved unflattened
when there was one, one `DispatchEnvelope` per surface, and `generation_prompt`:
the exact string a real model call would have been handed. That last field is why
swapping the placeholder generator for a model is one call site, and why a wrong
answer can be read back against the prompt that produced it.

## The three steps

| Step | Function | What it does |
|---|---|---|
| 1 · Prompt & Context Synthesis | `synthesize_context` | Folds prompt, history, knowledge chunks and tool payload into one `GenerationContext`. Nothing downstream reaches back past it. |
| 2 · Natural Language Generation | `llm_generate` | Chooses a `ResponseFormat` and writes the text. `build_llm_prompt` is the seam a real model call replaces. |
| 3 · Multi-Modal Dispatch | `dispatch_envelopes` | Addresses the response to Global Chat, the WebSocket broadcast and the Voice Synth TTS engines. |

## Response formats

- `natural_language` — prose, no tool behind it. Also the shape a **failed** tool
  takes: an error is reported in words, never as a success sentence.
- `structured` — prose over a tool payload that is also carried verbatim in
  `structured`.
- `summary` — prose rolled up from retrieved context.

## Dispatch surfaces

| Channel | Topic | Payload shape |
|---|---|---|
| `global_chat` | `APK.audio/Gui/Chat/Message` | `kind`/`clientId`/`from`/`text`/`at` |
| `web_socket` | *(none)* | the same chat object |
| `voice_synth` | `APK.audio/Yo/speech/say` | `speaker`/`text`/`is_alert`/`voice`/`pitch`/`rate`/`timestamp_ms` |

`web_socket` carries no topic because `ws://0.0.0.0:8080` is a broadcast channel
with nothing to publish on — the field is `Option`/`None`, not a placeholder string.

## What this stage does NOT own

**Transport.** The MQTT client, the WebSocket broadcast channel and the TTS engine
all live in `src/main.rs`. This stage addresses; `src/main.rs` sends. A stage that
published for itself would need a live client handle and could not be unit-tested
at all.

## Verifying

```bash
cargo test --offline core_reasoning     # from APK:DOCKERS/APK:Yo/
```
