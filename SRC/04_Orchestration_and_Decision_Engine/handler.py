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


def _self_test():
    """Mirrors the `#[cfg(test)]` block in mod.rs, case for case.

    THIS FILE USED TO EXIT 0 SAYING NOTHING. `python3 handler.py` ran the module
    top to bottom, defined four functions and stopped — which is indistinguishable
    from a suite that passed, and is exactly the shape of gate PLAN-945.01 was
    carved about. Stages 1, 2 and 3 already had one; 4, 5 and 6 did not.

    `mod.rs` IS CANONICAL and these cases are ITS cases, in its order. Where the
    two halves differ the Python half is wrong, so a case here that asserts
    something Rust does not is worse than no case at all.
    """
    context = {"history": ["Yo"], "knowledge_snippets": []}

    def intent(name, **entities):
        return {"intent": name, "entities": entities, "clean_text": ""}

    # registry_declares_the_four_system_tools
    assert [t["name"] for t in DEFAULT_TOOL_REGISTRY] == [
        "Voice Synth", "CEPO Rack Control", "Big Alarm", "Database Query",
    ], DEFAULT_TOOL_REGISTRY

    # a_conversational_intent_routes_straight_to_response_generation
    plan = orchestrate_sequence(intent("general_query"), context)
    assert plan["resolved_tool"] is None, plan
    assert len(plan["steps"]) == 1, plan
    assert plan["steps"][0]["action"] == "GENERATE_RESPONSE", plan

    # a_parameterless_tool_plans_execute_then_generate
    plan = orchestrate_sequence(intent("alarm"), context)
    assert plan["resolved_tool"] == "Big Alarm", plan
    assert len(plan["steps"]) == 2, plan
    assert plan["steps"][0]["action"] == "EXECUTE_TOOL", plan
    assert plan["steps"][0]["tool_name"] == "CMD_BIG_ALARM", plan
    assert plan["steps"][0]["parameters"] == {}, plan
    assert plan["steps"][1]["action"] == "GENERATE_RESPONSE", plan

    # a_tool_with_unmet_parameters_asks_instead_of_guessing
    plan = orchestrate_sequence(intent("audio_control", target="master"), context)
    step = plan["steps"][0]
    assert step["action"] == "REQUEST_CLARIFICATION", plan
    assert step["tool_name"] == "CEPO Rack Control", plan
    assert step["missing_parameters"] == ["value"], plan

    # a_blank_parameter_counts_as_missing — the entity bag is user-derived, so
    # whitespace is an absence and not a value.
    plan = orchestrate_sequence(intent("database_query", query="   "), context)
    assert plan["steps"][0]["action"] == "REQUEST_CLARIFICATION", plan

    # a_tool_receives_only_the_parameters_it_declared
    plan = orchestrate_sequence(
        intent("audio_control", target="master", value="+3", session_token="s3cret"), context)
    params = plan["steps"][0]["parameters"]
    assert len(params) == 2, params
    assert "session_token" not in params, params

    # every_sequence_ends_in_a_terminal_step — a tool step is never last, or a
    # tool result reaches the room unnarrated.
    for name in ("general_query", "alarm", "audio_control", "database_query"):
        steps = orchestrate_sequence(intent(name), context)["steps"]
        assert steps, name
        assert steps[-1]["action"] in ("GENERATE_RESPONSE", "REQUEST_CLARIFICATION"), (name, steps)

    # orchestrate_task_agrees_with_the_sequence_it_summarises
    parsed = intent("alarm")
    assert orchestrate_task(parsed, context) == orchestrate_sequence(parsed, context)["steps"][0]

    # the_flat_intent_map_covers_every_declared_intent. Rust builds the map with
    # `as_intent_map()`; this half has no such function, so the same fact is
    # asserted off the registry it would be built from — eight intents across
    # four tools, and `alarm` reaching CMD_BIG_ALARM.
    declared = [i for tool in DEFAULT_TOOL_REGISTRY for i in tool["intents"]]
    assert len(declared) == 8, declared
    assert len(set(declared)) == 8, "two tools claim one intent; resolve_tool would pick by order"
    assert resolve_tool("alarm", DEFAULT_TOOL_REGISTRY)["handler"] == "CMD_BIG_ALARM"

    print("stage 4 handler self-test: 9 cases ok")


if __name__ == "__main__":
    _self_test()
