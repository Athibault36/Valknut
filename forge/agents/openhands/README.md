# OpenHands (secondary)

Terminal-driven coding agent for high-volume edit/compile cycles.

## Use when

- Implementing kernel/userland files after architecture is set
- Iterating on compile errors inside Docker sandbox
- Ultra/Hermes should not burn tokens on routine fixes

## Hook

Point OpenHands workspace at the Valknut repo root. Prefer working tree under `os/` for OS code and `forge/` for builder tooling only.

Suggested startup instruction:

```
Follow AGENTS.md. Advance docs/roadmap/CURRENT.md only. No Linux kernel.
```
