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


def dispatch_envelopes(content, is_alert, timestamp):
    """Step 3 — address the response to all three surfaces.

    The Global Chat and WebSocket payloads are the same object because the shell
    renders one chat log out of both. The WebSocket entry carries no topic: it
    is a broadcast channel and has nothing to publish on.
    """
    chat_payload = {
        "kind": "said",
        "clientId": "apk-yo-chat-engine",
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
        "dispatch": dispatch_envelopes(content, is_alert, context["timestamp"]),
        "timestamp": context["timestamp"],
    }
