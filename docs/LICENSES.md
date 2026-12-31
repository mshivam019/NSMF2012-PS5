# Licences

| Part | Licence | Source |
| --- | --- | --- |
| The port and its engine, [OpenGMK](https://github.com/OpenGMK/OpenGMK) with [Elrn3's additions](https://github.com/Elrn3/OpenGMK) | GPL-2.0-only | [This repository](https://github.com/mshivam019/NSMF2012-PS5) |
| [ps5-opengl](https://github.com/BlackBearRevived/ps5-opengl) 0.3.0 | GPL-3.0-or-later, with Mesa and others under their own licences | Its repository, and the changes in `rust-ps5/patches/` |
| [ps5-native-app-boilerplate](https://github.com/BlackBearRevived/ps5-native-app-boilerplate) | GPL-3.0-or-later | Its repository, and the changes that `rust-ps5/build.sh` makes |
| SDL2 | Zlib | ps5-opengl's SDL2 integration, and the changes in `rust-ps5/patches/` |
| Rust's standard library and crates | Mostly MIT or Apache-2.0 | Listed in the download under `licenses/rust` |

## Open question

The app contains GPL-2.0-only and GPL-3.0-or-later code, and these two licences don't fit together without additional permission. The authors of the GPL-3.0-or-later parts have been asked for it: [ps5-opengl issue 60](https://github.com/BlackBearRevived/ps5-opengl/issues/60). There is no answer yet. If they object, the download will be removed.

The game, its name and its pictures belong to their owners. The icon and background are made from the game's logo. No game files are included.
