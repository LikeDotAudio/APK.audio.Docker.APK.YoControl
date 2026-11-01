mod chat_engine;
mod self_test;
mod voice_hub;
mod web_ui;

#[path = "../000_inputs/mod.rs"]
pub mod inputs_000;
pub use inputs_000 as user_interface_input;

#[path = "../010_preprocessing_and_nlp/mod.rs"]
pub mod preprocessing_nlp_010;
pub use preprocessing_nlp_010 as preprocessing_nlp;

#[path = "../020_context_assembly_and_rag/mod.rs"]
pub mod context_rag_020;
pub use context_rag_020 as context_assembly_rag;

#[path = "../030_orchestration_and_decision_engine/mod.rs"]
pub mod orchestration_030;
pub use orchestration_030 as orchestration_decision_engine;

#[path = "../040_tool_execution_and_integration/mod.rs"]
pub mod tool_execution_040;
pub use tool_execution_040 as tool_execution_integration;

#[path = "../050_core_reasoning_and_response_llm/mod.rs"]
pub mod reasoning_llm_050;
pub use reasoning_llm_050 as core_reasoning_response_llm;

#[path = "../100_outputs/mod.rs"]
pub mod outputs_100;


use anyhow::{anyhow, Context, Result};
use chat_engine::YoChatEngine;
use futures_util::{SinkExt, StreamExt};
use rumqttc::{AsyncClient, Event, LastWill, MqttOptions, Packet, QoS};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::env;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio::time::sleep;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::{error, info, warn};
use voice_hub::VoiceSynthPluginHub;

// EVERY TOPIC IS A STAGE CONSTANT, and the stage tests hold each one to
// `apkaudio_contracts::topics` (LOOSE-control-yocontrol-main). No literal below.
use inputs_000::{
    CHAT_INPUT_PREFIX, DISCOVERY_PREFIX, GLOBAL_CHAT_TOPIC, INGEST_TOPICS, PRESENCE_PREFIX, SOS_PREFIX,
    VOICE_CAPTURE_TOPIC, WATCH_TOPICS,
};
use outputs_100::{
    ALARM_TOPIC, ANNOUNCE_TOPIC, ECHO_TOPIC, MODULE, SOS_YO_TOPIC, SPEECH_AUDIO_TOPIC, SPEECH_SAY_TOPIC,
    STATUS_TOPIC,
};

/// How long the Big Alarm siren buffer runs.
const SIREN_SECS: f32 = 5.0;

/// The largest MQTT packet either way: a 5 s siren WAV, base64, with room over.
const MAX_PACKET: usize = 4 * 1024 * 1024;

// Chat payloads are read by Stage 1 (`inputs_000::normalize_from_topic`), which
// knows every spelling of identity; there is no second parser here.

/// Presence seat object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeatPresence {
    #[serde(rename = "clientId")]
    pub client_id: Option<String>,
    pub id: Option<String>,
    pub name: Option<String>,
    pub service: Option<String>,
    pub state: Option<String>,
}

/// Incoming generic/raw JSON payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenericChatPayload {
    pub room: Option<String>,
    pub sender: Option<String>,
    pub message: Option<String>,
    pub text: Option<String>,
}

/// Agent status.
#[derive(Debug, Serialize, Deserialize)]
pub struct YoStatus {
    pub agent: String,
    pub role: String,
    pub status: String,
    /// `null` when the WebSocket / debug page is off (the default).
    pub ws_port: Option<u16>,
    pub active_ws_clients: usize,
    pub uptime_secs: u64,
}

/// The module mailbox, `System/Protocols/yo/incoming/{state,detail}` — retained,
/// with `state` = `unavailable` as the Last Will, the word every reader of a
/// module's state already renders for "gone".
struct Mailbox {
    state: String,
    detail: String,
}

impl Mailbox {
    fn new() -> Result<Self> {
        let topic = |leaf| {
            apkaudio_contracts::baremetal_io::module_incoming(MODULE, leaf)
                .map(|(t, _)| t)
                .map_err(|e| anyhow!("{MODULE}/incoming/{leaf}: {e:?}"))
        };
        Ok(Self { state: topic("state")?, detail: topic("detail")? })
    }
}

