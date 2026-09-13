mod chat_engine;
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


use anyhow::{Context, Result};
use chat_engine::YoChatEngine;
use futures_util::{SinkExt, StreamExt};
use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio::time::sleep;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::{error, info};
use voice_hub::VoiceSynthPluginHub;


const GLOBAL_CHAT_TOPIC: &str = "APK.audio/Gui/Chat/Message";
const GLOBAL_CHAT_PRESENCE_PREFIX: &str = "APK.audio/Gui/Chat/Presence/";

/// User identity in Global Chat payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatFromIdentity {
    pub id: String,
    pub name: String,
    pub service: Option<String>,
    pub admin: Option<bool>,
}

/// Incoming Global Chat message object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalChatMessage {
    pub kind: Option<String>,
    #[serde(rename = "clientId")]
    pub client_id: Option<String>,
    pub from: Option<ChatFromIdentity>,
    pub text: Option<String>,
    pub at: Option<u64>,
}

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
    pub ws_port: u16,
    pub active_ws_clients: usize,
    pub uptime_secs: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let mqtt_host = env::var("MQTT_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let mqtt_port: u16 = env::var("MQTT_PORT")
        .unwrap_or_else(|_| "1883".to_string())
        .parse()
        .context("Invalid MQTT_PORT")?;
    let ws_port: u16 = env::var("WS_PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse()
        .context("Invalid WS_PORT")?;
    let client_id = env::var("MQTT_CLIENT_ID").unwrap_or_else(|_| "apk-yo-chat-engine-hub".to_string());

    info!(
        "Starting APK:Yo Chat Engine Container. MQTT: {}:{}, WS Port: {}",
        mqtt_host, mqtt_port, ws_port
    );

    // Track active connected devices & seats on the data bus
    let connected_devices: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
    
    // Register top-level system handlers & Executive Level hardware
    {
        let mut dev = connected_devices.lock().unwrap();
        dev.insert("YO Engine".to_string(), "YO Top-Level Chat Agent".to_string());
        dev.insert("CEPO Rack".to_string(), "CEPO (Executive Level Rack Unit)".to_string());
        dev.insert("MQTT Broker".to_string(), "Top-Level Data Bus Broker".to_string());
    }

    // Initialize embedded YoChatEngine & Voice Synthesis Plugin Hub
    let chat_engine = YoChatEngine::new();
    let voice_hub = VoiceSynthPluginHub::new();

    // Broadcast channel for local WS device-to-device room streaming
    let (ws_tx, _ws_rx) = broadcast::channel::<String>(100);
    let ws_tx = Arc::new(ws_tx);

    // Connect to MQTT Broker
    let mut mqttoptions = MqttOptions::new(&client_id, mqtt_host, mqtt_port);
    mqttoptions.set_keep_alive(Duration::from_secs(15));
    let (mqtt_client, mut eventloop) = AsyncClient::new(mqttoptions, 10);

    // Subscribe to Global Chat, Presence, and Discovery topics
    mqtt_client
        .subscribe(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce)
        .await
        .context("Failed to subscribe to Global Chat topic")?;
    mqtt_client
        .subscribe("APK.audio/Gui/Chat/Presence/+", QoS::AtLeastOnce)
        .await
        .context("Failed to subscribe to presence topic")?;
    mqtt_client
        .subscribe("APK.audio/Discovery/#", QoS::AtLeastOnce)
        .await
        .context("Failed to subscribe to discovery topic")?;
    mqtt_client
        .subscribe("APK.audio/Yo/chat/input/#", QoS::AtLeastOnce)
        .await
        .context("Failed to subscribe to Yo chat topics")?;
    mqtt_client
        .subscribe("APK.audio/Executive/#", QoS::AtLeastOnce)
        .await
        .context("Failed to subscribe to Executive level topics")?;
    mqtt_client
        .subscribe("APK.audio/Yo/voice/capture", QoS::AtLeastOnce)
        .await
        .context("Failed to subscribe to Voice Capture topic")?;
    mqtt_client
        .subscribe("APK.audio/Gui/Chat/SOS/#", QoS::AtLeastOnce)
        .await
        .context("Failed to subscribe to SOS Big Alarm topic")?;

    info!("Subscribed to data bus presence & chat topics.");

    // Announce YO presence in Global Chat room (retained presence)
    let presence_client = mqtt_client.clone();
    let presence_seat = format!("{}{}", GLOBAL_CHAT_PRESENCE_PREFIX, client_id);
    tokio::spawn(async move {
        sleep(Duration::from_millis(500)).await;
        let presence_payload = serde_json::json!({
            "clientId": client_id,
            "id": "YO",
            "name": "YO",
            "service": "Chat Agent",
            "admin": true,
            "state": "here",
            "at": current_time_ms()
        });
        let _ = presence_client
            .publish(&presence_seat, QoS::AtLeastOnce, true, presence_payload.to_string())
            .await;
        info!("Announced YO presence on retained topic '{}'", presence_seat);
    });

    // Spawn WebSocket Server
    let ws_tx_clone = ws_tx.clone();
    let mqtt_client_ws = mqtt_client.clone();
    let engine_ws = chat_engine.clone();
    let voice_hub_ws = voice_hub.clone();

    tokio::spawn(async move {
        let addr = format!("0.0.0.0:{}", ws_port);
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(e) => {
                error!("Failed to bind WebSocket listener on {}: {:?}", addr, e);
                return;
            }
        };
        info!("YO Chat Engine WebSocket server running on ws://{}", addr);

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
                                let (user_msg, engine_reply) = engine.process_message(&room, &sender, &message_text);

                                if let Ok(user_json) = serde_json::to_string(&user_msg) {
                                    let _ = ws_tx_conn.send(user_json);
                                }

                                let audio_pcm_base64 = if engine_reply.command_action.as_deref() == Some("CMD_BIG_ALARM") {
                                    v_hub.generate_big_alarm_siren(5.0).ok().map(|buf| buf.pcm_base64)
                                } else {
                                    v_hub.synthesize_speech(&engine_reply.reply).ok().map(|buf| buf.pcm_base64)
                                };


                                let global_reply = serde_json::json!({
                                    "kind": "said",
                                    "clientId": "apk-yo-chat-engine",
                                    "from": {
                                        "id": "YO",
                                        "name": "YO",
                                        "service": if engine_reply.is_alert { "Big Alarm" } else { "Voice Synth" },
                                        "admin": true
                                    },
                                    "text": engine_reply.reply,
                                    "audio_pcm_base64": audio_pcm_base64,
                                    "command_action": engine_reply.command_action,
                                    "is_alert": engine_reply.is_alert,
                                    "at": current_time_ms()
                                });

                                let global_reply_str = global_reply.to_string();
                                let _ = ws_tx_conn.send(global_reply_str.clone());
                                let _ = mqtt_c.publish(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce, false, global_reply_str).await;
                            }

                        }
                    }
                }
                send_task.abort();
                info!("WS connection closed for {}", peer_addr);
            });
        }
    });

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
                let _ = heartbeat_client
                    .publish("APK.audio/Yo/status", QoS::AtMostOnce, false, payload)
                    .await;
            }
        }
    });

    // MQTT Event Loop: Ingest messages & presence updates
    loop {
        match eventloop.poll().await {
            Ok(notification) => match notification {
                Event::Incoming(Packet::Publish(publish)) => {
                    let topic = publish.topic;
                    let payload_str = String::from_utf8_lossy(&publish.payload);

                    // Track seats/presence
                    if topic.starts_with(GLOBAL_CHAT_PRESENCE_PREFIX) {
                        if payload_str.trim().is_empty() {
                            // seat cleared
                            let seat_key = topic.trim_start_matches(GLOBAL_CHAT_PRESENCE_PREFIX);
                            connected_devices.lock().unwrap().remove(seat_key);
                        } else if let Ok(presence) = serde_json::from_str::<SeatPresence>(&payload_str) {
                            let name = presence.name.unwrap_or_else(|| "Unknown Device".to_string());
                            let service = presence.service.unwrap_or_else(|| "Device".to_string());
                            let key = presence.client_id.unwrap_or_else(|| topic.clone());
                            connected_devices.lock().unwrap().insert(key, format!("{} ({})", name, service));
                        }
                    }
                    // Handle Discovery topics
                    else if topic.starts_with("APK.audio/Discovery/") {
                        let parts: Vec<&str> = topic.split('/').collect();
                        if parts.len() >= 4 {
                            let proto_device = format!("{}:{}", parts[2], parts[3]);
                            connected_devices.lock().unwrap().insert(proto_device.clone(), proto_device);
                        }
                    }
                    // Handle Voice Capture buffers sent to YO for processing
                    else if topic == "APK.audio/Yo/voice/capture" {
                        info!("YO received raw Voice Capture buffer for processing.");
                        let (_user_msg, engine_reply) = chat_engine.process_message("Global", "VoiceCapture", "Voice command capture received");
                        let speech_payload = serde_json::json!({
                            "speaker": "YO",
                            "text": engine_reply.reply,
                            "is_alert": false,
                            "timestamp_ms": current_time_ms()
                        });
                        let _ = mqtt_client
                            .publish("APK.audio/Yo/speech/say", QoS::AtLeastOnce, false, speech_payload.to_string())
                            .await;
                    }
                    // Handle SOS / Big Alarm standing topics
                    else if topic.starts_with("APK.audio/Gui/Chat/SOS/") {
                        info!("YO Big Alarm triggered via SOS topic '{}': {}", topic, payload_str);
                        if let Ok(siren_buf) = voice_hub.generate_big_alarm_siren(5.0) {
                            if let Ok(siren_json) = serde_json::to_string(&siren_buf) {
                                let _ = mqtt_client
                                    .publish("APK.audio/Yo/alarm", QoS::AtLeastOnce, true, siren_json.clone())
                                    .await;
                                let _ = mqtt_client
                                    .publish("APK.audio/Yo/speech/audio", QoS::AtLeastOnce, false, siren_json)
                                    .await;
                            }
                        }
                    }
                    // Handle Global Chat Messages
                    else if topic == GLOBAL_CHAT_TOPIC {
                        if let Ok(global_msg) = serde_json::from_str::<GlobalChatMessage>(&payload_str) {
                            if let Some(ref from) = global_msg.from {
                                if from.id == "YO" || from.name == "YO" {
                                    continue;
                                }

                                if let Some(ref text) = global_msg.text {
                                    info!("Global Chat message from '{}': {}", from.name, text);
                                    let (_user_msg, engine_reply) = chat_engine.process_message("Global", &from.name, text);

                                    // If action is CMD_BIG_ALARM, trigger the Big Alarm siren and publish SOS payload
                                    if engine_reply.command_action.as_deref() == Some("CMD_BIG_ALARM") {
                                        info!("🚨 YO BIG ALARM ACTIVATED BY '{}'", from.name);

                                        // 1. Generate & publish Big Alarm siren audio buffer
                                        if let Ok(siren_buf) = voice_hub.generate_big_alarm_siren(5.0) {
                                            if let Ok(siren_json) = serde_json::to_string(&siren_buf) {
                                                let _ = mqtt_client
                                                    .publish("APK.audio/Yo/alarm", QoS::AtLeastOnce, true, siren_json.clone())
                                                    .await;
                                                let _ = mqtt_client
                                                    .publish("APK.audio/Yo/speech/audio", QoS::AtLeastOnce, false, siren_json)
                                                    .await;
                                            }
                                        }

                                        // 2. Publish retained SOS payload to Global Chat SOS topic
                                        let sos_payload = serde_json::json!({
                                            "caller": from.name,
                                            "level": "BIG_ALARM",
                                            "message": "YO BIG ALARM ACTIVATED ON SYSTEM DATA BUS",
                                            "at": current_time_ms()
                                        });
                                        let _ = mqtt_client
                                            .publish("APK.audio/Gui/Chat/SOS/YO_BIG_ALARM", QoS::AtLeastOnce, true, sos_payload.to_string())
                                            .await;

                                        let reply_payload = serde_json::json!({
                                            "kind": "said",
                                            "clientId": "apk-yo-chat-engine",
                                            "from": {
                                                "id": "YO",
                                                "name": "YO",
                                                "service": "Big Alarm",
                                                "admin": true
                                            },
                                            "text": engine_reply.reply,
                                            "at": current_time_ms()
                                        });

                                        let reply_str = reply_payload.to_string();
                                        let _ = ws_tx.send(reply_str.clone());
                                        let _ = mqtt_client
                                            .publish(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce, false, reply_str)
                                            .await;
                                    }
                                    // If action is CMD_BUS_YO_ECHO, broadcast device echo responses
                                    else if engine_reply.command_action.as_deref() == Some("CMD_BUS_YO_ECHO") {
                                        let devices_snapshot = {
                                            let dev = connected_devices.lock().unwrap();
                                            dev.values().cloned().collect::<Vec<String>>()
                                        };

                                        // 1. Send data bus echo broadcast signal
                                        let echo_signal = serde_json::json!({
                                            "action": "ECHO",
                                            "trigger": "YO",
                                            "sender": from.name,
                                            "at": current_time_ms()
                                        });
                                        let _ = mqtt_client
                                            .publish("APK.audio/Yo/echo", QoS::AtLeastOnce, false, echo_signal.to_string())
                                            .await;

                                        // 2. Publish device echo replies for each connected device
                                        let echo_lines: Vec<String> = devices_snapshot
                                            .iter()
                                            .map(|dev_name| format!("YO - {} is connected", dev_name))
                                            .collect();

                                        let full_echo_reply = format!(
                                            "Yo {}!\n{}",
                                            from.name,
                                            echo_lines.join("\n")
                                        );

                                        let reply_payload = serde_json::json!({
                                            "kind": "said",
                                            "clientId": "apk-yo-chat-engine",
                                            "from": {
                                                "id": "YO",
                                                "name": "YO",
                                                "service": "Chat Agent",
                                                "admin": true
                                            },
                                            "text": full_echo_reply,
                                            "at": current_time_ms()
                                        });

                                        let reply_str = reply_payload.to_string();
                                        let _ = ws_tx.send(reply_str.clone());
                                        let _ = mqtt_client
                                            .publish(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce, false, reply_str)
                                            .await;
                                    } else {
                                        // 1. Synthesize audio buffer via VoiceSynthPluginHub (Yo Plugin Hub)
                                        if let Ok(audio_buf) = voice_hub.synthesize_speech(&engine_reply.reply) {
                                            if let Ok(audio_json) = serde_json::to_string(&audio_buf) {
                                                let _ = mqtt_client
                                                    .publish("APK.audio/Yo/speech/audio", QoS::AtLeastOnce, false, audio_json)
                                                    .await;
                                            }
                                        }

                                        // 2. Publish Voice Synth speech payload for WebSpeech / TTS clients
                                        let speech_payload = serde_json::to_string(&chat_engine::YoSpeechPayload::new(
                                            "YO",
                                            &engine_reply.reply,
                                            engine_reply.is_alert,
                                            current_time_ms(),
                                        )).unwrap_or_default();
                                        let _ = mqtt_client
                                            .publish("APK.audio/Yo/speech/say", QoS::AtLeastOnce, false, speech_payload.clone())
                                            .await;
                                        let _ = mqtt_client
                                            .publish("APK.audio/Yo/announce", QoS::AtLeastOnce, false, speech_payload)
                                            .await;

                                        let reply_payload = serde_json::json!({
                                            "kind": "said",
                                            "clientId": "apk-yo-chat-engine",
                                            "from": {
                                                "id": "YO",
                                                "name": "YO",
                                                "service": "Voice Synth",
                                                "admin": true
                                            },
                                            "text": engine_reply.reply,
                                            "at": current_time_ms()
                                        });

                                        let reply_str = reply_payload.to_string();
                                        let _ = ws_tx.send(reply_str.clone());
                                        let _ = mqtt_client
                                            .publish(GLOBAL_CHAT_TOPIC, QoS::AtLeastOnce, false, reply_str)
                                            .await;
                                    }
                                }
                            }
                        }
                    }
                }
                Event::Incoming(Packet::ConnAck(_)) => {
                    info!("Connected to MQTT broker.");
                }
                _ => {}
            },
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
/// `CMD_CEPO_RACK` and `CMD_DB_QUERY` resolve the same way and this file dispatches neither
/// (`PLAN-1060.01`).
fn run_pipeline(user_id: &str, room: &str, text: &str, now_ms: u64, history: Vec<String>) -> (String, Option<String>, bool) {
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
                tool_result = Some(tool_execution_integration::execute_tool(tool_name, parameters));
            }
        }
    }

    let output =
        core_reasoning_response_llm::generate_response(&structured, &augmented_context, tool_result.as_ref());
    let is_alert = command_action.as_deref() == Some("CMD_BIG_ALARM");

    (output.content, command_action, is_alert)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raw_prompt_drives_all_six_stages_and_a_response_comes_out() {
        let (content, command_action, is_alert) =
            run_pipeline("operator-1", "studio-a", "what is the weather in the booth", 1_757_000_000_000, Vec::new());

        assert_eq!(content, "Yo! Responding to prompt: \"what is the weather in the booth\"");
        assert_eq!(command_action, None);
        assert!(!is_alert);
    }

    #[test]
    fn free_text_alarm_language_resolves_to_the_big_alarm_command_id() {
        let (_, command_action, is_alert) =
            run_pipeline("operator-1", "studio-a", "there is a fire in the booth", 1_757_000_000_000, Vec::new());

        assert_eq!(command_action, Some("CMD_BIG_ALARM".to_string()));
        assert!(is_alert);
    }

    #[test]
    fn a_command_action_step_never_narrates_a_plumbing_failure() {
        let (content, _, _) =
            run_pipeline("operator-1", "studio-a", "there is a fire in the booth", 1_757_000_000_000, Vec::new());
        assert!(!content.contains("unknown tool"), "{content}");
    }
}
