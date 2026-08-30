# Valknut — Forge Agent + Custom OS Plan

## Locked split (critical)

| Product | What it is | Where it runs |
|---|---|---|
| **Valknut Forge** | The **builder agent system** (this stack) | Your **dev host** (Windows + Core Ultra 7 265K + NIM cloud) |
| **Valknut OS** | The **custom bare-metal OS** Forge builds | QEMU + real metal ISO — **not** Linux |

Forge uses Nemotron / Hermes / Docker / CMake. The OS does **not** embed that stack as its kernel.

---

## Product 1 — Valknut Forge (agent stack)

### 1. Model layer (max throughput)

- **Primary model:** Nemotron‑3 Ultra via **NVIDIA NIM** (550B total / 55B active MoE; hybrid Mamba‑Attention; NVFP4 on NVIDIA cloud GPUs; MTP; long context up to provider limits).
- **Why NIM:** Runtime matched to Ultra; highest practical throughput without owning a DGX.
- **Host reality (locked):** No local DGX H100 / GB200. Ultra via **NIM** only as needed. Local Core Ultra NPU/iGPU for light helpers. **Budget ceiling ~$200** — prefer free NIM/HF tiers, batch Ultra calls, use cheaper/local models for routine compile-fix loops when quality allows.

### 2. Agent layer (autonomous OS construction)

- **Primary:** **Hermes Agent** (NVIDIA / Ultra-oriented agent framework) — multi-step planning, tool calling, code gen + execution loops, architecture + refactor, multi-agent workflows.
- **Secondary:**
  - **OpenHands** (and similar terminal-driven coding agents)
  - **MCP-based agents** — filesystem, compiler, debugger, QEMU, git
  - **OpenCode** — multi-file generation where useful
- **Cursor integration:** Project skill + `AGENTS.md` so local/Cloud Cursor agents follow Forge roles and hand work to Hermes/OpenHands loops when configured.

### 3. Tooling layer

- **Build:** CMake + Ninja (interop); **Mojo preferred over new C++** for Forge-native / userland performance code; Clang / GCC / MSVC only when ABI/deps force C++; **Rust** (OS kernel + concurrency); **Go** (networking/services agents produce)
- **Language policy (locked):** Mojo > C++ for new non-kernel systems code; never Mojo in `os/kernel`. Accept Modular toolchain immaturity/cost for that bet.
- **Sandbox:** Docker / Podman; **Firecracker** microVMs where the host allows (prefer WSL2/Linux runner on this Windows box; Docker Desktop as day-1 default)
- **Test:** GoogleTest / Catch2 / PyTest; CTest via CMake; Mojo tests when Mojo packages land
- **VCS/CI:** Git + CI that runs compile/test in containers

### 4. Acceleration layer (adapted to your hardware)

| Spec ask | Locked substitute |
|---|---|
| DGX H100 / GB200 cluster | **NIM Ultra** as needed — **no cluster purchase**; stay inside ~$200 |
| NVLink MoE parallelism | Handled inside NIM deployment |
| 8–32 concurrent agents | Cap concurrency to **budget** (often 1–3 hot agents + role prompts); scale only when free/credit allows |
| MTP / LatentMoE / hybrid attention | Consumed via NIM Ultra; not reimplemented locally |

**Parallel agent roles (Forge):** Kernel architect, compiler engineer, filesystem designer, networking stack engineer, UI/UX subsystem agent, security subsystem agent, integration agent, test/QA agent.

### 5. Forge UI identity

Forge’s own chrome (dashboards, agent consoles) uses the **Valknut** visual identity (Norse knot, northern slate/steel/ember)—same brand as the OS it builds.

### 6. Forge workflow (12-month OS build — budget-first)

Forge still uses the same agent roles and tooling; **calendar is 12 months**, not a 12-week crash. Time buys fewer paid Ultra tokens and more local compile/test loops.

| Quarter | Months | Forge + OS focus |
|---|---|---|
| Q1 Foundations | 1–3 | Architecture specs in `os/docs/`; Limine + custom Rust kernel boots (serial/FB); basic MM/IPC/init; Docker/QEMU compile-test loops |
| Q2 Core services | 4–6 | FS, networking, drivers via parallel roles; Valknut-branded shell chrome; continuous sandbox CI |
| Q3 Harden | 7–9 | Security, package manager, dual-node stretch goals, deeper tests/fuzz seeds |
| Q4 Release | 10–12 | Long-context integration passes (Ultra sparingly); fuzzing; docs; **bootable ISO beta** |

