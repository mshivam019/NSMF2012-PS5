# udon

> [!NOTE]
> This is a changed copy of [udon](https://github.com/Adamcake/udon) for [IWannaOpen](../../../IWannaOpen), an Android app
> that plays GameMaker fangames. Since December 2026, the `iwannaopen` branch adds sound output through
> Android's AAudio (`src/session/aaudio.rs`). Please report problems with this copy to IWannaOpen. What follows is
> udon's own text.

`udon` is an audio playback library designed with game engines in mind. It's built for optimal real-time performance while having a simple user interface.  It exists simply because there are no usable alternatives in the entire Rust ecosystem at time of writing, so we had to make our own.

Project began on 2021-03-14 and is mainly a backend for OpenGMK, but PRs are welcome.
