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
| `APK.audio/Gui/Chat/Message` | no | `SRC/src/main.rs:219` |
| `APK.audio/Gui/Chat/Presence/<MQTT_CLIENT_ID>` | yes | `SRC/100_outputs/mod.rs:134` |
| `APK.audio/Gui/Chat/SOS/YO_BIG_ALARM` | yes | `SRC/100_outputs/mod.rs:30` |
| `APK.audio/Yo/speech/say` | no | `SRC/100_outputs/mod.rs:17` |
| `APK.audio/Yo/announce` | no | `SRC/100_outputs/mod.rs:21` |
| `APK.audio/Yo/speech/audio` | no | `SRC/100_outputs/mod.rs:19` |
| `APK.audio/Yo/alarm` (cleared with a retained empty payload when no SOS call stands) | yes | `SRC/100_outputs/mod.rs:23`, `SRC/src/main.rs:515` |
| `APK.audio/Yo/echo` | no | `SRC/100_outputs/mod.rs:27` |
| `APK.audio/Yo/status` (every 10 s) | no | `SRC/100_outputs/mod.rs:25` |
| `APK.audio/System/Protocols/yo/incoming/state` and `/detail` | yes | `SRC/src/main.rs:107` |
| `APK.audio/Cepo/<unit>/<command>/Set` | no | `SRC/040_tool_execution_and_integration/mod.rs:118` |

The Last Will is `unavailable` on `incoming/state` (`SRC/src/main.rs:327`). The runner adds `incoming/api`, `config`, `status`, `telemetry` and the self test leaves under the token `yo` (`SRC/100_outputs/mod.rs:32`). Those come from `apk-plugin-runner` in APK.plugin.SDK.

## Payloads
| Payload | Fields | Kept at |
|---|---|---|
| Chat reply | `kind`, `clientId`, `from`, `text`, `at` | `SRC/100_outputs/mod.rs:77` |
| SOS call | `callerId` (`YO_BIG_ALARM`), `id`, `name`, `service`, `admin`, `caller`, `level` (`BIG_ALARM`), `text`, `at` | `SRC/100_outputs/mod.rs:116` |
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

## Messages that apk-yo accepts
| Input | Fields and rules | Kept at |
|---|---|---|
| Chat line or voice transcript (bus) | plain text, or JSON: `text`/`message`/`content`/`transcript`; `from.id`, `from.name`; `user_id`/`userId`/`sender`; `user_name`; `clientId`/`client_id`; `room`/`scope` (else the `<room>` topic level, else `Global`); `session_id`/`sessionId`; `at`/`timestamp` | `SRC/000_inputs/mod.rs:305-445` |
| Audio and files | `audio_pcm_base64`/`pcm`/`audio`; `audio_sample_rate`/`sample_rate`/`sampleRate`; `audio_channels`/`channels`/`channel_count`; `files`/`attachments` of `name`, `mime`, `bytes_base64` | `SRC/000_inputs/mod.rs:108-115`, `SRC/000_inputs/mod.rs:399-423` |
| Own messages | a sender `YO` is ignored | `SRC/src/main.rs:557` |
| Voice capture with audio and no text | not answered; a note goes to `incoming/detail` | `SRC/src/main.rs:531-547` |
| Seat presence | `clientId`, `id`, `name`, `service`, `state`; an empty payload removes the seat | `SRC/src/main.rs:73-81`, `SRC/src/main.rs:491-498` |
| `Discovery/<proto>/<device>` | only the two topic levels are used; an empty payload removes the device | `SRC/src/main.rs:500-507` |
| `Gui/Chat/SOS/<caller>` | a new, not retained call sounds the alarm; apk-yo's own `YO_BIG_ALARM` is ignored; an empty payload ends the call | `SRC/src/main.rs:510-529` |

