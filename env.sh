# Uses the Rust toolchain in .rust next to this file if there is one
rust=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/.rust
if [ -d "$rust" ]; then
    export RUSTUP_HOME=$rust/rustup CARGO_HOME=$rust/cargo
    export PATH=$CARGO_HOME/bin:$PATH
fi
