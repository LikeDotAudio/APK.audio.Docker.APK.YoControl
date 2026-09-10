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
