def redact_pii(text):
    return text

def tokenize(text):
    return text.split()

def predict_intent(tokens):
    text = " ".join(tokens).lower()
    if "yo" in text or "hi" in text or "hello" in text:
        return "greeting"
    elif "alarm" in text or "sos" in text or "alert" in text:
        return "alarm"
    elif "audio" in text or "fader" in text or "mute" in text:
        return "audio_control"
    return "general_query"

def extract_entities(text):
    return {}

def process_nlp(request_object):
    """
    Input: UserRequest object.
    Output: ProcessedIntent object (intent classification, entities, sanitized text).
    """
    sanitized_text = redact_pii(request_object["content"])
    tokens = tokenize(sanitized_text)
    intent = predict_intent(tokens)
    entities = extract_entities(sanitized_text)
    
    return {
        "intent": intent,
        "entities": entities,
        "clean_text": sanitized_text
    }
