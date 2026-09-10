"""Stage 6 — Core Reasoning & Response Generation (LLM).

Python mirror of `mod.rs`. Same three steps, same vocabulary, same topics:
synthesise one generation context, generate the response, then name every
surface the response is owed to.

Transport is NOT owned here. `dispatch_envelopes` returns addressed payloads;
publishing them is the caller's job, exactly as it is in the Rust stage.
"""

# Must match the constants in mod.rs and GLOBAL_CHAT_TOPIC in src/main.rs.
TOPIC_GLOBAL_CHAT = "APK.audio/Gui/Chat/Message"
TOPIC_SPEECH_SAY = "APK.audio/Yo/speech/say"

# The room a request with none names. Same constant as stage 1's DEFAULT_SCOPE
# and mod.rs's; a reply with no room is addressed to every seat in the building.
DEFAULT_SCOPE = "Global"

FORMAT_NATURAL_LANGUAGE = "natural_language"
FORMAT_STRUCTURED = "structured"
FORMAT_SUMMARY = "summary"


def synthesize_context(request_object, augmented_context, tool_result=None):
    """Step 1 — everything the generator is allowed to read, on one object."""
    context = augmented_context or {}
    tool_payload = None
    tool_error = None

    if tool_result:
        tool_payload = tool_result.get("data")
        if tool_result.get("status") != "success":
            tool_error = tool_result.get("message") or (
                "tool reported status '%s'" % tool_result.get("status")
            )

    return {
        "user_id": request_object.get("user_id"),
        "session_id": request_object.get("session_id"),
        "prompt": request_object["content"],
        # WHICH ROOM ASKED. `mod.rs` has carried this since PLAN-923.02 and this
        # half had not: `dispatch_envelopes` below had nothing to address with,
        # so every reply this reference implementation described went to every
        # seat in the building regardless of where the question was asked. The
        # two halves disagreed and nothing said so, which is the failure mode
        # PLAN-945.01 is about; `mod.rs` is canonical, so this half moved.
        "scope": (request_object.get("scope") or DEFAULT_SCOPE),
        "history": context.get("history", []),
        "knowledge_snippets": context.get("knowledge_snippets", []),
        "tool_payload": tool_payload,
        "tool_error": tool_error,
        "timestamp": request_object.get("timestamp"),
    }


def build_llm_prompt(context):
    """Flatten the generation context into the one string an LLM call takes.

    This is the seam a real model call replaces — assembly above it, dispatch
    below it, and the placeholder generator the only thing between.
    """
    parts = ["PROMPT: %s" % context["prompt"]]
    if context.get("history"):
        parts.append("HISTORY: %s" % " | ".join(context["history"]))
    if context.get("knowledge_snippets"):
        parts.append("KNOWLEDGE: %s" % " | ".join(context["knowledge_snippets"]))
    if context.get("tool_payload") is not None:
        parts.append("TOOL: %s" % (context["tool_payload"],))
    if context.get("tool_error"):
        parts.append("TOOL_ERROR: %s" % context["tool_error"])
    return "\n".join(parts)


def llm_generate(context):
    """Step 2 — deterministic stand-in for the model call.

    Returns (content, format). Deterministic on purpose: the dispatch surface
    is what this stage exists to prove, and a stochastic generator makes that
    untestable.
    """
    if context.get("tool_error"):
        return (
            'Yo — I could not finish "%s": %s' % (context["prompt"], context["tool_error"]),
            FORMAT_NATURAL_LANGUAGE,
        )
    if context.get("tool_payload") is not None:
        return (
            'Yo! Handled "%s" — tool returned %s.' % (context["prompt"], context["tool_payload"]),
            FORMAT_STRUCTURED,
        )
    if context.get("knowledge_snippets"):
        return (
            'Yo! On "%s": %s' % (context["prompt"], " ".join(context["knowledge_snippets"])),
            FORMAT_SUMMARY,
        )
    return ('Yo! Responding to prompt: "%s"' % context["prompt"], FORMAT_NATURAL_LANGUAGE)


def dispatch_envelopes(content, is_alert, timestamp, scope=DEFAULT_SCOPE):
    """Step 3 — address the response to all three surfaces.

    The Global Chat and WebSocket payloads are the same object because the shell
    renders one chat log out of both. The WebSocket entry carries no topic: it
    is a broadcast channel and has nothing to publish on.

    THE SPEECH PAYLOAD CARRIES NO ROOM, deliberately and as in `mod.rs`: a TTS
    client has no room concept, and a key it would have to ignore is a key
    somebody will one day branch on.
    """
    chat_payload = {
        "kind": "said",
        "clientId": "apk-yo-chat-engine",
        "room": scope,
        "from": {"id": "YO", "name": "YO", "service": "Core Reasoning", "admin": True},
        "text": content,
        "at": timestamp,
    }
    speech_payload = {
        "speaker": "YO",
        "text": content,
        "is_alert": is_alert,
        "voice": "en-US",
        "pitch": 1.0,
        "rate": 1.0,
        "timestamp_ms": timestamp,
    }
    return [
        {"channel": "global_chat", "topic": TOPIC_GLOBAL_CHAT, "payload": chat_payload},
        {"channel": "web_socket", "topic": None, "payload": chat_payload},
        {"channel": "voice_synth", "topic": TOPIC_SPEECH_SAY, "payload": speech_payload},
    ]


