"""Stage 5 - Tool Execution & External Integration (reference mirror).

The running implementation is `mod.rs`; this file is the readable statement of the
same contract, and the two must agree on TOOLS, on BUS_PREFIX and on what counts
as an error. It performs no I/O: like the Rust stage it RETURNS the bus payloads
it wants published and leaves the publishing to the caller's async loop.

An unknown tool is an error, never a success - TOOLS is the whitelist.
"""

import time

TOOL_VOICE_SPEAK = "voice.speak"
TOOL_VOICE_ALARM = "voice.alarm_siren"
TOOL_VOICE_SELECT = "voice.select_plugin"
TOOL_CEPO_COMMAND = "cepo.command"
TOOL_CEPO_STATUS = "cepo.status"
TOOL_BUS_BROADCAST = "bus.broadcast"

TOOLS = (
    TOOL_VOICE_SPEAK,
    TOOL_VOICE_ALARM,
    TOOL_VOICE_SELECT,
    TOOL_CEPO_COMMAND,
    TOOL_CEPO_STATUS,
    TOOL_BUS_BROADCAST,
)

BUS_PREFIX = "APK.audio/"
CEPO_PREFIX = "APK.audio/Cepo/"

DEFAULT_SIREN_SECS = 5.0
MIN_SIREN_SECS = 0.5
MAX_SIREN_SECS = 30.0

# Intent -> tool. Handed to stage 4 as its tool_registry. `greeting` and
# `general_query` are deliberately absent: those intents have no side effect to
# perform, so stage 4 falls through to GenerateResponse.
REGISTRY = {
    "alarm": TOOL_VOICE_ALARM,
    "audio_control": TOOL_CEPO_COMMAND,
}


def _now_ms():
    return int(time.time() * 1000)


def _ok(tool, data, publications=None):
    return {
        "tool": tool,
        "status": "success",
        "data": data,
        "message": None,
        "publications": publications or [],
        "timestamp_ms": _now_ms(),
    }


def _err(tool, message):
    return {
        "tool": tool,
        "status": "error",
        "data": None,
        "message": message,
        "publications": [],
        "timestamp_ms": _now_ms(),
    }


def _require(params, key, tool):
    value = params.get(key)
    if value is None:
        raise ValueError("missing required parameter '%s'" % key)
    if not str(value).strip():
        raise ValueError("parameter '%s' is empty" % key)
    return str(value)


def _reject_topic_segment(key, value):
    if any(c in value for c in ("/", "+", "#")):
        raise ValueError("parameter '%s' = '%s' may not contain '/', '+' or '#'" % (key, value))
    return value


def _publication(topic, payload):
    return {"topic": topic, "payload": payload, "qos": 1, "retain": False}