/// A publish, COUNTED in the loopback telemetry (ROAD-3472): `published` on a
/// queued request, `publish_failures` on a refused one — never `let _ =`.
fn counted<E>(result: std::result::Result<(), E>) -> bool {
    apk_plugin_runner::loopback::published(result.is_ok())
}

/// Publish every bus payload a Stage 5 tool asked for. Until this ran, a tool's
/// `publications` were built and dropped.
async fn publish_all(client: &AsyncClient, publications: &[tool_execution_integration::MqttPublication]) {
    for p in publications {
        let qos = match p.qos {
            0 => QoS::AtMostOnce,
            2 => QoS::ExactlyOnce,
            _ => QoS::AtLeastOnce,
        };
        let queued = client.publish(&p.topic, qos, p.retain, p.payload.to_string()).await;
        apk_plugin_runner::loopback::published(queued.is_ok());
        if let Err(e) = queued {
            warn!("tool publication to '{}' not queued: {e}", p.topic);
        }
    }
}

/// Sound the Big Alarm: the siren WAV retained on `Yo/alarm` (the sound host
/// plays it only while fresh) and once, live, on `Yo/speech/audio`.
async fn sound_siren(client: &AsyncClient, voice_hub: &VoiceSynthPluginHub) {
    if let Ok(siren_buf) = voice_hub.generate_big_alarm_siren(SIREN_SECS) {
        if let Ok(siren_json) = serde_json::to_string(&siren_buf) {
            counted(client.publish(ALARM_TOPIC, QoS::AtLeastOnce, true, siren_json.clone()).await);
            counted(client.publish(SPEECH_AUDIO_TOPIC, QoS::AtLeastOnce, false, siren_json).await);
        }
    }
}

/// Answer one chat line from `sender` in `room`, whichever door it came in by
/// (the Global Chat topic or `Yo/chat/input/<room>`), on the bus and to every
/// WebSocket client.
async fn answer(
    client: &AsyncClient,
    engine: &YoChatEngine,
    voice_hub: &VoiceSynthPluginHub,
    ws_tx: &broadcast::Sender<String>,
    devices: &Arc<Mutex<HashMap<String, String>>>,
    room: &str,
    sender: &str,
    text: &str,
) {
    // One chat line taken to answer, from the bus or a voice transcript: this
    // agent's packet (ROAD-3472). Presence and discovery it only watches.
    apk_plugin_runner::loopback::packet_received();
    info!("chat from '{sender}' in '{room}': {text}");
    let (_user_msg, reply) = engine.process_message(room, sender, text);
    publish_all(client, &reply.publications).await;

    let service = match reply.command_action.as_deref() {
        Some("CMD_BIG_ALARM") => {
            info!("🚨 YO BIG ALARM ACTIVATED BY '{sender}'");
            sound_siren(client, voice_hub).await;
            // YO's own standing call, in the shape the Chat window draws
            // (OS/Apps/Chat/sos/raise-sos.js). It stands until a person stands
            // it down there; YO does not clear a call for help by itself.
            let sos = outputs_100::format_yo_sos(sender, current_time_ms());
            counted(client.publish(SOS_YO_TOPIC, QoS::AtLeastOnce, true, sos).await);
            "Big Alarm"
        }
        Some("CMD_BUS_YO_ECHO") => {
            let snapshot: Vec<String> = devices.lock().unwrap().values().cloned().collect();
            let echo = serde_json::json!({ "action": "ECHO", "trigger": "YO", "sender": sender, "at": current_time_ms() });
            counted(client.publish(ECHO_TOPIC, QoS::AtLeastOnce, false, echo.to_string()).await);
            let lines: Vec<String> = snapshot.iter().map(|d| format!("YO - {d} is connected")).collect();
            let text = format!("Yo {sender}!\n{}", lines.join("\n"));
            let reply_str = outputs_100::format_global_chat_reply(&text, "Chat Agent", current_time_ms());
            let _ = ws_tx.send(reply_str.clone());
            counted(client.publish(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce, false, reply_str).await);
            return;
        }
        _ => {
            if let Ok(audio_buf) = voice_hub.synthesize_speech(&reply.reply) {
                if let Ok(audio_json) = serde_json::to_string(&audio_buf) {
                    counted(client.publish(SPEECH_AUDIO_TOPIC, QoS::AtLeastOnce, false, audio_json).await);
                }
            }
            let speech = serde_json::to_string(&chat_engine::YoSpeechPayload::new(
                "YO",
                &reply.reply,
                reply.is_alert,
                current_time_ms(),
            ))
            .unwrap_or_default();
            counted(client.publish(SPEECH_SAY_TOPIC, QoS::AtLeastOnce, false, speech.clone()).await);
            counted(client.publish(ANNOUNCE_TOPIC, QoS::AtLeastOnce, false, speech).await);
            "Voice Synth"
        }
    };
    let reply_str = outputs_100::format_global_chat_reply(&reply.reply, service, current_time_ms());
    let _ = ws_tx.send(reply_str.clone());
    counted(client.publish(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce, false, reply_str).await);
}

