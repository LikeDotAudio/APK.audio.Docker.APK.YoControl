//! Stage 5 — Tool Execution & External Integration.
//!
//! Owns: the registry of tools APK:Yo will admit, the dispatch of one
//! `ExecutionPlan::ExecuteTool` from stage 4 into a real side effect, and the
//! `ToolExecutionResult` handed on to stage 6.
//!
//! Must not open a socket or publish to MQTT itself. This stage is synchronous;
//! the bus is not. It RETURNS the payloads it wants sent — `ToolExecutionResult::
//! publications` — and the caller's async loop in `src/main.rs` does the publishing.
//! That is why `MqttPublication::qos` is a plain `u8` and not `rumqttc::QoS`:
//! stage 5 carries no transport dependency.
//!
//! `ToolResult`'s three fields are stage 6's contract — `06_Core_Reasoning_and_
//! Response_LLM/mod.rs` imports the type by name and reads `.status`. Extend
//! `ToolExecutionResult` instead of that struct, and keep `as_tool_result()` total.
//!
//! An unknown tool is an ERROR, never a success. `TOOLS` is the whitelist, and
//! nothing dispatches by string that is not in it.
//!
//! # THE STAGE 4 SEAM: A `CMD_*` ID IS NOT A TOOL NAME (`PLAN-1059.01`)
//!
//! Stage 4 hands every `ExecuteTool` step a `handler` off the crate's `CMD_*`
//! command-action vocabulary, and this stage's names are dotted. That is not a
//! mistake in either module, because the two vocabularies address two different
//! dispatchers: `src/main.rs` matches `CMD_BIG_ALARM` and fires the siren and
//! the SOS broadcast itself, and `src/chat_engine.rs` emits the same id off its
//! own literal matcher without Stage 4 involved at all. Renaming Stage 4's
//! handlers to `TOOLS` names would not remove the second dispatcher; it would
//! only stop it firing.
//!
//! **So a `CMD_*` id must not be handed to `execute_tool`.** It is not an
//! unknown tool — it is a known step that a different dispatcher owns, and the
//! difference matters because Stage 6 narrates a `ToolResult` error VERBATIM to
//! the user: driving `"there is a fire in the booth"` through the pipeline used
//! to answer `"unknown tool 'CMD_BIG_ALARM'; registered tools are …"` while the
//! siren was in fact sounding. A caller threading a Stage 4 step into this stage
//! asks [`route`] first, and a [`Route::CommandAction`] is skipped deliberately
//! rather than refused. [`Route::Unknown`] keeps its teeth: an id that is in
//! neither vocabulary is still an error, and still reaches the user as one.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::voice_hub::{SynthesizedAudioBuffer, VoiceSynthPluginHub};

/// Voice synthesis of arbitrary text through the active Voice Hub plugin.
pub const TOOL_VOICE_SPEAK: &str = "voice.speak";
/// The Big Alarm siren beacon.
pub const TOOL_VOICE_ALARM: &str = "voice.alarm_siren";
/// Select which registered Voice Hub plugin is active.
pub const TOOL_VOICE_SELECT: &str = "voice.select_plugin";
/// Dispatch a command payload at a CEPO Executive Level rack unit.
pub const TOOL_CEPO_COMMAND: &str = "cepo.command";
/// Ask a CEPO rack unit to report its state.
pub const TOOL_CEPO_STATUS: &str = "cepo.status";
/// Broadcast an arbitrary payload onto the top-level data bus.
pub const TOOL_BUS_BROADCAST: &str = "bus.broadcast";

/// Every tool this stage will dispatch. Anything else is refused.
pub const TOOLS: &[&str] = &[
    TOOL_VOICE_SPEAK,
    TOOL_VOICE_ALARM,
    TOOL_VOICE_SELECT,
    TOOL_CEPO_COMMAND,
    TOOL_CEPO_STATUS,
    TOOL_BUS_BROADCAST,
];

