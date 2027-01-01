# Licences

| Part | Licence | Source |
| --- | --- | --- |
| The port and its engine, [OpenGMK](https://github.com/OpenGMK/OpenGMK) with [Elrn3's additions](https://github.com/Elrn3/OpenGMK) | GPL-2.0-only | [This repository](https://github.com/mshivam019/NSMF2012-PS5) |
| [ps5-opengl](https://github.com/BlackBearRevived/ps5-opengl) 0.3.0 | GPL-3.0-or-later, with Mesa and others under their own licences | Its repository, and the changes in `rust-ps5/patches/` |
| [ps5-native-app-boilerplate](https://github.com/BlackBearRevived/ps5-native-app-boilerplate) | GPL-3.0-or-later | Its repository, and the changes that `rust-ps5/build.sh` makes |
| SDL2 | Zlib | PS5: ps5-opengl's SDL2 integration, and the changes in `rust-ps5/patches/`. Linux: [SDL 2.32.10](https://github.com/libsdl-org/SDL/releases/tag/release-2.32.10), unchanged |
| [Liberation Sans](https://github.com/liberationfonts/liberation-fonts), drawn into `setup-font.dat` for the PS5's setup screen | OFL-1.1 | The font package; `rust-ps5/make-font.py` makes the file |
| Rust's standard library and crates | Mostly MIT or Apache-2.0 | Listed in the download under `licenses/rust` |

## Open question

The Linux version contains neither ps5-opengl nor ps5-native-app-boilerplate, so this is only about the PS5 app.

The PS5 app contains GPL-2.0-only and GPL-3.0-or-later code, and these two licences don't fit together without additional permission. The authors of the GPL-3.0-or-later parts have been asked for it: [ps5-opengl issue 60](https://github.com/BlackBearRevived/ps5-opengl/issues/60). There is no answer yet. If they object, the download will be removed.

The game, its name and its pictures belong to their owners. The icon and background are made from the game's logo. No game files are included; the PS5 app downloads them from the [Slightly-Fixed Edition's release page](https://github.com/CST1229/NSMF2012SlightlyFixed/releases/tag/v1.1.1) if the player agrees.

The certificates in `rust-ps5/title/certificates.c` are public and come from their authorities.
