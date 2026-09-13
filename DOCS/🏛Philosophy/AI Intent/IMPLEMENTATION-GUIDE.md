# AI Intent Implementation Guide — Developer & Agent Step-by-Step Manual

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/IMPLEMENTATION-GUIDE.md`  
**Purpose:** Concrete step-by-step developer and AI agent manual for implementing, extending, and executing intent hooks across all 6 intent families.

---

## 1. Overview of the Intent Execution Model

The OneScope AI Intent layer sits above the `SchematicEngine` and Financial Engine substrates. It provides a pure TypeScript API that can be driven by LLM planners, automated scripts, or backend services without mounting any React components or relying on canvas DOM events.

```
┌────────────────────────────────────────────────────────────────────────┐
│                        AI AGENT / INTENT PLANNER                       │
│ Emits atomic Intent Plans: Array of Intent Actions (Discriminated Union) │
└───────────────────────────────────┬────────────────────────────────────┘
                                    │
                                    ▼
┌────────────────────────────────────────────────────────────────────────┐
│                       INTENT DISPATCHER & EXECUTOR                     │
│ 1. Validates schema & parameters                                        │
│ 2. Resolves target entity IDs deterministically                         │
│ 3. Acquires engine lock via runLockedReporting()                        │
│ 4. Executes intent hooks (DrawIntentHooks, ManipulationIntentHooks...) │
│ 5. Returns Outcome<T> (ok or skip with explicit reason)                │
└───────────────────────────────────┬────────────────────────────────────┘
                                    │
                                    ▼
┌────────────────────────────────────────────────────────────────────────┐
│                          SCHEMATIC ENGINE / SINGLETON                  │
│ Direct mutation on SchematicEngine, state commit, single revision tick │
└────────────────────────────────────────────────────────────────────────┘
```

---

## 2. The Standard Intent Interface & Outcome Contract

Every intent action returns `Outcome<T>` (defined in `frontend/src/shared/outcome.ts`):

```ts
export type SkipReason =
    | 'not-found'
    | 'stale-node-list'
    | 'already-gone'
    | 'locked'
    | 'no-engine'
    | 'refused'
    | 'not-permitted';

export type Outcome<T = void> =
    | { ok: true; value: T }
    | { ok: false; skipped: SkipReason; detail?: string };
```

### Golden Rules for Intent Execution
1. **Never return `void` or `null` without explanation**: Always return `Outcome<T>` so an AI agent can read failure diagnostics (`detail`).
2. **Never swallow errors or fall back silently**: If an entity type or target ID is invalid, return `skip('refused', detail)` (e.g. F-D3 fix).
3. **Always supply explicit IDs at plan time**: The planner mints `crypto.randomUUID()` upfront and passes `id` into creation actions (e.g. F-D1 fix).

---

## 3. Step-by-Step Implementation of Intent Families

### 3.1 Drawing Intents (`DrawIntentHooks`)
**File:** `frontend/src/SchematicEngine/intent/drawHooks.ts`

```ts
import { DrawIntentHooks } from '../intent/drawHooks';

// Example: Creating a new Camera entity deterministically
const result = DrawIntentHooks.prepareAddEntity({
    id: "e-camera-101-uuid",
    type: "DEVICE",
    mnemonic: "CAM-01",
    parentId: "room-control-room-id",
    position: { x: 400, y: 250 }
});

if (result.ok) {
    // Apply entity to SchematicEngine under runLockedReporting
} else {
    console.error(`Drawing refused: ${result.skipped} - ${result.detail}`);
}
```

### 3.2 Manipulation Intents (`ManipulationIntentHooks`)
**File:** `frontend/src/SchematicEngine/intent/manipulateHooks.ts`

**Pattern:** High-level structural actions bypassing UI confirmation dialogs.

- **Non-Modal Deletion (F-M1)**: `ManipulationIntentHooks.deleteMany()` runs `deleteEntityReporting` per id with no React confirmation modal. **The batch runs to completion** — every id gets an outcome, in input order, even after one is refused, so a caller can retry precisely the entries that failed instead of guessing which half of its plan applied.
- **Port-to-Port Wiring**:

> **CORRECTED 2026-08-14.** This section previously showed
> `engine.addConnection({ from_entity_id, from_port_id, to_entity_id, to_port_id })`.
> **That shape does not exist in this engine and never has.** `CONNECTION_SPEC`
> (`ts-engine/structSpecs.ts`) declares exactly two required fields, `from` and `to`,
> and **both are PORT ids** — the owning entity is derived from the port index, not
> supplied. Code written from the old example throws `Invalid connection JSON` at
> `SchematicEngine.add_connection`'s `parseStruct` call.

```ts
import { ManipulationIntentHooks } from '../intent/manipulateHooks';

