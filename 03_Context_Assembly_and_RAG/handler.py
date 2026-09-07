"""Stage 3 — Context Assembly & Information Retrieval (RAG) for APK:Yo.

The Python face of ``03_Context_Assembly_and_RAG/mod.rs``. Owns the same three sources of
grounding — conversation history, the live bus roster, and knowledge-base chunks matching the
Stage 2 intent — and produces the same ``AssembledContextStack``, as a dict.

Constraints this module must hold:
  * ``assemble_context`` keeps returning the two keys ``history`` and ``knowledge_snippets``.
    That is the shape Stages 4 and 6 read on both sides; the rich stack is a separate call.
  * No I/O. This module opens no MQTT connection and reads no file — the roster arrives as a
    snapshot of the seat map the agent already maintains.
  * Retrieval is lexical and deterministic, ties broken on chunk id, so the same question
    returns the same order. A chunk that matches nothing is dropped, never padded to top_k:
    an unrelated chunk in the prompt is how a grounded answer becomes a confident wrong one.
  * Scoring weights and the stop list are kept identical to the Rust so the two faces of this
    stage rank a query the same way. Change one, change both.
"""

# --- Knowledge base -----------------------------------------------------------------------

# Mirrors KnowledgeBase::builtin() in mod.rs, chunk for chunk.
BUILTIN_KNOWLEDGE_BASE = [
    {
        "id": "yo-role",
        "topic": "APK:Yo agent role",
        "text": (
            "APK:Yo is the WS device-to-device chat room agent and MQTT bus bridge for "
            "APK.audio. It carries the global chat room, the seat presence map and the "
            "voice synthesis hub."
        ),
        "tags": ["yo", "greeting", "agent", "chat"],
    },
    {
        "id": "bus-topics",
        "topic": "Global chat and presence topics",
        "text": (
            "Chat messages land on APK.audio/Gui/Chat/Message. Seats are retained under "
            "APK.audio/Gui/Chat/Presence/<clientId>; an empty payload clears the seat. "
            "Discovery announces under APK.audio/Discovery/<proto>/<device>."
        ),
        "tags": ["mqtt", "topic", "presence", "bus"],
    },
    {
        "id": "alarm-path",
        "topic": "SOS and big alarm",
        "text": (
            "An SOS published under APK.audio/Gui/Chat/SOS/ raises the big alarm siren "
            "through the voice synthesis hub and speaks on APK.audio/Yo/speech/say."
        ),
        "tags": ["alarm", "sos", "alert", "siren"],
    },
    {
        "id": "audio-control",
        "topic": "Audio control surface",
        "text": (
            "Fader, mute and gain moves are console parameters broadcast on the data bus as "
            "immediate parameter updates; the console desk and the mixer pane are two faces "
            "on the same channel strip."
        ),
        "tags": ["audio_control", "fader", "mute", "gain", "console", "mixer"],
    },
    {
        "id": "voice-capture",
        "topic": "Voice capture and speech",
        "text": (
            "Raw capture buffers arrive on APK.audio/Yo/voice/capture and are answered by "
            "the chat engine; spoken replies are published to APK.audio/Yo/speech/say."
        ),
        "tags": ["voice", "speech", "capture", "say"],
    },
    {
        "id": "loudness",
        "topic": "Loudness compliance",
        "text": (
            "APK.audio grades programme loudness to EBU R128: integrated LUFS, loudness "
            "range and a true-peak ceiling checked over every .PEAK sidecar."
        ),
        "tags": ["loudness", "lufs", "r128", "ebu"],
    },
]

# Deliberately short. An aggressive stop list silently deletes the only word a question had.
STOP_WORDS = frozenset(
    """the and for you your are was with that this what who how why can did does
    please from there then when into""".split()
)


def tokenize(text):
    """Lowercased alphanumeric terms, stop words and fragments under three characters dropped."""
    tokens, current = [], []
    for char in str(text):
        if char.isalnum() or char == "_":
            current.append(char.lower())
        else:
            if current:
                tokens.append("".join(current))
            current = []
    if current:
        tokens.append("".join(current))
    return [t for t in tokens if len(t) >= 3 and t not in STOP_WORDS]