/// The `CMD_*` handler ids this stage KNOWS ABOUT AND DELIBERATELY DOES NOT RUN.
///
/// Each is dispatched by `src/main.rs`'s command-action match or is declared by
/// Stage 4 and dispatched nowhere yet. Stage 4's `CEPO Rack Control` row is not
/// here: its handler is this stage's own `cepo.command`, so it routes as
/// [`Route::Dispatch`] and its publication reaches the bus. This list is a second spelling of Stage
/// 4's `ToolRegistry::default_registry()` handlers, and
/// `every_stage_four_handler_routes_somewhere` is what stops the two drifting:
/// a fifth handler added over there fails that test here until it is routed.
///
/// `CMD_BIG_ALARM` is the one that shows why this cannot be a mapping to
/// `TOOL_VOICE_ALARM` instead. `src/main.rs` already generates and publishes the
/// siren on that id; dispatching `voice.alarm_siren` here as well would sound it
/// twice for one sentence.
pub const COMMAND_ACTIONS: &[&str] = &[
    "CMD_SAY",
    "CMD_BIG_ALARM",
    "CMD_DB_QUERY",
];

/// What one id handed to this stage turns out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// A name in [`TOOLS`]. Hand it to `execute_tool`.
    Dispatch,
    /// A `CMD_*` id in [`COMMAND_ACTIONS`]. Another dispatcher owns it; skip it
    /// here, and do not narrate anything about it.
    CommandAction,
    /// In neither vocabulary. Still an error, and still worth saying out loud.
    Unknown,
}

/// Which dispatcher owns `id` — the question a caller at the Stage 4/5 seam has
/// to answer before it calls `execute_tool`. See this module's header.
pub fn route(id: &str) -> Route {
    if ToolExecutor::knows(id) {
        Route::Dispatch
    } else if COMMAND_ACTIONS.contains(&id) {
        Route::CommandAction
    } else {
        Route::Unknown
    }
}

/// Every topic this stage will emit sits under this prefix. A tool that accepts a
/// caller-supplied topic is checked against it rather than trusted.
pub const BUS_PREFIX: &str = "APK.audio/";
/// Topic root for the CEPO Executive Level rack.
pub const CEPO_PREFIX: &str = "APK.audio/Cepo/";

const DEFAULT_SIREN_SECS: f32 = 5.0;
const MIN_SIREN_SECS: f32 = 0.5;
const MAX_SIREN_SECS: f32 = 30.0;

/// A data bus broadcast this stage wants performed. Stage 5 builds it; the async
/// caller publishes it. Nothing here touches the broker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MqttPublication {
    pub topic: String,
    pub payload: serde_json::Value,
    pub qos: u8,
    pub retain: bool,
}

impl MqttPublication {
    fn at_least_once(topic: impl Into<String>, payload: serde_json::Value) -> Self {
        Self {
            topic: topic.into(),
            payload,
            qos: 1,
            retain: false,
        }
    }
}

/// The narrow view stage 6 consumes. Its shape is that stage's contract; do not
/// widen it — widen `ToolExecutionResult`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub status: String, // "success" or "error"
    pub data: Option<serde_json::Value>,
    pub message: Option<String>,
}

/// The full record of one tool execution: what ran, whether it worked, the audio
/// buffer it synthesized (if any) and the bus traffic it wants sent (if any).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecutionResult {
    pub tool: String,
    pub status: String, // "success" or "error"
    pub data: Option<serde_json::Value>,
    pub message: Option<String>,
    /// Present only for the voice tools.
    pub audio: Option<SynthesizedAudioBuffer>,
    /// Bus payloads the caller must publish for this execution to have happened.
    pub publications: Vec<MqttPublication>,
    pub timestamp_ms: u64,
}

impl ToolExecutionResult {
    fn base(tool: &str, status: &str) -> Self {
        Self {
            tool: tool.to_string(),
            status: status.to_string(),
            data: None,
            message: None,
            audio: None,
            publications: Vec::new(),
            timestamp_ms: now_ms(),
        }
    }

    fn ok(tool: &str, data: serde_json::Value) -> Self {
        let mut r = Self::base(tool, "success");
        r.data = Some(data);
        r
    }

    fn err(tool: &str, message: impl Into<String>) -> Self {
        let mut r = Self::base(tool, "error");
        r.message = Some(message.into());
        r
    }

    fn with_audio(mut self, audio: SynthesizedAudioBuffer) -> Self {
        self.audio = Some(audio);
        self
    }

    fn publishing(mut self, publication: MqttPublication) -> Self {
        self.publications.push(publication);
        self
    }