/// ON apk-plugin-runner (LOOSE-control-yocontrol-apkyo-is-not). The runner owns
/// what every container here does once: the retained config and `incoming/api`
/// self-description, the `outgoing/selftest_run` door ([`self_test`]), the
/// telemetry tick and health file, the watchdog and the SIGTERM exit. The chat
/// loop below is its one agent; it returning (a failed bind) or wedging (no
/// [`apk_plugin_runner::tick`] for `APK_PLUGIN_STALL_SECS`) ends the process.
fn main() {
    apk_plugin_runner::stamp!();
    apk_plugin_runner::stamp_plugin_kind("agent");
    if let Some(code) = apk_plugin_runner::answer_arguments(std::env::args().skip(1), &[MODULE], &["chat"]) {
        std::process::exit(code);
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    // The compiled-in agent.toml (ROAD-3472): the runner serves GET /status and
    // GET /telemetry on 127.0.0.1:8233 — `running` until the first chat line is
    // answered, `serving` after. The hand-written `main`'s `manifest =`.
    apk_plugin_runner::__declare_manifest!("agent.toml");
    apk_plugin_runner::serve(
        apk_plugin_runner::Plugin {
            token: MODULE,
            config_ini: self_test::CONFIG_INI,
            self_test: self_test::self_test_json,
        },
        vec![("chat", Box::new(|_host: String, _port: u16| run_chat()) as Box<dyn FnOnce(String, u16) + Send>)],
    )
}

/// The agent the runner starts: a tokio runtime around [`chat_main`]. It
/// returns only when the chat loop cannot run, which the runner turns into a
/// non-zero exit.
fn run_chat() {
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            error!("no tokio runtime: {e}");
            return;
        }
    };
    if let Err(e) = runtime.block_on(chat_main()) {
        error!("apk-yo chat loop ended: {e:#}");
    }
}

