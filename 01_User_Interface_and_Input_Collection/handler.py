"""Stage 1 — User Interface & Input Collection (Python side).

The mirror of `mod.rs` for callers that reach APK:Yo from Python rather than
from the Rust agent. Contract:

- Input  — one raw payload off one ingest channel plus whatever session
  metadata the transport carried.
- Output — one flat StructuredRequest dict. It is FLAT on purpose: the Rust
  `StructuredRequest` serializes with `#[serde(flatten)]`, so the two sides put
  the same object on the wire and `02_Preprocessing_and_NLP/handler.py` keeps
  reading `request_object["content"]`.
- This module does NOT interpret content. Intent, entities and PII redaction
  are stage 2's; a normaliser that guesses meaning duplicates one decision.
- Topic strings and channel names are kept identical to `mod.rs`. If one side
  changes, the other is wrong.

Run this file directly to execute its self-test.
"""

import json
import time

CHAT_INPUT_PREFIX = "APK.audio/Yo/chat/input/"
GLOBAL_CHAT_TOPIC = "APK.audio/Gui/Chat/Message"
VOICE_CAPTURE_TOPIC = "APK.audio/Yo/voice/capture"

# The MQTT topics stage 1 collects from, in subscribe form.
INGEST_TOPICS = (
    "APK.audio/Yo/chat/input/#",
    GLOBAL_CHAT_TOPIC,
    VOICE_CAPTURE_TOPIC,
)

WS_BIND_DEFAULT = "0.0.0.0:8080"
DEFAULT_SCOPE = "Global"

# Ingest channels, spelled as `IngestChannel` serializes in mod.rs.
CHANNEL_BUS = "bus"
CHANNEL_WEB_SOCKET = "web_socket"
CHANNEL_VOICE = "voice"
CHANNEL_API = "api"

# Faults, spelled as `IngestFault` serializes in mod.rs.
FAULT_UNKNOWN_TOPIC = "unknown_topic"
FAULT_EMPTY_PAYLOAD = "empty_payload"
FAULT_NO_CONTENT = "no_content"


class IngestFault(Exception):
    """Raised when a payload produces no request. `.kind` is the mod.rs name."""

    def __init__(self, kind):
        super().__init__(kind)
        self.kind = kind


def get_current_time():
    return int(time.time() * 1000)


def channel_for_topic(topic):
    """Which channel owns a bus topic, or None when nothing does."""
    if topic == VOICE_CAPTURE_TOPIC:
        return CHANNEL_VOICE
    if topic == GLOBAL_CHAT_TOPIC or topic.startswith(CHAT_INPUT_PREFIX):
        return CHANNEL_BUS
    return None


def _first_string(payload, keys):
    """First non-blank string at any of `keys`, or None."""
    if not isinstance(payload, dict):
        return None
    for key in keys:
        found = payload.get(key)
        if isinstance(found, str) and found.strip():
            return found.strip()
    return None


def bind_session(payload, topic=None, now_ms=None):
    """Bind session metadata off a parsed payload.

    Three payload shapes reach this agent and each spells identity differently:
    the GUI global chat message (`from.id` / `from.name` / `clientId` / `at`),
    the generic WebSocket frame (`room` / `sender`), and the plain API object
    (`user_id` / `session_id` / `timestamp`). Reading all three here is why
    stage 1 exists — every downstream stage sees one spelling.
    """
    now_ms = get_current_time() if now_ms is None else now_ms
    sender = payload.get("from") if isinstance(payload, dict) else None

    user_id = (
        _first_string(sender, ["id"])
        or _first_string(payload, ["user_id", "userId", "sender"])
        or "guest"
    )
    user_name = _first_string(sender, ["name"]) or _first_string(
        payload, ["user_name", "sender"]
    )
    client_id = _first_string(payload, ["clientId", "client_id"])

    # `APK.audio/Yo/chat/input/<room>` names the room in the topic and not in
    # the body, so the topic is the second place scope is read from.
    scope = _first_string(payload, ["room", "scope"])
    if scope is None and topic and topic.startswith(CHAT_INPUT_PREFIX):
        room = topic[len(CHAT_INPUT_PREFIX):].strip()
        scope = room or None
    if scope is None:
        scope = DEFAULT_SCOPE

    session_id = (
        _first_string(payload, ["session_id", "sessionId"])
        or client_id
        or "{}:{}".format(scope, user_id)
    )

    stamp = payload.get("at") if isinstance(payload, dict) else None
    if not isinstance(stamp, int):
        stamp = payload.get("timestamp") if isinstance(payload, dict) else None
    if not isinstance(stamp, int) or stamp == 0:
        stamp = now_ms

    return {
        "client_id": client_id,
        "user_id": user_id,
        "user_name": user_name,
        "session_id": session_id,
        "scope": scope,
        "timestamp": stamp,
    }


