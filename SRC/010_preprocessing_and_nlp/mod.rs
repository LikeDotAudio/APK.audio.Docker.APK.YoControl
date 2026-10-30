//! Stage 2 of the APK:Yo pipeline — Preprocessing & Natural Language Processing.
//!
//! Owns: turning the `UserRequest` Stage 1 hands over into a `ProcessedIntent` —
//! normalized text, a token stream, PII redacted out of the payload, one intent
//! class, and whatever named entities the sentence actually carries.
//!
//! Must not: reach the network, load a model, or take a dependency. Every rule
//! here is deterministic and hand-rolled on purpose — `Cargo.toml` carries no
//! `regex`, the container builds offline, and Stage 2 must never be the reason a
//! chat message cannot be classified.
//!
//! Constraints that are not obvious:
//!   * `ProcessedIntent.intent` is a CONTRACT. Stage 4 (`orchestrate_task`) keys
//!     its tool registry on this exact string, so a class may be ADDED but the
//!     five names below must not be renamed without moving that registry too.
//!   * Redaction runs BEFORE `clean_text` is published, so every later stage —
//!     RAG embeddings, the LLM prompt, the transcript — sees the masked text and
//!     only the masked text. It is BEST EFFORT over the kinds in
//!     `DEFAULT_REDACTIONS` and NOT a PII boundary: a personal name, a street
//!     address or a sentence about somebody's health carries straight through.
//!     The README states the ruling; do not widen this claim without widening
//!     the code and `nlp_fixtures.json` together.
//!   * Entity values never come out of a `[REDACTED:*]` placeholder; masking a
//!     field must not smuggle it back as an entity.
//!   * Intent matching is WHOLE-TOKEN. Substring matching classified "What is
//!     this fader doing?" as a greeting (`hi` inside `this`) and demoted an SOS
//!     to a greeting whenever it opened with "Yo".

use crate::user_interface_input::UserRequest;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The five intent classes. Stage 4's tool registry is keyed on these strings.
pub const INTENT_ALARM: &str = "alarm";
pub const INTENT_AUDIO_CONTROL: &str = "audio_control";
pub const INTENT_SYSTEM_STATUS: &str = "system_status";
pub const INTENT_GREETING: &str = "greeting";
pub const INTENT_GENERAL_QUERY: &str = "general_query";

/// Ordered most urgent first: an SOS that opens with "Yo" is an alarm.
const ALARM_WORDS: &[&str] = &[
    "sos", "alarm", "alert", "emergency", "evacuate", "mayday", "fire", "panic",
];
const AUDIO_WORDS: &[&str] = &[
    "audio", "fader", "gain", "mute", "unmute", "volume", "trim", "pan", "solo",
    "level", "db", "eq", "crosspoint", "monitor", "hz", "khz",
];
/// The audio words that NAME A CONTROL — what a rack unit is told to move.
/// A subset of `AUDIO_WORDS`: `audio`, `db`, `hz` and the like say the sentence
/// is about sound without saying which control. The first one said is the
/// `control` entity, which Stage 4 hands to Stage 5's `cepo.command` as its
/// `command` (LOOSE-control-yocontrol-apkyo-is-not).
const CONTROL_WORDS: &[&str] = &[
    "fader", "gain", "mute", "unmute", "volume", "trim", "pan", "solo", "level", "eq",
];
const STATUS_WORDS: &[&str] = &[
    "status", "health", "online", "offline", "uptime", "state", "report",
    "diagnostics", "heartbeat",
];
const GREETING_WORDS: &[&str] = &["yo", "hi", "hey", "hello", "howdy", "greetings"];

/// Words that name a place and want the word after them carried along.
const PLACE_WORDS: &[&str] = &["studio", "room", "rack", "booth", "bay", "control"];

/// The placeholder prefix. Nothing carrying it may become an entity value.
const REDACTED_PREFIX: &str = "REDACTED";

/// Every kind `redact_pii` knows how to mask, and the policy it applies when
/// the caller does not name one. A caller that needs a kind left alone — a
/// dispatch room that must keep the phone number — calls `redact_pii_with` with
/// a narrower slice.
pub const DEFAULT_REDACTIONS: &[&str] = &[
    "ACCOUNT", "CREDENTIAL", "EMAIL", "IP", "MAC", "PHONE", "POSTAL", "SECRET",
];

