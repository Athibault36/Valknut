---
name: valknut-forge
description: >-
  Advance Valknut Forge and OS milestones. Use when the user asks to build Valknut,
  advance a milestone, work on the custom kernel, Forge agents, Hermes/NIM, OpenHands,
  or the bootable ISO. Read CURRENT.md first.
---

# Valknut Forge — builder skill

## When to use

Any request to implement, advance, or debug Valknut Forge or Valknut OS in this repo.

## Procedure (every run)

1. Read `docs/roadmap/CURRENT.md` — source of truth for the active milestone.
2. **Design (fluid, default):** For any non-trivial next step, call Lightning with no ceremony:
   `python forge/tools/nim_design.py --prompt-file docs/roadmap/prompts/design-next.md`
   (or a one-shot `--prompt "..."`). Read `forge/out/nim-design-latest.md` and implement that plan unless it violates hard rules. Do **not** wait for the user to ask for a design call.
3. Skim `AGENTS.md` and `docs/brand/IDENTITY.md` if UI or product boundaries are involved.
4. If architecture scope is unclear, read the relevant section of `docs/roadmap/MASTER_PLAN.md`.
5. Implement the **smallest** change that moves `CURRENT.md` forward (per Lightning’s plan when applicable).
6. Run verification listed in `CURRENT.md` (or compile/test stubs if that is all that exists yet).
7. Update `CURRENT.md` checkboxes / status when a step completes.
8. Prefer local compile/test loops; **Ultra** only for sticky failures (budget). Lightning is the design model.

## Hard constraints

- **Forge** stack lives under `forge/` (NIM Ultra, Hermes primary, OpenHands/MCP secondary, CMake/Ninja, Docker).
- **OS** lives under `os/` — custom Rust microkernel. **Never** add a Linux kernel to the OS product.
- Do not treat Axum/Hermes/Docker as the kernel.
- Keep Valknut visual identity for any UI chrome.

## Role hints

When splitting work, use prompts in `forge/agents/roles/`:

- `kernel-architect.md`
- `compiler-engineer.md`
- `filesystem-designer.md`
- `networking-stack.md`
- `ui-ux-subsystem.md`
- `security-subsystem.md`
- `integration.md`
- `test-qa.md`

## Sandbox

Prefer `forge/sandbox/Dockerfile` for isolated builds when Docker is available. On Windows without Firecracker, Docker Desktop / WSL2 is the default.