async fn chat_main() -> Result<()> {

    let mqtt_host = env::var("MQTT_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let mqtt_port: u16 = env::var("MQTT_PORT")
        .unwrap_or_else(|_| "1883".to_string())
        .parse()
        .context("Invalid MQTT_PORT")?;
    // OFF UNLESS ASKED: no port per plugin (AES67 is the one exception). The
    // chat is the bus; a bench that wants the WebSocket / debug page sets
    // WS_PORT=8150 (inputs_000::ws_port_from).
    let ws_port: Option<u16> = inputs_000::ws_port_from(env::var("WS_PORT").ok().as_deref()).map_err(|e| anyhow!(e))?;
    let client_id = env::var("MQTT_CLIENT_ID").unwrap_or_else(|_| "apk-yo-chat-engine-hub".to_string());
    let mailbox = Mailbox::new()?;

    info!("Starting APK:Yo. MQTT: {}:{}, WS Port: {}", mqtt_host, mqtt_port,
        ws_port.map_or_else(|| "off (bus only)".to_string(), |p| p.to_string()));

    // BIND FIRST, AND A FAILED BIND ENDS THE PROCESS. It used to end only the
    // WebSocket task, leaving a process that served nothing and that
    // `restart: unless-stopped` never restarted (LOOSE-control-yocontrol-main-4).
    let listener = match ws_port {
        None => None,
        Some(port) => {
            let addr = format!("0.0.0.0:{port}");
            let l = TcpListener::bind(&addr)
                .await
                .with_context(|| format!("cannot bind the WebSocket / debug page on {addr}"))?;
            info!("YO Chat Engine WebSocket server running on ws://{}", addr);
            Some(l)
        }
    };

    // Track active connected devices & seats on the data bus
    let connected_devices: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
    {
        let mut dev = connected_devices.lock().unwrap();
        dev.insert("YO Engine".to_string(), "YO Top-Level Chat Agent".to_string());
        dev.insert("MQTT Broker".to_string(), "Top-Level Data Bus Broker".to_string());
    }

    // Kept in $APK_YO_HISTORY_DIR (the compose file mounts a volume there).
    let chat_engine = YoChatEngine::from_environment();
    let voice_hub = VoiceSynthPluginHub::new();

    // Broadcast channel for local WS device-to-device room streaming
    let (ws_tx, _ws_rx) = broadcast::channel::<String>(100);
    let ws_tx = Arc::new(ws_tx);

    let mut mqttoptions = MqttOptions::new(&client_id, mqtt_host, mqtt_port);
    mqttoptions.set_keep_alive(Duration::from_secs(15));
    // A SPEECH OR SIREN WAV IS ~160 KB, and rumqttc's default ceiling is 10 KiB.
    // Over it the publish is not refused — the session dies with
    // `OutgoingPacketTooLarge`, reconnects, and drops whatever was in flight.
    mqttoptions.set_max_packet_size(MAX_PACKET, MAX_PACKET);
    if let Some((user, secret)) = apkaudio_contracts::broker_auth::credentials() {
        mqttoptions.set_credentials(user, secret);
    }
    mqttoptions.set_last_will(LastWill::new(&mailbox.state, "unavailable", QoS::AtLeastOnce, true));
    let (mqtt_client, mut eventloop) = AsyncClient::new(mqttoptions, 64);

    // WebSocket server on the listener bound above
    let ws_tx_clone = ws_tx.clone();
    let mqtt_client_ws = mqtt_client.clone();
    let engine_ws = chat_engine.clone();
    let voice_hub_ws = voice_hub.clone();
    if let Some(listener) = listener { tokio::spawn(async move {
        while let Ok((mut stream, peer_addr)) = listener.accept().await {
            info!("New connection from {}", peer_addr);
            let ws_tx_conn = ws_tx_clone.clone();
            let mut ws_rx_conn = ws_tx_clone.subscribe();
            let mqtt_c = mqtt_client_ws.clone();
            let engine = engine_ws.clone();
            let v_hub = voice_hub_ws.clone();

            tokio::spawn(async move {
                let mut buf = [0u8; 512];
                if let Ok(n) = stream.peek(&mut buf).await {
                    let req_str = String::from_utf8_lossy(&buf[..n]);
                    if (req_str.starts_with("GET ") || req_str.starts_with("HEAD ")) && !req_str.to_lowercase().contains("upgrade: websocket") {
                        let is_head = req_str.starts_with("HEAD ");
                        let (content_type, body) = if req_str.contains(" /style.css") {
                            ("text/css; charset=utf-8", web_ui::get_style_css())
                        } else if req_str.contains(" /app.js") {
                            ("application/javascript; charset=utf-8", web_ui::get_app_js())
                        } else {
                            ("text/html; charset=utf-8", web_ui::get_index_html())
                        };

                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            content_type,
                            body.len(),
                            if is_head { "" } else { body }
                        );
                        let _ = stream.write_all(response.as_bytes()).await;
                        let _ = stream.flush().await;
                        return;
                    }
                }

                let ws_stream = match accept_async(stream).await {
                    Ok(s) => s,
                    Err(e) => {
                        error!("WS handshake error with {}: {:?}", peer_addr, e);
                        return;
                    }
                };

                let (mut write, mut read) = ws_stream.split();

                let send_task = tokio::spawn(async move {
                    while let Ok(msg) = ws_rx_conn.recv().await {
                        if write.send(WsMessage::Text(msg)).await.is_err() {
                            break;
                        }
                    }
                });

                while let Some(Ok(msg)) = read.next().await {
                    if let WsMessage::Text(text) = msg {
                        if let Ok(incoming) = serde_json::from_str::<GenericChatPayload>(&text) {
                            let sender = incoming.sender.unwrap_or_else(|| peer_addr.to_string());
                            let message_text = incoming.message.or(incoming.text).unwrap_or_default();
                            let room = incoming.room.unwrap_or_else(|| "Global".to_string());

                            if !message_text.is_empty() {
                                // One WebSocket chat line taken to answer (ROAD-3472).
                                apk_plugin_runner::loopback::packet_received();
                                let (user_msg, engine_reply) = engine.process_message(&room, &sender, &message_text);
                                publish_all(&mqtt_c, &engine_reply.publications).await;

                                if let Ok(user_json) = serde_json::to_string(&user_msg) {
                                    let _ = ws_tx_conn.send(user_json);
                                }

                                let audio_pcm_base64 = if engine_reply.command_action.as_deref() == Some("CMD_BIG_ALARM") {
                                    v_hub.generate_big_alarm_siren(SIREN_SECS).ok().map(|buf| buf.pcm_base64)
                                } else {
                                    v_hub.synthesize_speech(&engine_reply.reply).ok().map(|buf| buf.pcm_base64)
                                };

                                let global_reply_str = outputs_100::format_ws_chat_reply(
                                    &engine_reply.reply,
                                    engine_reply.is_alert,
                                    engine_reply.command_action.as_deref(),
                                    audio_pcm_base64.as_deref(),
                                    current_time_ms(),
                                );
                                let _ = ws_tx_conn.send(global_reply_str.clone());
                                counted(mqtt_c.publish(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce, false, global_reply_str).await);
                            }
                        }
                    }
                }
                send_task.abort();
                info!("WS connection closed for {}", peer_addr);
            });
        }
    }); }

    // Background heartbeat task
    let heartbeat_client = mqtt_client.clone();
    let ws_tx_hb = ws_tx.clone();
    tokio::spawn(async move {
        let start_time = std::time::Instant::now();
        loop {
            sleep(Duration::from_secs(10)).await;
            let status = YoStatus {
                agent: "APK:Yo".to_string(),
                role: "YO Global Chat Agent & WS Hub".to_string(),
                status: "ONLINE".to_string(),
                ws_port,
                active_ws_clients: ws_tx_hb.receiver_count(),
                uptime_secs: start_time.elapsed().as_secs(),
            };
            if let Ok(payload) = serde_json::to_string(&status) {
                counted(heartbeat_client.publish(STATUS_TOPIC, QoS::AtMostOnce, false, payload).await);
            }
        }
    });

    // SOS calls standing on the bus, by caller. When the last one is stood
    // down the retained siren on `Yo/alarm` is cleared with it, so a reload
    // finds no alarm the room has already ended (LOOSE-control-yocontrol-main-2).
    let mut standing_sos: HashSet<String> = HashSet::new();
    let presence_seat = format!("{}{}", PRESENCE_PREFIX, client_id);

    loop {
        let polled = eventloop.poll().await;
        // Every return of the poll is the loop making progress — the keep-alive
        // pings alone return one every 15 s — so the runner's stall clock moves
        // even while the broker is down and only a wedged loop stops it.
        apk_plugin_runner::tick();
        match polled {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                // EVERY (RE)CONNECT: a clean session forgets subscriptions, so
                // they are made here, against the two declared lists, and the
                // mailbox and the seat are restated.
                info!("Connected to MQTT broker.");
                for topic in INGEST_TOPICS.iter().chain(WATCH_TOPICS) {
                    if let Err(e) = mqtt_client.try_subscribe(*topic, QoS::AtLeastOnce) {
                        error!("cannot subscribe to {topic}: {e}");
                    }
                }
                counted(mqtt_client.try_publish(&mailbox.state, QoS::AtLeastOnce, true, "listening"));
                counted(mqtt_client.try_publish(
                    &mailbox.detail,
                    QoS::AtLeastOnce,
                    true,
                    match ws_port {
                        Some(p) => format!("WebSocket and debug page on :{p}; chat on {GLOBAL_CHAT_TOPIC} and {CHAT_INPUT_PREFIX}<room>"),
                        None => format!("chat on {GLOBAL_CHAT_TOPIC} and {CHAT_INPUT_PREFIX}<room> (no WebSocket port: WS_PORT unset)"),
                    },
                ));
                let seat = outputs_100::format_presence_seat(&client_id, current_time_ms());
                counted(mqtt_client.try_publish(&presence_seat, QoS::AtLeastOnce, true, seat));
            }
            Ok(Event::Incoming(Packet::Publish(publish))) => {
                let topic = publish.topic.clone();
                let payload_str = String::from_utf8_lossy(&publish.payload).to_string();

                if let Some(seat_key) = topic.strip_prefix(PRESENCE_PREFIX) {
                    if payload_str.trim().is_empty() {
                        connected_devices.lock().unwrap().remove(seat_key);
                    } else if let Ok(presence) = serde_json::from_str::<SeatPresence>(&payload_str) {
                        let name = presence.name.unwrap_or_else(|| "Unknown Device".to_string());
                        let service = presence.service.unwrap_or_else(|| "Device".to_string());
                        let key = presence.client_id.unwrap_or_else(|| topic.clone());
                        connected_devices.lock().unwrap().insert(key, format!("{} ({})", name, service));
                    }
                } else if let Some(rest) = topic.strip_prefix(DISCOVERY_PREFIX) {
                    let parts: Vec<&str> = rest.split('/').collect();
                    if parts.len() >= 2 {
                        let proto_device = format!("{}:{}", parts[0], parts[1]);
                        if payload_str.trim().is_empty() {
                            connected_devices.lock().unwrap().remove(&proto_device);
                        } else {
                            connected_devices.lock().unwrap().insert(proto_device.clone(), proto_device);
                        }
                    }
                } else if let Some(caller) = topic.strip_prefix(SOS_PREFIX) {
                    if payload_str.trim().is_empty() {
                        // Stood down. The last one standing takes the siren with it.
                        standing_sos.remove(caller);
                        if standing_sos.is_empty() {
                            counted(mqtt_client.publish(ALARM_TOPIC, QoS::AtLeastOnce, true, Vec::<u8>::new()).await);
                        }
                    } else {
                        let new_call = standing_sos.insert(caller.to_string());
                        // A RETAINED delivery is a call that was already standing
                        // when this session subscribed — sounded when it was
                        // raised, not again on every reconnect. YO's own call
                        // was sounded by the turn that raised it.
                        if publish.retain || topic == SOS_YO_TOPIC || !new_call {
                            continue;
                        }
                        // A new SOS call, sounded: a request taken (ROAD-3472).
                        apk_plugin_runner::loopback::packet_received();
                        info!("YO Big Alarm triggered via SOS topic '{}': {}", topic, payload_str);
                        sound_siren(&mqtt_client, &voice_hub).await;
                    }
                } else if topic == VOICE_CAPTURE_TOPIC {
                    match inputs_000::normalize_from_topic(&topic, &payload_str, current_time_ms()) {
                        Ok(request) if !request.as_user_request().content.trim().is_empty() => {
                            // The capture brought its own transcript: answer the words.
                            let sender = request.user_name.clone().unwrap_or_else(|| request.request.user_id.clone());
                            answer(&mqtt_client, &chat_engine, &voice_hub, &ws_tx, &connected_devices,
                                   &request.scope, &sender, &request.request.content).await;
                        }
                        Ok(request) if request.is_untranscribed_voice() => {
                            // PCM and no words. There is no speech recognizer in
                            // this agent, so nothing is answered as if one had
                            // listened (LOOSE-control-yocontrol-main-3).
                            warn!("voice capture without a transcript — no speech recognizer here");
                            counted(mqtt_client
                                .publish(&mailbox.detail, QoS::AtLeastOnce, true,
                                    "a voice capture arrived without a transcript; apk-yo has no speech recognizer, so it was not answered")
                                .await);
                        }
                        Ok(_) => {}
                        Err(fault) => warn!("voice capture ignored: {fault}"),
                    }
                } else if topic == GLOBAL_CHAT_TOPIC || topic.starts_with(CHAT_INPUT_PREFIX) {
                    let Ok(request) = inputs_000::normalize_from_topic(&topic, &payload_str, current_time_ms()) else {
                        continue;
                    };
                    // YO never answers itself.
                    if request.request.user_id == "YO" || request.user_name.as_deref() == Some("YO") {
                        continue;
                    }
                    let text = request.request.content.trim();
                    if text.is_empty() {
                        continue;
                    }
                    // The Global Chat room is `Global`; `Yo/chat/input/<room>` names its own.
                    let room = if topic == GLOBAL_CHAT_TOPIC { "Global" } else { request.scope.as_str() };
                    let sender = request.user_name.clone().unwrap_or_else(|| request.request.user_id.clone());
                    answer(&mqtt_client, &chat_engine, &voice_hub, &ws_tx, &connected_devices,
                           room, &sender, text).await;
                }
            }
            Ok(_) => {}
            Err(e) => {
                error!("MQTT loop error: {:?}", e);
                sleep(Duration::from_secs(2)).await;
            }
        }
    }
}

fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// The six-stage pipeline's one call site (`PLAN-927.01`). `chat_engine.rs`'s literal
/// matcher stays authoritative for slash commands, the alert-keyword shortcut and the
/// exact-match "yo" greeting — this runs only for the free text none of those claims,
/// which is what Stages 2, 4 and 6 exist to read. Stage 3's `history` arrives as an
/// argument, rendered by `chat_engine::render_history_turn` and taken before the turn
/// being answered was recorded (`PLAN-953.01`); this file still performs no lookup of
/// its own, because it holds no engine. Stage 4's `ToolRegistry::default_registry()` hands back the crate's own
/// `CMD_*` handler ids (see that module's header), not Stage 5's `TOOLS` names, so a
/// resolved tool step is threaded into `command_action` for the dispatch this file
/// already runs on `CMD_BIG_ALARM`. Stage 5 recognises none of those ids and is no longer
/// asked to: `tool_execution_integration::route` says which dispatcher owns a step, and a
/// `CommandAction` is skipped here deliberately (`PLAN-1059.01`). It used to be handed over
/// anyway and refused as `unknown tool`, which Stage 6 then read out to the room as the answer
/// to what was asked — while the siren the id had already triggered was sounding.
/// `CMD_DB_QUERY` resolves the same way and this file does not dispatch it (`PLAN-1060.01`).
/// Stage 4's `CEPO Rack Control` row names Stage 5's `cepo.command` directly, so an
/// `audio_control` turn that names a unit and a control ("mute Rack-12") runs Stage 5 and
/// comes back with the publication `publish_all` sends (LOOSE-control-yocontrol-apkyo-is-not).
/// One turn out of the pipeline. `publications` are what a Stage 5 tool asked
/// to have sent; the caller publishes them (`publish_all`), or the tool's side
/// effect never happens (LOOSE-control-yocontrol-main-3).
pub struct PipelineTurn {
    pub content: String,
    pub command_action: Option<String>,
    pub is_alert: bool,
    pub publications: Vec<tool_execution_integration::MqttPublication>,
}

