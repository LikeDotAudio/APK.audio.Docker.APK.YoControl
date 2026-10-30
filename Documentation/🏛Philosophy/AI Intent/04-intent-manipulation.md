# AI Intent Implementation — Manipulation Intents (`manipulate.*`)

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/04-intent-manipulation.md`  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/04-intent-manipulation.md`

---

## 1. Intent Scope

Manipulation intents alter structural relationships, group memberships, physical parenting, wiring connections, and entity deletion.

### Handled Verbs
- `manipulate.group`: Encapsulates multiple entities into a group/rack/zone.
- `manipulate.reparent`: Moves an entity into a new parent container or root canvas.
- `manipulate.delete`: Non-modal batch removal of entities and associated wires.
- `manipulate.wire`: Establishes port-to-port cable connections.

---

## 2. Implementation Rules

1. **Non-Modal Deletion (F-M1)**: Deletion intents execute directly through engine headless calls without triggering UI confirmation modal dialogs.
2. **Wiring Validation**: `manipulate.wire` validates port existence and compatibility before writing the connection into the engine model.
3. **Atomic Grouping**: Grouping operations compute exact bounding boxes and assign `parent_id` relationships in a single atomic locked revision.

---

## 3. Built — `frontend/src/SchematicEngine/intent/manipulateHooks.ts` (2026-08-14)

`ManipulationIntentHooks` implements rules 1 and 2. Rule 3 is **not built** — see §4.

| Verb | Method |
|---|---|
| `manipulate.wire` | `prepareWire()` validates · `wire()` validates and writes |
| `manipulate.delete` | `deleteMany()` · `summarize()` |
| `manipulate.reparent` | `reparent()` |
| — | `unwire()`, the disconnect half `04` implies but does not name |

**A wire is two PORT ids.** `CONNECTION_SPEC` declares `from` and `to` and nothing
else is required; the owning entity comes from the port index. The old
`{from_entity_id, from_port_id, …}` example in `IMPLEMENTATION-GUIDE.md` was
corrected on 2026-08-14 — it throws `Invalid connection JSON`.

**Rule 2 is this layer's whole reason for existing.** `SchematicEngine.add_connection`
accepts any two strings, stores them, and commits. An unknown port id then resolves
to no endpoint at layout time: a wire that is in the file and absent from the drawing.
`prepareWire` refuses first, and names **which** end is unknown.

**Batches run to completion.** Every id in a `deleteMany` gets an outcome, in input
order, past any refusal — a batch that aborts at the first failure leaves a
half-applied plan the caller cannot reconcile.

**Reparenting refuses a cycle.** The engine will make an entity its own ancestor; the
resulting tree has no root, nothing renders, and nothing says why.

## 4. Not built

**`manipulate.group` — atomic grouping with bounding boxes.** Rule 3 above needs the
group-creation path and the bounding-box maths, which live on the canvas side and have
no headless equivalent to compose. Raised on the Backlog rather than half-built.
