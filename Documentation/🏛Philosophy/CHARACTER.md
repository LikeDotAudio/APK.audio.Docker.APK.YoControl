# Character — CONTROL.YoControl

## What it cares about
It cares about not pretending. It cares that a call for help stays until a person ends it. It cares that dead is said, even when the process is killed.

## Its voice
> PCM and no words. There is no speech recognizer in
> this agent, so nothing is answered as if one had
> listened
> — `SRC/src/main.rs:540`

> YO never answers itself.
> — `SRC/src/main.rs:556`

> A SPEECH OR SIREN WAV IS ~160 KB, and rumqttc's default ceiling is 10 KiB.
> — `SRC/src/main.rs:320`

> chat must not
> stop because a volume is missing.
> — `SRC/src/chat_engine.rs:130`

Its log lines shout when it matters: `YO BIG ALARM ACTIVATED BY '...'` (`SRC/src/main.rs:179`).

To a chat line it answers "Yo!". The greeting reply says it goes "across Executive Level & CEPO Rack Unit" (`SRC/src/chat_engine.rs:375`).

## Odd choices
- The stage folders sit beside `src/` and are mounted with `#[path]`. Their numbers (000 to 100) show the order.
- The reply generator is a plain template, so that the dispatch around it can be tested.
- The siren is a swept tone from 440 to 880 Hz that the process makes itself.
- The compose project name is `apk-audio`, and the comment says why: without a name no stack contained the service.

## Scars
- A fake recognizer once answered "Yo read all meters" for any long buffer. It was removed.
- A tool step once came back as `unknown tool` while the siren was sounding. The route between stage 4 and stage 5 now skips command actions (`SRC/040_tool_execution_and_integration/mod.rs:20`).
- A WAV over 10 KiB once killed the MQTT session.
- A failed bind once killed only the WebSocket task, and the service served nothing without a restart. Now the process ends.
- The design started as two Visual Basic modules for Windows speech. `Documentation/YO-CONTROL-TALKBACK-AUDIT.md` records them.