fn run_pipeline(user_id: &str, room: &str, text: &str, now_ms: u64, history: Vec<String>) -> PipelineTurn {
    // THE ROOM IS BOTH THE SESSION AND THE SCOPE HERE, and it is passed twice on
    // purpose rather than conflated into one argument (`PLAN-923.02`). The chat
    // engine's session IS its room -- `chat_engine.rs` calls this with
    // `room_name` -- so the two strings are equal at the only live call site;
    // they are separate parameters of stage 1 because a session that is not a
    // room is the ordinary case everywhere else, and stage 6 addresses its reply
    // off `scope` and not off `session_id`.
    let structured = user_interface_input::handle_api_input(user_id, room, room, text, now_ms);
    let request = structured.as_user_request();

    let processed_intent = preprocessing_nlp::process_nlp(request);
    let augmented_context =
        context_assembly_rag::assemble_context(request, &processed_intent, history, Vec::new());

    let registry = orchestration_decision_engine::ToolRegistry::default_registry();
    let plan =
        orchestration_decision_engine::orchestrate_sequence(&processed_intent, &augmented_context, &registry);

    let mut command_action = None;
    let mut tool_result = None;
    for step in &plan.steps {
        if let orchestration_decision_engine::ExecutionPlan::ExecuteTool { tool_name, parameters } = step {
            command_action = Some(tool_name.clone());
            // A `CMD_*` id belongs to the command-action dispatch above, not to Stage 5. It is
            // skipped rather than refused, because a refusal here is narrated to the user as the
            // answer to what they asked. An id in neither vocabulary is still handed over, and
            // still comes back as the error it is.
            if tool_execution_integration::route(tool_name) != tool_execution_integration::Route::CommandAction {
                // The whole result, not `execute_tool`'s narrowed `ToolResult`:
                // that drops `publications`, which is the tool's side effect.
                tool_result = Some(tool_execution_integration::ToolExecutor::default().execute(tool_name, parameters));
            }
        }
    }

    let output =
        core_reasoning_response_llm::generate_response(
            &structured,
            &augmented_context,
            tool_result.as_ref().map(|r| r.as_tool_result()).as_ref(),
        );
    let is_alert = command_action.as_deref() == Some("CMD_BIG_ALARM");
    let publications = tool_result.map(|r| r.publications).unwrap_or_default();

    PipelineTurn { content: output.content, command_action, is_alert, publications }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raw_prompt_drives_all_six_stages_and_a_response_comes_out() {
        let PipelineTurn { content, command_action, is_alert, publications } =
            run_pipeline("operator-1", "studio-a", "what is the weather in the booth", 1_757_000_000_000, Vec::new());
        assert!(publications.is_empty());

        assert_eq!(content, "Yo! Responding to prompt: \"what is the weather in the booth\"");
        assert_eq!(command_action, None);
        assert!(!is_alert);
    }

    #[test]
    fn free_text_alarm_language_resolves_to_the_big_alarm_command_id() {
        let PipelineTurn { command_action, is_alert, .. } =
            run_pipeline("operator-1", "studio-a", "there is a fire in the booth", 1_757_000_000_000, Vec::new());

        assert_eq!(command_action, Some("CMD_BIG_ALARM".to_string()));
        assert!(is_alert);
    }

    #[test]
    fn a_rack_command_reaches_stage_five_and_comes_back_as_a_publication() {
        let PipelineTurn { command_action, publications, content, .. } =
            run_pipeline("operator-1", "studio-a", "mute Rack-12 please", 1_757_000_000_000, Vec::new());
        assert_eq!(command_action.as_deref(), Some("cepo.command"));
        assert_eq!(publications.len(), 1, "{content}");
        assert_eq!(publications[0].topic, "APK.audio/Cepo/Rack-12/mute/Set");
        assert!(!publications[0].retain, "a command is a live event, never retained");
        assert_eq!(publications[0].payload["unit"], "Rack-12");
    }

    #[test]
    fn a_command_action_step_never_narrates_a_plumbing_failure() {
        let content =
            run_pipeline("operator-1", "studio-a", "there is a fire in the booth", 1_757_000_000_000, Vec::new()).content;
        assert!(!content.contains("unknown tool"), "{content}");
    }
}
