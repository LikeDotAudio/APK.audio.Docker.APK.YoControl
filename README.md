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