/// A credential a person states in prose has no shape at all: `hunter2` is
/// seven characters. What is recognizable is the word in front of it.
const CREDENTIAL_WORDS: &[&str] = &[
    "password", "passwd", "passphrase", "pwd", "token", "secret", "apikey",
    "credential", "credentials", "pin", "key",
];
const CREDENTIAL_LINKS: &[&str] = &["is", "was", "=", ":"];

/// Canadian postal codes never use these letters; excluding them keeps a three
/// character device label from being read as half a postal code.
const POSTAL_EXCLUDED: &[char] = &['D', 'F', 'I', 'O', 'Q', 'U'];
const POSTAL_EXCLUDED_FIRST: &[char] = &['W', 'Z'];

/// Stage 2's output, and a THREE-FIELD CONTRACT. Stages 3 and 4 construct this
/// struct literally in their own tests, so a field added here is a compile
/// error in two other stages' files. The token stream and the redaction record
/// therefore live on `NlpAnalysis` beside it rather than inside it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessedIntent {
    pub intent: String,
    pub entities: HashMap<String, String>,
    pub clean_text: String,
}

/// Everything Stage 2 learned, for callers that want the working and not just
/// the answer. Diagnostic: nothing downstream is required to read it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NlpAnalysis {
    pub processed: ProcessedIntent,
    /// Lower-cased token stream taken off `clean_text`.
    pub tokens: Vec<String>,
    /// Sorted, de-duplicated kinds of PII that were masked out.
    pub redactions: Vec<String>,
}

/// Normalize → redact → tokenize → classify → extract. In that order: every
/// later step reads the redacted text, never the raw content.
pub fn analyze(request_object: &UserRequest) -> NlpAnalysis {
    let normalized = normalize(&request_object.content);
    let (clean_text, redactions) = redact_pii(&normalized);
    let tokens = tokenize(&clean_text);
    let intent = predict_intent(&tokens);
    let entities = extract_entities(&clean_text, &tokens);

    NlpAnalysis {
        processed: ProcessedIntent {
            intent,
            entities,
            clean_text,
        },
        tokens,
        redactions,
    }
}

/// The pipeline entry point Stage 3 and Stage 4 call.
pub fn process_nlp(request_object: &UserRequest) -> ProcessedIntent {
    analyze(request_object).processed
}

// ---------------------------------------------------------------------------
// 1. Normalization & tokenization
// ---------------------------------------------------------------------------

/// Control characters become spaces, whitespace runs collapse to one space,
/// ends are trimmed. Case is preserved — device ids and room names need it.
pub fn normalize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut pending_space = false;
    for ch in raw.chars() {
        let is_gap = ch.is_whitespace() || ch.is_control();
        if is_gap {
            pending_space = !out.is_empty();
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(ch);
        }
    }
    out
}

/// A token char is alphanumeric or one of the separators that carry meaning in
/// this domain: `+3db`, `14:30`, `TouchPanel-1`, `50%`, `feed/1`, `#4`.
fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '+' | '-' | '.' | '_' | ':' | '/' | '#' | '%')
}

/// Lower-cased token stream. Sentence punctuation is dropped; a trailing `.` or
/// `:` left on the end of a token is sentence punctuation too.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if is_token_char(ch) {
            current.push(ch);
        } else if !current.is_empty() {
            push_token(&mut tokens, &current);
            current.clear();
        }
    }
    if !current.is_empty() {
        push_token(&mut tokens, &current);
    }
    tokens
}

fn push_token(tokens: &mut Vec<String>, raw: &str) {
    let trimmed = raw.trim_end_matches(['.', ':']).trim_start_matches('.');
    if !trimmed.is_empty() {
        tokens.push(trimmed.to_lowercase());
    }
}

// ---------------------------------------------------------------------------
// 2. PII & sensitivity masking
// ---------------------------------------------------------------------------

