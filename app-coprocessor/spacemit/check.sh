#!/usr/bin/env bash
# Software application integration only. Never installs a deployment contract.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here"
export CARGO_TARGET_DIR="$here/target"
export PYTHONDONTWRITEBYTECODE=1
manifest="$here/Cargo.toml"
out="$CARGO_TARGET_DIR/integration"
mkdir -p "$out"
cargo fmt --manifest-path "$manifest" -- --check
cargo test --locked --manifest-path "$manifest" --lib
cargo clippy --locked --manifest-path "$manifest" --lib --tests -- -D warnings
# Resolve validation tools from the same pinned Git source as the firmware crate.
support_root=$(cargo metadata --locked --manifest-path "$manifest" --format-version 1 | python3 -c '
import json, pathlib, sys
packages = json.load(sys.stdin)["packages"]
firmware = next(p for p in packages if p["name"] == "spacemit-firmware")
print(pathlib.Path(firmware["manifest_path"]).parent.parent)
')
for profile in debug release; do
    args=()
    [[ $profile == release ]] && args+=(--release)
    for image in k1 k3-1 k3-0-experimental; do
        extra=()
        case $image in
            k1) target=riscv32imafc-unknown-none-elf; feature=k1-rcpu; script=n308.ld; extra=(-C link-arg=--defsym=ENTRY_POINT=0x30800004);;
            k3-1) target=riscv64gc-unknown-none-elf; feature=k3-rcpu1; script=rt24-core1.ld;;
            k3-0-experimental) target=riscv64gc-unknown-none-elf; feature=k3-rcpu0-experimental; script=rt24-core0.ld;;
        esac
        cargo rustc --locked --manifest-path "$manifest" --bin spacemit-auxiliary --target "$target" --no-default-features --features "$feature" "${args[@]}" -- \
            "${extra[@]}" -C link-arg=-T"$script" -C link-arg=--defsym=MAIN_STACK_SIZE=65536
        cp "$CARGO_TARGET_DIR/$target/$profile/spacemit-auxiliary" "$out/$image-$profile.elf"
        python3 "$support_root/tools/validate-elf.py" "$out/$image-$profile.elf" --image "$image"
        cargo clippy --locked --manifest-path "$manifest" --bin spacemit-auxiliary --target "$target" --no-default-features --features "$feature" "${args[@]}" -- -D warnings
    done
done
printf 'SpacemiT application library and six linked ELF/contract checks passed; physical deployment remains blocked.\n'
