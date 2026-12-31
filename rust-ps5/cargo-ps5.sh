#!/usr/bin/env bash
# Runs cargo for the PS5: cargo-ps5.sh rustc --release -p gm8emulator --lib --crate-type staticlib
# The staticlib lands in <target dir>/x86_64-ps5-freebsd/release. build.sh makes the title from it.
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
. ~/ps5sdk-ports/env.sh
. "$root/../env.sh"
wrapper=$PS5_NATIVE_APP_TEMPLATE/tooling/prospero-clang18
export CC_x86_64_ps5_freebsd=$wrapper CXX_x86_64_ps5_freebsd=$wrapper++ AR_x86_64_ps5_freebsd=llvm-ar
export CFLAGS_x86_64_ps5_freebsd=-fPIC CXXFLAGS_x86_64_ps5_freebsd=-fPIC
# build-std is unstable; the libc crate must keep the console's FreeBSD 11 layouts in every version.
export RUSTC_BOOTSTRAP=1 RUST_LIBC_UNSTABLE_FREEBSD_VERSION=11
export RUSTFLAGS="${RUSTFLAGS:-} --cfg libc_unstable_freebsd_version=\"11\""
command=$1
shift
exec cargo "$command" --target "$root/target-spec/x86_64-ps5-freebsd.json" \
    -Zbuild-std=std,panic_abort -Zbuild-std-features= "$@"
