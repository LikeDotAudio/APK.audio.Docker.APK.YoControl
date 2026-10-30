# AI Intent Implementation — Drawing Intents (`draw.*`)

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/03-intent-drawing.md`  
**Implementation Code:** `frontend/src/SchematicEngine/intent/drawHooks.ts`  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/03-intent-drawing.md`

---

## 1. Intent Scope

Drawing intents bring new entities, rooms, portals, and catalog items into existence.

### Handled Verbs
- `draw.addEntity`: Adds a device, adapter, accessory, computer, etc.
- `draw.addRoom`: Adds a named container room/zone.
- `draw.addPortal`: Adds a directionless portal anchor.
- `draw.addFromCatalog`: Instantiates a predefined catalog equipment template.

---

## 2. Implementation Rules & Contracts

### F-D1 Resolution — Deterministic ID Minting
Intents MUST supply an explicit UUID (`id`) in `AddEntityIntentParams`. The service layer uses the caller's ID directly:

```ts
const res = DrawIntentHooks.prepareAddEntity({
    id: "e-101-uuid",
    type: "DEVICE",
    mnemonic: "CAM-01",
    parentId: "room-roomA-id",
    position: { x: 100, y: 200 }
});
```

### F-D3 Resolution — Strict Type Refusal
When an unregistered entity type string is passed (e.g. `DISPLAY`, `STICKY_NOTE`), `DrawIntentHooks` **strictly refuses** the operation and returns:

```ts
{
    ok: false,
    skipped: 'refused',
    detail: "AddEntityIntent: entity type 'DISPLAY' is unregistered/unsupported by handler registry"
}
```
*Silent fallback to `DEVICE` is strictly forbidden in the intent layer.*

---

## 3. Workflow Sequence

```
1. AI Planner generates intent with explicit ID ("e-101").
2. DrawIntentHooks.prepareAddEntity(params) validates handler registration.
3. Handler mints standard CreatedEntity template with caller's ID.
4. Payload passed to SchematicEngine within runLockedReporting().
5. Single undo commit logged as 'ENTITY_ADD'.
```
