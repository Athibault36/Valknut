# Mojo (Forge preference)

Valknut **prefers Mojo over C++** for new Forge-native and OS-userland performance code.

- Kernel (`os/kernel`) remains **Rust** — no Mojo there.
- C++ only when a dependency or ABI requires it.
- See `AGENTS.md` and `docs/roadmap/MASTER_PLAN.md` (tooling layer).

When Modular’s SDK is installed on the host, put packages under `forge/mojo/` and wire CI later. Until then this folder documents the locked bet.
