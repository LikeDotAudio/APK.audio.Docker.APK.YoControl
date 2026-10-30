# AI Intent Implementation — Saving & Publishing Intents (`publish.*`)

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/07-intent-saving-publishing.md`  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/07-intent-saving-publishing.md`

---

## 1. Intent Scope

Saving and publishing intents manage document persistence, commit logging, project revision incrementing, and publishing validation gates.

### Handled Verbs
- `publish.commit`: Writes undo/redo state transaction to project ledger.
- `publish.save`: Persists document state to file (`.schon` / `.bom`) and database (`MariaDB`).
- `publish.export`: Exports project artifacts (PDF, CAD DXF, CSV BOM).
- `publish.gate`: Executes pre-publishing validation rules and red-flag checks.

---

## 2. Publishing Red-Flag Gate

Before an AI agent publishes or exports a drawing, `publish.gate` evaluates document red flags. If critical red flags exist (e.g. unassigned portals, unpriced mandatory devices), publishing is blocked and diagnostic reasons are returned.

---

## 3. Built — `frontend/src/SchematicEngine/intent/publishHooks.ts` (2026-08-14)

| Verb | Method |
|---|---|
| `publish.gate` | `gate(flags)` · `gateFromBus()` |
| `publish.save` | `save(engine, flags)` — gated, returns the serialised document |
| — | `describe()`, `refusalMessage()` |

### An agent cannot override a blocker. That is the design, not a limitation.

`money/exportGate.guardExport` lets a **person** release a blocked export by answering
a dialog, and records who did. That escape hatch is considered and correct: *"a blocker
with no override gets worked around"* — by exporting from another panel, or by typing
a 1 into the field — and a recorded override beats all of those.

**None of that reasoning transfers to an agent.** An agent has no client on the phone,
cannot be named in the file's header as the person who released it, and does not
experience the friction that makes the override deliberate. So `gate()` has no override
path at all. An agent that needs a document released asks a person, who uses the UI
gate, which records them.

An **acknowledged** blocker still passes. That is a person having already signed for
it — not a loophole an agent can reach, since it cannot acknowledge anything.

### `save()` refuses with no document in hand

On a blocked gate `save()` returns `skip('not-permitted', …)` and **no `value`**. A
function that hands back a refusal alongside the JSON will have that JSON used; the
refusal has to be the only thing the caller holds. A test asserts the absence.

### `gate()` takes flags; `gateFromBus()` reads the bus, and is named separately

`redFlagBus` holds whatever the last mounted panel published. A headless caller has no
panels, so reading the bus would gate an export on another session's stale snapshot —
or on an empty one, **which passes everything**. Pair `gate()` with
`PriceIntentHooks.quote(...).redFlags`, so the document is judged on the figures the
caller actually computed.

## 4. Not built

- **`publish.commit`** — the revision-ledger write. `useCommitStateChange` is a React
  hook with no headless equivalent to compose.
- **`publish.export`** — PDF, DXF and CSV artefacts. `save()` serialises the project;
  no exporter is reachable headlessly.

Both are on the Backlog rather than half-built.
