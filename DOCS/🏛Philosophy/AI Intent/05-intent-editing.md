# AI Intent Implementation — Editing Intents (`edit.*`)

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/05-intent-editing.md`  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/05-intent-editing.md`

---

## 1. Intent Scope

Editing intents modify entity properties, port labels, custom metadata, and device mnemonics.

### Handled Verbs
- `edit.setProperty`: Modifies entity properties (mnemonic, label, model, role).
- `edit.setPortLabel`: Renames or re-indexes input/output ports.
- `edit.setMetadata`: Updates custom user key-value tags.

---

## 2. Implementation Rules

1. **Deterministic Target Addressing**: Entities are target-addressed by explicit UUID or unambiguous mnemonic within a room context. If a mnemonic resolves to multiple entities, the intent executor returns `skip('refused', 'Ambiguous mnemonic target')`.
2. **Reporting Update Sibling**: Uses `applyEntityUpdateReporting()` from `frontend/src/SchematicEngine/core/entityVerbsReporting.ts` to return explicit `Outcome<{ id }>` rather than no-op silent guards.

---

## 3. Built — `frontend/src/SchematicEngine/intent/editHooks.ts` (2026-08-14)

| Verb | Method |
|---|---|
| `edit.setProperty` | `setProperty()` |
| `edit.setPortLabel` | `setPortLabel()` |
| `edit.setMetadata` | `setMetadata()` |
| — | `resolveByMnemonic()`, which rule 1 above requires and nothing implemented |

**The refusal string is a contract.** `resolveByMnemonic` returns the literal phrase
**`Ambiguous mnemonic target`** exactly as §2.1 publishes it, followed by the count and
**every matching id** — an agent's only route forward is to re-address by UUID, and a
count alone does not let it.

Matching is case-insensitive and trimmed, which makes ambiguity *more* likely. That is
the right trade only because ambiguity is refused: a first-match resolver renames one
of two `CAM-01`s, reports success, leaves the other still called `CAM-01`, and picks
which one by array order — so the same plan run twice gives two different projects.

**Two rules beyond the spec, both about silence:**

- **`setProperty` writes only a whitelisted field** (`EDITABLE_PROPERTIES`).
  `update_entity` stores whatever JSON it is handed, so a typo'd key is written,
  persisted, and read by nothing — the shape of the retired `is_room` field. Arbitrary
  agent keys go to `setMetadata`, quarantined under one `metadata` object where they
  cannot be mistaken for fields the engine owns.
- **A no-op reports `changed: false`.** An agent replanning against a project has to
  tell *"I set it"* from *"it was already right"*, and a bare `ok` cannot.

`label` never reaches the engine — it is aliased onto the mnemonic field there and a
payload carrying both is rejected. The shared verb strips it; a test pins that it still
does through this path.
