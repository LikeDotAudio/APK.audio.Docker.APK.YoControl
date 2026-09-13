# 05. Tool Execution & External Integration

## Description
Dispatches one `ExecutionPlan::ExecuteTool` from stage 4 into a real side effect on
this bench, and returns the record of it to stage 6.

This stage is **synchronous and opens nothing**. The bus is async, so a tool that
wants to talk to the broker returns the payload it wants sent — `ToolExecutionResult
::publications` — and the caller's event loop in `src/main.rs` publishes it. That is
why `MqttPublication::qos` is a plain `u8` rather than `rumqttc::QoS`: stage 5 carries
no transport dependency.

## Input
A tool name and its parameters, produced by the orchestration layer (stage 4). The
intent → tool map stage 4 consumes as its `tool_registry` is `ToolExecutor::registry()`,
declared here — because this stage is what has to honour it.

## Output
`ToolExecutionResult` — the tool that ran, its status, its data, an optional
`SynthesizedAudioBuffer`, and the bus publications the caller must perform.
`as_tool_result()` narrows it to the three fields stage 6 imports as `ToolResult`.

## The tools
| Tool | Required parameters | Effect |
|---|---|---|
| `voice.speak` | `text` | Synthesizes a WAV buffer through the active Voice Hub plugin |
| `voice.alarm_siren` | — (`duration_secs`, default 5, clamped 0.5–30) | The Big Alarm siren beacon |
| `voice.select_plugin` | `plugin_id` | Points the Voice Hub at a different registered engine |
| `cepo.command` | `unit`, `command` (`value` optional) | Publishes to `APK.audio/Cepo/<unit>/<command>/Set` |
| `cepo.status` | `unit` | Asks on `APK.audio/Cepo/<unit>/Status/Get`; reports `pending`, never an answer it has not heard |
| `bus.broadcast` | `topic`, `message` | Publishes an arbitrary payload under `APK.audio/` |

## What is refused
An **unknown tool is an error**, not a success — `TOOLS` is the whitelist. So is a
missing or empty required parameter, an unparseable `duration_secs`, an unregistered
`plugin_id`, a topic outside `APK.audio/`, a topic carrying `+` or `#`, and a `unit`
or `command` carrying `/`, `+` or `#` — that last one is what stops a parameter
addressing a rack unit nobody named.

## Files
- `mod.rs` — the running implementation, with its unit tests
- `handler.py` — the readable mirror of the same contract; the two agree on `TOOLS`,
  on `BUS_PREFIX` and on what counts as an error. That agreement used to be held by
  this sentence alone, which is a thing that cannot fail; `../stage_parity.py` now
  compares the two and exits non-zero when they diverge (PLAN-933.01).