    pub fn is_ok(&self) -> bool {
        self.status == "success"
    }

    /// Narrow to what stage 6 reads. Total — an error result narrows to an error
    /// `ToolResult`, so the response generator never sees a silent success.
    pub fn as_tool_result(&self) -> ToolResult {
        ToolResult {
            status: self.status.clone(),
            data: self.data.clone(),
            message: self.message.clone(),
        }
    }
}

impl From<&ToolExecutionResult> for ToolResult {
    fn from(r: &ToolExecutionResult) -> Self {
        r.as_tool_result()
    }
}

/// Holds the external handles stage 5 dispatches into. One per process — the Voice
/// Hub is `Arc`-backed, so cloning this is cheap and shares the registered plugins.
#[derive(Clone)]
pub struct ToolExecutor {
    voice: VoiceSynthPluginHub,
}

impl Default for ToolExecutor {
    fn default() -> Self {
        Self::new(VoiceSynthPluginHub::new())
    }
}

impl ToolExecutor {
    pub fn new(voice: VoiceSynthPluginHub) -> Self {
        Self { voice }
    }

    /// The intent → tool map stage 4's `orchestrate_task` takes as `tool_registry`.
    /// Stage 5 owns it because stage 5 is what has to honour it: an intent mapped
    /// here to a tool that is not in `TOOLS` would reach dispatch and be refused.
    ///
    /// `greeting` and `general_query` are deliberately absent — those intents have
    /// no side effect to perform, so stage 4 falls through to `GenerateResponse`.
    pub fn registry() -> HashMap<String, String> {
        HashMap::from([
            ("alarm".to_string(), TOOL_VOICE_ALARM.to_string()),
            ("audio_control".to_string(), TOOL_CEPO_COMMAND.to_string()),
        ])
    }

    pub fn knows(tool_name: &str) -> bool {
        TOOLS.contains(&tool_name)
    }

    /// Dispatch one tool. Never panics and never returns success for work it did
    /// not do: a missing parameter, an unparseable one, an out-of-prefix topic and
    /// an unregistered plugin each come back as an error result.
    pub fn execute(
        &self,
        tool_name: &str,
        params: &HashMap<String, String>,
    ) -> ToolExecutionResult {
        match tool_name {
            TOOL_VOICE_SPEAK => self.voice_speak(params),
            TOOL_VOICE_ALARM => self.voice_alarm(params),
            TOOL_VOICE_SELECT => self.voice_select(params),
            TOOL_CEPO_COMMAND => cepo_command(params),
            TOOL_CEPO_STATUS => cepo_status(params),
            TOOL_BUS_BROADCAST => bus_broadcast(params),
            other => ToolExecutionResult::err(
                other,
                format!(
                    "unknown tool '{}'; registered tools are {}",
                    other,
                    TOOLS.join(", ")
                ),
            ),
        }
    }

    // ---- 1. Voice Synth Plugin Hub execution ------------------------------

    fn voice_speak(&self, params: &HashMap<String, String>) -> ToolExecutionResult {
        let text = match require(params, "text", TOOL_VOICE_SPEAK) {
            Ok(v) => v,
            Err(e) => return e,
        };

        match self.voice.synthesize_speech(text) {
            Ok(buf) => ToolExecutionResult::ok(
                TOOL_VOICE_SPEAK,
                serde_json::json!({
                    "plugin_id": buf.plugin_id,
                    "sample_rate": buf.sample_rate,
                    "channels": buf.channels,
                    "duration_ms": buf.duration_ms,
                    "encoded_bytes": buf.pcm_base64.len(),
                }),
            )
            .with_audio(buf),
            Err(e) => ToolExecutionResult::err(
                TOOL_VOICE_SPEAK,
                format!("voice synthesis failed: {}", e),
            ),
        }
    }

