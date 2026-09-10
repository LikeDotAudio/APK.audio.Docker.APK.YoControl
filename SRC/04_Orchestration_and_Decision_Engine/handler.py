"""Stage 4 — Orchestration & Decision-Making Engine for APK:Yo (Python parallel).

Mirrors `mod.rs` step for step: it decides between calling a tool and answering directly,
and orders the steps that decision implies.

Contract:
- Executes nothing. Every EXECUTE_TOOL step is a description handed to Stage 5.
- A tool step is never terminal: every sequence ends in GENERATE_RESPONSE or
  REQUEST_CLARIFICATION, so a tool result is always narrated by Stage 6.
- `handler` ids are the crate's existing CMD_* command-action vocabulary
  (`src/chat_engine.rs`), not new names.
- Required parameters are checked before a tool step is emitted; a tool is never handed a
  key it did not declare, because the entity bag is user-derived.
- This file and `mod.rs` must agree. If you change the routing here, change it there.
"""

# The four system tool handlers Stage 4 was carved for. `audio_control` and `alarm` are the
# only intents Stage 2 emits today; `voice_synth` and `database_query` are reachable only
# through a caller-supplied registry or a widened Stage 2 (PLAN-921.01).
DEFAULT_TOOL_REGISTRY = [
    {
        "name": "Voice Synth",
        "handler": "CMD_SAY",
        "intents": ["voice_synth", "speak"],
        "required_parameters": ["text"],
    },
    {
        "name": "CEPO Rack Control",
        "handler": "CMD_CEPO_RACK",
        "intents": ["audio_control", "rack_control"],
        "required_parameters": ["target", "value"],
    },
    {
        "name": "Big Alarm",
        "handler": "CMD_BIG_ALARM",
        "intents": ["alarm", "sos"],
        "required_parameters": [],
    },
    {
        "name": "Database Query",
        "handler": "CMD_DB_QUERY",
        "intents": ["database_query", "lookup"],
        "required_parameters": ["query"],
    },
]


def resolve_tool(intent, tool_registry):
    """First tool declaring `intent`, or None when the intent is conversational."""
    for tool in tool_registry:
        if intent in tool.get("intents", []):
            return tool
    return None


def missing_parameters(tool, entities):
    """Required keys the entity extractor did not supply, in declaration order."""
    return [
        key
        for key in tool.get("required_parameters", [])
        if not str(entities.get(key, "")).strip()
    ]


def extract_params(tool, entities):
    """Narrow the entity bag to the parameters the tool declared."""
    return {
        key: entities[key]
        for key in tool.get("required_parameters", [])
        if key in entities
    }


def orchestrate_sequence(processed_intent, augmented_context, tool_registry=None):
    """Plan the full step sequence for one turn.

    Returns an OrchestrationSequencePlan: {intent, resolved_tool, steps}. `steps` is never
    empty and always terminates in GENERATE_RESPONSE or REQUEST_CLARIFICATION.
    """
    registry = DEFAULT_TOOL_REGISTRY if tool_registry is None else tool_registry
    intent = processed_intent["intent"]
    entities = processed_intent.get("entities", {})

    tool = resolve_tool(intent, registry)
    if tool is None:
        return {
            "intent": intent,
            "resolved_tool": None,
            "steps": [{"action": "GENERATE_RESPONSE", "context": augmented_context}],
        }

    missing = missing_parameters(tool, entities)
    if missing:
        return {
            "intent": intent,
            "resolved_tool": tool["name"],
            "steps": [
                {
                    "action": "REQUEST_CLARIFICATION",
                    "tool_name": tool["name"],
                    "missing_parameters": missing,
                }
            ],
        }

    return {
        "intent": intent,
        "resolved_tool": tool["name"],
        "steps": [
            {
                "action": "EXECUTE_TOOL",
                "tool_name": tool["handler"],
                "parameters": extract_params(tool, entities),
            },
            # A tool result is narrated by Stage 6, never returned raw.
            {"action": "GENERATE_RESPONSE", "context": augmented_context},
        ],
    }


def orchestrate_task(processed_intent, augmented_context, tool_registry=None):
    """Single-decision entry point: the first step of the sequence the same inputs plan."""
    return orchestrate_sequence(processed_intent, augmented_context, tool_registry)["steps"][0]
