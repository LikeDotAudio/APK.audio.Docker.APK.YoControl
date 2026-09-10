//! Stage 3 — Context Assembly & Information Retrieval (RAG) for `APK:Yo`.
//!
//! Owns everything the reasoning stages are allowed to know that the user did not just say:
//! the conversation history, the live roster of seats on the bus, and the knowledge-base
//! chunks that match the Stage 2 intent. Input is a Stage 1 `UserRequest` plus a Stage 2
//! `ProcessedIntent`; output is an `AssembledContextStack`.
//!
//! Constraints this module must hold:
//! - **`AugmentedContext` is frozen at two fields.** Stages 4 and 6 import it by name and
//!   Stage 4's tests build it as a struct literal, so a seventh field here is a compile error
//!   over there. The rich shape is `AssembledContextStack`; `flatten()` narrows it back down.
//! - **This stage performs no I/O.** It opens no MQTT connection and reads no file. `src/main.rs`
//!   owns the client and the seat map it fills from `APK.audio/Gui/Chat/Presence/+`; the roster
//!   arrives here as a borrowed snapshot of that map. History arrives the same way, already
//!   rendered — see below.
//! - **One history turn is `"sender: text"`, oldest first, and this stage does not render it.**
//!   `history: Vec<String>` is a contract with Stage 6, which builds the prompt from these
//!   strings, so the form is declared once and adapted once: `chat_engine::render_history_turn`
//!   turns a `ChatMessage` into the line, and `YoChatEngine::recent_history` hands over the last
//!   `HISTORY_TURNS_FOR_PROMPT` of them. It is capped at five, not at the hundred a room keeps,
//!   because an unbounded history pushes the retrieved chunks out of the prompt. YO's own turns
//!   need no role marker — the engine records them under the sender `YO`, so they read as
//!   `"YO: …"` already. PLAN-953.01.
//! - **Upstream objects are built through their own stages**, never as struct literals —
//!   Stage 1's `handle_user_input` and Stage 2's `process_nlp`. Both structs grew fields
//!   while this stage was being written; a literal here fails on somebody else's addition.
//! - **Retrieval is lexical and deterministic**, not embedded. Ties break on chunk id so the
//!   same query returns the same order every run — a ranking that reshuffles is untestable.
//! - Zero-scoring chunks are dropped rather than padded to `top_k`. Handing the LLM an
//!   unrelated chunk to fill a quota is how a grounded answer becomes a confident wrong one.

use crate::preprocessing_nlp::ProcessedIntent;
use crate::user_interface_input::UserRequest;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The two-field view Stages 4 and 6 consume. Do not extend it — see the module header.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AugmentedContext {
    pub history: Vec<String>,
    pub knowledge_snippets: Vec<String>,
}

/// One addressable chunk of the knowledge base.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnowledgeChunk {
    /// Stable id. Also the tie-break for equal scores, so it must be unique in a base.
    pub id: String,
    /// Short subject line, weighted above the body during retrieval.
    pub topic: String,
    /// The text handed to the model.
    pub text: String,
    /// Retrieval keys — Stage 2 intents and entity values, weighted above the topic.
    pub tags: Vec<String>,
}

/// A chunk that survived retrieval, carrying the score that got it there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetrievedChunk {
    pub chunk: KnowledgeChunk,
    pub score: f32,
}

/// One seat on the bus, projected into context.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RosterEntry {
    /// The presence key — a `clientId` off `APK.audio/Gui/Chat/Presence/+`, or a
    /// `protocol:device` pair off `APK.audio/Discovery/`.
    pub seat: String,
    /// What that seat announced itself as, e.g. `"Kad (Schematic Editor)"`.
    pub description: String,
}

/// The grounded stack Stage 3 produces: who is asking, what they meant, who is on the bus,
/// what was said before, and what the knowledge base had to say about it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssembledContextStack {
    pub user_id: String,
    pub session_id: String,
    /// The Stage 2 intent this stack was retrieved for.
    pub intent: String,
    /// The terms retrieval actually ran on, kept so a thin result can be explained.
    pub query_terms: Vec<String>,
    pub history: Vec<String>,
    pub roster: Vec<RosterEntry>,
    pub retrieved: Vec<RetrievedChunk>,
}