def execute_tool(plan, voice_hub=None):
    """Input: an ExecutionPlan::ExecuteTool - a tool name and its parameters.
    Output: a ToolExecutionResult. Narrow it with `as_tool_result` for stage 6.
    """
    tool_name = plan.get("tool_name")
    params = plan.get("parameters") or {}

    if tool_name not in TOOLS:
        return _err(tool_name, "unknown tool '%s'; registered tools are %s"
                    % (tool_name, ", ".join(TOOLS)))

    try:
        if tool_name == TOOL_VOICE_SPEAK:
            text = _require(params, "text", tool_name)
            if voice_hub is None:
                return _err(tool_name, "no voice hub attached to this executor")
            buf = voice_hub.synthesize_speech(text)
            return _ok(tool_name, {"plugin_id": buf["plugin_id"],
                                   "duration_ms": buf["duration_ms"]})

        if tool_name == TOOL_VOICE_ALARM:
            raw = params.get("duration_secs")
            if raw is None:
                duration = DEFAULT_SIREN_SECS
            else:
                try:
                    duration = float(raw)
                except (TypeError, ValueError):
                    return _err(tool_name, "duration_secs '%s' is not a number of seconds" % raw)
                duration = max(MIN_SIREN_SECS, min(MAX_SIREN_SECS, duration))
            if voice_hub is None:
                return _err(tool_name, "no voice hub attached to this executor")
            voice_hub.generate_big_alarm_siren(duration)
            return _ok(tool_name, {"duration_secs": duration})

        if tool_name == TOOL_VOICE_SELECT:
            plugin_id = _require(params, "plugin_id", tool_name)
            if voice_hub is None:
                return _err(tool_name, "no voice hub attached to this executor")
            voice_hub.set_active_plugin(plugin_id)
            return _ok(tool_name, {"active_plugin_id": plugin_id})

        if tool_name == TOOL_CEPO_COMMAND:
            unit = _reject_topic_segment("unit", _require(params, "unit", tool_name))
            command = _reject_topic_segment("command", _require(params, "command", tool_name))
            value = params.get("value", "")
            topic = "%s%s/%s/Set" % (CEPO_PREFIX, unit, command)
            payload = {"unit": unit, "command": command, "value": value,
                       "source": "APK:Yo/stage5", "at": _now_ms()}
            return _ok(tool_name, {"dispatched_to": topic, "unit": unit, "command": command},
                       [_publication(topic, payload)])

        if tool_name == TOOL_CEPO_STATUS:
            unit = _reject_topic_segment("unit", _require(params, "unit", tool_name))
            topic = "%s%s/Status/Get" % (CEPO_PREFIX, unit)
            # The rack answers asynchronously on its own topic. Report that the
            # question was asked, never an answer this stage has not heard.
            return _ok(tool_name, {"requested_from": topic, "unit": unit, "state": "pending"},
                       [_publication(topic, {"unit": unit, "source": "APK:Yo/stage5",
                                             "at": _now_ms()})])

        if tool_name == TOOL_BUS_BROADCAST:
            topic = _require(params, "topic", tool_name)
            message = _require(params, "message", tool_name)
            if not topic.startswith(BUS_PREFIX):
                return _err(tool_name, "topic '%s' is outside this bench's namespace; "
                                       "it must start with '%s'" % (topic, BUS_PREFIX))
            if "+" in topic or "#" in topic:
                return _err(tool_name, "topic '%s' carries a subscription wildcard; "
                                       "publish is not a subscribe" % topic)
            payload = {"message": message, "source": "APK:Yo/stage5", "at": _now_ms()}
            return _ok(tool_name, {"broadcast_to": topic}, [_publication(topic, payload)])

    except ValueError as exc:
        return _err(tool_name, str(exc))
    except Exception as exc:  # a tool that throws is an error result, not a crash
        return _err(tool_name, "%s: %s" % (type(exc).__name__, exc))

    return _err(tool_name, "tool '%s' is registered but has no dispatch arm" % tool_name)


def as_tool_result(execution_result):
    """Narrow a ToolExecutionResult to the three fields stage 6 reads."""
    return {
        "status": execution_result["status"],
        "data": execution_result.get("data"),
        "message": execution_result.get("message"),
    }


