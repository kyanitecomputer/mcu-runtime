# AST2700 flash image with a NATS payload

A test image from before [Cairn](https://github.com/kyanitecomputer/cairn), which builds its
own now (`dagger call image` there). It consists of the BootMCU firmware from `app-rot`, a
TamaGo program for the main cores from `../cmd/nats`, and the vendor's prebuilt files, put
together by `tools/imgtools`.

```sh
dagger call build-ast-2700-image \
    --aspeed-rs ../aspeed-rs \
    --aspeed-data ../aspeed-data \
    --tamago ../tamago \
    --tamago-go ../../tamago/tamago-go \
    --cmd-nats ../cmd/nats \
    --aspeed-go ../aspeed-go \
    --lneto ../lneto \
    --nats-server ../nats-server \
    --scree ../scree \
    --bmc-pb ../bmc-pb/ast2700a1 \
    export --path ./out
```

| Flag | Default | |
|---|---|---|
| `--image-size` | `32M` | Size of the image |
| `--output-name` | `ast2700_bootmcu_nats.bin` | Its name |
| `--ca35-link-address` | `0x404000000` | Where the main cores' program is linked |
| `--ca35-reserve` | `0x1000` | Bytes kept free in front of it |
| `--go-build-tags` | `linkcpuinit,ast2700dcscm` | |
| `--include-ssp`, `--include-tsp` | `false` | Add the vendor's firmware for these cores |

`cd tools/imgtools && GOWORK=off go run . spi-image --help` does the last step without Dagger.
