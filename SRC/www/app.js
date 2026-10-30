let ws;
const wsUrl = `ws://${location.hostname || 'localhost'}:${location.port || '8150'}`;

function connect() {
    ws = new WebSocket(wsUrl);

    ws.onopen = () => {
        const ind = document.getElementById('conn-indicator');
        ind.innerText = 'Connected';
        ind.className = 'badge online';
        document.getElementById('status-summary').innerText = `Active WebSocket stream connected to ${wsUrl}`;
        addLog('sys', `Connected to APK:Yo WebSocket server at ${wsUrl}`);
    };

    ws.onmessage = (event) => {
        try {
            const data = JSON.parse(event.data);
            handleIncomingPayload(data, event.data);
        } catch(e) {
            addLog('in', `[RAW] ${event.data}`);
        }
    };

    ws.onclose = () => {
        const ind = document.getElementById('conn-indicator');
        ind.innerText = 'Disconnected';
        ind.className = 'badge disconnected';
        document.getElementById('status-summary').innerText = 'Connection lost. Reconnecting in 3s...';
        setTimeout(connect, 3000);
    };

    ws.onerror = () => {
        addLog('alarm', 'WebSocket connection error');
    };
}

function addLog(type, text) {
    const box = document.getElementById('log-box');
    const entry = document.createElement('div');
    const now = new Date().toTimeString().split(' ')[0];
    entry.className = `log-entry ${type}`;
    entry.innerHTML = `<span class="time">[${now}]</span><span>${escapeHtml(text)}</span>`;
    box.appendChild(entry);
    box.scrollTop = box.scrollHeight;
}

function escapeHtml(str) {
    return str.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function clearLogs() {
    document.getElementById('log-box').innerHTML = '';
}

function sendTurn() {
    const room = document.getElementById('input-room').value;
    const sender = document.getElementById('input-sender').value;
    const text = document.getElementById('input-text').value.trim();
    if (!text) return;

    const payload = {
        room: room,
        sender: sender,
        message: text
    };

    ws.send(JSON.stringify(payload));
    addLog('out', `[SENT -> ${room}] ${sender}: ${text}`);

    updatePipelineInspector(room, sender, text);
}

function quickCommand(txt) {
    document.getElementById('input-text').value = txt;
    sendTurn();
}

function triggerAlarm() {
    document.getElementById('input-text').value = 'there is a fire in the booth';
    sendTurn();
}

function triggerEcho() {
    document.getElementById('input-text').value = 'yo';
    sendTurn();
}

let micPermState = 'unknown';

function checkMicPermissions() {
    if (navigator.permissions && navigator.permissions.query) {
        navigator.permissions.query({ name: 'microphone' }).then(result => {
            micPermState = result.state;
            updateMicBadge(result.state);
            result.onchange = () => {
                micPermState = result.state;
                updateMicBadge(result.state);
            };
        }).catch(() => {
            updateMicBadge('unknown');
        });
    } else {
        updateMicBadge('unknown');
    }
}

function updateMicBadge(state, customError) {
    const banner = document.getElementById('mic-perm-banner');
    const badge = document.getElementById('mic-perm-badge');
    const help = document.getElementById('mic-perm-help');
    if (!badge || !banner || !help) return;

    banner.style.display = 'flex';

    if (state === 'granted') {
        badge.className = 'badge online';
        badge.innerText = '🟢 Mic Status: Granted';
        help.className = 'mic-perm-help';
        help.innerText = 'System microphone permission is active and ready.';
    } else if (state === 'denied') {
        badge.className = 'badge disconnected';
        badge.innerText = '🔴 Mic Status: Denied / Blocked';
        help.className = 'mic-perm-help error';
        help.innerHTML = `⚠️ <b>Microphone Access Blocked</b><br>` +
            `1. Click the lock icon 🔒 or site controls in your address bar (e.g. <code>http://localhost:8150</code>).<br>` +
            `2. Toggle Microphone to <b>Allow</b>.<br>` +
            `3. Click the <b>🔄 Re-Request Mic Permission</b> button above.`;
    } else if (state === 'not_found') {
        badge.className = 'badge disconnected';
        badge.innerText = '⚠️ Mic Status: No Hardware Found';
        help.className = 'mic-perm-help error';
        help.innerText = 'No physical microphone hardware detected on system. Please connect an audio input device.';
    } else {
        badge.className = 'badge';
        badge.innerText = '🟡 Mic Status: Permission Required';
        help.className = 'mic-perm-help';
        help.innerText = 'Click "🎙️ Voice Capture" or "🔄 Re-Request Mic Permission" to trigger browser permission dialog.';
    }
}

function reRequestMicPermission() {
    addLog('sys', '🔄 Triggering browser system microphone permission request...');
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
        addLog('alarm', 'Microphone access is not supported by this browser.');
        updateMicBadge('denied');
        return;
    }

    navigator.mediaDevices.getUserMedia({ audio: true })
        .then(stream => {
            addLog('sys', '🟢 System Microphone Access Granted!');
            micPermState = 'granted';
            updateMicBadge('granted');
            stream.getTracks().forEach(track => track.stop());
        })
        .catch(err => {
            addLog('alarm', `System Microphone Access Refused: [${err.name}] ${err.message}`);
            if (err.name === 'NotFoundError' || err.name === 'DevicesNotFoundError') {
                updateMicBadge('not_found');
            } else {
                micPermState = 'denied';
                updateMicBadge('denied', err.message);
            }
        });
}