def _self_test():
    """Mirrors the `#[cfg(test)]` block in mod.rs, arm for arm.

    THIS FILE USED TO EXIT 0 SAYING NOTHING — `python3 handler.py` defined some
    functions and stopped, which reads exactly like a suite that passed
    (PLAN-945.01). `mod.rs` is canonical, so every case here is one of its cases
    and none of them asserts anything Rust does not.

    THE VOICE HUB IS A STUB, and it is the smallest one the three voice arms
    need: this stage performs no I/O by design — it RETURNS the bus payloads it
    wants published — and a hub that really synthesised audio would make the one
    file in this stage that touches nothing into the one that needs a sound card.
    """

    class _Hub(object):
        def __init__(self):
            self.plugin = "default"
            self.siren_secs = None

        def synthesize_speech(self, text):
            return {"plugin_id": self.plugin, "duration_ms": max(1, len(text) * 60)}

        def generate_big_alarm_siren(self, secs):
            self.siren_secs = secs

        def set_active_plugin(self, plugin_id):
            if plugin_id not in ("default", "espeak"):
                raise ValueError("unknown plugin '%s'" % plugin_id)
            self.plugin = plugin_id

    def run(tool, hub=None, **params):
        return execute_tool({"tool_name": tool, "parameters": params}, hub)

    hub = _Hub()

    # an_unknown_tool_is_an_error_not_a_success — TOOLS is the whitelist, and a
    # tool nobody registered must never come back "success" with no side effect.
    r = run("nope")
    assert r["status"] == "error", r
    assert "unknown tool" in r["message"], r
    assert r["publications"] == [], r

    # every_registry_target_is_a_tool_that_dispatches, and the two conversational
    # intents are deliberately absent so stage 4 falls through to a response.
    for intent, tool in REGISTRY.items():
        assert tool in TOOLS, (intent, tool)
    assert "greeting" not in REGISTRY
    assert "general_query" not in REGISTRY

    # voice_speak_returns_a_real_buffer, and synthesis is NOT a bus broadcast.
    r = run(TOOL_VOICE_SPEAK, hub, text="hello")
    assert r["status"] == "success", r
    assert r["data"]["duration_ms"] > 0, r
    assert r["publications"] == [], r

    # voice_speak_without_text_refuses
    assert run(TOOL_VOICE_SPEAK, hub)["status"] == "error"
    # ... and with no hub at all, which is the reference half's own arm.
    assert run(TOOL_VOICE_SPEAK, None, text="hello")["status"] == "error"

    # the_siren_duration_is_clamped_and_a_non_number_refuses
    assert run(TOOL_VOICE_ALARM, hub, duration_secs=900)["data"]["duration_secs"] == MAX_SIREN_SECS
    assert run(TOOL_VOICE_ALARM, hub, duration_secs=0.1)["data"]["duration_secs"] == MIN_SIREN_SECS
    assert run(TOOL_VOICE_ALARM, hub, duration_secs="soon")["status"] == "error"
    assert run(TOOL_VOICE_ALARM, hub)["data"]["duration_secs"] == DEFAULT_SIREN_SECS

    # a_cepo_command_becomes_exactly_one_bus_publication
    r = run(TOOL_CEPO_COMMAND, hub, unit="Rack1", command="Mute", value="true")
    assert r["status"] == "success", r
    assert len(r["publications"]) == 1, r
    assert r["publications"][0]["topic"] == "APK.audio/Cepo/Rack1/Mute/Set", r
    assert r["publications"][0]["payload"]["value"] == "true", r

    # a_unit_carrying_a_separator_cannot_address_a_rack_nobody_named
    r = run(TOOL_CEPO_COMMAND, hub, unit="Rack1/../Other", command="Mute", value="1")
    assert r["status"] == "error", r
    assert r["publications"] == [], r

    # cepo_status_reports_pending_rather_than_an_answer_it_has_not_heard
    r = run(TOOL_CEPO_STATUS, hub, unit="Rack1")
    assert r["data"]["state"] == "pending", r
    assert r["publications"][0]["topic"] == "APK.audio/Cepo/Rack1/Status/Get", r

    # a_broadcast_outside_the_bench_namespace_is_refused, and so is one carrying
    # a subscription wildcard — publish is not a subscribe.
    assert run(TOOL_BUS_BROADCAST, hub, topic="other/thing", message="hi")["status"] == "error"
    assert run(TOOL_BUS_BROADCAST, hub, topic="APK.audio/Yo/+", message="hi")["status"] == "error"
    good = run(TOOL_BUS_BROADCAST, hub, topic="APK.audio/Yo/notice", message="hi")
    assert good["status"] == "success", good
    assert len(good["publications"]) == 1, good

    # selecting_an_unregistered_plugin_refuses_and_the_default_one_holds. A tool
    # that THROWS is an error result, never a crash — that is the whole point of
    # the bare `except` arm in execute_tool.
    assert run(TOOL_VOICE_SELECT, hub, plugin_id="nope")["status"] == "error"
    assert hub.plugin == "default"
    assert run(TOOL_VOICE_SELECT, hub, plugin_id="espeak")["status"] == "success"
    assert hub.plugin == "espeak"

    # narrowing_to_stage_six_preserves_the_error
    narrow = as_tool_result(run("nope"))
    assert narrow["status"] == "error", narrow
    assert narrow["message"], narrow

    # `route()` IS NOT MIRRORED. mod.rs grew a three-way route -- Dispatch for a
    # TOOLS name, CommandAction for one of the CMD_* ids stage 4 plans, Unknown
    # otherwise -- and this half has no such function to test. It is named here
    # so the gap is on the record rather than looking like an oversight.

    print("stage 5 handler self-test: 12 cases ok")


if __name__ == "__main__":
    _self_test()
