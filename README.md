# mcu-runtime

Firmware for the helper processors in ASPEED's management controllers: the one that boots the
chip and the ones that watch it. The main cores run something else, such as
[Cairn](https://github.com/kyanitecomputer/cairn), whose AST2700 images start with the firmware from here.

> **Experimental.** The boot firmware of the AST2700 and the UART start of the AST1060 have
> run on hardware. Most of the rest only compiles.

## What is in here

| Directory | For | Language |
|---|---|---|
| `app-rot/` | Boot and root of trust: AST2700 BootMCU, AST1060 | Rust, [Embassy](https://embassy.dev) |
| `app-coprocessor/ssp/` | Sensors and fans on the AST2600 and AST2700 | Rust, Embassy |
| `app-coprocessor/coldfire/` | SDK for the ColdFire core of the AST2400 and AST2500, see [its README](app-coprocessor/coldfire/README.md) | C |
| `ipc-proto/` | Messages between the cores | Rust |
| `tools/` | Loaders for booting over UART, and a tool that builds flash images | Go |

## State by chip

| Chip | Role | State |
|---|---|---|
| AST2700 BootMCU | Trains the DRAM, starts the main cores | works on hardware |
| AST1060 | Checks the firmware of a server before it starts | boots on hardware; the checks are in progress |
| AST2400, AST2500 ColdFire | Helper core | passes its tests on the host |
| AST2600 SSP | Sensors, fans | compiles |
| AST1040, AST1080, AST2700 SSP and TSP | | stubs |

## Build it

You need [Dagger](https://dagger.io), which fetches [aspeed-rs](https://github.com/kyanitecomputer/aspeed-rs) and
[aspeed-data](https://github.com/kyanitecomputer/aspeed-data) too.

```sh
dagger call ci               # everything CI runs, with a boot test in QEMU
dagger call check-rot        # or one part of it
dagger call check-ssp
dagger call check-coldfire
dagger call qemu-test
```

## Boot an AST1060 over UART

```sh
cd app-rot
cargo build --bin rot_ast1060 --features ast1060 --target thumbv7em-none-eabihf --release
rust-objcopy --strip-all -O binary \
    target/thumbv7em-none-eabihf/release/rot_ast1060 /tmp/rot_ast1060.bin

(cd ../tools/imgtools && GOWORK=off go run . uart-image \
    --input /tmp/rot_ast1060.bin --output /tmp/rot_ast1060_uart.bin)
(cd ../tools/ast1060-load && GOWORK=off go run . \
    -port /dev/ttyUSB0 -wait 30s -monitor /tmp/rot_ast1060_uart.bin)
```

## More

[Bringing up the BootMCU](docs/bootmcu-bringup.md),
[AST2700 test image](docs/ast2700-image.md), [roadmap](ROADMAP.md).

## Contributing

The [contributing guide](https://github.com/kyanitecomputer/.github/blob/main/CONTRIBUTING.md) applies to all Kyanite repositories.
Working with an LLM? [AGENTS.md](AGENTS.md) is written for it, and
[Using LLMs](https://github.com/kyanitecomputer/.github/blob/main/CONTRIBUTING.md#using-llms) has the
rules. Please report vulnerabilities [in private](https://github.com/kyanitecomputer/.github/blob/main/SECURITY.md).

## License

[Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
