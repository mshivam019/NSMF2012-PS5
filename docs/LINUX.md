# Linux version

The same engine as on the PS5, as a normal Linux program. It does not include the game. You add its files yourself, from the safe source below.

## What you need

- A 64-bit PC with OpenGL 3.3 and a system from 2022 or later (glibc 2.35, such as Ubuntu 22.04, Debian 12 or newer)
- The game's files. They are not included, see step 1.

## Setup

1. Download `NSMFSlightlyFixed-v1.1.1.zip` from **[the Slightly-Fixed Edition's release page](https://github.com/CST1229/NSMF2012SlightlyFixed/releases/tag/v1.1.1)**. Use no other source: fake versions of this game contain malware.
2. Check it with `sha256sum NSMFSlightlyFixed-v1.1.1.zip`. The result must be `27205401a6d5bdaf17ecde2c9fc75486da237d7e20474caac907fca553d8bb81`. If it differs, delete the file.
3. Download `NSMF2012-linux-x86_64.tar.gz` from the [releases](https://github.com/mshivam019/NSMF2012-PS5/releases) and unpack it: `tar xzf NSMF2012-linux-x86_64.tar.gz`
4. Copy the game's files into its `game` folder, so that it looks like this:

```
NSMF2012-linux-x86_64/
├── new-super-mario-forever
└── game/
    ├── NSMFSlightlyFixed.exe
    ├── custom_levels/
    └── data/
```

5. Start `new-super-mario-forever`. The Windows program is only read, never run, and Wine is not needed.

Choose your language by clicking a flag.

## Controls

| Keyboard | Controller (Xbox / PlayStation) | What it does |
| --- | --- | --- |
| Arrow keys | D-pad or left stick | Move |
| Z | A / Cross | Jump |
| X | X or B / Square or Circle | Run and fire |
| Enter | Menu / Options | Confirm |
| Tab | Y / Triangle | Look around the map |
| 1 | LB / L1 | Items, on the map |
| 2 | RB / R1 | Choose a world, on the map |
| Delete, held | Right stick, held in / R3 | Delete a save slot, in the slot room |
| Escape, held for half a second | View / Create or touchpad | Go back: level → map → save slots → title screen |
| F4 | | Window or full screen |

The options on the title screen have the keys and a larger window. QUIT is there too. To change the language later, hold Tab while the game starts.

## Saves

They are in `~/.local/share/nsmf2012`, or in `$XDG_DATA_HOME/nsmf2012` if that is set, together with `log.txt`. The game's folder is never changed. To update, replace `new-super-mario-forever`; to start over, delete the save folder.

To keep the game's files elsewhere, give their place: `new-super-mario-forever /path/to/NSMFSlightlyFixed.exe [SAVE_FOLDER]`

## What has been tested

With automatic tests on CachyOS: the menus, a new game, the first room, the map, saving, sound, X11, Wayland and full screen. On Ubuntu 22.04: starting, up to the choice of the language. Nobody has played through it on Linux yet. Controllers use the same code as on the PS5. EDIT LEVELS needs a Windows program and does not work.

Five pieces of music are silent unless you convert them, as on the PS5: see the [PS5 setup guide](SETUP.md#optional-music-in-five-places), with `game` instead of `assets`.

If something goes wrong, [open an issue](https://github.com/mshivam019/NSMF2012-PS5/issues) with your system and `log.txt`.