/// Strip the punctuation a word wears in a sentence, so the core can be
/// classified and then put back inside its wrapper.
fn split_affixes(word: &str) -> (&str, &str, &str) {
    let lead_len = word
        .find(|c: char| !matches!(c, '(' | '[' | '{' | '"' | '\'' | '<'))
        .unwrap_or(word.len());
    let (lead, rest) = word.split_at(lead_len);
    let core_len = rest
        .rfind(|c: char| !matches!(c, ')' | ']' | '}' | '"' | '\'' | '>' | ',' | ';' | '!' | '?' | '.'))
        .map(|i| i + rest[i..].chars().next().map_or(1, |c| c.len_utf8()))
        .unwrap_or(0);
    let (core, trail) = rest.split_at(core_len);
    (lead, core, trail)
}

fn is_email(core: &str) -> bool {
    match core.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !domain.contains('@')
        }
        None => false,
    }
}

fn is_mac(core: &str) -> bool {
    let sep = if core.contains(':') { ':' } else { '-' };
    let groups: Vec<&str> = core.split(sep).collect();
    groups.len() == 6
        && groups
            .iter()
            .all(|g| g.len() == 2 && g.chars().all(|c| c.is_ascii_hexdigit()))
}

fn is_ipv4(core: &str) -> bool {
    let groups: Vec<&str> = core.split('.').collect();
    groups.len() == 4
        && groups.iter().all(|g| {
            !g.is_empty()
                && g.len() <= 3
                && g.chars().all(|c| c.is_ascii_digit())
                && g.parse::<u16>().map(|n| n <= 255).unwrap_or(false)
        })
}

/// A long opaque mixed-case-and-digits blob: an API key, a bearer token, a
/// session secret. Short of a vault this is the only signature available.
fn is_secret(core: &str) -> bool {
    core.len() >= 24
        && core
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        && core.chars().any(|c| c.is_ascii_digit())
        && core.chars().any(|c| c.is_ascii_alphabetic())
}

fn is_account_number(core: &str) -> bool {
    core.len() >= 13 && core.chars().all(|c| c.is_ascii_digit())
}

fn is_dial_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '(' | ')' | '+' | '-' | '.')
}

/// A phone number writes its own brackets — `(416)` is not a parenthesised
/// `416` — so the dial pass cannot reuse `split_affixes`, which would strip the
/// opening paren off the area code and hand back an unbalanced replacement.
/// Lead and trail here are only what sits OUTSIDE the dial run.
fn dial_affixes(word: &str) -> (&str, &str, &str) {
    let Some(first) = word.find(is_dial_char) else {
        return (word, "", "");
    };
    let last = word.rfind(is_dial_char).expect("a first implies a last");
    let end = last + word[last..].chars().next().map_or(1, |c| c.len_utf8());
    (&word[..first], &word[first..end], &word[end..])
}

fn is_dial_fragment(core: &str) -> bool {
    !core.is_empty()
        && core.chars().all(is_dial_char)
        && core.chars().any(|c| c.is_ascii_digit())
}

fn looks_like_date(core: &str) -> bool {
    let parts: Vec<&str> = core.split('-').collect();
    parts.len() == 3
        && parts[0].len() == 4
        && parts[1].len() == 2
        && parts[2].len() == 2
        && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()))
}

fn is_postal_letter(c: char, first: bool) -> bool {
    let up = c.to_ascii_uppercase();
    up.is_ascii_uppercase()
        && !POSTAL_EXCLUDED.contains(&up)
        && !(first && POSTAL_EXCLUDED_FIRST.contains(&up))
}

/// `M5H` — the forward sortation area.
fn is_postal_head(core: &str) -> bool {
    let c: Vec<char> = core.chars().collect();
    c.len() == 3 && is_postal_letter(c[0], true) && c[1].is_ascii_digit() && is_postal_letter(c[2], false)
}

/// `1Y2` — the local delivery unit.
fn is_postal_tail(core: &str) -> bool {
    let c: Vec<char> = core.chars().collect();
    c.len() == 3 && c[0].is_ascii_digit() && is_postal_letter(c[1], false) && c[2].is_ascii_digit()
}

/// `M5H1Y2` written closed up.
fn is_postal_code(core: &str) -> bool {
    core.len() == 6 && is_postal_head(&core[..3]) && is_postal_tail(&core[3..])
}

