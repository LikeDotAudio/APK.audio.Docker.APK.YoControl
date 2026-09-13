# APK:Yo - WebSocket Device-to-Device Chat Room Agent

`APK:Yo` is the container hosting the **WebSocket Device-to-Device Chat Room Agent** and MQTT Bus Bridge for **APK.audio**.

It enables real-time device-to-device chat communication over WebSockets (`ws://<host>:8080`), allowing touch panels, SPOG dashboards, WebPortal browsers, and hardware nodes to join chat rooms, exchange real-time messages, and tie into the central MQTT bus (`APK.audio/Yo/chat/...`).

## Architecture & Features

- **Nearly 100% Native Rust Runtime**: The container runtime in `APK:Yo/SRC` is written entirely in Rust (`tokio`, `tokio-tungstenite`, `rumqttc`, `serde_json`).
- **`000_Input` Stage (Chat & Voice STT Ingestion)**: Ingests WebSocket text frames, MQTT bus chat messages (`APK.audio/Yo/chat/input/#`), and raw Base64 PCM voice capture audio buffers (`APK.audio/Yo/voice/capture`).
- **Control System Pipeline**: Processes inputs through Stage 002 (NLP/Intent), Stage 003 (Context/RAG), Stage 004 (Orchestration/Decision), Stage 005 (Tool & Hardware Control: CEPO, Multimeter, Scope, PSU), and Stage 006 (Response Synthesis).
- **`100_Outputs` Stage (Text & Voice TTS Output Hub)**:
  - **Text Outputs**: Broadcasts WebSocket text frames across rooms and publishes MQTT chat messages to `APK.audio/Gui/Chat/Message`.
  - **Audio / Voice Synthesis (TTS) Outputs**: Generates synthesized PCM WAV buffers (`VoiceSynthPluginHub`) published to `APK.audio/Yo/speech/audio`, `APK.audio/Yo/speech/say`, `APK.audio/Yo/announce`, and Big Alarm sirens (`APK.audio/Yo/alarm`).

## Connection

Connect any client or device over WebSockets:
```text
ws://localhost:8080
```

### JSON Message Format
```json
{
  "room": "studio-a",
  "sender": "TouchPanel-1",
  "message": "Yo! Setting master gain to +3dB"
}
```

## Running the Container

### Using Docker Compose
```bash
docker compose up -d --build
```

### Local Execution
```bash
cargo run
```

## The two halves of every stage

Each `NN_*/` folder ships a `mod.rs` and a `handler.py` for the same stage.

**`mod.rs` is canonical.** It is the half the container runs, so where the two
disagree the Python half is what is wrong, and the fix is to move `handler.py` to
`mod.rs` rather than to pick whichever reads better. `handler.py` is the readable
statement of the same contract and the place to go to understand a stage; it is
not a second opinion about it.

That ruling was held by prose in each stage's README until PLAN-933.01 — and a
sentence cannot fail. A tool added to one half and not the other produces an
orchestrator that plans a tool the executor refuses; the refusal is correct, so
nothing looks broken until a user's intent quietly stops doing anything.

```bash
python3 "APK:DOCKERS/APK:Yo/SRC/stage_parity.py"              # constants
python3 "APK:DOCKERS/APK:Yo/SRC/stage_parity.py" --self-tests # constants + behaviour
```

compares every constant both halves declare by name, across all six stages, and
exits 1 on a disagreement. It holds no per-stage table: a stage that grows a
shared constant is covered the day it is spelled the same on both sides, and a
stage that declares none is reported rather than failed. Only the intersection is
compared, deliberately — each half legitimately has private helpers the other does
not need, and a checker that demanded symmetry is one nobody could keep green.

**Constant parity is not behaviour parity.** Two halves can agree on every name
and still route a turn differently, so each `handler.py` carries a
`_self_test()` mirroring its `mod.rs` `#[cfg(test)]` block case for case, run by
`--self-tests` above. Three of the six had none until PLAN-945.01: they exited 0
having asserted nothing, which is indistinguishable from a suite that passed.
`--self-tests` therefore treats a handler that runs and prints NOTHING as a
failure rather than a pass — the silence is the defect it exists to surface.
Writing the missing three found a real disagreement on the spot: stage 6's
Python half had never carried the `room` that `mod.rs` has addressed replies
with since PLAN-923.02, so the reference implementation described a YO that
answered every seat in the building whatever room had asked.

### What `handler.py` is NOT, said plainly

It is a **specification**, and the three things that look like neglect are the
consequences of that rather than gaps in it:

- **Nothing imports it.** `grep -rn "handler" --include=*.py` over this
  repository finds no importer of any of the six, and that is correct: an
  importable Python stage would be a second implementation, and the paragraph
  above says there is one implementation.
- **It owes no test suite.** The Rust half carries the unit tests because the
  Rust half is what runs. A pytest suite mirroring them case for case would be
  testing a document, and the thing actually worth holding — that the two halves
  say the same thing — is what `stage_parity.py` holds.
- **It is not in the runtime image.** `Docker/Dockerfile` copies the six stage
  folders into the BUILDER, because `src/main.rs` mounts each stage's `mod.rs`
  with `#[path]` and cannot compile without them; `handler.py` rides along in
  that copy and goes no further. The runtime stage copies exactly one file, the
  binary.

The alternative was to delete all six and let each stage's `README.md` carry the
contract in prose. That was refused for the reason `stage_parity.py` exists: prose
cannot be compared to `mod.rs` by a program, and this contract had already drifted
once while a sentence was holding it. PLAN-942.01, closing PLAN-933.01's step 1.
