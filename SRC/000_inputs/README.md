# 01. User Interface & Input Collection

## Description
Ingests raw user requests via text, voice recordings, files, or API payloads, accompanied by session metadata.

## Input
Raw user requests via text, voice recordings, files, or API payloads with session metadata.

## Output
Standardized, structured request objects ready for system processing.

## Ingest channels

`IngestChannel` is carried on every request, because by the time stage 4 routes it
the topic is gone and a voice request is routed differently from a typed one.

| Channel | Arrives on | Carries |
|---|---|---|
| `bus` | `APK.audio/Yo/chat/input/#`, `APK.audio/Gui/Chat/Message` | text |
| `web_socket` | a text frame on `ws://0.0.0.0:8150` | text |
| `voice` | `APK.audio/Yo/voice/capture` | base64 PCM, no text |
| `api` | an HTTP/API post | text and file arrays |

`INGEST_TOPICS` in `mod.rs` is the list of MQTT topics this stage collects from,
and `src/main.rs` subscribes against it (and against `WATCH_TOPICS`: presence,
discovery, SOS — bus state, not requests). A topic that is ingested but not named
there is a channel nothing owns. The constants are tested against
`apkaudio_contracts::topics`.

There is no speech recognizer. A `voice` capture is answered only when it carries
its own `transcript` / `text`; PCM alone is reported as untranscribed.

## The three payload spellings

Three shapes reach this agent and each spells identity differently. Reading all
three here is the whole reason the stage exists — every later stage sees one
spelling.

| Shape | Identity | Scope | Time |
|---|---|---|---|
| GUI global chat message | `from.id` / `from.name`, `clientId` | — | `at` |
| Generic WebSocket frame | `sender` | `room` | — |
| Plain API object | `user_id` | `scope` | `timestamp` |

A room named only in the topic (`APK.audio/Yo/chat/input/<room>`) is read off the
topic, because that shape puts it nowhere else. A frame that is not JSON is not a
fault on a text channel: the raw string becomes the content.

## Output shape

`StructuredRequest` **wraps** `UserRequest`; it does not extend it. Stages 2, 3
and 6 take `&UserRequest` by that name and one of them builds it with a struct
literal, so a field added to the core type breaks a module this stage does not
own. The wrapper serializes flat via `#[serde(flatten)]`, so the object on the
wire is one level deep and `content` is read at the top.

```json
{
  "user_id": "TouchPanel-1", "session_id": "seat-7",
  "content": "Yo! master gain +3dB", "timestamp": 42,
  "channel": "bus", "client_id": "seat-7", "user_name": "Touch Panel",
  "scope": "Global", "topic": "APK.audio/Gui/Chat/Message",
  "audio_pcm_base64": null, "attachments": []
}
```

## Faults

Returned, never logged and swallowed, so the caller decides whether a malformed
frame deserves a reply: `unknown_topic`, `empty_payload`, `no_content`.

## Verifying

```bash
cargo test --offline user_interface_input   # from SRC/
```

The two implementations are held to emitting the same object for the same
payload; the parity is asserted by case in both self-tests.
