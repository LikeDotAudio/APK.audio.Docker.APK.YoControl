# 03. Context Assembly & Information Retrieval (RAG)

## Description

Grounds the turn. Everything the reasoning stages are allowed to know that the user did not
just say is retrieved here — the conversation history, the live roster of seats on the bus,
and the knowledge-base chunks that match the Stage 2 intent.

## Input

The Stage 1 `UserRequest`, the Stage 2 `ProcessedIntent` (intent, entities, redacted
`clean_text`), the conversation history the caller holds, and a snapshot of the seat map
`src/main.rs` fills from `APK.audio/Gui/Chat/Presence/+`.

## Output

`AssembledContextStack` — who is asking, what they meant, the terms retrieval actually ran
on, the history, the ordered roster, and the scored chunks that survived retrieval.
`flatten()` narrows it to the two-field `AugmentedContext` that Stages 4 and 6 import.

## The three retrievals

| Step | Entry point | What it produces |
|---|---|---|
| Roster & presence | `collect_roster_context` | One `RosterEntry` per seat, sorted by seat |
| Knowledge-base chunking | `KnowledgeBase::retrieve` | Top-*k* `RetrievedChunk`, best score first |
| Context assembly | `assemble_context_stack` | The `AssembledContextStack` |

## Rules this stage holds

- **`AugmentedContext` is frozen at two fields.** Stages 4 and 6 import it by name and build
  it as a struct literal; a new field here is a compile error over there. Extend
  `AssembledContextStack` instead.
- **No I/O.** No MQTT client, no file read. The roster arrives as a borrowed snapshot.
- **Retrieval is lexical and deterministic** — weighted term overlap, ties broken on chunk id,
  so the same question returns the same order every run.
- **A chunk that matches nothing is dropped**, never padded out to fill `top_k`. An unrelated
  chunk in the prompt is how a grounded answer becomes a confident wrong one.
- **The two faces agree.** `mod.rs` and `handler.py` carry the same corpus, the same stop
  list and the same scoring weights. Change one, change both.

## Verifying

    cargo test --offline context_assembly_rag        # from APK:DOCKERS/APK:Yo
    python3 03_Context_Assembly_and_RAG/handler.py   # the same assertions, Python side

Ruled by `PLAN-920.01`.