fn placeholder(kind: &str) -> String {
    format!("[{}:{}]", REDACTED_PREFIX, kind)
}

/// Mask what a PERSON writes rather than what a machine does: a credential
/// named in prose, and a postal code split over two words.
///
/// Runs before the shape passes. `the password is hunter2` carries no shape any
/// of them can see — seven characters is not a `SECRET` — so the only signal is
/// the word in front of it. Over-masking is the safe direction here: `the
/// secret is out` loses "out", and that is the trade this pass makes on purpose.
fn prose_pass(words: &[String], kinds: &[&str], note: &mut dyn FnMut(&str)) -> Vec<String> {
    let credentials = kinds.contains(&"CREDENTIAL");
    let postal = kinds.contains(&"POSTAL");
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < words.len() {
        let (lead, core, trail) = split_affixes(&words[i]);
        let anchor = core.trim_end_matches([':', '=']).to_lowercase();
        let mut target: Option<usize> = None;
        if credentials && CREDENTIAL_WORDS.contains(&anchor.as_str()) {
            if core.ends_with(':') || core.ends_with('=') {
                target = Some(i + 1);
            } else if i + 1 < words.len()
                && CREDENTIAL_LINKS.contains(&split_affixes(&words[i + 1]).1.to_lowercase().as_str())
            {
                target = Some(i + 2);
            }
        }
        if let Some(t) = target.filter(|t| *t < words.len()) {
            let (t_lead, t_core, t_trail) = split_affixes(&words[t]);
            if !t_core.is_empty() {
                note("CREDENTIAL");
                out.extend_from_slice(&words[i..t]);
                out.push(format!("{}{}{}", t_lead, placeholder("CREDENTIAL"), t_trail));
                i = t + 1;
                continue;
            }
        }
        if postal {
            if is_postal_code(core) {
                note("POSTAL");
                out.push(format!("{}{}{}", lead, placeholder("POSTAL"), trail));
                i += 1;
                continue;
            }
            if is_postal_head(core) && i + 1 < words.len() {
                let (n_lead, n_core, n_trail) = split_affixes(&words[i + 1]);
                if n_lead.is_empty() && is_postal_tail(n_core) {
                    note("POSTAL");
                    out.push(format!("{}{}{}", lead, placeholder("POSTAL"), n_trail));
                    i += 2;
                    continue;
                }
            }
        }
        out.push(words[i].clone());
        i += 1;
    }
    out
}

/// Mask the kinds in `DEFAULT_REDACTIONS`. Returns the masked text and the
/// sorted set of kinds that were hit.
pub fn redact_pii(text: &str) -> (String, Vec<String>) {
    redact_pii_with(text, DEFAULT_REDACTIONS)
}

