# AI Intent Implementation — The Schematic Engine Substrate

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/01-the-engine.md`  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/01-the-engine.md`

---

## 1. Engine Substrate Overview

The `SchematicEngine` (`frontend/src/SchematicEngine/core/`) is the central state container for all schematic data in OneScope. It is a synchronous, revision-counted core class managing entities, ports, connections, and placement layout.

### Substrate Capabilities
- **22 Mutator Methods**: Synchronous operations modifying the underlying document model.
- **Revision Counter**: Incremented on every mutation to invalidate cached render graphs and layout calculations.
- **Entity & Port Lookups**: High-performance internal maps for direct entity resolving by UUID.

---

## 2. Intent Execution Rules

1. **Re-entrant Engine Locking**: All engine operations from AI intents MUST execute wrapped in `runLockedReporting()` or `runLockedCore()`. The lock is re-entrant, preventing deadlocks when multi-step intent execution runs nested actions.
2. **Synchronous Execution**: Intent actions execute synchronously against the engine model state before triggering a single UI state sync tick.
3. **Revision Integrity**: Every intent batch MUST increment the engine revision counter exactly once per atomic commit, preserving undo/redo grouping boundary.

---

## 3. Engine API Interfaces for Intent Executors

```ts
// Core lock execution wrapper for intent actions
export function runLockedReporting<T>(fn: () => T): Outcome<T> {
    // Executes fn within engine lock, returning Outcome<T>
}
```