## Chat commands
`/yo`, `/ping`, `/say <msg>`, `/time`, `/alarm`, `/help`, `/status`, `/room`, `/history`, `/clear`. A line with `alert`, `warning`, `sos` or `emergency` is an alert. `yo` is an echo call. The `command_action` values are `CMD_YO`, `CMD_PING`, `CMD_SAY`, `CMD_TIME`, `CMD_BIG_ALARM`, `CMD_HELP`, `CMD_STATUS`, `CMD_ROOM_INFO`, `CMD_HISTORY`, `CMD_CLEAR`, `CMD_BUS_YO_ECHO`, `BROADCAST_ALERT`, or a tool name (`SRC/src/chat_engine.rs:257-384`, `SRC/src/main.rs:638`).

## More payloads
| Payload | Fields | Kept at |
|---|---|---|
| `Yo/speech/say`, `Yo/announce` | `speaker`, `text`, `is_alert`, `voice`, `pitch`, `rate`, `timestamp_ms` | `SRC/src/chat_engine.rs:64-71`, `SRC/src/main.rs:205-213` |
| `Yo/speech/audio`, `Yo/alarm` | `plugin_id`, `text`, `sample_rate`, `channels`, `duration_ms`, `pcm_base64` (a whole WAV file), `timestamp_ms` | `SRC/src/voice_hub.rs:34-41` |
| `Yo/echo` | `action` (`ECHO`), `trigger` (`YO`), `sender`, `at` | `SRC/src/main.rs:190` |
| WebSocket output, the user line | `id`, `room`, `sender`, `text`, `timestamp_ms`, `is_system` | `SRC/src/chat_engine.rs:37-43` |
| WebSocket output, the reply | chat reply plus `audio_pcm_base64`, `command_action`, `is_alert` | `SRC/100_outputs/mod.rs:96-110` |
| Chat history file | array of the user-line fields, at most 100 for each room | `SRC/src/chat_engine.rs:7`, `SRC/src/chat_engine.rs:443-447` |

## Other environment
| Name | Effect | Kept at |
|---|---|---|
| `APK_POD` | the pod that `incoming/api` reports; compose sets `POD.THIN` | `Docker/docker-compose.yml:24` |
| `APKAUDIO_LOG_DIR` | log folder; compose sets `/logs/apk-yo` | `Docker/docker-compose.yml:39` |
| `RUST_LOG` | log filter; default `info` | `SRC/src/main.rs:236-237` |
| `APK_TELEMETRY_PORT` | moves the telemetry port; `0` turns it off (runner) | `SRC/agent.toml:20` |

## Debug page
The page opens `ws://<host>:<port or 8150>` (`SRC/www/app.js:2`). It sends `room`, `sender`, `message`. Its recorder path sends `audio_pcm_base64` with no `message` (`SRC/www/app.js:244-249`). The WebSocket server reads only `room`, `sender`, `message`, `text`, so it ignores that message (`SRC/src/main.rs:85-89`, `SRC/src/main.rs:390-395`).

## Names in the source that are not contracts

The source holds these names. Each one is not a contract, for the reason given.

| Name | File and line | Why |
|---|---|---|
| `APK.audio/Yo/chat/input/studio-b` | `SRC/000_inputs/mod.rs:614` | test value in unit test code: instance of pattern `APK.audio/Yo/chat/input/<room>` |

## Audit coverage
Read, line by line: `SRC/000_inputs/mod.rs`, `SRC/010_preprocessing_and_nlp/mod.rs` and `nlp_fixtures.json`, `SRC/020_context_assembly_and_rag/mod.rs`, `SRC/030_orchestration_and_decision_engine/mod.rs`, `SRC/040_tool_execution_and_integration/mod.rs`, `SRC/050_core_reasoning_and_response_llm/mod.rs`, `SRC/100_outputs/mod.rs`, `SRC/src/*.rs`, `SRC/www/*`, `SRC/Cargo.toml`, `SRC/agent.toml`, `SRC/config.ini`, `Docker/*`, `.dockerignore`, `.github/workflows/ci.yml`. Comment lines were skipped in most files. Trailing test modules were not read.

Not read: the `README.md` files, the other documents, the shared SDK crates. `SRC/Cargo.lock` is generated and was not audited.
