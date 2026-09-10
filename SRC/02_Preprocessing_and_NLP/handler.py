#!/usr/bin/env python3
# Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
# MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
"""Stage 2 of the APK:Yo pipeline — Preprocessing & Natural Language Processing.

The Python half of `mod.rs`. Same order, same rules, same answers: normalize the
raw content, mask the PII out of it, tokenize, classify one intent, extract the
entities the sentence actually carries.

Constraints that are not obvious:
  * `process_nlp()` returns THREE KEYS — `intent`, `entities`, `clean_text`.
    Stages 3 and 4 read that shape. The token stream and the redaction record
    come back from `analyze()` instead, so adding detail here cannot break them.
  * `intent` is a contract string: Stage 4 keys its tool registry on it.
  * Nothing masked may return as an entity value.
  * `nlp_fixtures.json` beside this file is the table BOTH halves are held to.
    `cargo test` asserts the Rust against it; `python3 handler.py` asserts this.
    They cannot drift without one of them going red.

Deliberately stdlib-only and deterministic — no model, no network, no service.
"""
from __future__ import annotations

import json
import os
import sys
import unicodedata

INTENT_ALARM = "alarm"
INTENT_AUDIO_CONTROL = "audio_control"
INTENT_SYSTEM_STATUS = "system_status"
INTENT_GREETING = "greeting"
INTENT_GENERAL_QUERY = "general_query"

# Ordered most urgent first: an SOS that opens with "Yo" is an alarm.
ALARM_WORDS = ("sos", "alarm", "alert", "emergency", "evacuate", "mayday", "fire", "panic")
AUDIO_WORDS = ("audio", "fader", "gain", "mute", "unmute", "volume", "trim", "pan", "solo",
               "level", "db", "eq", "crosspoint", "monitor", "hz", "khz")
STATUS_WORDS = ("status", "health", "online", "offline", "uptime", "state", "report",
                "diagnostics", "heartbeat")
GREETING_WORDS = ("yo", "hi", "hey", "hello", "howdy", "greetings")

PLACE_WORDS = ("studio", "room", "rack", "booth", "bay", "control")
REDACTED_PREFIX = "REDACTED"

TOKEN_EXTRA = "+-._:/#%"
LEAD_PUNCTUATION = "([{\"'<"
TRAIL_PUNCTUATION = ")]}\"'>,;!?."
DIAL_EXTRA = "()+-."


# ---------------------------------------------------------------------------
# 1. Normalization & tokenization
# ---------------------------------------------------------------------------

def normalize(raw):
    """Control characters become spaces, whitespace runs collapse, ends trim.

    Case is preserved — device ids and room names need it.
    """
    out = []
    pending_space = False
    for ch in raw:
        if ch.isspace() or unicodedata.category(ch) == "Cc":
            pending_space = bool(out)
        else:
            if pending_space:
                out.append(" ")
                pending_space = False
            out.append(ch)
    return "".join(out)


def _is_token_char(ch):
    return ch.isalnum() or ch in TOKEN_EXTRA


def tokenize(text):
    """Lower-cased token stream. `+3db`, `14:30`, `TouchPanel-1`, `50%` survive."""
    tokens, current = [], []
    for ch in text:
        if _is_token_char(ch):
            current.append(ch)
        elif current:
            _push_token(tokens, "".join(current))
            current = []
    if current:
        _push_token(tokens, "".join(current))
    return tokens


def _push_token(tokens, raw):
    trimmed = raw.rstrip(".:").lstrip(".")
    if trimmed:
        tokens.append(trimmed.lower())


# ---------------------------------------------------------------------------
# 2. PII & sensitivity masking
# ---------------------------------------------------------------------------

def _split_affixes(word):
    """Peel the punctuation a word wears in a sentence off its classifiable core."""
    start = 0
    while start < len(word) and word[start] in LEAD_PUNCTUATION:
        start += 1
    end = len(word)
    while end > start and word[end - 1] in TRAIL_PUNCTUATION:
        end -= 1
    return word[:start], word[start:end], word[end:]


def _is_email(core):
    if core.count("@") != 1:
        return False
    local, domain = core.split("@")
    return bool(local) and "." in domain and not domain.startswith(".") and not domain.endswith(".")


def _is_mac(core):
    sep = ":" if ":" in core else "-"
    groups = core.split(sep)
    return len(groups) == 6 and all(
        len(g) == 2 and all(c in "0123456789abcdefABCDEF" for c in g) for g in groups
    )


def _is_ipv4(core):
    groups = core.split(".")
    return len(groups) == 4 and all(
        g.isdigit() and len(g) <= 3 and int(g) <= 255 for g in groups
    )


