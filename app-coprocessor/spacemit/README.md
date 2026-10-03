# SpacemiT auxiliary-core applications

Standalone edition-2024 package using sibling `spacemit-rs` and `spacemit-data`.
Existing ASPEED applications, targets and locks are unchanged. Place all three
repositories beside one another. The tested toolchain is Rust 1.98.1.

| Feature | Target | Role |
| --- | --- | --- |
| `k1-rcpu` | `riscv32imafc-unknown-none-elf` | N308 RPMsg echo, no PM endpoint |
| `k3-rcpu1` | `riscv64gc-unknown-none-elf` | Independent RT24 hart1, retain vendor core0 |
| `k3-rcpu0-experimental` | `riscv64gc-unknown-none-elf` | Base-only lab service, never management-ready |

`spacemit-auxiliary` compiles the canonical firmware entry file, rather than
copying its startup, traps, resource table, critical sections or physical gate.
The library exposes the same Echo/transport/contract components and selected HAL.
This is working application packaging, not a claim that ASPEED sensor/fan
services or unsupported SpacemiT PM backends have been ported.

**Not deployable as shipped.** The shared absent contract halts before MMIO,
queue initialization or readiness. Hardware testing is deferred. No fixture
proofs, dummy management success, translations or cache coherency are invented.
The existing firmware physical-contract documentation remains authoritative.

```sh
CARGO_NET_OFFLINE=true bash app-coprocessor/spacemit/check.sh
```

The check includes host library tests, Clippy, three independent images in both
debug/release, and canonical ELF/resource/absent-contract validation. Builds
live under this package's ignored `target/`; no flashing is performed.
