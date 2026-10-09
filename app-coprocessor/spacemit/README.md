# SpacemiT auxiliary-core applications

Standalone edition-2024 package consuming
[`spacemit-rs`](https://github.com/kyanitecomputer/spacemit-rs) through pinned
Git dependencies. Its HAL in turn pins the generated
[`spacemit-pac`](https://github.com/kyanitecomputer/spacemit-data).
No sibling checkouts are needed. Existing ASPEED applications, targets and locks
are unchanged. Rust 1.98.1 is pinned in this package's `rust-toolchain.toml`.

| Feature | Target | Role |
| --- | --- | --- |
| `k1-rcpu` | `riscv32imafc-unknown-none-elf` | N308 RPMsg echo, no PM endpoint |
| `k3-rcpu1` | `riscv64gc-unknown-none-elf` | Independent RT24 hart1, retain vendor core0 |
| `k3-rcpu0-experimental` | `riscv64gc-unknown-none-elf` | Base-only lab service, never management-ready |

`spacemit-auxiliary` is a local binary calling the canonical firmware library,
rather than referencing another repository's binary source or copying its
startup, traps, resource table, critical sections or physical gate.
The library exposes the same Echo/transport/contract components and selected HAL.
This is working application packaging, not a claim that ASPEED sensor/fan
services or unsupported SpacemiT PM backends have been ported.

**Not deployable as shipped.** The shared absent contract halts before MMIO,
queue initialization or readiness. Hardware testing is deferred. No fixture
proofs, dummy management success, translations or cache coherency are invented.
The firmware's
[physical-contract documentation](https://github.com/kyanitecomputer/spacemit-rs/blob/main/docs/physical-contract.md)
remains authoritative.

```sh
bash app-coprocessor/spacemit/check.sh
```

The check includes host library tests, Clippy, three independent images in both
debug/release, and canonical ELF/resource/absent-contract validation. Builds
live under this package's ignored `target/`; no flashing is performed. Linker
scripts are supplied by the runtime crate; validation tools are resolved from
the pinned firmware Git checkout via Cargo metadata. Once dependencies have
been fetched, `CARGO_NET_OFFLINE=true` also works.
