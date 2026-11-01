// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! apk-yo's self test: the runner answers `System/Protocols/yo/outgoing/selftest_run`
//! with it, so the Protocols window can test YO like any plugin
//! (LOOSE-control-yocontrol-apkyo-is-not).
//!
//! All `Depth::Own` — YO has no hardware, and the runner itself records the
//! `Depth::Bus` check that the press arrived over its session. Every check runs
//! the code in THIS binary, never a stub: the pipeline that answers a chat line,
//! the Stage 4 → Stage 5 seam whose publication `publish_all` sends, and the
//! voice hub that writes the WAV the room hears.

use apkaudio_contracts::self_test::{Check, Depth, Report};

use crate::outputs_100::MODULE;

/// The compiled-in `config.ini` the runner publishes.
pub const CONFIG_INI: &str = include_str!("../config.ini");

pub fn self_test(depth: Depth) -> Report {
    let mut report = Report::new(MODULE, depth);
    report.record(Check::from_result(
        "landing_spots_build",
        Depth::Own,
        "the mailbox and the self-test leaves address legal topics",
        landing_spots(),
    ));
    report.record(Check::from_result(
        "config_section_still_names_this_module",
        Depth::Own,
        "config.ini declares this module under the name the bus knows it by",
        config_declares_module(),
    ));
    report.record(Check::from_result(
        "free_text_alarm_resolves_to_the_big_alarm",
        Depth::Own,
        "\"there is a fire in the booth\" plans CMD_BIG_ALARM through all six stages",
        alarm_resolves(),
    ));
    report.record(Check::from_result(
        "a_rack_command_reaches_stage_five_as_a_publication",
        Depth::Own,
        "\"mute Rack-12\" runs cepo.command and comes back as APK.audio/Cepo/Rack-12/mute/Set",
        rack_command_publishes(),
    ));
    report.record(Check::from_result(
        "the_voice_hub_synthesizes_speech",
        Depth::Own,
        "the active voice plugin turns a sentence into a non-empty WAV",
        voice_speaks(),
    ));
    report
}

fn landing_spots() -> Result<(), String> {
    use apkaudio_contracts::{baremetal_io, self_test as st};
    baremetal_io::module_incoming(MODULE, "state").map_err(|e| format!("{e:?}"))?;
    baremetal_io::module_incoming(MODULE, "detail").map_err(|e| format!("{e:?}"))?;
    baremetal_io::module_api(MODULE).map_err(|e| format!("{e:?}"))?;
    st::run_topic(MODULE).map_err(|e| format!("{e:?}"))?;
    Ok(())
}

fn config_declares_module() -> Result<(), String> {
    let wanted = format!("[{MODULE}]");
    if CONFIG_INI.lines().any(|line| line.trim() == wanted) {
        Ok(())
    } else {
        Err(format!("config.ini does not declare {wanted}"))
    }
}

fn alarm_resolves() -> Result<(), String> {
    let turn = crate::run_pipeline("selftest", "selftest", "there is a fire in the booth", 0, Vec::new());
    match (turn.command_action.as_deref(), turn.is_alert) {
        (Some("CMD_BIG_ALARM"), true) => Ok(()),
        other => Err(format!("planned {other:?}")),
    }
}

fn rack_command_publishes() -> Result<(), String> {
    let turn = crate::run_pipeline("selftest", "selftest", "mute Rack-12", 0, Vec::new());
    match turn.publications.as_slice() {
        [p] if p.topic == "APK.audio/Cepo/Rack-12/mute/Set" && !p.retain => Ok(()),
        other => Err(format!("publications {:?}", other.iter().map(|p| &p.topic).collect::<Vec<_>>())),
    }
}

fn voice_speaks() -> Result<(), String> {
    let buffer = crate::voice_hub::VoiceSynthPluginHub::new()
        .synthesize_speech("self test")
        .map_err(|e| e.to_string())?;
    if buffer.pcm_base64.is_empty() {
        Err("the WAV is empty".to_string())
    } else {
        Ok(())
    }
}

/// The door the runner calls: `fn(depth_word) -> report JSON`.
pub fn self_test_json(depth_word: &str) -> String {
    apkaudio_contracts::self_test::run_as_json(MODULE, depth_word, self_test)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apkaudio_contracts::self_test::Verdict;

    /// The manifest the binary compiles in parses, declares the loopback port
    /// and lists every key of config.ini's [yo] that code reads (ROAD-3472).
    #[test]
    fn the_compiled_in_manifest_parses_and_reads_every_config_key() {
        let manifest = apkaudio_contracts::embedded_manifest!().expect("agent.toml parses");
        assert_eq!(manifest.name, "yo");
        assert_eq!(manifest.telemetry_port, 8233);
        let config = apk_plugin_runner::ini_to_json(CONFIG_INI);
        let keys: Vec<&str> = config["yo"].as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(manifest.unread_config_keys(keys), Some(0), "a [yo] key nothing reads");
    }

    #[test]
    fn the_self_test_passes_against_this_build() {
        let report = self_test(Depth::Own);
        assert_eq!(report.verdict(), Verdict::Pass, "{}", report.headline());
    }
}