def _attachments(payload):
    items = payload.get("files")
    if not isinstance(items, list):
        items = payload.get("attachments")
    if not isinstance(items, list):
        return []

    kept = []
    for item in items:
        if not isinstance(item, dict):
            continue
        name = item.get("name")
        if not isinstance(name, str) or not name.strip():
            continue
        kept.append(
            {
                "name": name,
                "mime": item.get("mime"),
                "bytes_base64": item.get("bytes_base64"),
            }
        )
    return kept


def normalize(payload, channel=CHANNEL_API, topic=None, now_ms=None):
    """Normalize one raw payload into a flat StructuredRequest dict.

    A str payload that is not JSON is not an error on a text channel — the
    WebSocket and chat topics both carry bare strings — so the raw text becomes
    the content and the session falls back to defaults.
    """
    now_ms = get_current_time() if now_ms is None else now_ms

    if isinstance(payload, (bytes, bytearray)):
        payload = payload.decode("utf-8", "replace")

    if isinstance(payload, str):
        trimmed = payload.strip()
        if not trimmed:
            raise IngestFault(FAULT_EMPTY_PAYLOAD)
        try:
            payload = json.loads(trimmed)
        except ValueError:
            payload = trimmed

    if not isinstance(payload, dict):
        # A bare string frame: everything except the words is a default.
        return {
            "user_id": "guest",
            "session_id": DEFAULT_SCOPE,
            "content": str(payload).strip(),
            "timestamp": now_ms,
            "channel": channel,
            "client_id": None,
            "user_name": None,
            "scope": DEFAULT_SCOPE,
            "topic": topic,
            "audio_pcm_base64": None,
            "attachments": [],
        }

    session = bind_session(payload, topic, now_ms)
    content = _first_string(payload, ["text", "message", "content", "transcript"]) or ""
    audio = _first_string(payload, ["audio_pcm_base64", "pcm", "audio"])
    attachments = _attachments(payload)

    if not content and audio is None and not attachments:
        raise IngestFault(FAULT_NO_CONTENT)

    return {
        "user_id": session["user_id"],
        "session_id": session["session_id"],
        "content": content,
        "timestamp": session["timestamp"],
        "channel": channel,
        "client_id": session["client_id"],
        "user_name": session["user_name"],
        "scope": session["scope"],
        "topic": topic,
        "audio_pcm_base64": audio,
        "attachments": attachments,
    }


def normalize_from_topic(topic, payload, now_ms=None):
    """Normalize a bus payload, resolving the channel from the topic itself."""
    channel = channel_for_topic(topic)
    if channel is None:
        raise IngestFault(FAULT_UNKNOWN_TOPIC)
    return normalize(payload, channel, topic, now_ms)


def is_untranscribed_voice(request_object):
    """A voice buffer awaiting transcription rather than words."""
    return not request_object.get("content", "").strip() and bool(
        request_object.get("audio_pcm_base64")
    )


def handle_user_input(raw_payload):
    """
    Input: Raw client payload (JSON, audio stream, metadata).
    Output: Standardized StructuredRequest object.

    Kept for callers that already hold a dict and want no fault raised for a
    blank one; `normalize` is the entry point everything else should use.
    """
    if not isinstance(raw_payload, dict):
        raw_payload = {}

    session = bind_session(raw_payload, None, get_current_time())
    return {
        "user_id": session["user_id"],
        "session_id": session["session_id"],
        "content": (raw_payload.get("text") or "").strip(),
        "timestamp": session["timestamp"],
        "channel": CHANNEL_API,
        "client_id": session["client_id"],
        "user_name": session["user_name"],
        "scope": session["scope"],
        "topic": None,
        "audio_pcm_base64": _first_string(raw_payload, ["audio_pcm_base64", "pcm"]),
        "attachments": _attachments(raw_payload),
    }