def query_terms(processed_intent):
    """The terms this turn retrieves on: intent, then entity keys and values, then clean text.

    Entities are walked in sorted key order so a dict's insertion order cannot reshuffle the
    query. First-seen order is preserved and duplicates are dropped.
    """
    terms = []

    def push(candidate):
        if candidate and candidate not in terms:
            terms.append(candidate)

    push(str(processed_intent.get("intent", "")).lower())

    entities = processed_intent.get("entities") or {}
    for key in sorted(entities):
        for token in tokenize(key):
            push(token)
        for token in tokenize(entities[key]):
            push(token)

    for token in tokenize(processed_intent.get("clean_text", "")):
        push(token)

    return terms


def score_chunk(chunk, terms):
    """Weighted term overlap: a tag hit outweighs a topic hit outweighs a body hit.

    Normalised by the number of query terms, so a long question does not out-score a short
    one on volume alone. Identical to score_chunk() in mod.rs.
    """
    tags = [str(tag).lower() for tag in chunk.get("tags", [])]
    topic = str(chunk.get("topic", "")).lower()
    body = str(chunk.get("text", "")).lower()

    total = 0.0
    for term in terms:
        if any(tag == term for tag in tags):
            total += 3.0
        elif any(term in tag for tag in tags):
            total += 2.0
        elif term in topic:
            total += 1.5
        elif term in body:
            total += 1.0

    return total / len(terms)


def retrieve_chunks(terms, top_k=3, knowledge_base=None):
    """Rank the base against ``terms``; best first, ties broken on chunk id.

    Chunks that match nothing are omitted rather than padded out to ``top_k``.
    """
    if not terms or top_k <= 0:
        return []

    base = BUILTIN_KNOWLEDGE_BASE if knowledge_base is None else knowledge_base
    hits = []
    for chunk in base:
        score = score_chunk(chunk, terms)
        if score > 0.0:
            hits.append({"chunk": chunk, "score": score})

    hits.sort(key=lambda hit: (-hit["score"], hit["chunk"]["id"]))
    return hits[:top_k]


# --- Roster & history ----------------------------------------------------------------------


def collect_roster_context(roster_snapshot):
    """Project the live seat map into ordered roster context, sorted by seat."""
    snapshot = roster_snapshot or {}
    return [
        {"seat": seat, "description": snapshot[seat]}
        for seat in sorted(snapshot)
    ]


def fetch_recent_history(user_id, limit=5):
    """The last ``limit`` turns for this user.

    No transcript store is wired to this stage yet, so it is empty rather than invented —
    see PLAN-920.01. A caller that HAS history passes it to assemble_context_stack directly.
    """
    return []


# --- Assembly ------------------------------------------------------------------------------


def assemble_context_stack(
    request_object,
    processed_intent,
    history=None,
    roster_snapshot=None,
    knowledge_base=None,
    top_k=3,
):
    """Stage 3's entry point: the grounded stack for one turn.

    Input: the Stage 1 request, the Stage 2 intent, plus whatever history and bus roster the
    caller holds. Output: AssembledContextStack, mirroring the Rust struct field for field.
    """
    terms = query_terms(processed_intent)
    return {
        "user_id": request_object.get("user_id", ""),
        "session_id": request_object.get("session_id", ""),
        "intent": processed_intent.get("intent", ""),
        "query_terms": terms,
        "history": list(history or []),
        "roster": collect_roster_context(roster_snapshot),
        "retrieved": retrieve_chunks(terms, top_k=top_k, knowledge_base=knowledge_base),
    }


def flatten(stack):
    """Narrow the stack to the two keys Stages 4 and 6 read.

    The roster is rendered into the snippet list rather than dropped: "who is on the bus" is
    answered by presence and by nothing in the knowledge base.
    """
    snippets = []
    roster = stack.get("roster") or []
    if roster:
        seats = "; ".join("{} = {}".format(e["seat"], e["description"]) for e in roster)
        snippets.append("Bus roster ({} seats): {}".format(len(roster), seats))

    for hit in stack.get("retrieved") or []:
        chunk = hit["chunk"]
        snippets.append("[{}] {}: {}".format(chunk["id"], chunk["topic"], chunk["text"]))

    return {"history": list(stack.get("history") or []), "knowledge_snippets": snippets}


