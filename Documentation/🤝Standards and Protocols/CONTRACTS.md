# Contracts — CONTROL.YoControl (`apk-yo`)

## Bus topics that apk-yo reads
| Topic | Constant | Kept at |
|---|---|---|
| `APK.audio/Gui/Chat/Message` | `GLOBAL_CHAT_TOPIC` | `SRC/000_inputs/mod.rs:33` |
| `APK.audio/Yo/chat/input/<room>` | `CHAT_INPUT_PREFIX` | `SRC/000_inputs/mod.rs:25` |
| `APK.audio/Yo/voice/capture` | `VOICE_CAPTURE_TOPIC` | `SRC/000_inputs/mod.rs:35` |
| `APK.audio/Gui/Chat/Presence/+` | `PRESENCE_PREFIX` | `SRC/000_inputs/mod.rs:48` |
| `APK.audio/Discovery/#` | `DISCOVERY_PREFIX` | `SRC/000_inputs/mod.rs:50` |
| `APK.audio/Gui/Chat/SOS/#` | `SOS_PREFIX` | `SRC/000_inputs/mod.rs:53` |

The subscriptions use two lists only: `INGEST_TOPICS` (`SRC/000_inputs/mod.rs:41`) and `WATCH_TOPICS` (`SRC/000_inputs/mod.rs:59`). They are made on every connect (`SRC/src/main.rs:464`).

## Bus topics that apk-yo writes
| Topic | Retained | Kept at |
|---|---|---|
| `APK.audio/Gui/Chat/Message` | no | `SRC/src/main.rs:160` |
| `APK.audio/Gui/Chat/Presence/<MQTT_CLIENT_ID>` | yes | `SRC/100_outputs/mod.rs:134` |
| `APK.audio/Gui/Chat/SOS/YO_BIG_ALARM` | yes | `SRC/100_outputs/mod.rs:30` |
| `APK.audio/Yo/speech/say` | no | `SRC/100_outputs/mod.rs:17` |
| `APK.audio/Yo/announce` | no | `SRC/100_outputs/mod.rs:21` |
| `APK.audio/Yo/speech/audio` | no | `SRC/100_outputs/mod.rs:19` |
| `APK.audio/Yo/alarm` | yes | `SRC/100_outputs/mod.rs:23` |
| `APK.audio/Yo/echo` | no | `SRC/100_outputs/mod.rs:27` |
| `APK.audio/Yo/status` (every 10 s) | no | `SRC/100_outputs/mod.rs:25` |
| `APK.audio/System/Protocols/yo/incoming/state` and `/detail` | yes | `SRC/src/main.rs:107` |
| `APK.audio/Cepo/<unit>/<command>/Set` | no | `SRC/040_tool_execution_and_integration/mod.rs:118` |

The Last Will is `unavailable` on `incoming/state` (`SRC/src/main.rs:327`). The runner adds `incoming/api`, `config`, `status`, `telemetry` and the self test leaves under the token `yo` (`SRC/100_outputs/mod.rs:32`). Those come from `apk-plugin-runner` in APK.plugin.SDK.

## Payloads
| Payload | Fields | Kept at |
|---|---|---|
| Chat reply | `kind`, `clientId`, `from`, `text`, `at` | `SRC/100_outputs/mod.rs:77` |
| SOS call | `callerId`, `caller`, `level`, `text`, `at` | `SRC/100_outputs/mod.rs:116` |
| Status | `agent`, `role`, `status`, `ws_port`, `active_ws_clients`, `uptime_secs` | `SRC/src/main.rs:94` |
| WebSocket input | `room`, `sender`, `message` or `text` | `SRC/src/main.rs:85` |

The chat shape is the one that the OS chat reads. A test pins it (`a_chat_reply_has_the_fields_the_os_chat_reads`). The maximum packet is 4 MiB (`SRC/src/main.rs:67`).

## Network
| Port | When | Kept at |
|---|---|---|
| None by default | | `SRC/000_inputs/mod.rs:79` |
| `WS_PORT` (by convention 8150), `0.0.0.0`: WebSocket, and `GET /`, `/style.css`, `/app.js` | only when set | `SRC/src/main.rs:294` |
| 127.0.0.1:8233 `GET /status`, `GET /telemetry` | runner | `SRC/agent.toml` |

## Environment
| Name | Default | Kept at |
|---|---|---|
| `MQTT_HOST` | `127.0.0.1` | `SRC/src/main.rs:272` |
| `MQTT_PORT` | `1883` | `SRC/src/main.rs:273` |
| `MQTT_CLIENT_ID` | `apk-yo-chat-engine-hub` (compose sets `apk-yo-ws-chat-hub`) | `SRC/src/main.rs:281` |
| `WS_PORT` | unset (off) | `SRC/src/main.rs:280` |
| `APK_YO_HISTORY_DIR` | unset (memory only) | `SRC/src/chat_engine.rs:97` |
| `APK_MQTT_USERNAME`, `APK_MQTT_PASSWORD` | anonymous | `Docker/docker-compose.yml` |

## Files
- Config: `SRC/config.ini` `[yo] raise = compose`. It is compiled in and published. `SRC/agent.toml` is compiled in.
- History: one JSON array of messages per room, named by the hex of the room name (`SRC/src/chat_engine.rs:430`). It is written beside and renamed (`SRC/src/chat_engine.rs:443`).
- Containers: service `apk-yo`, host network, volumes `apk-audio-logs` (external) and `apk-yo-state`, health probe `apk-plugin-health`.

## Tools (whitelist)
`voice.speak`, `voice.alarm_siren`, `voice.select_plugin`, `cepo.command`, `cepo.status`, `bus.broadcast` (`SRC/040_tool_execution_and_integration/mod.rs:61`). A name that is not in the list is an error. `route` (`SRC/040_tool_execution_and_integration/mod.rs:104`) tells a tool name from a `CMD_*` command action.

## Shared contracts
`apkaudio-contracts` and `apk-plugin-runner` come from APK.plugin.SDK at tag `sdk-v2.5` (`SRC/Cargo.toml`). Audio is 16 kHz mono 16-bit WAV (`SRC/src/voice_hub.rs`).

## Additions: rack status question, tool parameters and command line

| Contract | Direction | Detail | Kept at |
|---|---|---|---|
| `APK.audio/Cepo/<unit>/Status/Get` | publish, QoS 1, not retained | `{unit, source, at}`. apk-yo does not read the answer; the tool reports `pending` | `SRC/040_tool_execution_and_integration/mod.rs:404-425` |
| `Cepo/<unit>/<command>/Set` payload | publish, QoS 1 | `{unit, command, value, source, at}`; `unit` and `command` must be one legal topic level | `SRC/040_tool_execution_and_integration/mod.rs:371-401` |
| `bus.broadcast` | publish | parameters `topic`, `message`; the topic starts with `APK.audio/` and has no `+` or `#` | `SRC/040_tool_execution_and_integration/mod.rs:427-447` |
| `voice.select_plugin` | tool | parameter `plugin_id` | `SRC/040_tool_execution_and_integration/mod.rs:345` |
| Command line | CLI | the runner answers `--help` and `--version`; the argument `chat` is accepted | `SRC/src/main.rs:231` |

## Names in the source that are not contracts

The source holds these names. Each one is not a contract, for the reason given.

| Name | File and line | Why |
|---|---|---|
| `APK.audio/Yo/chat/input/studio-b` | `SRC/000_inputs/mod.rs:614` | test value in unit test code: instance of pattern `APK.audio/Yo/chat/input/<room>` |
