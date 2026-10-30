# Contract Bindings — `APK:Yo`

What `apk-yo` actually puts on and takes off the bus, measured against
`SRC/src/main.rs`, and where that departs from the system-wide contract.

---

## The contract it does not follow

The APK.audio contracts (`PODS/POD.THICK/NODE.BareMetal/SRC/contracts`) give every
module a mailbox:

```text
APK.audio/System/Protocols/<module>/incoming/{state,detail,…}   module → bus, conclusions retained
APK.audio/System/Protocols/<module>/outgoing/{command,…}        bus → module
```

**`apk-yo` has no mailbox.** It publishes nothing under `System/Protocols/`, sets
no last will, does not link `apkaudio-contracts`, and answers no
`outgoing/selftest_run`. Its liveness is `APK.audio/Yo/status`, unretained, every
10 s — so a dead YO is "no status for a while", not a retained `unavailable`.

## What it does use

| Topic | Dir | Retained | Source |
|---|---|---|---|
| `APK.audio/Gui/Chat/Message` | in/out | no | Global Chat |
| `APK.audio/Gui/Chat/Presence/+` | in | — | seats |
| `APK.audio/Gui/Chat/Presence/{MQTT_CLIENT_ID}` | out | yes | YO's seat |
| `APK.audio/Gui/Chat/SOS/#` | in | — | sounds the siren |
| `APK.audio/Gui/Chat/SOS/YO_BIG_ALARM` | out | yes | YO's SOS |
| `APK.audio/Discovery/#` | in | — | devices for `/status` |
| `APK.audio/Yo/voice/capture` | in | — | voice buffer (not transcribed) |
| `APK.audio/Yo/chat/input/#`, `APK.audio/Executive/#` | in | — | subscribed, no handler |
| `APK.audio/Yo/speech/say`, `APK.audio/Yo/announce` | out | no | speech text |
| `APK.audio/Yo/speech/audio` | out | no | base64 WAV |
| `APK.audio/Yo/alarm` | out | yes | siren buffer |
| `APK.audio/Yo/echo` | out | no | `CMD_BUS_YO_ECHO` |
| `APK.audio/Yo/status` | out | no | heartbeat |

The `yo*` families (`yoSpeech`, `yoAlarm`, `yoStatus`, `yoAnnounce`, `yoEcho`,
`yoChatInput`, `yoVoiceCapture`) are declared in the contracts' `topics/tree.ts`.
In this crate the same strings are constants in `SRC/000_inputs/mod.rs` and
`SRC/100_outputs/mod.rs`, and again as literals in `SRC/src/main.rs`, which is
what actually subscribes and publishes.

## Retain

Retained: YO's presence seat, `Yo/alarm`, and `Gui/Chat/SOS/YO_BIG_ALARM`.
Nothing clears the last two, and YO subscribes to `Gui/Chat/SOS/#`, so its own
retained SOS is delivered back to it on every (re)subscribe and sounds the siren
again.