impl AssembledContextStack {
    /// Narrow to the two-field shape Stages 4 and 6 read. The roster is rendered into the
    /// snippet list rather than dropped, because a question about "who is on the bus" is
    /// answered by presence and by nothing in the knowledge base.
    pub fn flatten(&self) -> AugmentedContext {
        let mut knowledge_snippets: Vec<String> = Vec::new();

        if !self.roster.is_empty() {
            let seats: Vec<String> = self
                .roster
                .iter()
                .map(|entry| format!("{} = {}", entry.seat, entry.description))
                .collect();
            knowledge_snippets.push(format!("Bus roster ({} seats): {}", self.roster.len(), seats.join("; ")));
        }

        knowledge_snippets.extend(
            self.retrieved
                .iter()
                .map(|hit| format!("[{}] {}: {}", hit.chunk.id, hit.chunk.topic, hit.chunk.text)),
        );

        AugmentedContext {
            history: self.history.clone(),
            knowledge_snippets,
        }
    }

    /// True when nothing grounded this turn — no history, no seats, no chunks. Stage 4 may
    /// route an ungrounded stack differently; it is not an error.
    pub fn is_ungrounded(&self) -> bool {
        self.history.is_empty() && self.roster.is_empty() && self.retrieved.is_empty()
    }
}

/// The corpus retrieval runs against. Seeded from `builtin()` today; a real document store
/// replaces the seed by handing `with_chunks` its own vector, without touching this stage.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KnowledgeBase {
    chunks: Vec<KnowledgeChunk>,
}

impl KnowledgeBase {
    pub fn with_chunks(chunks: Vec<KnowledgeChunk>) -> Self {
        Self { chunks }
    }

    pub fn push(&mut self, chunk: KnowledgeChunk) {
        self.chunks.push(chunk);
    }

    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// The system facts `APK:Yo` can answer from with no store attached. Tags are Stage 2
    /// intents (`greeting`, `alarm`, `audio_control`) and the vocabulary the bus already uses.
    pub fn builtin() -> Self {
        Self::with_chunks(vec![
            KnowledgeChunk {
                id: "yo-role".to_string(),
                topic: "APK:Yo agent role".to_string(),
                text: "APK:Yo is the WS device-to-device chat room agent and MQTT bus bridge \
                       for APK.audio. It carries the global chat room, the seat presence map \
                       and the voice synthesis hub."
                    .to_string(),
                tags: vec!["yo".to_string(), "greeting".to_string(), "agent".to_string(), "chat".to_string()],
            },
            KnowledgeChunk {
                id: "bus-topics".to_string(),
                topic: "Global chat and presence topics".to_string(),
                text: "Chat messages land on APK.audio/Gui/Chat/Message. Seats are retained \
                       under APK.audio/Gui/Chat/Presence/<clientId>; an empty payload clears \
                       the seat. Discovery announces under APK.audio/Discovery/<proto>/<device>."
                    .to_string(),
                tags: vec!["mqtt".to_string(), "topic".to_string(), "presence".to_string(), "bus".to_string()],
            },
            KnowledgeChunk {
                id: "alarm-path".to_string(),
                topic: "SOS and big alarm".to_string(),
                text: "An SOS published under APK.audio/Gui/Chat/SOS/ raises the big alarm \
                       siren through the voice synthesis hub and speaks on \
                       APK.audio/Yo/speech/say."
                    .to_string(),
                tags: vec!["alarm".to_string(), "sos".to_string(), "alert".to_string(), "siren".to_string()],
            },
            KnowledgeChunk {
                id: "audio-control".to_string(),
                topic: "Audio control surface".to_string(),
                text: "Fader, mute and gain moves are console parameters broadcast on the \
                       data bus as immediate parameter updates; the console desk and the \
                       mixer pane are two faces on the same channel strip."
                    .to_string(),
                tags: vec![
                    "audio_control".to_string(),
                    "fader".to_string(),
                    "mute".to_string(),
                    "gain".to_string(),
                    "console".to_string(),
                    "mixer".to_string(),
                ],
            },
            KnowledgeChunk {
                id: "voice-capture".to_string(),
                topic: "Voice capture and speech".to_string(),
                text: "Raw capture buffers arrive on APK.audio/Yo/voice/capture and are \
                       answered by the chat engine; spoken replies are published to \
                       APK.audio/Yo/speech/say."
                    .to_string(),
                tags: vec!["voice".to_string(), "speech".to_string(), "capture".to_string(), "say".to_string()],
            },
            KnowledgeChunk {
                id: "loudness".to_string(),
                topic: "Loudness compliance".to_string(),
                text: "APK.audio grades programme loudness to EBU R128: integrated LUFS, \
                       loudness range and a true-peak ceiling checked over every .PEAK sidecar."
                    .to_string(),
                tags: vec!["loudness".to_string(), "lufs".to_string(), "r128".to_string(), "ebu".to_string()],
            },
        ])
    }

