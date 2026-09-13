//! Web Testing, Logging, and Debug Dashboard for APK:Yo.
//!
//! Serves an interactive HTML5/CSS3/JavaScript SPA over HTTP (http://localhost:8080/)
//! enabling real-time chat testing, voice STT/TTS debugging, stage pipeline inspection,
//! and live MQTT/WebSocket event logging.

/// Generate the full HTML5 Debug Dashboard SPA string
pub fn get_debug_ui_html(ws_port: u16) -> String {
    format!(r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>APK:Yo — Container Test, Log & Debug Dashboard</title>
    <style>
        :root {{
            --bg-color: #0f172a;
            --card-bg: #1e293b;
            --card-border: #334155;
            --accent: #38bdf8;
            --accent-hover: #0284c7;
            --danger: #ef4444;
            --warning: #f59e0b;
            --success: #10b981;
            --text-main: #f8fafc;
            --text-muted: #94a3b8;
            --code-bg: #090d16;
            --font-mono: 'JetBrains Mono', 'Fira Code', 'Courier New', monospace;
        }}

        * {{ box-sizing: border-box; margin: 0; padding: 0; }}
        body {{
            background-color: var(--bg-color);
            color: var(--text-main);
            font-family: system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
            line-height: 1.5;
            padding: 20px;
        }}

        header {{
            display: flex;
            justify-content: space-between;
            align-items: center;
            padding-bottom: 20px;
            border-bottom: 1px solid var(--card-border);
            margin-bottom: 20px;
        }}

        .brand {{
            display: flex;
            align-items: center;
            gap: 12px;
        }}
        .brand h1 {{ font-size: 1.5rem; font-weight: 700; color: var(--accent); }}
        .badge {{
            background: rgba(56, 189, 248, 0.15);
            color: var(--accent);
            padding: 4px 10px;
            border-radius: 9999px;
            font-size: 0.75rem;
            font-weight: 600;
            border: 1px solid rgba(56, 189, 248, 0.3);
        }}
        .badge.online {{ background: rgba(16, 185, 129, 0.15); color: var(--success); border-color: rgba(16, 185, 129, 0.3); }}

        .grid {{
            display: grid;
            grid-template-columns: 1fr 1fr;
            gap: 20px;
        }}

        @media (max-width: 1024px) {{
            .grid {{ grid-template-columns: 1fr; }}
        }}

        .card {{
            background: var(--card-bg);
            border: 1px solid var(--card-border);
            border-radius: 10px;
            padding: 20px;
            display: flex;
            flex-direction: column;
            gap: 16px;
        }}
        .card-header {{
            display: flex;
            justify-content: space-between;
            align-items: center;
            font-size: 1.1rem;
            font-weight: 600;
            color: var(--text-main);
            border-bottom: 1px solid var(--card-border);
            padding-bottom: 10px;
        }}

        .form-group {{
            display: flex;
            flex-direction: column;
            gap: 6px;
        }}
        label {{ font-size: 0.85rem; color: var(--text-muted); font-weight: 500; }}
        input, select, textarea {{
            background: var(--code-bg);
            border: 1px solid var(--card-border);
            border-radius: 6px;
            padding: 10px;
            color: var(--text-main);
            font-size: 0.9rem;
            outline: none;
            transition: border-color 0.2s;
        }}
        input:focus, select:focus, textarea:focus {{
            border-color: var(--accent);
        }}

        .btn-group {{
            display: flex;
            flex-wrap: wrap;
            gap: 10px;
        }}
        button {{
            background: var(--accent);
            color: #000;
            font-weight: 600;
            padding: 10px 16px;
            border: none;
            border-radius: 6px;
            cursor: pointer;
            transition: background 0.2s, transform 0.1s;
            display: inline-flex;
            align-items: center;
            gap: 6px;
            font-size: 0.85rem;
        }}
        button:hover {{ background: var(--accent-hover); color: #fff; }}
        button:active {{ transform: scale(0.98); }}
        button.btn-danger {{ background: var(--danger); color: #fff; }}
        button.btn-danger:hover {{ background: #dc2626; }}
        button.btn-warning {{ background: var(--warning); color: #000; }}
        button.btn-secondary {{ background: #475569; color: #fff; }}
        button.btn-secondary:hover {{ background: #334155; }}

        .log-container {{
            background: var(--code-bg);
            border: 1px solid var(--card-border);
            border-radius: 6px;
            padding: 12px;
            height: 350px;
            overflow-y: auto;
            font-family: var(--font-mono);
            font-size: 0.8rem;
            display: flex;
            flex-direction: column;
            gap: 6px;
        }}
        .log-entry {{
            padding: 4px 8px;
            border-radius: 4px;
            word-break: break-all;
            display: flex;
            gap: 8px;
        }}
        .log-entry .time {{ color: var(--text-muted); flex-shrink: 0; }}
        .log-entry.in {{ background: rgba(56, 189, 248, 0.1); color: #7dd3fc; }}
        .log-entry.out {{ background: rgba(16, 185, 129, 0.1); color: #6ee7b7; }}
        .log-entry.alarm {{ background: rgba(239, 68, 68, 0.15); color: #fca5a5; border-left: 3px solid var(--danger); }}
        .log-entry.sys {{ background: rgba(245, 158, 11, 0.1); color: #fcd34d; }}

        .pipeline-stages {{
            display: flex;
            flex-direction: column;
            gap: 8px;
        }}
        .stage-box {{
            background: var(--code-bg);
            border: 1px solid var(--card-border);
            border-radius: 6px;
            padding: 10px 14px;
            font-size: 0.85rem;
        }}
        .stage-title {{
            font-weight: 700;
            color: var(--accent);
            display: flex;
            justify-content: space-between;
            margin-bottom: 4px;
        }}
        .stage-detail {{ color: var(--text-muted); font-family: var(--font-mono); font-size: 0.75rem; white-space: pre-wrap; }}

        audio {{
            width: 100%;
            height: 40px;
            border-radius: 6px;
            outline: none;
        }}
    </style>
</head>
<body>
    <header>
        <div class="brand">
            <h1>🎙️ APK:Yo</h1>
            <span class="badge online">Container Runtime Online</span>
            <span class="badge">WS: {}</span>
        </div>
        <div id="status-summary" style="font-size:0.85rem; color:var(--text-muted);">
            Connecting to WebSocket room server...
        </div>
    </header>

    <div class="grid">
        <!-- Interactive Test Panel -->
        <div class="card">
            <div class="card-header">
                <span>🎛️ Interactive Turn Tester</span>
                <span id="conn-indicator" class="badge" style="background:#475569; color:#fff;">Disconnected</span>
            </div>

            <div style="display:grid; grid-template-columns:1fr 1fr; gap:10px;">
                <div class="form-group">
                    <label>Target Room Scope</label>
                    <select id="input-room">
                        <option value="Global">Global</option>
                        <option value="studio-a">Studio A</option>
                        <option value="studio-b">Studio B</option>
                        <option value="control-room">Control Room</option>
                    </select>
                </div>
                <div class="form-group">
                    <label>Sender Identity</label>
                    <input type="text" id="input-sender" value="Operator-1">
                </div>
            </div>

            <div class="form-group">
                <label>Input Message / Voice Command Prompt</label>
                <textarea id="input-text" rows="3" placeholder="Type a command (e.g. 'open meter 1', 'read all meters', 'fire in booth')...">Yo read all meters</textarea>
            </div>

            <button id="btn-send" onclick="sendTurn()">🚀 Dispatch Turn to APK:Yo</button>

            <div style="border-top:1px solid var(--card-border); padding-top:12px;">
                <label style="margin-bottom:8px; display:block;">Quick Command Triggers:</label>
                <div class="btn-group">
                    <button class="btn-danger" onclick="triggerAlarm()">🚨 Big Alarm SOS</button>
                    <button class="btn-warning" onclick="triggerVoiceCapture()">🎙️ Voice Capture (STT)</button>
                    <button class="btn-secondary" onclick="triggerEcho()">📻 Bus Echo</button>
                    <button class="btn-secondary" onclick="quickCommand('open meter 1')">📊 Open Meter 1</button>
                    <button class="btn-secondary" onclick="quickCommand('open scope 2')">📈 Open Scope 2</button>
                </div>
            </div>
        </div>

        <!-- Synthesized Audio & Voice Player -->
        <div class="card">
            <div class="card-header">
                <span>🔊 Voice Synthesis & TTS Output Hub</span>
                <span class="badge">ToneWavSynthesizer</span>
            </div>
            <p style="font-size:0.85rem; color:var(--text-muted);">
                Synthesized audio WAV buffers produced by <code>100_outputs</code> (Talkback TTS & Big Alarm Sirens) automatically load and play here:
            </p>
            <audio id="tts-player" controls autoplay></audio>

            <div class="form-group" style="margin-top:10px;">
                <label>Manual TTS Synthesis Test</label>
                <div style="display:flex; gap:10px;">
                    <input type="text" id="tts-text-input" value="Testing APK:Yo built-in WAV voice synthesizer" style="flex:1;">
                    <button onclick="synthesizeTestSpeech()">Synthesize WAV</button>
                </div>
            </div>
        </div>
    </div>

    <!-- 7-Stage Pipeline Telemetry & Debug Logs -->
    <div class="grid" style="margin-top:20px;">
        <!-- 7-Stage Pipeline Inspector -->
        <div class="card">
            <div class="card-header">
                <span>⚙️ 7-Stage Pipeline Inspector</span>
                <span class="badge">Pure Rust</span>
            </div>
            <div class="pipeline-stages">
                <div class="stage-box">
                    <div class="stage-title"><span>Stage 000 — Inputs</span><span id="stg-000-badge">READY</span></div>
                    <div class="stage-detail" id="stg-000-detail">Awaiting ingest turn...</div>
                </div>
                <div class="stage-box">
                    <div class="stage-title"><span>Stage 010 — Preprocessing & NLP</span><span id="stg-010-badge">READY</span></div>
                    <div class="stage-detail" id="stg-010-detail">Awaiting NLP intent classification...</div>
                </div>
                <div class="stage-box">
                    <div class="stage-title"><span>Stage 020 — Context Assembly & RAG</span><span id="stg-020-badge">READY</span></div>
                    <div class="stage-detail" id="stg-020-detail">Awaiting grounded context assembly...</div>
                </div>
                <div class="stage-box">
                    <div class="stage-title"><span>Stage 030 — Orchestration & Decision</span><span id="stg-030-badge">READY</span></div>
                    <div class="stage-detail" id="stg-030-detail">Awaiting sequence plan generation...</div>
                </div>
                <div class="stage-box">
                    <div class="stage-title"><span>Stage 040 — Tool Execution</span><span id="stg-040-badge">READY</span></div>
                    <div class="stage-detail" id="stg-040-detail">Awaiting bench tool dispatch...</div>
                </div>
                <div class="stage-box">
                    <div class="stage-title"><span>Stage 050 — Core Reasoning & LLM</span><span id="stg-050-badge">READY</span></div>
                    <div class="stage-detail" id="stg-050-detail">Awaiting response synthesis...</div>
                </div>
                <div class="stage-box">
                    <div class="stage-title"><span>Stage 100 — Outputs</span><span id="stg-100-badge">READY</span></div>
                    <div class="stage-detail" id="stg-100-detail">Awaiting Global Chat & Audio dispatch...</div>
                </div>
            </div>
        </div>

        <!-- Live Event Stream Log -->
        <div class="card">
            <div class="card-header">
                <span>📋 Live Debug & Event Stream Log</span>
                <button class="btn-secondary" style="padding:4px 8px; font-size:0.75rem;" onclick="clearLogs()">Clear Log</button>
            </div>
            <div class="log-container" id="log-box">
                <div class="log-entry sys">
                    <span class="time">[00:00:00]</span>
                    <span>System initialized. Listening on ws://localhost:{}</span>
                </div>
            </div>
        </div>
    </div>

    <script>
        let ws;
        const port = {};
        const wsUrl = `ws://${{location.hostname || 'localhost'}}:${{port}}`;

        function connect() {{
            ws = new WebSocket(wsUrl);

            ws.onopen = () => {{
                document.getElementById('conn-indicator').innerText = 'Connected';
                document.getElementById('conn-indicator').style.background = 'rgba(16, 185, 129, 0.2)';
                document.getElementById('conn-indicator').style.color = '#10b981';
                document.getElementById('status-summary').innerText = `Active WebSocket stream connected to ${{wsUrl}}`;
                addLog('sys', `Connected to APK:Yo WebSocket server at ${{wsUrl}}`);
            }};

            ws.onmessage = (event) => {{
                try {{
                    const data = JSON.parse(event.data);
                    handleIncomingPayload(data, event.data);
                }} catch(e) {{
                    addLog('in', `[RAW] ${{event.data}}`);
                }}
            }};

            ws.onclose = () => {{
                document.getElementById('conn-indicator').innerText = 'Disconnected';
                document.getElementById('conn-indicator').style.background = '#475569';
                document.getElementById('conn-indicator').style.color = '#fff';
                document.getElementById('status-summary').innerText = 'Connection lost. Reconnecting in 3s...';
                setTimeout(connect, 3000);
            }};

            ws.onerror = (err) => {{
                addLog('alarm', 'WebSocket error encountered');
            }};
        }}

        function addLog(type, text) {{
            const box = document.getElementById('log-box');
            const entry = document.createElement('div');
            const now = new Date().toTimeString().split(' ')[0];
            entry.className = `log-entry ${{type}}`;
            entry.innerHTML = `<span class="time">[${{now}}]</span><span>${{escapeHtml(text)}}</span>`;
            box.appendChild(entry);
            box.scrollTop = box.scrollHeight;
        }}

        function escapeHtml(str) {{
            return str.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
        }}

        function clearLogs() {{
            document.getElementById('log-box').innerHTML = '';
        }}

        function sendTurn() {{
            const room = document.getElementById('input-room').value;
            const sender = document.getElementById('input-sender').value;
            const text = document.getElementById('input-text').value.trim();
            if (!text) return;

            const payload = {{
                room: room,
                sender: sender,
                message: text
            }};

            ws.send(JSON.stringify(payload));
            addLog('out', `[SENT -> ${{room}}] ${{sender}}: ${{text}}`);

            // Update Pipeline Inspector preview
            updatePipelineInspector(room, sender, text);
        }}

        function quickCommand(txt) {{
            document.getElementById('input-text').value = txt;
            sendTurn();
        }}

        function triggerAlarm() {{
            document.getElementById('input-text').value = 'there is a fire in the booth';
            sendTurn();
        }}

        function triggerEcho() {{
            document.getElementById('input-text').value = 'yo';
            sendTurn();
        }}

        function triggerVoiceCapture() {{
            const payload = {{
                room: "Global",
                sender: "VoiceMic",
                audio_pcm_base64: "AAECAwQFBgcICQ=="
            }};
            ws.send(JSON.stringify(payload));
            addLog('out', `[SENT -> VoiceCapture] Raw PCM Buffer Dispatched`);
        }}

        function synthesizeTestSpeech() {{
            const txt = document.getElementById('tts-text-input').value.trim();
            if (!txt) return;
            document.getElementById('input-text').value = txt;
            sendTurn();
        }}

        function handleIncomingPayload(data, rawText) {{
            if (data.kind === 'said') {{
                const fromName = data.from ? data.from.name : 'YO';
                const text = data.text || '';
                const isAlarm = text.includes('BIG ALARM') || text.includes('fire') || text.includes('siren');
                
                addLog(isAlarm ? 'alarm' : 'in', `[RECEIVED <- ${{fromName}}] ${{text}}`);
                
                document.getElementById('stg-050-detail').innerText = `Reply: "${{text}}"`;
                document.getElementById('stg-100-detail').innerText = `Dispatched to Global Chat MQTT & WS stream`;
            }} else {{
                addLog('in', `[JSON] ${{rawText}}`);
            }}
        }}

        function updatePipelineInspector(room, sender, text) {{
            document.getElementById('stg-000-detail').innerText = `Scope: ${{room}} | User: ${{sender}} | Text: "${{text}}"`;
            
            const isAlarm = text.toLowerCase().includes('fire') || text.toLowerCase().includes('alarm');
            const isAudio = text.toLowerCase().includes('meter') || text.toLowerCase().includes('scope') || text.toLowerCase().includes('fader');
            
            let intent = 'general_query';
            if (isAlarm) intent = 'alarm';
            else if (isAudio) intent = 'audio_control';
            else if (text.toLowerCase().startsWith('yo')) intent = 'greeting';

            document.getElementById('stg-010-detail').innerText = `Intent: "${{intent}}" | Clean Text: "${{text}}"`;
            document.getElementById('stg-020-detail').innerText = `History window: 5 turns | Context grounded`;
            document.getElementById('stg-030-detail').innerText = `Planned steps: ExecuteTool -> GenerateResponse`;
            document.getElementById('stg-040-detail').innerText = isAlarm ? `Action: CMD_BIG_ALARM` : `Action: Standard Response`;
        }}

        window.onload = connect;
    </script>
</body>
</html>
"#, ws_port, ws_port, ws_port)
}
