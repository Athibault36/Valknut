# Scheduler

**Status:** Q1 — cooperative switch + soft preempt on PIT ticks.

## Model

- Boot roster: idle + init tasks (`sched: task id=`).
- Cooperative context switch (`sched: switch_ok`).
- Soft preempt: PIT IRQ sets flag; switch path observes it (`sched: preempt_ok`).
- No full preemptive multiprocessor yet (`acpi: cpu_n=1` on default QEMU).

## Markers

| Marker | Meaning |
|--------|---------|
| `sched: idle_ready` | Roster parked |
| `sched: switch_ok` | Context switch completed |
| `timer: ticks=` | PIT tick counter advanced |
| `sched: preempt_ok` | Soft preempt observed |
| `ipc: block_timeout_ok` | Blocking wait uses ticks |

## Next

- Hard preempt with saved IRQ frames.
- Per-CPU runqueues after SMP bring-up (MADT already enumerates LAPICs).
