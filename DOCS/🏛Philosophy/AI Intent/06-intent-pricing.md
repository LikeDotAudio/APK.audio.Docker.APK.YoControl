# AI Intent Implementation — Pricing Intents (`price.*`)

**Location:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/06-intent-pricing.md`  
**Derived From:** `APK:Documentation/002_🏛⚖📜 Philosophy/AI Intent/06-intent-pricing.md`

---

## 1. Intent Scope & Financial Substrate

Pricing intents calculate equipment BOM totals, labor costs, and financial red flags.

### Core Pricing Principles (M1 Doctrine)
1. **Totals are Never Scalars**: Financial totals return `MoneySum` structures containing currency totals along with counts of unpriced items.
2. **Unpriced is a Value, Not Zero**: Absent price data is represented as an explicit `Unpriced(Reason)` value (e.g. `NO_PRICE_ROW`, `DISCONTINUED`), never converted silently to $0.00.
3. **Red-Flag Reporting**: Provides 33 structured `RF-` code diagnostics for missing rates, unpriced parts, or incomplete vendor costing.

---

## 2. Intent Interfaces

```ts
export interface PriceCalculationResult {
    total: MoneySum;
    redFlags: RedFlagDiagnostic[];
    unpricedEntities: Array<{ id: string; reason: UnpricedReason }>;
}
```

---

## 3. Built — `frontend/src/SchematicEngine/intent/priceHooks.ts` (2026-08-14)

`PriceIntentHooks.quote()` returns `PriceIntentResult` — the interface above, plus
`blocked` and `rowCount`. Read-only: nothing in the module writes to the engine, the
price book, or the project.

**There is deliberately no scalar total, and a test asserts its absence.** No
`totalAmount`, no `grandTotal`. The regression this guards against is an *addition*
rather than a change: somebody adds one "so the agent can just read it", and from then
on an LLM asked for a number takes the number while *"3 parts are awaiting quote"*
never reaches the human. `MoneySum` cannot be printed carelessly, which is the whole
of principle 1.

**Quantity multiplies a priced row and never an unpriced one.** A hole is one hole
however many of the part there are — counting it four times would make "4 unpriced"
mean two different things depending on whether the four were one line or four lines.

**A null cost with no stated reason is `'not-in-book'`, not zero.** Something was
looked for and not found, which is the distinction principle 2 exists to carry.

**`explain()` reads its advice out of `RED_FLAG_REGISTER`** rather than composing a
sentence, so an agent's advice and the RED FLAGS panel's advice are the same sentence.
Re-measured 2026-08-14: **33** codes in `RedFlagCode` and **33** rows in the register,
and `redFlagDef()` throws on a code with no row, so the two cannot diverge silently.

## 4. Not built

**Labour costs and rate-card estimation.** §1 names labour alongside equipment BOM
totals; `quote()` prices rows and does not reach `blendedLabourRate` or the LOM. Raised
on the Backlog rather than half-built.
