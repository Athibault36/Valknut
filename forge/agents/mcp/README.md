# MCP agents (secondary)

Structured tool calling for Forge.

## Planned MCP surfaces

| Tool domain | Purpose |
|-------------|---------|
| Filesystem | Read/write under repo (respect `.gitignore` / secrets) |
| Compiler | Invoke CMake/Ninja, `cargo`, rustc freestanding builds |
| Debugger | GDB/LLDB against QEMU stubs |
| QEMU | Boot ISO / serial capture |
| Git | Status, diff, commit when user requests |

## Catalog stub

See `tools.json` for a machine-readable list Forge/Cursor can extend.