function triggerVoiceCapture() {
    const btn = document.getElementById('btn-mic');
    
    if (micPermState === 'denied') {
        addLog('alarm', '⚠️ Cannot start voice capture: Microphone access is denied. Click "🔄 Re-Request Mic Permission".');
        updateMicBadge('denied');
        return;
    }

    if ('SpeechRecognition' in window || 'webkitSpeechRecognition' in window) {
        const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition;
        const recognition = new SpeechRecognition();
        recognition.continuous = false;
        recognition.interimResults = false;
        recognition.lang = 'en-US';

        recognition.onstart = () => {
            addLog('sys', '🎙️ System Microphone Activated. Speak your command now!');
            if (btn) btn.innerText = '🔴 Listening...';
            updateMicBadge('granted');
        };

        recognition.onresult = (event) => {
            const transcript = event.results[0][0].transcript;
            addLog('sys', `🎙️ Live Microphone STT Captured: "${transcript}"`);
            document.getElementById('input-text').value = transcript;
            sendTurn();
        };

        recognition.onerror = (event) => {
            addLog('alarm', `Microphone recognition error: ${event.error}`);
            if (btn) btn.innerText = '🎙️ Voice Capture (STT)';
            if (event.error === 'not-allowed' || event.error === 'service-not-allowed') {
                micPermState = 'denied';
                updateMicBadge('denied');
            }
            fallbackMediaRecorderMic();
        };

        recognition.onend = () => {
            if (btn) btn.innerText = '🎙️ Voice Capture (STT)';
        };

        try {
            recognition.start();
        } catch (e) {
            fallbackMediaRecorderMic();
        }
    } else {
        fallbackMediaRecorderMic();
    }
}

function fallbackMediaRecorderMic() {
    const btn = document.getElementById('btn-mic');
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
        addLog('alarm', 'Microphone access is not supported by this browser.');
        updateMicBadge('denied');
        return;
    }

    navigator.mediaDevices.getUserMedia({ audio: true })
        .then(stream => {
            addLog('sys', '🎙️ System Microphone Access Granted. Recording audio buffer...');
            if (btn) btn.innerText = '🔴 Recording Audio...';
            micPermState = 'granted';
            updateMicBadge('granted');
            
            const mediaRecorder = new MediaRecorder(stream);
            const chunks = [];
            
            mediaRecorder.ondataavailable = e => chunks.push(e.data);
            mediaRecorder.onstop = () => {
                const blob = new Blob(chunks, { type: 'audio/wav' });
                const reader = new FileReader();
                reader.onloadend = () => {
                    const base64 = reader.result.split(',')[1];
                    const payload = {
                        room: document.getElementById('input-room').value || "Global",
                        sender: document.getElementById('input-sender').value || "VoiceMic",
                        audio_pcm_base64: base64
                    };
                    ws.send(JSON.stringify(payload));
                    addLog('out', `[SENT -> VoiceCapture] Live System Microphone Audio Buffer Dispatched`);
                    if (btn) btn.innerText = '🎙️ Voice Capture (STT)';
                };
                reader.readAsDataURL(blob);
                stream.getTracks().forEach(track => track.stop());
            };

            mediaRecorder.start();
            setTimeout(() => mediaRecorder.stop(), 3000);
        })
        .catch(err => {
            addLog('alarm', `System Microphone Access Refused: [${err.name}] ${err.message}`);
            if (btn) btn.innerText = '🎙️ Voice Capture (STT)';
            if (err.name === 'NotFoundError' || err.name === 'DevicesNotFoundError') {
                updateMicBadge('not_found');
            } else {
                micPermState = 'denied';
                updateMicBadge('denied', err.message);
            }
        });
}


function synthesizeTestSpeech() {
    const txt = document.getElementById('tts-text-input').value.trim();
    if (!txt) return;
    document.getElementById('input-text').value = txt;
    sendTurn();
}