    fn voice_alarm(&self, params: &HashMap<String, String>) -> ToolExecutionResult {
        let duration = match params.get("duration_secs") {
            None => DEFAULT_SIREN_SECS,
            Some(raw) => match raw.trim().parse::<f32>() {
                Ok(v) if v.is_finite() => v.clamp(MIN_SIREN_SECS, MAX_SIREN_SECS),
                _ => {
                    return ToolExecutionResult::err(
                        TOOL_VOICE_ALARM,
                        format!("duration_secs '{}' is not a number of seconds", raw),
                    )
                }
            },
        };

        match self.voice.generate_big_alarm_siren(duration) {
            Ok(buf) => ToolExecutionResult::ok(
                TOOL_VOICE_ALARM,
                serde_json::json!({
                    "plugin_id": buf.plugin_id,
                    "duration_secs": duration,
                    "duration_ms": buf.duration_ms,
                    "encoded_bytes": buf.pcm_base64.len(),
                }),
            )
            .with_audio(buf),
            Err(e) => ToolExecutionResult::err(
                TOOL_VOICE_ALARM,
                format!("alarm siren generation failed: {}", e),
            ),
        }
    }

    fn voice_select(&self, params: &HashMap<String, String>) -> ToolExecutionResult {
        let plugin_id = match require(params, "plugin_id", TOOL_VOICE_SELECT) {
            Ok(v) => v,
            Err(e) => return e,
        };

        match self.voice.set_active_plugin(plugin_id) {
            Ok(()) => ToolExecutionResult::ok(
                TOOL_VOICE_SELECT,
                serde_json::json!({
                    "active_plugin_id": plugin_id,
                    "registered": self
                        .voice
                        .list_plugins()
                        .into_iter()
                        .map(|p| p.id)
                        .collect::<Vec<_>>(),
                }),
            ),
            Err(e) => ToolExecutionResult::err(TOOL_VOICE_SELECT, e.to_string()),
        }
    }
}

// ---- 2. Executive & hardware control -------------------------------------

fn cepo_command(params: &HashMap<String, String>) -> ToolExecutionResult {
    let unit = match require(params, "unit", TOOL_CEPO_COMMAND) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let command = match require(params, "command", TOOL_CEPO_COMMAND) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if let Some(e) = reject_topic_segment(TOOL_CEPO_COMMAND, "unit", unit) {
        return e;
    }
    if let Some(e) = reject_topic_segment(TOOL_CEPO_COMMAND, "command", command) {
        return e;
    }

    let value = params.get("value").cloned().unwrap_or_default();
    let topic = format!("{}{}/{}/Set", CEPO_PREFIX, unit, command);
    let payload = serde_json::json!({
        "unit": unit,
        "command": command,
        "value": value,
        "source": "APK:Yo/stage5",
        "at": now_ms(),
    });

    ToolExecutionResult::ok(
        TOOL_CEPO_COMMAND,
        serde_json::json!({ "dispatched_to": topic, "unit": unit, "command": command }),
    )
    .publishing(MqttPublication::at_least_once(topic, payload))
}

fn cepo_status(params: &HashMap<String, String>) -> ToolExecutionResult {
    let unit = match require(params, "unit", TOOL_CEPO_STATUS) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if let Some(e) = reject_topic_segment(TOOL_CEPO_STATUS, "unit", unit) {
        return e;
    }

    let topic = format!("{}{}/Status/Get", CEPO_PREFIX, unit);
    ToolExecutionResult::ok(
        TOOL_CEPO_STATUS,
        // The rack answers on its own topic, asynchronously. This stage reports
        // that the question was asked, never an answer it has not heard.
        serde_json::json!({ "requested_from": topic, "unit": unit, "state": "pending" }),
    )
    .publishing(MqttPublication::at_least_once(
        topic,
        serde_json::json!({ "unit": unit, "source": "APK:Yo/stage5", "at": now_ms() }),
    ))
}

fn bus_broadcast(params: &HashMap<String, String>) -> ToolExecutionResult {
    let topic = match require(params, "topic", TOOL_BUS_BROADCAST) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let message = match require(params, "message", TOOL_BUS_BROADCAST) {
        Ok(v) => v,
        Err(e) => return e,
    };

    if !topic.starts_with(BUS_PREFIX) {
        return ToolExecutionResult::err(
            TOOL_BUS_BROADCAST,
            format!(
                "topic '{}' is outside this bench's namespace; it must start with '{}'",
                topic, BUS_PREFIX
            ),
        );
    }
    if topic.contains('+') || topic.contains('#') {
        return ToolExecutionResult::err(
            TOOL_BUS_BROADCAST,
            format!("topic '{}' carries a subscription wildcard; publish is not a subscribe", topic),
        );
    }

    let payload = serde_json::json!({
        "message": message,
        "source": "APK:Yo/stage5",
        "at": now_ms(),
    });

    ToolExecutionResult::ok(
        TOOL_BUS_BROADCAST,
        serde_json::json!({ "broadcast_to": topic }),
    )
    .publishing(MqttPublication::at_least_once(topic, payload))
}