    /// Rank chunks against `terms` and return the best `top_k`, highest first, ties broken on
    /// id. Chunks that match nothing are omitted — see the module header.
    pub fn retrieve(&self, terms: &[String], top_k: usize) -> Vec<RetrievedChunk> {
        if terms.is_empty() || top_k == 0 {
            return Vec::new();
        }

        let mut hits: Vec<RetrievedChunk> = self
            .chunks
            .iter()
            .filter_map(|chunk| {
                let score = score_chunk(chunk, terms);
                if score > 0.0 {
                    Some(RetrievedChunk { chunk: chunk.clone(), score })
                } else {
                    None
                }
            })
            .collect();

        // Descending score; equal scores fall back to id so the order is reproducible.
        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.chunk.id.cmp(&b.chunk.id))
        });
        hits.truncate(top_k);
        hits
    }
}

/// Terms too common to discriminate between chunks. Kept deliberately short — an aggressive
/// stop list silently deletes the only word a question had.
const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "you", "your", "are", "was", "with", "that", "this", "what", "who",
    "how", "why", "can", "did", "does", "please", "from", "there", "then", "when", "into",
];

/// Split text into retrieval terms: lowercased, punctuation stripped, stop words and
/// fragments under three characters dropped.
fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .map(|word| word.trim().to_lowercase())
        .filter(|word| word.len() >= 3 && !STOP_WORDS.contains(&word.as_str()))
        .collect()
}

/// The terms this turn retrieves on: the sanitized text, plus the Stage 2 intent and every
/// entity key and value, deduplicated with first-seen order preserved.
pub fn query_terms(processed_intent: &ProcessedIntent) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    let push = |candidate: String, terms: &mut Vec<String>| {
        if !candidate.is_empty() && !terms.contains(&candidate) {
            terms.push(candidate);
        }
    };

    push(processed_intent.intent.to_lowercase(), &mut terms);

    // Entity keys and values are the strongest signal Stage 2 produces; sorted so a HashMap's
    // iteration order cannot reshuffle the query.
    let mut entity_pairs: Vec<(&String, &String)> = processed_intent.entities.iter().collect();
    entity_pairs.sort_by(|a, b| a.0.cmp(b.0));
    for (key, value) in entity_pairs {
        for token in tokenize(key) {
            push(token, &mut terms);
        }
        for token in tokenize(value) {
            push(token, &mut terms);
        }
    }

    for token in tokenize(&processed_intent.clean_text) {
        push(token, &mut terms);
    }

    terms
}