// Wire port A to port B. Two PORT ids — not four entity-and-port ids.
const result = ManipulationIntentHooks.wire(engine, {
    fromPortId: 'port-uuid-a',
    toPortId:   'port-uuid-b',
    wireNumber: 'W-001',
});

if (!result.ok) {
    // 'not-found' names WHICH end is unknown — source or destination.
    console.error(`Wiring refused: ${result.skipped} — ${result.detail}`);
}
```

`wire()` validates before it writes, which the engine itself does not: `add_connection`
accepts any two strings and stores them, and an unknown port id then resolves to no
endpoint at layout time — a wire that is in the file and absent from the drawing. Use
`prepareWire()` to validate a whole plan before applying any of it.

### 3.3 Editing Intents (`EditIntentHooks`)
**File:** `frontend/src/SchematicEngine/intent/editHooks.ts`

**Pattern:** Property and label mutations using `entityVerbsReporting.ts`.

- Target entities via explicit UUID, or resolve a name with `resolveByMnemonic()`.
- **An ambiguous mnemonic is REFUSED, not resolved by first match.** `resolveByMnemonic` returns `skip('refused', 'ResolveIntent: Ambiguous mnemonic target — …')` listing **every** matching id, because a first-match resolver renames one of two `CAM-01`s, reports success, and leaves the other one still called `CAM-01` — and which one it picks depends on array order, so the same plan run twice gives different projects.
- `setProperty` writes only a **whitelisted** field (`EDITABLE_PROPERTIES`). `update_entity` stores whatever JSON it is handed, so a typo'd key is written, persisted, and read by nothing. Arbitrary agent keys go to `setMetadata`, quarantined under one `metadata` object.
- A no-op edit returns `ok` with `changed: false` — an agent replanning needs to tell *"I set it"* from *"it was already right"*.

```ts
const target = EditIntentHooks.resolveByMnemonic(ctx, 'CAM-01');
if (target.ok) {
    EditIntentHooks.setProperty(ctx, { entityId: target.value.id, property: 'model', value: 'AW-UE150' });
}
```

### 3.4 Pricing Intents (`PriceIntentHooks`)
**File:** `frontend/src/SchematicEngine/intent/priceHooks.ts`

**Pattern:** Read-only financial calculation. Nothing here writes.

- Totals return `MoneySum` (never scalar floats). **There is deliberately no `totalAmount: number` beside it** — an agent asked for a number takes the number, and *"3 parts are awaiting quote"* then never reaches the human.
- Missing prices return `Unpriced` with a reason (`'not-in-book'` when none is stated), never $0.00.
- Quantity multiplies a **priced** row and never an unpriced one: a hole is one hole however many of the part there are.
- `explain()` reads each flag's action text out of `RED_FLAG_REGISTER`, so an agent's advice and the panel's advice are the same sentence.

### 3.5 Saving & Publishing Intents (`PublishIntentHooks`)
**File:** `frontend/src/SchematicEngine/intent/publishHooks.ts`

**Pattern:** Red-flag validation, then serialisation.

- `gate(flags)` judges the flags you pass it. **An open blocker refuses, and an agent has no override path** — the UI gate (`money/exportGate.guardExport`) lets a *person* release a blocked export and records who did, and none of that reasoning transfers to an agent that cannot be named in the file header as the releaser. An agent that needs a document released asks a person.
- An **acknowledged** blocker passes. That is a person having already signed, not a loophole an agent can reach.
- `save()` refuses a blocked document and returns **no JSON at all** — a refusal handed back alongside the document will have that document used.
- `gate()` takes flags; `gateFromBus()` reads the live UI bus and is named separately, because in a headless run that bus is empty and an empty bus passes everything.

```ts
const quote = PriceIntentHooks.quote(rows);
if (quote.ok) {
    const saved = PublishIntentHooks.save(engine, quote.value.redFlags);
    if (!saved.ok) console.error(saved.detail);   // names the blocking RF- codes
}
```

---

## 4. How to Add a New Intent Action

To add a new intent action (e.g. `draw.addFromCatalog`):

1. **Define the Parameter Interface**:
   ```ts
   export interface AddFromCatalogParams {
       id: string;
       catalogItemId: string;
       position?: { x: number; y: number };
   }
   ```
2. **Add Method to the Intent Hook Class**:
   ```ts
   static prepareAddFromCatalog(params: AddFromCatalogParams): Outcome<CreatedEntity> {
       // Validate catalog template existence
       // Instantiate entity template with caller's params.id
       // Return ok(entity) or skip('not-found', ...)
   }
   ```
3. **Add Vitest Coverage**:
   Create or expand `<module>.test.ts` to assert both successful execution and refusal cases.
4. **Register in Document Index**:
   Update `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/` markdown files and update the changelog!
