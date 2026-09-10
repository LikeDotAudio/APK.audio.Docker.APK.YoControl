# 02. Preprocessing & Natural Language Processing (NLP)

## Description
Cleans, tokenizes, redacts sensitive data (PII), recognizes intent classes, and extracts named entities.

## Input
`UserRequest` — raw text or transcribed speech tokens, handed over by Stage 1's `as_user_request()`.

## Output
`ProcessedIntent` — three keys, and the shape Stages 3 and 4 read:

| Field | What it carries |
|---|---|
| `clean_text` | Normalized text with every recognized PII field masked. There is no un-redacted path out of this stage. |
| `intent` | One of `alarm` · `audio_control` · `system_status` · `greeting` · `general_query`. **A contract string** — Stage 4 keys its tool registry on it. |
| `entities` | `date` · `time` · `channel` · `gain_db` · `percent` · `frequency_hz` · `frequency_khz` · `device_id` · `location`, when the sentence carries them. |

`analyze()` returns the same thing plus the working — the lower-cased `tokens` and the
sorted `redactions` list — for callers that want to see what was masked. It is a separate
struct on purpose: Stages 3 and 4 construct `ProcessedIntent` literally in their own tests,
so a field added to it is a compile error in two other stages' files.

## The order is load-bearing

    normalize → redact → tokenize → classify → extract

Redaction runs before `clean_text` is published, so the transcript, the RAG embedding and the
LLM prompt all see the masked text and only the masked text. Entity extraction then refuses
any value that starts with `REDACTED` — masking a field must not smuggle it back out as a
tool parameter.

## What is masked

`EMAIL` · `IP` · `MAC` · `ACCOUNT` (13+ contiguous digits) · `SECRET` (24+ char mixed
alphanumeric key) in a per-word pass, then `PHONE` (10–15 digits spread over up to four
words, so `(416) 555 1234` is one number) in a second pass. Dates and clock times are
excluded from the phone pass whatever their digit count.

Everything here is hand-rolled and stdlib-only: `Cargo.toml` carries no `regex`, the
container builds offline, and Stage 2 must never be the reason a chat message cannot be
classified.

## Intent matching is whole-token

Substring matching classified *"What is this fader doing?"* as a greeting — `hi` sits inside
`this` — and demoted an SOS to a greeting whenever it opened with *"Yo"*. Classes are tested
in urgency order, so `alarm` outranks everything.

## Verifying

`nlp_fixtures.json` is one table both halves are held to, so they cannot drift silently:

```bash
cargo test --offline preprocessing_nlp   # the Rust half, from APK:Yo/
python3 handler.py                       # the Python half, from this folder
```