def is_ungrounded(stack):
    """True when nothing grounded this turn. Not an error — Stage 4 may route it differently."""
    return not (stack.get("history") or stack.get("roster") or stack.get("retrieved"))


def assemble_context(request_object, processed_intent, roster_snapshot=None):
    """The legacy two-key entry point, now backed by real retrieval.

    Input: ProcessedIntent, user id, historical state.
    Output: AugmentedContext dict — chat history and retrieved documents.
    """
    stack = assemble_context_stack(
        request_object,
        processed_intent,
        history=fetch_recent_history(request_object.get("user_id"), limit=5),
        roster_snapshot=roster_snapshot,
        top_k=3,
    )
    return flatten(stack)


if __name__ == "__main__":
    # Self-check: the same nine assertions the Rust unit tests make, so `python3 handler.py`
    # is a verification command rather than a no-op. Silence means both faces agree.
    REQUEST = {"user_id": "kuzub", "session_id": "sess-1", "content": "mute the fader"}
    ROSTER = {
        "YO Engine": "YO Top-Level Chat Agent",
        "CEPO Rack": "CEPO (Executive Level Rack Unit)",
        "MQTT Broker": "Top-Level Data Bus Broker",
    }

    def intent(name, clean_text, entities=None):
        return {"intent": name, "entities": entities or {}, "clean_text": clean_text}

    hits = retrieve_chunks(query_terms(intent("audio_control", "mute the fader on channel 3")), 3)
    assert hits and hits[0]["chunk"]["id"] == "audio-control", hits

    hits = retrieve_chunks(query_terms(intent("alarm", "sound the sos alert")), 2)
    assert hits[0]["chunk"]["id"] == "alarm-path", hits

    terms = query_terms(intent("general_query", "mqtt topic presence fader alarm voice"))
    first, second = retrieve_chunks(terms, 2), retrieve_chunks(terms, 2)
    assert len(first) == 2 and first == second, (first, second)
    assert first[0]["score"] >= first[1]["score"]

    assert retrieve_chunks(query_terms(intent("general_query", "zzzqqx wibblefrotz")), 3) == []

    terms = query_terms(intent("general_query", "check it", {"subject": "loudness", "unit": "LUFS"}))
    assert "loudness" in terms and "lufs" in terms, terms
    assert retrieve_chunks(terms, 1)[0]["chunk"]["id"] == "loudness"

    assert [e["seat"] for e in collect_roster_context(ROSTER)] == [
        "CEPO Rack",
        "MQTT Broker",
        "YO Engine",
    ]

    STACK = assemble_context_stack(
        REQUEST,
        intent("audio_control", "mute the fader on channel 3"),
        history=["kuzub: yo"],
        roster_snapshot=ROSTER,
        top_k=2,
    )
    assert STACK["user_id"] == "kuzub" and STACK["session_id"] == "sess-1"
    assert STACK["intent"] == "audio_control" and len(STACK["roster"]) == 3
    assert not is_ungrounded(STACK)

    FLAT = flatten(STACK)
    assert FLAT["history"] == ["kuzub: yo"]
    assert len(FLAT["knowledge_snippets"]) == len(STACK["retrieved"]) + 1
    assert FLAT["knowledge_snippets"][0].startswith("Bus roster (3 seats):")
    assert FLAT["knowledge_snippets"][1].startswith("[audio-control]")

    EMPTY = assemble_context_stack(REQUEST, intent("general_query", "zzzqqx"))
    assert is_ungrounded(EMPTY) and flatten(EMPTY)["knowledge_snippets"] == []

    LOCAL = [{"id": "site-local", "topic": "Studio B patch",
              "text": "Studio B is patched through the NRC desk.", "tags": ["studio"]}]
    hits = retrieve_chunks(query_terms(intent("general_query", "studio patch")), 3, LOCAL)
    assert len(hits) == 1 and hits[0]["chunk"]["id"] == "site-local"

    LEGACY = assemble_context(REQUEST, intent("audio_control", "mute the fader"), ROSTER)
    assert sorted(LEGACY) == ["history", "knowledge_snippets"], sorted(LEGACY)

    print("03_Context_Assembly_and_RAG/handler.py: 10 self-checks passed")