/// Mask only the kinds `kinds` names — the policy hook for a caller that needs
/// one left alone, a dispatch room that must keep the phone number.
///
/// BEST EFFORT, not a boundary: what is masked is the eight kinds in
/// `DEFAULT_REDACTIONS` and nothing else. A personal name, a street address or
/// a sentence about somebody's health reaches `clean_text` intact.
///
/// Three passes, and the order is load-bearing: the prose pass first, so `the
/// password is 4111111111111111` is a CREDENTIAL rather than an ACCOUNT; then
/// the word pass for the shapes that are self-contained (an IPv4 is masked
/// before its twelve digits could be read as a phone number); then the dial
/// pass for number sequences that span whitespace — `(416) 555-1234` is three
/// words and one phone number.
pub fn redact_pii_with(text: &str, kinds: &[&str]) -> (String, Vec<String>) {
    let mut hits: Vec<String> = Vec::new();
    let note = |k: &str, hits: &mut Vec<String>| {
        if !hits.iter().any(|e| e == k) {
            hits.push(k.to_string());
        }
    };

    // Pass A — what a person writes: a credential in prose, a split postal code.
    let raw: Vec<String> = text.split(' ').map(|w| w.to_string()).collect();
    let prose = {
        let mut seen: Vec<String> = Vec::new();
        let taken = prose_pass(&raw, kinds, &mut |k: &str| note(k, &mut seen));
        for k in seen {
            note(&k, &mut hits);
        }
        taken
    };

    // Pass B — one word, one shape.
    let mut words: Vec<String> = Vec::new();
    for word in prose.iter().map(|w| w.as_str()) {
        let (lead, core, trail) = split_affixes(word);
        let kind = if is_email(core) {
            Some("EMAIL")
        } else if is_mac(core) {
            Some("MAC")
        } else if is_ipv4(core) {
            Some("IP")
        } else if is_account_number(core) {
            Some("ACCOUNT")
        } else if is_secret(core) {
            Some("SECRET")
        } else {
            None
        };
        match kind.filter(|k| kinds.contains(k)) {
            Some(k) => {
                note(k, &mut hits);
                words.push(format!("{}{}{}", lead, placeholder(k), trail));
            }
            None => words.push(word.to_string()),
        }
    }

    // Pass B — a dial string is 10 to 15 digits spread over up to four words.
    // A date or a clock time is never one, whatever its digit count.
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    let dial = kinds.contains(&"PHONE");
    while i < words.len() {
        let mut taken = 0usize;
        for span in (1..=4usize).rev() {
            if !dial || i + span > words.len() {
                continue;
            }
            let window = &words[i..i + span];
            let cores: Vec<(&str, &str, &str)> = window.iter().map(|w| dial_affixes(w)).collect();
            if !cores.iter().all(|(_, c, _)| is_dial_fragment(c)) {
                continue;
            }
            if cores.iter().any(|(_, c, _)| looks_like_date(c) || c.contains(':')) {
                continue;
            }
            let digits: usize = cores
                .iter()
                .map(|(_, c, _)| c.chars().filter(|c| c.is_ascii_digit()).count())
                .sum();
            if (10..=15).contains(&digits) {
                note("PHONE", &mut hits);
                let lead = cores[0].0;
                let trail = cores[span - 1].2;
                out.push(format!("{}{}{}", lead, placeholder("PHONE"), trail));
                taken = span;
                break;
            }
        }
        if taken == 0 {
            out.push(words[i].clone());
            i += 1;
        } else {
            i += taken;
        }
    }

    hits.sort();
    (out.join(" "), hits)
}

/// The one honest destination for the redaction record: a line naming the kinds
/// that were masked and never a value. `None` when nothing was masked, so a
/// caller can log it unconditionally.
///
/// Nothing wires this up yet — nothing in the running binary calls the pipeline
/// at all. The point is that the record now has somewhere to go.
pub fn redaction_summary(redactions: &[String]) -> Option<String> {
    if redactions.is_empty() {
        return None;
    }
    Some(format!("stage 2 redacted: {}", redactions.join(", ")))
}

// ---------------------------------------------------------------------------
// 3. Intent classification & named entity recognition
// ---------------------------------------------------------------------------

fn any_token_in(tokens: &[String], words: &[&str]) -> bool {
    tokens.iter().any(|t| words.contains(&t.as_str()))
}

/// Whole-token, urgency-ordered. An alarm outranks everything: "Yo! SOS in
/// Studio A" is an alarm that happens to open with a greeting, not a greeting.
pub fn predict_intent(tokens: &[String]) -> String {
    if any_token_in(tokens, ALARM_WORDS) {
        INTENT_ALARM.to_string()
    } else if any_token_in(tokens, AUDIO_WORDS) {
        INTENT_AUDIO_CONTROL.to_string()
    } else if any_token_in(tokens, STATUS_WORDS) {
        INTENT_SYSTEM_STATUS.to_string()
    } else if any_token_in(tokens, GREETING_WORDS) {
        INTENT_GREETING.to_string()
    } else {
        INTENT_GENERAL_QUERY.to_string()
    }
}

/// A number with an optional sign and one optional decimal point.
fn numeric_prefix<'a>(token: &'a str, unit: &str) -> Option<&'a str> {
    let head = token.strip_suffix(unit)?;
    if head.is_empty() {
        return None;
    }
    let body = head.strip_prefix(['+', '-']).unwrap_or(head);
    if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    if !body.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(head)
}

fn is_signed_number(token: &str) -> bool {
    numeric_prefix(token, "").is_some()
}

fn looks_like_time(token: &str) -> bool {
    let parts: Vec<&str> = token.split(':').collect();
    (parts.len() == 2 || parts.len() == 3)
        && (1..=2).contains(&parts[0].len())
        && parts[1..].iter().all(|p| p.len() == 2)
        && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()))
}

