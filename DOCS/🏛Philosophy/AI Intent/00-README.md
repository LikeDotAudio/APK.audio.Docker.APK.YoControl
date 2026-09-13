# AI Intent Architecture & Implementation Guide

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/00-README.md`  
**Scope:** Architectural blueprint, substrate connections, and implementation guide for driving OneScope via AI Intent planners.  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/` (Audited 2026-08-13) and `Documentation/10_Plans/12_AIFoundations/`.

---

## 1. System Architecture

The AI Intent system provides a clean, deterministic, headless API for language models, automated planners, and scripts to manipulate schematic drawings and compute financial pricing without invoking React hooks or UI rendering layers.

```
                    ┌───────────────────────────────────────┐
                    │  Chat / Agent Planner / AI Client     │
                    └───────────────┬───────────────────────┘
                                    │  Intent Payload (Discriminated Union)
                    ┌───────────────▼───────────────────────┐
                    │  INTENT LAYER                         │
                    │  validate · plan · execute            │
                    │  returns Outcome<T>                   │
                    └───────┬───────────────────┬───────────┘
                            │                   │
            ┌───────────────▼──────┐   ┌────────▼─────────────────┐
            │ SchematicEngine      │   │ Financial Costing Engine │
            │ 22 methods, sync     │   │ MoneySum, RedFlags       │
            └───────────┬──────────┘   └────────┬─────────────────┘
                        │                       │
            ┌───────────▼───────────────────────▼─────────────────┐
            │ engineSingleton · runLockedReporting · api/client   │
            └──────────────────────────────────────────────────────┘
```

---

## 2. Core Operational Principles

1. **Refusal over Fabrication (F-D3)**: The intent engine strictly refuses invalid entity types, ambiguous parent targets, or missing target IDs with an explicit `skip('refused', detail)` outcome rather than falling back to default device types or silently creating invalid objects.
2. **Intent-Supplied Deterministic IDs (F-D1)**: The intent planner mints entity UUIDs upfront (`crypto.randomUUID()`) and supplies them in creation payloads so that multi-step operations (create, parent, wire, rename) reference the new entity deterministically in a single transactional plan without relying on UI diffing.
3. **Structured Outcomes (`Outcome<T>`)**: Methods do not return raw `void` or ambiguous `null`. Operations return `{ ok: true, value }` or `{ ok: false, skipped: SkipReason, detail?: string }`.
4. **Bypass the React State Seam**: Intent execution bypasses React hooks (`useEntityOperations`) and operates directly on `SchematicEngine` / `engineSingleton` via pure service handlers.

---

## 3. Intent Engines & Modules Index

| Intent Module | Documentation File | Primary Scope & Functionality |
|---|---|---|
| **Architecture Overview** | 00-README.md | High-level system design, layer mapping, and implementation doctrine. |
| **Developer & Agent Guide** | IMPLEMENTATION-GUIDE.md | Step-by-step developer and AI agent manual for implementing and extending intent hooks. |
| **Engine & Substrate** | 01-the-engine.md | `SchematicEngine` mutators, revision counting, entity lookup, and execution locking. |
| **Connection & Transport** | 02-the-connection.md | `engineSingleton`, transport boundaries, and headless non-React execution hooks. |
| **Intent: Drawing** | 03-intent-drawing.md | `DrawIntentHooks`: Entity creation (`addEntity`), room creation (`addRoom`), portals (`addPortal`), catalog insertion, and type validation. |
| **Intent: Manipulation** | 04-intent-manipulation.md | Structural operations: grouping, reparenting, non-modal batch deletion, and automatic port-to-port wiring. |
| **Intent: Editing** | 05-intent-editing.md | Property updates, port label modifications, metadata editing, and deterministic entity addressing. |
| **Intent: Pricing** | 06-intent-pricing.md | Financial estimation substrate: `MoneySum`, costing tables, `UnpricedReason` handling, and red-flag calculation. |
| **Intent: Saving & Publishing** | 07-intent-saving-publishing.md | State commit, revision history, push/export validation gates, and publishing red-flag checks. |
