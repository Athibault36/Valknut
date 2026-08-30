# Hermes Agent (primary) — Valknut Forge

Hermes is the **primary** long-running agent framework. **Design model: Nemotron-3.5 Lightning** (not Ultra by default).

## Intent

- Multi-step planning over Valknut OS architecture and code
- Tool calling (filesystem, build, test, QEMU)
- Code generation + execution loops inside `forge/sandbox`
- Multi-agent orchestration of roles under `forge/agents/roles/`

## Config

| Key | Source |
|-----|--------|
| Design model | `NIM_MODEL_DESIGN` (= Lightning) in `forge/.env` |
| API | `NIM_BASE_URL` + `NIM_API_KEY` |
| Ultra | `NIM_MODEL_ULTRA` — rare sticky / whole-tree reviews only |
| Parallelism | `FORGE_MAX_PARALLEL_AGENTS` (budget throttle) |

## Cursor / local design call

```powershell
powershell -File forge/tools/nim-design.ps1 -PromptFile docs/roadmap/prompts/design-next.md
# or: -Prompt "..."
```

Output: `forge/out/nim-design-latest.md`. Implement that plan next (unless it violates `AGENTS.md` hard rules).

## Run notes

Full Hermes package wiring lands when the NVIDIA Hermes CLI/SDK path you use is installed on this host. Until then:

1. Use `nim-design.ps1` (Lightning) for architecture / next-step design.
2. Point any Hermes install at this repo root and `AGENTS.md`; set its model to `NIM_MODEL_DESIGN`.
3. Keep day-to-day compile/test on OpenHands / local toolchains / Cursor.

## System preamble (paste into Hermes)

```
You build Valknut OS: a custom Rust microkernel (Limine), not Linux.
Read docs/roadmap/CURRENT.md before every task.
Design with Nemotron-3.5 Lightning; Ultra only if explicitly requested for a sticky failure.
Stay within ~$200 budget; prefer local builds.
UI brand: docs/brand/IDENTITY.md (valknut knot, northern palette).
Repo: forge/ = builder; os/ = OS sources. Mojo > C++ outside os/kernel.
```