/// A device id is `Name-<digits>`: `TouchPanel-1`, `Rack-12`. The head has to
/// carry a letter, which is what keeps `2026-09-07` out.
fn looks_like_device_id(core: &str) -> bool {
    match core.rsplit_once('-') {
        Some((head, tail)) => {
            !head.is_empty()
                && !tail.is_empty()
                && tail.chars().all(|c| c.is_ascii_digit())
                && head.chars().any(|c| c.is_alphabetic())
        }
        None => false,
    }
}

fn is_placeholder(core: &str) -> bool {
    core.starts_with(REDACTED_PREFIX)
}

/// Pull the parameters an operator actually says out loud. First match per key
/// wins; a masked field is never allowed back out as an entity value.
pub fn extract_entities(text: &str, tokens: &[String]) -> HashMap<String, String> {
    let mut entities: HashMap<String, String> = HashMap::new();
    let put = |key: &str, value: String, entities: &mut HashMap<String, String>| {
        if !value.is_empty() && !is_placeholder(&value) {
            entities.entry(key.to_string()).or_insert(value);
        }
    };

    for (index, token) in tokens.iter().enumerate() {
        if looks_like_date(token) {
            put("date", token.clone(), &mut entities);
        }
        if looks_like_time(token) {
            put("time", token.clone(), &mut entities);
        }
        if let Some(value) = numeric_prefix(token, "%") {
            put("percent", value.to_string(), &mut entities);
        }
        if let Some(value) = numeric_prefix(token, "khz") {
            put("frequency_khz", value.to_string(), &mut entities);
        } else if let Some(value) = numeric_prefix(token, "hz") {
            put("frequency_hz", value.to_string(), &mut entities);
        }
        if let Some(value) = numeric_prefix(token, "db") {
            put("gain_db", value.to_string(), &mut entities);
        }
        if CONTROL_WORDS.contains(&token.as_str()) {
            put("control", token.clone(), &mut entities);
        }
        // The spaced forms: `+3 dB`, `channel 12`.
        if let Some(next) = tokens.get(index + 1) {
            if is_signed_number(token) {
                match next.as_str() {
                    "db" => put("gain_db", token.clone(), &mut entities),
                    "khz" => put("frequency_khz", token.clone(), &mut entities),
                    "hz" => put("frequency_hz", token.clone(), &mut entities),
                    _ => {}
                }
            }
            if matches!(token.as_str(), "channel" | "ch" | "fader")
                && next.chars().all(|c| c.is_ascii_digit())
                && !next.is_empty()
            {
                put("channel", next.clone(), &mut entities);
            }
        }
    }

    // Device ids and place names keep their original case, so they come off the
    // words rather than the lower-cased token stream.
    let words: Vec<&str> = text
        .split(' ')
        .map(|w| split_affixes(w).1)
        .filter(|w| !w.is_empty())
        .collect();

    for word in &words {
        if looks_like_device_id(word) {
            put("device_id", word.to_string(), &mut entities);
        }
    }

    for (index, word) in words.iter().enumerate() {
        let lowered = word.to_lowercase();
        let anchored = matches!(lowered.as_str(), "in" | "at");
        let place = PLACE_WORDS.contains(&lowered.as_str());
        if !anchored && !place {
            continue;
        }
        let start = if anchored { index + 1 } else { index };
        let Some(first) = words.get(start) else {
            continue;
        };
        // A place name starts with a letter. `at 14:30` is a time, not a room.
        if !first.chars().next().is_some_and(|c| c.is_alphabetic()) {
            continue;
        }
        // ...and it is not a word this stage already reads as a parameter.
        let candidate = first.to_lowercase();
        if AUDIO_WORDS.contains(&candidate.as_str())
            || STATUS_WORDS.contains(&candidate.as_str())
            || matches!(candidate.as_str(), "channel" | "ch")
        {
            continue;
        }
        let value = if PLACE_WORDS.contains(&first.to_lowercase().as_str()) {
            match words.get(start + 1) {
                Some(second) => format!("{} {}", first, second),
                None => first.to_string(),
            }
        } else if anchored {
            first.to_string()
        } else {
            continue;
        };
        put("location", value, &mut entities);
    }

    entities
}

