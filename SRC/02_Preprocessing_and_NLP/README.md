# 02. Preprocessing & Natural Language Processing (NLP)

## Description
Cleans, tokenizes, redacts sensitive data (PII), recognizes intent classes, and extracts named entities.

## Input
`UserRequest` — raw text or transcribed speech tokens, handed over by Stage 1's `as_user_request()`.

## Output
`ProcessedIntent` — three keys, and the shape Stages 3 and 4 read:

| Field | What it carries |
|---|---|
| `clean_text` | Normalized text with every recognized PII shape masked. Best effort over the list below — **not** a PII boundary. |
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

## The ruling: best-effort masker, not a PII boundary

Stage 2 masks **shapes it can recognize**. It is not a guarantee that `clean_text` is free
of personal information, and no downstream stage may treat it as one. Say it plainly,
because the vector store in Stage 3 and the prompt in Stage 6 both keep what they are given:

**Not detected, and reaches `clean_text` intact** — personal names (*"tell Anthony Kuzub
the rack is down"*), street addresses without a postal code, and any sensitive free text:
health, employment, discipline. Personal-name detection needs a gazetteer or a model, and
Stage 2 is stdlib-only and offline by constitution; it is a decision for whoever owns the
transcript retention policy, not a rule to be guessed at with a regex.

## What is masked

Machine-written shapes, in a per-word pass: `EMAIL` · `IP` · `MAC` · `ACCOUNT` (13+
contiguous digits) · `SECRET` (24+ char mixed alphanumeric key) · `POSTAL` (a Canadian
postal code, `M5H 1Y2` or `M5H1Y2`; the letters `DFIOQU` are excluded, and `WZ` in first
position, so a three-character device label is not read as half of one).

Person-written shapes, in a pass that runs **first**: `CREDENTIAL` — a credential named in
prose. `password` · `passwd` · `passphrase` · `pwd` · `token` · `secret` · `apikey` ·
`credential(s)` · `pin` · `key`, followed by `is` / `was` / `=` / `:` or written with a
trailing `:` or `=`, masks the word after it. `the password is hunter2` is seven characters
and no shape rule would ever see it. This pass over-masks on purpose — *"the secret is
out"* loses "out" — because the other direction leaks.

Then `PHONE` (10–15 digits spread over up to four words, so `(416) 555 1234` is one
number) in a final pass. Dates and clock times are excluded from the phone pass whatever
their digit count.

Order matters between the three: `the password is 4111111111111111` is a `CREDENTIAL`, not
an `ACCOUNT`.

## The policy

`DEFAULT_REDACTIONS` is the list `redact_pii()` applies. A caller that must keep one kind —
a dispatch room that needs the phone number to dial — calls `redact_pii_with(text, kinds)`
with a narrower slice (`redact_pii(text, kinds)` in Python). It is a constant, not
configuration: nothing calls the pipeline yet, and plumbing can wait for a caller.

`redaction_summary(redactions)` turns the record into one log line naming the kinds and
never a value, `None`/`null` when nothing was masked. Emitting it belongs to whoever wires
the pipeline up.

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
cargo test --offline preprocessing_nlp   # the Rust half, from APK:Yo/SRC/
python3 handler.py                       # the Python half, from this folder
```
