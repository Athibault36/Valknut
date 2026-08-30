# Valknut Forge

Host-side multi-agent builder that constructs **Valknut OS**.

## Stack

| Layer | Choice |
|-------|--------|
| Model (design) | **Nemotron-3.5 Lightning** via NIM (`NIM_MODEL_DESIGN`) |
| Model (rare) | Nemotron-3 Ultra — sticky reviews only |
| Primary agent | Hermes (Lightning for design) |
| Secondary | OpenHands, MCP agents, OpenCode-style workflows |
| Build | CMake + Ninja (interop), **Mojo > C++** for new Forge code, Rust (OS kernel), Go |
| Sandbox | Docker / Podman (Firecracker when available) |
| Test | GoogleTest / Catch2 / PyTest + CTest; Mojo tests when adopted |

## Setup

```bash
cp forge/.env.example forge/.env
# edit NIM_API_KEY / NIM_BASE_URL / NIM_MODEL_ULTRA
```

Optional Docker sandbox build:

```bash
docker build -t valknut-forge-sandbox forge/sandbox
```

## Layout

- `agents/hermes/` — primary agent config + run notes
- `agents/openhands/` — secondary terminal agent hooks
- `agents/mcp/` — MCP tool catalog notes
- `agents/roles/` — parallel role system prompts
- `sandbox/` — Dockerfile for isolated compile/test
- `tools/` — host helper scripts