/// Weighted term overlap. A tag hit outweighs a topic hit outweighs a body hit, and the total
/// is normalised by the number of query terms so a long question does not out-score a short
/// one on volume alone.
fn score_chunk(chunk: &KnowledgeChunk, terms: &[String]) -> f32 {
    let tags: Vec<String> = chunk.tags.iter().map(|tag| tag.to_lowercase()).collect();
    let topic = chunk.topic.to_lowercase();
    let body = chunk.text.to_lowercase();

    let mut total = 0.0_f32;
    for term in terms {
        if tags.iter().any(|tag| tag == term) {
            total += 3.0;
        } else if tags.iter().any(|tag| tag.contains(term.as_str())) {
            total += 2.0;
        } else if topic.contains(term.as_str()) {
            total += 1.5;
        } else if body.contains(term.as_str()) {
            total += 1.0;
        }
    }

    total / terms.len() as f32
}

/// Project the live seat map `src/main.rs` maintains into ordered roster context. Sorted by
/// seat so two calls against the same bus produce the same stack.
pub fn collect_roster_context(roster_snapshot: &HashMap<String, String>) -> Vec<RosterEntry> {
    let mut roster: Vec<RosterEntry> = roster_snapshot
        .iter()
        .map(|(seat, description)| RosterEntry {
            seat: seat.clone(),
            description: description.clone(),
        })
        .collect();
    roster.sort_by(|a, b| a.seat.cmp(&b.seat));
    roster
}

/// Stage 3's entry point: assemble the grounded stack for one turn.
pub fn assemble_context_stack(
    request_object: &UserRequest,
    processed_intent: &ProcessedIntent,
    history: Vec<String>,
    roster_snapshot: &HashMap<String, String>,
    knowledge_base: &KnowledgeBase,
    top_k: usize,
) -> AssembledContextStack {
    let terms = query_terms(processed_intent);
    let retrieved = knowledge_base.retrieve(&terms, top_k);

    AssembledContextStack {
        user_id: request_object.user_id.clone(),
        session_id: request_object.session_id.clone(),
        intent: processed_intent.intent.clone(),
        query_terms: terms,
        history,
        roster: collect_roster_context(roster_snapshot),
        retrieved,
    }
}

