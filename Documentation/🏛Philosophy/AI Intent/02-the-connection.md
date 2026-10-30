# AI Intent Implementation — Connection & Transport

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/02-the-connection.md`  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/02-the-connection.md`

---

## 1. Transport & Access Model

The AI Intent engine connects to OneScope via `engineSingleton` (`frontend/src/SchematicEngine/core/engineSingleton.ts`). 

```ts
import { getEngineInstance } from '../SchematicEngine/core/engineSingleton';

const engine = getEngineInstance();
```

### Architectural Key Takeaway
- **No React Lifecycle Dependency**: The engine singleton exists as a module-level instance. An AI agent script, headless worker, or web worker can execute intents against the drawing without mounting React components or waiting for hook context renders.

---

## 2. Execution Pipeline

```
[ AI Intent Payload ]
        │
        ▼
[ Intent Executor Module ] ── (Validates & prepares entity structures)
        │
        ▼
[ runLockedReporting ] ───── (Acquires synchronous execution lock)
        │
        ▼
[ engineSingleton ] ──────── (Applies mutations directly to engine state)
        │
        ▼
[ Commit & State Sync ] ──── (Emits single ENTITY_ADD / STATE_CHANGE event)
```

---

## 3. Error Channel Integration

Intents register errors and skips through `shared/appLog.ts` and `shared/report.ts` rather than calling `console.error`. This ensures all execution traces are interceptable by the AI intent runner via `subscribeReports()` or `collectReports()`.
