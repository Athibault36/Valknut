# Valknut — agent instructions

You are working in the **Valknut** monorepo. There are two products; do not mix their stacks.

## Products

1. **Valknut Forge** (`forge/`) — builder agent system on the **dev host** (Windows + Core Ultra + NIM).
2. **Valknut OS** (`os/`) — **custom** bare-metal Rust microkernel. **No Linux kernel** in the OS product.

## Hard rules

- Never introduce a Linux kernel (guest or host) as Valknut OS.
- Never treat Hermes, NIM, Docker, CMake, or Axum as the OS kernel.
- Keep spend near **$0–$200**: prefer OSS, local compile/test, free NIM credits; Ultra only for hard design reviews and sticky failures.
- UI (Forge consoles and OS shell) must follow **Valknut** brand: Norse triple-triangle knot, northern slate/steel/ember — see `docs/brand/IDENTITY.md`. No purple AI defaults.
- **Mojo over C++ (locked):** Prefer **Mojo** for new Forge-native / userland performance code that would otherwise be C++. Allow C++ only when a dependency or ABI forces it. **Never Mojo in `os/kernel`** (kernel stays Rust). Immature toolchain and Modular cost are accepted for that bet — do not default new work to C++ out of habit.

## Before coding

1. Read `docs/roadmap/CURRENT.md` (active milestone).
2. Read `docs/roadmap/MASTER_PLAN.md` if scope is unclear.
3. Prefer the smallest change that advances `CURRENT.md`.

## Forge stack (host only)

- **Model (design, default):** Nemotron-3.5 Lightning via NVIDIA NIM (`NIM_MODEL_DESIGN` / `NIM_MODEL_SUPPORT`).
- **Model (rare reviews):** Nemotron-3 Ultra (`NIM_MODEL_ULTRA`) — sticky failures / whole-tree reviews only.
- **Primary agent:** Hermes (`forge/agents/hermes/`) — should target Lightning for design.
- **Secondary:** OpenHands, MCP tools, OpenCode-style multi-file work (`forge/agents/`).
- **Tooling:** CMake + Ninja (legacy/interop), **Mojo preferred over new C++**, Clang/GCC/MSVC when forced, **Rust** (OS kernel), Go, Docker/Podman, GTest/Catch2/PyTest / Mojo tests as adopted.
- **Design loop:** Before non-trivial architecture/impl, run `powershell -File forge/tools/nim-design.ps1` (Lightning) and follow the returned plan unless it violates hard rules.
- **Roles:** see `forge/agents/roles/`.

## OS stack (what Forge builds)

- Limine + custom Rust kernel under `os/kernel/`.
- Boot/ISO tooling under `os/boot/`.
- Architecture specs under `os/docs/` (Q1 deliverable).

## After coding

- Run the verification steps listed in `CURRENT.md`.
- Update `CURRENT.md` status when a milestone completes.
- Do not commit secrets (`.env`).