def _self_test():
    """Mirrors the `#[cfg(test)]` block in mod.rs, case for case."""
    now = 1_757_000_000_000

    for topic in INGEST_TOPICS:
        concrete = topic.replace("/#", "/studio-a")
        assert channel_for_topic(concrete) is not None, concrete
    assert channel_for_topic(VOICE_CAPTURE_TOPIC) == CHANNEL_VOICE
    assert channel_for_topic("APK.audio/Yo/status") is None

    chat = normalize_from_topic(
        GLOBAL_CHAT_TOPIC,
        '{"kind":"said","clientId":"seat-7","from":{"id":"TouchPanel-1",'
        '"name":"Touch Panel"},"text":" Yo! master gain +3dB ","at":42}',
        now,
    )
    assert chat["user_id"] == "TouchPanel-1", chat
    assert chat["user_name"] == "Touch Panel", chat
    assert chat["session_id"] == "seat-7", chat
    assert chat["content"] == "Yo! master gain +3dB", chat
    assert chat["timestamp"] == 42, chat
    assert chat["channel"] == CHANNEL_BUS, chat

    ws = normalize(
        '{"room":"studio-a","sender":"SPOG-2","message":"mute channel 4"}',
        CHANNEL_WEB_SOCKET,
        None,
        now,
    )
    assert ws["scope"] == "studio-a", ws
    assert ws["session_id"] == "studio-a:SPOG-2", ws
    assert ws["timestamp"] == now, ws

    roomed = normalize_from_topic(
        "APK.audio/Yo/chat/input/studio-b",
        '{"sender":"KAD-3","text":"open the patch"}',
        now,
    )
    assert roomed["scope"] == "studio-b", roomed
    assert roomed["session_id"] == "studio-b:KAD-3", roomed

    bare = normalize("  yo  ", CHANNEL_WEB_SOCKET, None, now)
    assert bare["content"] == "yo", bare
    assert bare["user_id"] == "guest", bare

    voice = normalize_from_topic(
        VOICE_CAPTURE_TOPIC, '{"user_id":"mic-1","audio_pcm_base64":"AAECAw=="}', now
    )
    assert voice["channel"] == CHANNEL_VOICE, voice
    assert voice["audio_pcm_base64"] == "AAECAw==", voice
    assert is_untranscribed_voice(voice), voice

    filed = normalize(
        '{"user_id":"api","files":[{"name":"kick.wav","mime":"audio/wav",'
        '"bytes_base64":"UklG"},{"name":"  ","bytes_base64":"nope"}]}',
        CHANNEL_API,
        None,
        now,
    )
    assert len(filed["attachments"]) == 1, filed
    assert filed["attachments"][0]["name"] == "kick.wav", filed

    for payload, expected in (
        ("   ", FAULT_EMPTY_PAYLOAD),
        ('{"room":"studio-a"}', FAULT_NO_CONTENT),
    ):
        try:
            normalize(payload, CHANNEL_BUS, None, now)
        except IngestFault as fault:
            assert fault.kind == expected, (payload, fault.kind)
        else:
            raise AssertionError("expected {} for {!r}".format(expected, payload))

    try:
        normalize_from_topic("APK.audio/Yo/status", "{}", now)
    except IngestFault as fault:
        assert fault.kind == FAULT_UNKNOWN_TOPIC, fault.kind
    else:
        raise AssertionError("expected unknown_topic")

    legacy = handle_user_input({"user_id": "u", "session_id": "s", "text": " hi "})
    assert legacy["content"] == "hi", legacy
    assert legacy["scope"] == DEFAULT_SCOPE, legacy
    assert legacy["attachments"] == [], legacy

    print("stage 1 handler self-test: 13 cases ok")


if __name__ == "__main__":
    _self_test()
