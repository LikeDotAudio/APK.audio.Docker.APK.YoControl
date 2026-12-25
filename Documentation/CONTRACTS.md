# Contract Bindings — `APK:Yo`

The full contract list is in [🤝Standards and Protocols/CONTRACTS.md](%F0%9F%A4%9DStandards%20and%20Protocols/CONTRACTS.md). This page stays so that older links work.

## Retain

Retained: the mailbox, the presence seat of YO, `Yo/alarm` and `Gui/Chat/SOS/YO_BIG_ALARM`.

- **An SOS is a standing call.** It stays until a person stands it down with an empty retained payload. YO does not clear its own call.
- **A retained SOS delivered on subscribe is not sounded again.** Only a new call that arrives live sounds the siren.
- **`Yo/alarm` is cleared when the last standing call is stood down.**