def _is_secret(core):
    """A long opaque blob of letters and digits: an API key, a bearer token."""
    return (
        len(core) >= 24
        and all(c.isalnum() and c.isascii() or c in "-_" for c in core)
        and any(c.isdigit() for c in core)
        and any(c.isalpha() for c in core)
    )


def _is_account_number(core):
    return len(core) >= 13 and core.isdigit()


def _is_dial_char(ch):
    return ch.isdigit() and ch.isascii() or ch in DIAL_EXTRA


def _dial_affixes(word):
    """A phone number writes its own brackets — `(416)` is not a parenthesised
    `416` — so the dial pass cannot reuse `_split_affixes`, which would strip the
    opening paren off the area code and leave an unbalanced replacement."""
    indices = [i for i, ch in enumerate(word) if _is_dial_char(ch)]
    if not indices:
        return word, "", ""
    first, last = indices[0], indices[-1] + 1
    return word[:first], word[first:last], word[last:]


def _is_dial_fragment(core):
    return bool(core) and all(_is_dial_char(c) for c in core) and any(c.isdigit() for c in core)


def _looks_like_date(core):
    parts = core.split("-")
    return (
        len(parts) == 3
        and len(parts[0]) == 4 and len(parts[1]) == 2 and len(parts[2]) == 2
        and all(p.isdigit() for p in parts)
    )


def _placeholder(kind):
    return "[%s:%s]" % (REDACTED_PREFIX, kind)


def redact_pii(text):
    """Mask everything that must not reach the transcript, the vector store or
    the model. Returns `(masked_text, sorted_kinds)`.

    Two passes, and the order is load-bearing: the word pass takes the shapes
    that are self-contained (an IPv4 is redacted before its twelve digits could
    be read as a phone number), then the dial pass takes number sequences that
    span whitespace — `(416) 555 1234` is three words and one phone number.
    """
    kinds = []

    def note(kind):
        if kind not in kinds:
            kinds.append(kind)

    words = []
    for word in text.split(" "):
        lead, core, trail = _split_affixes(word)
        kind = None
        if _is_email(core):
            kind = "EMAIL"
        elif _is_mac(core):
            kind = "MAC"
        elif _is_ipv4(core):
            kind = "IP"
        elif _is_account_number(core):
            kind = "ACCOUNT"
        elif _is_secret(core):
            kind = "SECRET"
        if kind:
            note(kind)
            words.append(lead + _placeholder(kind) + trail)
        else:
            words.append(word)

    out, i = [], 0
    while i < len(words):
        taken = 0
        for span in (4, 3, 2, 1):
            if i + span > len(words):
                continue
            cores = [_dial_affixes(w) for w in words[i:i + span]]
            if not all(_is_dial_fragment(c) for _, c, _ in cores):
                continue
            if any(_looks_like_date(c) or ":" in c for _, c, _ in cores):
                continue
            digits = sum(sum(ch.isdigit() for ch in c) for _, c, _ in cores)
            if 10 <= digits <= 15:
                note("PHONE")
                out.append(cores[0][0] + _placeholder("PHONE") + cores[span - 1][2])
                taken = span
                break
        if taken:
            i += taken
        else:
            out.append(words[i])
            i += 1

    return " ".join(out), sorted(kinds)


# ---------------------------------------------------------------------------
# 3. Intent classification & named entity recognition
# ---------------------------------------------------------------------------

def predict_intent(tokens):
    """Whole-token, urgency-ordered. Substring matching classified "What is this
    fader doing?" as a greeting (`hi` inside `this`) and demoted an SOS to a
    greeting whenever it opened with "Yo"."""
    seen = set(tokens)
    if seen & set(ALARM_WORDS):
        return INTENT_ALARM
    if seen & set(AUDIO_WORDS):
        return INTENT_AUDIO_CONTROL
    if seen & set(STATUS_WORDS):
        return INTENT_SYSTEM_STATUS
    if seen & set(GREETING_WORDS):
        return INTENT_GREETING
    return INTENT_GENERAL_QUERY


def _numeric_prefix(token, unit):
    """A number with an optional sign and one optional decimal point."""
    if unit:
        if not token.endswith(unit):
            return None
        head = token[: len(token) - len(unit)]
    else:
        head = token
    if not head:
        return None
    body = head[1:] if head[0] in "+-" else head
    if not body or not all(c.isdigit() and c.isascii() or c == "." for c in body):
        return None
    if not any(c.isdigit() for c in body):
        return None
    return head


def _is_signed_number(token):
    return _numeric_prefix(token, "") is not None


def _looks_like_time(token):
    parts = token.split(":")
    return (
        len(parts) in (2, 3)
        and 1 <= len(parts[0]) <= 2
        and all(len(p) == 2 for p in parts[1:])
        and all(p.isdigit() for p in parts)
    )