// ---- 3. Payload capture & return -----------------------------------------

/// Compatibility entry point: dispatch by name against a default executor and
/// narrow straight to what stage 6 reads. Prefer holding a `ToolExecutor` — this
/// one builds a fresh Voice Hub per call and so cannot see registered plugins.
pub fn execute_tool(tool_name: &str, params: &HashMap<String, String>) -> ToolResult {
    ToolExecutor::default().execute(tool_name, params).as_tool_result()
}

fn require<'p>(
    params: &'p HashMap<String, String>,
    key: &str,
    tool: &str,
) -> Result<&'p str, ToolExecutionResult> {
    match params.get(key) {
        Some(v) if !v.trim().is_empty() => Ok(v.as_str()),
        Some(_) => Err(ToolExecutionResult::err(
            tool,
            format!("parameter '{}' is empty", key),
        )),
        None => Err(ToolExecutionResult::err(
            tool,
            format!("missing required parameter '{}'", key),
        )),
    }
}

/// A parameter that becomes part of a topic may not carry a separator or a
/// wildcard — otherwise a value addresses a rack unit nobody named.
fn reject_topic_segment(tool: &str, key: &str, value: &str) -> Option<ToolExecutionResult> {
    if value.contains('/') || value.contains('+') || value.contains('#') {
        return Some(ToolExecutionResult::err(
            tool,
            format!("parameter '{}' = '{}' may not contain '/', '+' or '#'", key, value),
        ));
    }
    None
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn an_unknown_tool_is_an_error_not_a_success() {
        let r = ToolExecutor::default().execute("calendar.availability", &params(&[]));
        assert_eq!(r.status, "error");
        assert!(r.message.unwrap().contains("unknown tool"));
        assert!(r.publications.is_empty());
    }

    #[test]
    fn every_registry_target_is_a_tool_that_dispatches() {
        for tool in ToolExecutor::registry().values() {
            assert!(ToolExecutor::knows(tool), "registry names unknown tool {}", tool);
        }
        // Intents with no side effect must fall through to stage 6, not to a tool.
        assert!(!ToolExecutor::registry().contains_key("greeting"));
        assert!(!ToolExecutor::registry().contains_key("general_query"));
    }

    /// The Stage 4/5 seam, as a test rather than as prose (`PLAN-1059.01`).
    ///
    /// Every handler Stage 4 declares must be owned by one dispatcher or the
    /// other. A handler owned by neither reaches `execute_tool`, is refused, and
    /// Stage 6 reads the refusal out to the user as the answer to what they
    /// asked — which is how an alarm that fired correctly was reported as a
    /// plumbing failure.
    #[test]
    fn every_stage_four_handler_routes_somewhere() {
        use crate::orchestration_decision_engine::ToolRegistry;

        for tool in ToolRegistry::default_registry().tools() {
            assert_ne!(
                route(&tool.handler),
                Route::Unknown,
                "Stage 4 declares handler {} that neither dispatcher owns",
                tool.handler
            );
        }

        // And the skip list is not a place to hide a name this stage should be
        // running: the two vocabularies are disjoint by construction.
        for id in COMMAND_ACTIONS {
            assert!(!TOOLS.contains(id), "{id} is in both vocabularies");
        }

        // An id in neither keeps its teeth.
        assert_eq!(route("CMD_NO_SUCH_THING"), Route::Unknown);
        assert_eq!(route(TOOL_VOICE_SPEAK), Route::Dispatch);
    }

    #[test]
    fn voice_speak_returns_a_real_wav_buffer() {
        let r = ToolExecutor::default().execute(TOOL_VOICE_SPEAK, &params(&[("text", "Yo")]));
        assert!(r.is_ok(), "voice.speak failed: {:?}", r.message);
        let audio = r.audio.expect("voice.speak must carry an audio buffer");
        assert!(!audio.pcm_base64.is_empty());
        assert!(audio.duration_ms > 0);
        assert!(r.publications.is_empty(), "synthesis is not a bus broadcast");
    }

    #[test]
    fn voice_speak_without_text_refuses() {
        let r = ToolExecutor::default().execute(TOOL_VOICE_SPEAK, &params(&[]));
        assert_eq!(r.status, "error");
        assert!(r.audio.is_none());
    }

    #[test]
    fn the_siren_duration_is_clamped_and_a_non_number_refuses() {
        let x = ToolExecutor::default();

        let long = x.execute(TOOL_VOICE_ALARM, &params(&[("duration_secs", "9000")]));
        assert!(long.is_ok());
        assert_eq!(long.data.unwrap()["duration_secs"], MAX_SIREN_SECS);

        let junk = x.execute(TOOL_VOICE_ALARM, &params(&[("duration_secs", "loud")]));
        assert_eq!(junk.status, "error");

        let bare = x.execute(TOOL_VOICE_ALARM, &params(&[]));
        assert!(bare.is_ok());
        assert_eq!(bare.data.unwrap()["duration_secs"], DEFAULT_SIREN_SECS);
    }

    #[test]
    fn a_cepo_command_becomes_exactly_one_bus_publication() {
        let r = ToolExecutor::default().execute(
            TOOL_CEPO_COMMAND,
            &params(&[("unit", "Rack1"), ("command", "Mute"), ("value", "true")]),
        );
        assert!(r.is_ok());
        assert_eq!(r.publications.len(), 1);
        assert_eq!(r.publications[0].topic, "APK.audio/Cepo/Rack1/Mute/Set");
        assert_eq!(r.publications[0].payload["value"], "true");
    }

    #[test]
    fn a_unit_carrying_a_separator_cannot_address_a_rack_nobody_named() {
        let r = ToolExecutor::default().execute(
            TOOL_CEPO_COMMAND,
            &params(&[("unit", "Rack1/../Gui"), ("command", "Mute")]),
        );
        assert_eq!(r.status, "error");
        assert!(r.publications.is_empty());
    }

    #[test]
    fn cepo_status_reports_pending_rather_than_an_answer_it_has_not_heard() {
        let r = ToolExecutor::default().execute(TOOL_CEPO_STATUS, &params(&[("unit", "Rack1")]));
        assert!(r.is_ok());
        assert_eq!(r.data.unwrap()["state"], "pending");
        assert_eq!(r.publications[0].topic, "APK.audio/Cepo/Rack1/Status/Get");
    }

    #[test]
    fn a_broadcast_outside_the_bench_namespace_is_refused() {
        let x = ToolExecutor::default();

        let off = x.execute(
            TOOL_BUS_BROADCAST,
            &params(&[("topic", "somebody/else/Bus"), ("message", "hi")]),
        );
        assert_eq!(off.status, "error");
        assert!(off.publications.is_empty());

        let wild = x.execute(
            TOOL_BUS_BROADCAST,
            &params(&[("topic", "APK.audio/Gui/#"), ("message", "hi")]),
        );
        assert_eq!(wild.status, "error");

        let good = x.execute(
            TOOL_BUS_BROADCAST,
            &params(&[("topic", "APK.audio/Gui/Chat/Message"), ("message", "hi")]),
        );
        assert!(good.is_ok());
        assert_eq!(good.publications.len(), 1);
    }

    #[test]
    fn selecting_an_unregistered_plugin_refuses_and_the_default_one_holds() {
        let x = ToolExecutor::default();

        let bad = x.execute(TOOL_VOICE_SELECT, &params(&[("plugin_id", "elevenlabs")]));
        assert_eq!(bad.status, "error");

        let ok = x.execute(TOOL_VOICE_SELECT, &params(&[("plugin_id", "tone-wav-gen")]));
        assert!(ok.is_ok());
    }

    #[test]
    fn narrowing_to_stage_six_preserves_the_error() {
        let r = ToolExecutor::default().execute("nope", &params(&[]));
        let narrow: ToolResult = (&r).into();
        assert_eq!(narrow.status, "error");
        assert!(narrow.message.is_some());
        // The compatibility entry point narrows the same way.
        assert_eq!(execute_tool("nope", &params(&[])).status, "error");
    }
}