Ultra long-context architecture/integration passes are **scheduled milestones**, not daily burn. Day-to-day: OpenHands/MCP + local toolchains + Cursor; Ultra for hard design reviews and sticky failures.

---

## Product 2 — Valknut OS (what Forge builds)

### Locked OS decisions

- **Custom Rust microkernel** — Limine boot → bare metal / QEMU ISO.
- **No Linux kernel** in the product.
- **Valknut-themed** framebuffer/shell UI (Dear ImGui or equivalent produced by the UI agent)—brand tokens as previously locked.
- OS userland/services grow from Forge’s Q1 architecture work; stack details (IPC, FS, net) are **outputs of Months 1–2**, not pre-copied from Forge’s agent stack.
- Dual-node / NPU-in-OS / WireGuard-in-OS are **OS features** scheduled by the architecture pass if still desired—not confused with Forge’s Docker networking.

```mermaid
flowchart LR
  subgraph forgeHost [Dev host - Core Ultra + NIM]
    Ultra[Nemotron3 Ultra NIM]
    Hermes[Hermes primary]
    Hands[OpenHands MCP OpenCode]
    Sandbox[Docker Podman Firecracker]
    Ultra --> Hermes
    Hermes --> Hands
    Hands --> Sandbox
  end

  subgraph osTree [os/ repo tree]
    Specs[Architecture specs]
    Kernel[Custom Rust kernel]
    Services[OS services]
    Iso[Bootable ISO]
  end

  Hermes -->|generates reviews| Specs
  Hands -->|compile test loops| Kernel
  Kernel --> Services --> Iso
```

---

## Repo layout (after Phase 0 approval)

```
valknut/
  forge/                    # builder agent system (THIS stack)
    agents/                 # Hermes config, role prompts, MCP
    sandbox/                # Docker/Firecracker recipes
    tools/                  # CMake wrappers, CI helpers
  os/                       # custom OS (built by Forge)
    boot/
    kernel/
    userland/
    drivers/
    docs/                   # architecture specs from Q1
  docs/roadmap/
    MASTER_PLAN.md
    CURRENT.md
  .cursor/skills/valknut-forge/
  .cursor/rules/valknut.mdc
  AGENTS.md
```

---

## Phase 0 — Workspace + Forge scaffold (do first)

1. Create `Desktop\Valknut` monorepo (`forge/` + `os/` stubs).
2. Wire **Forge**: NIM Ultra env template, Hermes-primary agent docs/config, OpenHands/MCP secondary hooks, Docker sandbox skeleton, CMake/Ninja + Rust/Go toolchain docs.
3. Cursor: `valknut-forge` skill + `AGENTS.md` (role roster, no Linux-kernel-in-OS rule, Valknut brand).
4. `CURRENT.md` → Phase 0 complete / Month 1 foundations.

Phase 0 does **not** generate the full kernel; it makes Forge runnable for the 12-month build.

---

## Budget map (~$200 intact)

**Hard rule:** Prefer $0 burn; never require DGX or paid clusters.

| Spend | Amount |
|---|---|
| USB / blank media for real-metal boots | small slice of $200 |
| Domain/docs hosting (optional) | small slice or free |
| Toolchains, QEMU, Docker, Limine, Rust/Go | **$0** OSS |
| NIM Ultra | **free tier / credits first**; paid only if you explicitly top up later — not assumed |
| Concurrent agents | throttled so API cost stays near zero |

Forge’s “acceleration” features (MTP, MoE, etc.) come **for free inside NIM’s runtime** when you call Ultra — you do not buy Hopper/Blackwell hardware.

---

## Verification

**Forge:** Agent can open repo, call tools, compile a hello kernel crate in sandbox, post a log Ultra can critique.  
**OS:** ISO boots in QEMU; serial “Valknut boot OK”; no Linux kernel in boot chain; brand splash matches Valknut identity by UI milestone.

---

## What we will not do

- Treat Hermes/NIM/Docker/CMake as the **OS kernel**
- Default new Forge systems code to **C++** when Mojo would do (locked: Mojo > C++)
- Burn the $200 on cloud GPUs or always-on paid agents
- Require a personal DGX cluster to start
- Ship Linux as Valknut OS
- Confuse Forge UI with the OS shell (same brand language, different binaries)

---

## Immediate next steps

1. Work from **`C:\dev\Valknut`** (local path; not OneDrive).
2. Advance **Month 1** per `docs/roadmap/CURRENT.md` (architecture + Limine/QEMU boot).
3. Prefer local/Docker compile loops; Ultra only for sticky design reviews.