def _looks_like_device_id(core):
    """`Name-<digits>`: `TouchPanel-1`, `Rack-12`. The head must carry a letter,
    which is what keeps `2026-09-07` out."""
    if "-" not in core:
        return False
    head, _, tail = core.rpartition("-")
    return bool(head) and bool(tail) and tail.isdigit() and any(c.isalpha() for c in head)


def extract_entities(text, tokens):
    """Pull the parameters an operator actually says out loud. First match per
    key wins; a masked field is never allowed back out as an entity value."""
    entities = {}

    def put(key, value):
        if value and not value.startswith(REDACTED_PREFIX) and key not in entities:
            entities[key] = value

    for index, token in enumerate(tokens):
        if _looks_like_date(token):
            put("date", token)
        if _looks_like_time(token):
            put("time", token)
        value = _numeric_prefix(token, "%")
        if value is not None:
            put("percent", value)
        value = _numeric_prefix(token, "khz")
        if value is not None:
            put("frequency_khz", value)
        else:
            value = _numeric_prefix(token, "hz")
            if value is not None:
                put("frequency_hz", value)
        value = _numeric_prefix(token, "db")
        if value is not None:
            put("gain_db", value)

        # The spaced forms: `+3 dB`, `1000 Hz`, `channel 12`.
        if index + 1 < len(tokens):
            nxt = tokens[index + 1]
            if _is_signed_number(token):
                if nxt == "db":
                    put("gain_db", token)
                elif nxt == "khz":
                    put("frequency_khz", token)
                elif nxt == "hz":
                    put("frequency_hz", token)
            if token in ("channel", "ch", "fader") and nxt.isdigit():
                put("channel", nxt)

    # Device ids and place names keep their original case, so they come off the
    # words rather than the lower-cased token stream.
    words = [w for w in (_split_affixes(w)[1] for w in text.split(" ")) if w]

    for word in words:
        if _looks_like_device_id(word):
            put("device_id", word)

    for index, word in enumerate(words):
        lowered = word.lower()
        anchored = lowered in ("in", "at")
        place = lowered in PLACE_WORDS
        if not anchored and not place:
            continue
        start = index + 1 if anchored else index
        if start >= len(words):
            continue
        first = words[start]
        # A place name starts with a letter. `at 14:30` is a time, not a room.
        if not first[0].isalpha():
            continue
        # ...and it is not a word this stage already reads as a parameter.
        candidate = first.lower()
        if candidate in AUDIO_WORDS or candidate in STATUS_WORDS or candidate in ("channel", "ch"):
            continue
        if candidate in PLACE_WORDS:
            value = first + " " + words[start + 1] if start + 1 < len(words) else first
        elif anchored:
            value = first
        else:
            continue
        put("location", value)

    return entities


# ---------------------------------------------------------------------------
# Pipeline entry points
# ---------------------------------------------------------------------------

def analyze(request_object):
    """Normalize → redact → tokenize → classify → extract. In that order: every
    later step reads the redacted text, never the raw content."""
    normalized = normalize(request_object["content"])
    clean_text, redactions = redact_pii(normalized)
    tokens = tokenize(clean_text)
    return {
        "processed": {
            "intent": predict_intent(tokens),
            "entities": extract_entities(clean_text, tokens),
            "clean_text": clean_text,
        },
        "tokens": tokens,
        "redactions": redactions,
    }


def process_nlp(request_object):
    """Input: UserRequest. Output: ProcessedIntent — the three keys Stages 3
    and 4 read."""
    return analyze(request_object)["processed"]


# ---------------------------------------------------------------------------
# Parity self-check: `python3 handler.py`. Exit 1 on any drift from the table
# `cargo test` holds the Rust half to.
# ---------------------------------------------------------------------------

def _self_check():
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "nlp_fixtures.json")
    with open(path, encoding="utf-8") as handle:
        fixtures = json.load(handle)

    failures = []
    for fixture in fixtures:
        got = analyze({"user_id": "test", "session_id": "test",
                       "content": fixture["text"], "timestamp": 0})
        actual = {
            "clean_text": got["processed"]["clean_text"],
            "intent": got["processed"]["intent"],
            "entities": got["processed"]["entities"],
            "redactions": got["redactions"],
            "tokens": got["tokens"],
        }
        for key, expected in actual.items():
            if fixture[key] != expected:
                failures.append("%r  %s\n    want %r\n    got  %r"
                                % (fixture["text"], key, fixture[key], expected))

    if failures:
        print("FAIL  %d of %d fixtures drifted from nlp_fixtures.json"
              % (len(failures), len(fixtures)))
        for line in failures:
            print("  " + line)
        return 1
    print("ok  %d fixtures, Python half agrees with nlp_fixtures.json" % len(fixtures))
    return 0


if __name__ == "__main__":
    sys.exit(_self_check())
