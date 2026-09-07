import time

def get_current_time():
    return int(time.time() * 1000)

def handle_user_input(raw_payload):
    """
    Input: Raw client payload (JSON, audio stream, metadata).
    Output: Standardized UserRequest object.
    """
    user_id = raw_payload.get("user_id", "guest")
    raw_text = raw_payload.get("text", "")
    session_id = raw_payload.get("session_id", "default")
    
    request_object = {
        "user_id": user_id,
        "session_id": session_id,
        "content": raw_text.strip(),
        "timestamp": raw_payload.get("timestamp", get_current_time())
    }
    return request_object