def generate_response(request_object, augmented_context, tool_result=None):
    """
    Input: Original request, AugmentedContext, and optional ToolResult.
    Output: CoreReasoningOutput — the response text, the structured payload when
    a tool produced one, and the envelope for every surface it is owed to.
    """
    context = synthesize_context(request_object, augmented_context, tool_result)
    generation_prompt = build_llm_prompt(context)
    content, response_format = llm_generate(context)
    is_alert = context.get("tool_error") is not None

    return {
        "content": content,
        "format": response_format,
        # The exact string a real model call would be handed — kept on the output
        # so swapping the placeholder for a model is one call site.
        "generation_prompt": generation_prompt,
        "structured": context["tool_payload"] if response_format == FORMAT_STRUCTURED else None,
        "dispatch": dispatch_envelopes(content, is_alert, context["timestamp"], context["scope"]),
        "timestamp": context["timestamp"],
    }


def _self_test():
    """Mirrors the `#[cfg(test)]` block in mod.rs, case for case.

    THIS FILE USED TO EXIT 0 SAYING NOTHING (PLAN-945.01), and writing these
    cases is what found the divergence the `scope` comment above records: the
    Rust half has addressed replies to the room that asked since PLAN-923.02 and
    this half addressed everything to everybody. A reference implementation
    nobody runs describes a system that does not exist.
    """
    def request(text, scope=None, timestamp=42):
        req = {"user_id": "kuzub", "session_id": "sess-1", "content": text,
               "timestamp": timestamp}
        if scope is not None:
            req["scope"] = scope
        return req

    def context(history=(), snippets=()):
        return {"history": list(history), "knowledge_snippets": list(snippets)}

    # synthesis_carries_history_and_knowledge, and the prompt shows both.
    ctx = synthesize_context(request("what is the master gain"),
                             context(["earlier turn"], ["gain is +3dB"]))
    assert ctx["history"] == ["earlier turn"], ctx
    assert ctx["knowledge_snippets"] == ["gain is +3dB"], ctx
    prompt = build_llm_prompt(ctx)
    assert "HISTORY: earlier turn" in prompt, prompt
    assert "KNOWLEDGE: gain is +3dB" in prompt, prompt

    # the_prompt_the_generator_saw_is_on_the_output — the seam a real model call
    # replaces, kept where it can be read after the fact.
    out = generate_response(request("what is the master gain"), context((), ["gain is +3dB"]))
    assert "PROMPT: what is the master gain" in out["generation_prompt"], out
    assert "KNOWLEDGE: gain is +3dB" in out["generation_prompt"], out

    # a_failed_tool_becomes_an_alert_not_a_success_sentence
    out = generate_response(request("mute rack 1"), context(),
                            {"status": "error", "data": None, "message": "timeout"})
    assert out["format"] == FORMAT_NATURAL_LANGUAGE, out
    assert "timeout" in out["content"], out
    assert out["structured"] is None, out
    speech = [e for e in out["dispatch"] if e["channel"] == "voice_synth"][0]
    assert speech["payload"]["is_alert"] is True, speech

    # a_tool_payload_survives_unflattened — stage 6 does not judge the shape.
    payload = {"tool": "fader", "gain_db": 3.0}
    out = generate_response(request("set the fader"), context(),
                            {"status": "success", "data": payload, "message": None})
    assert out["format"] == FORMAT_STRUCTURED, out
    assert out["structured"] == payload, out

    # every_response_addresses_all_three_surfaces, and the WebSocket one has no
    # topic because it is a broadcast channel with nothing to publish on.
    out = generate_response(request("yo"), context())
    assert [e["channel"] for e in out["dispatch"]] == ["global_chat", "web_socket", "voice_synth"]
    assert out["dispatch"][0]["topic"] == TOPIC_GLOBAL_CHAT, out
    assert out["dispatch"][1]["topic"] is None, out
    assert out["dispatch"][2]["topic"] == TOPIC_SPEECH_SAY, out

    # a_reply_is_addressed_to_the_room_that_asked, and speech is not.
    out = generate_response(request("yo", scope="studio-a"), context())
    assert out["dispatch"][0]["payload"]["room"] == "studio-a", out
    assert out["dispatch"][1]["payload"]["room"] == "studio-a", out
    assert "room" not in out["dispatch"][2]["payload"], "TTS clients have no room concept"

    # a_roomless_request_is_still_addressed_to_global
    out = generate_response(request("yo"), context())
    assert out["dispatch"][0]["payload"]["room"] == DEFAULT_SCOPE, out
    assert out["dispatch"][1]["payload"]["room"] == DEFAULT_SCOPE, out

    print("stage 6 handler self-test: 7 cases ok")


if __name__ == "__main__":
    _self_test()
