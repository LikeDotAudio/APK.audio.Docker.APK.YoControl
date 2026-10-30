# Contract Bindings — `APK:Yo`

What `apk-yo` puts on and takes off the bus, measured against `SRC/src/main.rs`,
and where that departs from the system-wide contract.

---

## The module mailbox

The APK.audio contracts (`contracts/rust`, `apkaudio_contracts::baremetal_io`) give
every module a mailbox:

```text
APK.audio/System/Protocols/<module>/incoming/{state,detail,…}   module → bus, conclusions retained
APK.audio/System/Protocols/<module>/outgoing/{command,…}        bus → module
```

`apk-yo` keeps the incoming half under the token `yo` (`outputs_100::MODULE`):

| Topic | Retained | What |
|---|---|---|
| `APK.audio/System/Protocols/yo/incoming/state` | yes | `listening` on every connect; the Last Will is `unavailable` |
| `APK.audio/System/Protocols/yo/incoming/detail` | yes | the WebSocket port and chat topics; or why a voice capture went unanswered |

Since LOOSE-control-yocontrol-apkyo-is-not it is on `apk-plugin-runner`, which adds,
under the same token: `outgoing/selftest` (engage) and `outgoing/selftest_run` answered
with `incoming/selftest_result` / `selftest_report` (`SRC/src/self_test.rs`, all
`Depth::Own`), `outgoing/api_get` and the retained `incoming/api` description (`kind`
`agent`), `incoming/telemetry`, and the retained `System/Protocols/yo/{config,status}`.

## Chat, speech and alarm topics

| Topic | Dir | Retained | Constant |
|---|---|---|---|
| `APK.audio/Gui/Chat/Message` | in/out | no | `GLOBAL_CHAT_TOPIC` |
| `APK.audio/Yo/chat/input/<room>` | in | — | `CHAT_INPUT_PREFIX` (`INGEST_TOPICS`) |
| `APK.audio/Yo/voice/capture` | in | — | `VOICE_CAPTURE_TOPIC` (`INGEST_TOPICS`) |
| `APK.audio/Gui/Chat/Presence/+` | in | — | `WATCH_TOPICS` |
| `APK.audio/Discovery/#` | in | — | `WATCH_TOPICS` |
| `APK.audio/Gui/Chat/SOS/#` | in | — | `WATCH_TOPICS` |
| `APK.audio/Gui/Chat/Presence/{MQTT_CLIENT_ID}` | out | yes | `PRESENCE_PREFIX` |
| `APK.audio/Gui/Chat/SOS/YO_BIG_ALARM` | out | yes | `SOS_YO_TOPIC` |
| `APK.audio/Yo/speech/say`, `APK.audio/Yo/announce` | out | no | `SPEECH_SAY_TOPIC`, `ANNOUNCE_TOPIC` |
| `APK.audio/Yo/speech/audio` | out | no | `SPEECH_AUDIO_TOPIC` |
| `APK.audio/Yo/alarm` | out | yes | `ALARM_TOPIC` |
| `APK.audio/Yo/echo` | out | no | `ECHO_TOPIC` |
| `APK.audio/Yo/status` | out | no | `STATUS_TOPIC` |

The `yo*` families (`yoSpeech`, `yoAlarm`, `yoStatus`, `yoAnnounce`, `yoEcho`,
`yoChatInput`, `yoVoiceCapture`) are declared in the contracts' `topics/tree.ts`
and `contracts/rust/src/topics.rs` (`yo_*`). The constants above live in
`SRC/000_inputs/mod.rs` and `SRC/100_outputs/mod.rs`, and the tests
`ingest_topics_are_the_contracts_yo_family` and
`output_topics_are_the_contracts_yo_family` hold each one to the contract.
`src/main.rs` subscribes against `INGEST_TOPICS` and `WATCH_TOPICS` on every
(re)connect and spells no topic of its own.

## Retain

Retained: the mailbox, YO's presence seat, `Yo/alarm`, and
`Gui/Chat/SOS/YO_BIG_ALARM`.

- **An SOS is a standing call** (`PODS/POD.THIN/OS/Apps/Chat/sos/raise-sos.js`):
  it stays until a person stands it down with an empty retained payload. YO does
  not clear its own call by itself.
- **A retained SOS delivered on subscribe is not re-sounded.** Only a call that
  arrives live (`retain` flag clear) and is new sounds the siren; YO's own call
  was sounded by the turn that raised it.
- **`Yo/alarm` is cleared when the last standing call is stood down.** The sound
  host also plays a buffer only while its `timestamp_ms` is fresh.