/// The pre-retrieval path: history and snippets somebody else already fetched, packed into the
/// shape Stages 4 and 6 read. Kept because it is the crate's original Stage 3 signature.
pub fn assemble_context(
    _request_object: &UserRequest,
    _processed_intent: &ProcessedIntent,
    history: Vec<String>,
    rag_snippets: Vec<String>,
) -> AugmentedContext {
    AugmentedContext {
        history,
        knowledge_snippets: rag_snippets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preprocessing_nlp::process_nlp;
    use crate::user_interface_input::handle_user_input;

    /// Build the two upstream objects THROUGH their own stages, never as struct literals.
    /// Stage 1 and Stage 2 both grew fields mid-flight; a literal here would have made this
    /// stage's tests fail on somebody else's addition. See the module header.
    fn turn(text: &str) -> (UserRequest, ProcessedIntent) {
        let request = handle_user_input("kuzub", "sess-1", text, 1_757_000_000);
        let processed = process_nlp(&request);
        (request, processed)
    }

    fn roster() -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("YO Engine".to_string(), "YO Top-Level Chat Agent".to_string());
        map.insert("CEPO Rack".to_string(), "CEPO (Executive Level Rack Unit)".to_string());
        map.insert("MQTT Broker".to_string(), "Top-Level Data Bus Broker".to_string());
        map
    }

    #[test]
    fn retrieval_ranks_the_chunk_the_intent_names() {
        let (_request, processed) = turn("mute the fader on channel 3");
        assert_eq!(processed.intent, "audio_control", "the fixture must exercise the audio path");

        let hits = KnowledgeBase::builtin().retrieve(&query_terms(&processed), 3);
        assert!(!hits.is_empty(), "an audio_control turn must retrieve something");
        assert_eq!(hits[0].chunk.id, "audio-control");
    }

    #[test]
    fn an_alarm_turn_retrieves_the_alarm_path() {
        let (_request, processed) = turn("sound the sos alert");
        let hits = KnowledgeBase::builtin().retrieve(&query_terms(&processed), 2);
        assert_eq!(hits[0].chunk.id, "alarm-path");
    }

    #[test]
    fn top_k_is_a_ceiling_and_ordering_is_stable() {
        let (_request, processed) = turn("mqtt topic presence fader alarm voice");
        let base = KnowledgeBase::builtin();
        let terms = query_terms(&processed);

        let first = base.retrieve(&terms, 2);
        let second = base.retrieve(&terms, 2);
        assert_eq!(first.len(), 2, "top_k must cap the result");
        assert_eq!(first, second, "the same query must return the same order");
        assert!(first[0].score >= first[1].score);
    }

    #[test]
    fn nothing_matching_retrieves_nothing_rather_than_padding() {
        let (_request, processed) = turn("zzzqqx wibblefrotz");
        assert!(KnowledgeBase::builtin().retrieve(&query_terms(&processed), 3).is_empty());
    }

    #[test]
    fn entities_reach_the_query_and_the_order_does_not_wander() {
        let (_request, mut processed) = turn("check it");
        // Mutated rather than rebuilt: Stage 2 owns the struct's shape, this stage owns
        // only what it puts in the map.
        processed.entities.insert("subject".to_string(), "loudness".to_string());
        processed.entities.insert("unit".to_string(), "LUFS".to_string());

        let terms = query_terms(&processed);
        assert!(terms.contains(&"loudness".to_string()));
        assert!(terms.contains(&"lufs".to_string()));
        assert_eq!(terms, query_terms(&processed), "a HashMap must not reshuffle the query");

        let hits = KnowledgeBase::builtin().retrieve(&terms, 1);
        assert_eq!(hits[0].chunk.id, "loudness");
    }

    #[test]
    fn the_roster_is_complete_and_sorted() {
        let entries = collect_roster_context(&roster());
        let seats: Vec<&str> = entries.iter().map(|e| e.seat.as_str()).collect();
        assert_eq!(seats, vec!["CEPO Rack", "MQTT Broker", "YO Engine"]);
    }

    #[test]
    fn the_stack_carries_its_turn_and_flattens_for_stage_four() {
        let (request, processed) = turn("mute the fader on channel 3");
        let stack = assemble_context_stack(
            &request,
            &processed,
            vec!["kuzub: yo".to_string()],
            &roster(),
            &KnowledgeBase::builtin(),
            2,
        );

        assert_eq!(stack.user_id, "kuzub");
        assert_eq!(stack.session_id, "sess-1");
        assert_eq!(stack.intent, "audio_control");
        assert_eq!(stack.roster.len(), 3);
        assert!(!stack.is_ungrounded());

        let flat = stack.flatten();
        assert_eq!(flat.history, vec!["kuzub: yo".to_string()]);
        // One roster line, then one line per retrieved chunk.
        assert_eq!(flat.knowledge_snippets.len(), stack.retrieved.len() + 1);
        assert!(flat.knowledge_snippets[0].starts_with("Bus roster (3 seats):"));
        assert!(flat.knowledge_snippets[1].starts_with("[audio-control]"));
    }

    #[test]
    fn an_empty_bus_and_an_unmatched_question_is_ungrounded_not_faulted() {
        let (request, processed) = turn("zzzqqx");
        let stack = assemble_context_stack(
            &request,
            &processed,
            Vec::new(),
            &HashMap::new(),
            &KnowledgeBase::builtin(),
            3,
        );
        assert!(stack.is_ungrounded());
        assert!(stack.flatten().knowledge_snippets.is_empty());
    }

    #[test]
    fn a_replaced_corpus_is_the_one_that_gets_searched() {
        let mut base = KnowledgeBase::with_chunks(Vec::new());
        assert!(base.is_empty());
        base.push(KnowledgeChunk {
            id: "site-local".to_string(),
            topic: "Studio B patch".to_string(),
            text: "Studio B is patched through the NRC desk.".to_string(),
            tags: vec!["studio".to_string()],
        });
        assert_eq!(base.len(), 1);

        let (_request, processed) = turn("studio patch");
        let hits = base.retrieve(&query_terms(&processed), 3);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].chunk.id, "site-local");
    }
}