function handleIncomingPayload(data, rawText) {
    if (data.kind === 'said') {
        const fromName = data.from ? data.from.name : 'YO';
        const text = data.text || '';
        const isAlarm = text.includes('BIG ALARM') || text.includes('fire') || text.includes('siren');
        
        addLog(isAlarm ? 'alarm' : 'in', `[RECEIVED <- ${fromName}] ${text}`);
        
        document.getElementById('stg-050-detail').innerText = `Reply: "${text}"`;
        document.getElementById('stg-100-detail').innerText = `Dispatched to Global Chat MQTT & WS stream`;

        playSynthesizedAudio(data.audio_pcm_base64 || data.pcm, text);
    } else {
        addLog('in', `[JSON] ${rawText}`);
    }
}

let lastSpokenText = '';

function populateVoiceList() {
    if (!('speechSynthesis' in window)) return;
    const voiceSelect = document.getElementById('voice-select');
    if (!voiceSelect) return;
    
    const voices = window.speechSynthesis.getVoices();
    if (!voices || voices.length === 0) return;
    
    const currentSelection = voiceSelect.value;
    voiceSelect.innerHTML = '';
    
    voices.forEach((voice, index) => {
        const option = document.createElement('option');
        option.textContent = `${voice.name} (${voice.lang})`;
        option.value = index;
        if (voice.default || voice.lang.startsWith('en')) {
            if (currentSelection === '') {
                option.selected = true;
            }
        }
        voiceSelect.appendChild(option);
    });

    if (currentSelection !== '' && voices[currentSelection]) {
        voiceSelect.value = currentSelection;
    }

    if (!voiceSelect.dataset.hasListener) {
        voiceSelect.dataset.hasListener = 'true';
        voiceSelect.onchange = () => {
            const selectedVoiceName = voiceSelect.options[voiceSelect.selectedIndex] ? voiceSelect.options[voiceSelect.selectedIndex].text : '';
            addLog('sys', `🔊 Synthesizer Voice switched to: "${selectedVoiceName}"`);
            const fallbackText = document.getElementById('tts-text-input') ? document.getElementById('tts-text-input').value.trim() : '';
            const textToSpeak = lastSpokenText || fallbackText;
            if (textToSpeak) {
                speakWebSpeech(textToSpeak);
            }
        };
    }
}

if ('speechSynthesis' in window) {
    window.speechSynthesis.onvoiceschanged = populateVoiceList;
}

function speakWebSpeech(text) {
    if (!('speechSynthesis' in window) || !text) return;
    lastSpokenText = text;
    window.speechSynthesis.cancel();

    const cleanText = text.replace(/[\r\n]+/g, '. ').trim();
    if (!cleanText) return;

    const utterance = new SpeechSynthesisUtterance(cleanText);
    utterance.rate = 1.0;
    utterance.pitch = 1.0;

    const voiceSelect = document.getElementById('voice-select');
    const voices = window.speechSynthesis.getVoices();
    if (voiceSelect && voiceSelect.value !== '' && voices[voiceSelect.value]) {
        utterance.voice = voices[voiceSelect.value];
    } else {
        const pref = voices.find(v => v.lang.startsWith('en'));
        if (pref) utterance.voice = pref;
    }

    window.speechSynthesis.speak(utterance);
}

function playSynthesizedAudio(base64Pcm, text) {
    if (text) {
        speakWebSpeech(text);
    }
}

function updatePipelineInspector(room, sender, text) {
    document.getElementById('stg-000-detail').innerText = `Scope: ${room} | User: ${sender} | Text: "${text}"`;
    
    const lower = text.toLowerCase();
    const isAlarm = lower.includes('fire') || lower.includes('alarm');
    const isAudio = lower.includes('meter') || lower.includes('scope') || lower.includes('fader');
    
    let intent = 'general_query';
    if (isAlarm) intent = 'alarm';
    else if (isAudio) intent = 'audio_control';
    else if (lower.startsWith('yo')) intent = 'greeting';

    document.getElementById('stg-010-detail').innerText = `Intent: "${intent}" | Clean Text: "${text}"`;
    document.getElementById('stg-020-detail').innerText = `History window: 5 turns | Context grounded`;
    document.getElementById('stg-030-detail').innerText = `Planned steps: ExecuteTool -> GenerateResponse`;
    document.getElementById('stg-040-detail').innerText = isAlarm ? `Action: CMD_BIG_ALARM` : `Action: Standard Response`;
}

window.onload = () => {
    connect();
    checkMicPermissions();
    populateVoiceList();
};
