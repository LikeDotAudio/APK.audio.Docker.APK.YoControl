let ws;
const wsUrl = `ws://${location.hostname || 'localhost'}:${location.port || '8080'}`;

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

function triggerVoiceCapture() {
    const btn = document.getElementById('btn-mic');
    
    if ('SpeechRecognition' in window || 'webkitSpeechRecognition' in window) {
        const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition;
        const recognition = new SpeechRecognition();
        recognition.continuous = false;
        recognition.interimResults = false;
        recognition.lang = 'en-US';

        recognition.onstart = () => {
            addLog('sys', '🎙️ System Microphone Activated. Speak your command now!');
            if (btn) btn.innerText = '🔴 Listening...';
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
        return;
    }

    navigator.mediaDevices.getUserMedia({ audio: true })
        .then(stream => {
            addLog('sys', '🎙️ System Microphone Access Granted. Recording audio buffer...');
            if (btn) btn.innerText = '🔴 Recording Audio...';
            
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
            addLog('alarm', `System Microphone Access Refused: ${err.message}`);
            if (btn) btn.innerText = '🎙️ Voice Capture (STT)';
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

function populateVoiceList() {
    if (!('speechSynthesis' in window)) return;
    const voiceSelect = document.getElementById('voice-select');
    if (!voiceSelect) return;
    
    const voices = window.speechSynthesis.getVoices();
    if (!voices || voices.length === 0) return;
    voiceSelect.innerHTML = '';
    
    voices.forEach((voice, index) => {
        const option = document.createElement('option');
        option.textContent = `${voice.name} (${voice.lang})`;
        option.value = index;
        if (voice.default || voice.lang.startsWith('en')) {
            option.selected = true;
        }
        voiceSelect.appendChild(option);
    });
}

if ('speechSynthesis' in window) {
    window.speechSynthesis.onvoiceschanged = populateVoiceList;
}

function speakWebSpeech(text) {
    if (!('speechSynthesis' in window) || !text) return;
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

window.onload = connect;