// ---------------------------------------------------------------------------
// Fixtures. `nlp_fixtures.json` is the table this stage is held to; the
// tests below read it, so a case changed there is a case asserted here.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Fixture {
        text: String,
        clean_text: String,
        intent: String,
        entities: HashMap<String, String>,
        redactions: Vec<String>,
        tokens: Vec<String>,
    }

    fn fixtures() -> Vec<Fixture> {
        serde_json::from_str(include_str!("nlp_fixtures.json")).expect("nlp_fixtures.json parses")
    }

    #[test]
    fn every_fixture_holds() {
        for fixture in fixtures() {
            let request = UserRequest {
                user_id: "test".into(),
                session_id: "test".into(),
                content: fixture.text.clone(),
                timestamp: 0,
            };
            let got = analyze(&request);
            assert_eq!(got.processed.clean_text, fixture.clean_text, "clean_text for {:?}", fixture.text);
            assert_eq!(got.processed.intent, fixture.intent, "intent for {:?}", fixture.text);
            assert_eq!(got.tokens, fixture.tokens, "tokens for {:?}", fixture.text);
            assert_eq!(got.redactions, fixture.redactions, "redactions for {:?}", fixture.text);
            assert_eq!(got.processed.entities, fixture.entities, "entities for {:?}", fixture.text);
        }
    }

    #[test]
    fn substring_matching_no_longer_decides_the_class() {
        // "this" carries "hi"; the old contains() classifier called it a greeting.
        let tokens = tokenize("What is this fader doing?");
        assert_eq!(predict_intent(&tokens), INTENT_AUDIO_CONTROL);
    }

    #[test]
    fn an_sos_that_opens_with_yo_is_still_an_sos() {
        let tokens = tokenize("Yo! SOS in Studio A");
        assert_eq!(predict_intent(&tokens), INTENT_ALARM);
    }

    #[test]
    fn nothing_masked_leaks_back_out_as_an_entity() {
        let (clean, kinds) = redact_pii("ping the box at 192.168.1.10 now");
        assert_eq!(kinds, vec!["IP".to_string()]);
        let entities = extract_entities(&clean, &tokenize(&clean));
        assert!(!entities.values().any(|v| v.contains("REDACTED")), "{:?}", entities);
    }

    #[test]
    fn an_untranscribed_voice_request_is_empty_not_a_panic() {
        // Stage 1's `is_untranscribed_voice()` request carries PCM and no text.
        // Stage 2 is not the place that fails on it.
        let request = UserRequest {
            user_id: "mic-1".into(),
            session_id: "s".into(),
            content: String::new(),
            timestamp: 0,
        };
        let got = analyze(&request);
        assert_eq!(got.processed.clean_text, "");
        assert_eq!(got.processed.intent, INTENT_GENERAL_QUERY);
        assert!(got.tokens.is_empty());
        assert!(got.redactions.is_empty());
        assert!(got.processed.entities.is_empty());
    }

    #[test]
    fn a_narrowed_policy_leaves_the_kind_it_excludes_alone() {
        // The dispatch-room case: keep the phone, mask everything else.
        let keep_phone: Vec<&str> = DEFAULT_REDACTIONS
            .iter()
            .copied()
            .filter(|k| *k != "PHONE")
            .collect();
        let (clean, kinds) =
            redact_pii_with("call 416-555-1234 or mail bob@apk.audio", &keep_phone);
        assert_eq!(kinds, vec!["EMAIL".to_string()]);
        assert!(clean.contains("416-555-1234"), "{clean}");
    }

    #[test]
    fn the_redaction_record_names_kinds_and_never_values() {
        let (_, kinds) = redact_pii("the password is hunter2");
        assert_eq!(
            redaction_summary(&kinds).as_deref(),
            Some("stage 2 redacted: CREDENTIAL")
        );
        assert_eq!(redaction_summary(&[]), None);
    }

    #[test]
    fn normalization_collapses_control_characters() {
        assert_eq!(normalize("  hello\t\tthere\n\nfriend  "), "hello there friend");
    }
}
