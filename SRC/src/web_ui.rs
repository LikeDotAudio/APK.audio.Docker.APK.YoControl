//! Web Testing, Logging, and Debug Dashboard for APK:Yo.
//!
//! Serves the interactive HTML5/CSS3/JavaScript SPA over HTTP (http://localhost:8150/)
//! enabling real-time chat testing, voice STT/TTS debugging, stage pipeline inspection,
//! and live MQTT/WebSocket event logging inside Docker.

pub fn get_index_html() -> &'static str {
    include_str!("../www/index.html")
}

pub fn get_style_css() -> &'static str {
    include_str!("../www/style.css")
}

pub fn get_app_js() -> &'static str {
    include_str!("../www/app.js")
}
