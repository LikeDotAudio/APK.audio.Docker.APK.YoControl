# YoControl (apk-yo) — operator manual

## Purpose
`apk-yo` is the chat agent named YO. It answers lines in the Global Chat on the MQTT bus. It sounds a siren on a new SOS call. It can also run a small WebSocket chat hub with a debug page.

## Before you start
- A broker must run at `MQTT_HOST` and `MQTT_PORT`. The default is `127.0.0.1:1883`.
- The external volume `apk-audio-logs` must exist.
- Docker with Compose is necessary.

WARNING: The word "alarm" or "fire" in a chat line sounds a loud siren on the hosts that play `Yo/alarm`. It also raises a standing SOS call.

WARNING: The WebSocket port has no password. Open it only on a trusted bench network.

## Install and start
1. Open a shell at the root of APK.audio.
2. Run `PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh CONTROL.YoControl`.
3. Read the retained topic `APK.audio/System/Protocols/yo/incoming/state`.
4. Make sure that it says `listening`.

To open the WebSocket and the debug page, set `WS_PORT=8150` before you start the stack.

## How to operate
Talk to YO in the Global Chat:
1. Type a line in the chat window of the desktop.
2. Send `/help` to see the commands.
3. Read the reply from YO.

| Command | Effect |
|---|---|
| `/yo` | Greeting and uptime |
| `/ping` | Check that YO answers |
| `/say <text>` | Spoken announcement text |
| `/time` | System time in milliseconds |
| `/status` | Status, uptime and room |
| `/room` | Number of participants |
| `/history` | Number of stored messages |
| `/clear` | Delete the history of the room |
| `/alarm` | Sound the Big Alarm |

Other text goes through the pipeline. A line that names a rack unit and a control, such as `mute Rack-12`, sends a command to that unit.

Stop an alarm:
1. Open the chat window.
2. Stand down every standing SOS call.
3. YO then clears the retained siren.

Run the self test:
1. Publish `engaged` to `APK.audio/System/Protocols/yo/outgoing/selftest`.
2. Publish `self` to `APK.audio/System/Protocols/yo/outgoing/selftest_run`.
3. Read `incoming/selftest_report`.

## The screen
The service has no screen of its own on the bus. With `WS_PORT` set, it serves this debug page.

![The debug page inside the apk-yo binary, with no agent behind it](../%F0%9F%93%B8Shots/CONTROL.YoControl-debug-page.png)

The screenshot shows the page files served alone, so the page says `Disconnected`.

The page has an input tester, quick command buttons, a voice synthesis panel, a pipeline panel and a log.

CAUTION: The badge `Docker Container Online` and the first log line always show the same text. Trust the `Connected` badge only. The pipeline panel is a guess that the browser makes. It does not come from the agent.

## Troubleshooting
| Problem | Cause | Action |
|---|---|---|
| No reply in the chat | The broker is down or the container stopped | Read `incoming/state`; `unavailable` means gone |
| The container restarts again and again | `WS_PORT` cannot bind | Set a free port or remove `WS_PORT` |
| A voice capture gets no reply | The capture has no transcript | Send a transcript; there is no speech recognizer |
| A line with "sos" inside a longer word gets an alert reply | The alert words are matched as parts of words | Change the word |
| `/alarm` sent over the WebSocket raises no SOS on the bus | The WebSocket path only answers the clients and the chat | Send `/alarm` in the Global Chat |
| History is lost after a restart | `APK_YO_HISTORY_DIR` is not set | Keep the volume `apk-yo-state` |

## Limits
- There is no language model. Each reply comes from a fixed template.
- There is no speech recognition and no speech synthesis. The WAV is a tone whose length follows the text.
- A room keeps 100 messages. The pipeline reads the last 5.
- Nothing in APK.audio reads the `APK.audio/Cepo/` topics yet.
