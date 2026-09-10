# APK:Yo - WebSocket Device-to-Device Chat Room Agent

`APK:Yo` is the container hosting the **WebSocket Device-to-Device Chat Room Agent** and MQTT Bus Bridge for **APK.audio**.

It enables real-time device-to-device chat communication over WebSockets (`ws://<host>:8080`), allowing touch panels, SPOG dashboards, WebPortal browsers, and hardware nodes to join chat rooms, exchange real-time messages, and tie into the central MQTT bus (`APK.audio/Yo/chat/...`).

## Architecture & Features

- **WebSocket Chat Server**: Accepts TCP/WS client connections on port `8080`.
- **Device-to-Device Room Broadcasting**: Instantly broadcasts messages to all connected WS devices across rooms.
- **MQTT Bus Tie-in**: Relays WS chat messages to/from `APK.audio/Yo/chat/reply` and `APK.audio/Yo/announce`.
- **YO Agent Replies**: Auto-processes room chat queries and announces responses.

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
python3 "APK:DOCKERS/APK:Yo/SRC/stage_parity.py"
```

compares every constant both halves declare by name, across all six stages, and
exits 1 on a disagreement. It holds no per-stage table: a stage that grows a
shared constant is covered the day it is spelled the same on both sides, and a
stage that declares none is reported rather than failed. Only the intersection is
compared, deliberately — each half legitimately has private helpers the other does
not need, and a checker that demanded symmetry is one nobody could keep green.
