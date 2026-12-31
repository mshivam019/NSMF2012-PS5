# Setup guide

The app does not include the game. You add its files yourself, from the safe source below.

## What you need

- A PS5 that can run homebrew folder apps, with kstuff and ShadowMount running. Tested on firmware 9.00 only.
- A computer, and an FTP program such as FileZilla or a USB drive.
- About 150 MB on the PS5.
- The game's files. They are not included, see step 1.

## 1. Get the game's files

1. Download `NSMFSlightlyFixed-v1.1.1.zip` from **[the Slightly-Fixed Edition's release page](https://github.com/CST1229/NSMF2012SlightlyFixed/releases/tag/v1.1.1)**. Use no other source: fake versions of this game contain malware.
2. Check the file.
   - Windows: open a command prompt in the download folder and run `certutil -hashfile NSMFSlightlyFixed-v1.1.1.zip SHA256`
   - Linux: `sha256sum NSMFSlightlyFixed-v1.1.1.zip`
   - Mac: `shasum -a 256 NSMFSlightlyFixed-v1.1.1.zip`

   The result must be `27205401a6d5bdaf17ecde2c9fc75486da237d7e20474caac907fca553d8bb81`. If it differs, delete the file.
3. Unzip it. **Do not start the program in it**; the PS5 only reads its files.

## 2. Put the folder together

Download `PPSA99650.zip` from the [latest release](https://github.com/mshivam019/NSMF2012-PS5/releases/latest) and unzip it. Copy the game's files into its `assets` folder, so that it looks like this:

```
PPSA99650/
├── eboot.bin
├── sce_module/
├── sce_sys/
└── assets/
    ├── NSMFSlightlyFixed.exe
    ├── custom_levels/
    └── data/
```

`NSMFSlightlyFixed.exe` has to be directly inside `assets`, not in another folder.

## 3. Copy it to the PS5

1. Copy the whole `PPSA99650` folder to a folder that ShadowMount scans, for example `/data/homebrew/`.
2. Over FTP, give the folder another name while it is copied, such as `copying`, and rename it to `PPSA99650` at the end. ShadowMount can otherwise pick it up half finished.
3. Wait until **New Super Mario Forever** appears on the home screen, then start it.

**Installed from a store on the PS5?** Copy `NSMFSlightlyFixed.exe`, `custom_levels` and `data` over FTP into the `assets` folder of the installed `PPSA99650` folder.

The first start loads about 380 pictures. Then choose your language with left and right and confirm with Cross.

## Controls

| Button | What it does |
| --- | --- |
| D-pad or left stick | Move |
| Cross | Jump, confirm |
| Square or Circle | Fire |
| Options | Enter |
| Triangle | Look around the map |
| L1 | Items, on the map |
| R1 | Choose a world, on the map |
| R3, held | Delete a save slot, in the slot room |
| Touchpad, held for half a second | Go back: level → map → save slots → title screen |

To change the language later, hold Triangle while the game starts. The options are on the title screen.

## Saves

The game saves by itself on the map. This port also remembers the language, the last checkpoint and the power-up that Mario wears; the Windows version forgets them.

Deleting the app from the home screen deletes the saves too.

## Updating

Close the game, then replace the app's files. Keep your game files in `assets`; if an update removed them, copy them there again. Saves are stored elsewhere on the PS5 and stay.

## Optional: music in five places

Boss fights, the ending and three bonus rooms use music in a PlayStation format that the engine can't play, so they are silent. To hear it, convert the files in `assets/data/m/` to OGG Vorbis and put the result next to them. The new name is the old one plus `.ogg`:

`boss.psf.ogg`, `theeng.psf.ogg`, `bonus_toad_house_1.PSF.ogg`, `bonus_toad_house_2.psf.ogg`, `bonus_armaten_shooten.psf2.ogg`

[Audacious](https://audacious-media-player.org/) can play them and write them to files with its FileWriter output.

## If something goes wrong

| Problem | What to do |
| --- | --- |
| The app closes right after it starts | Check that `NSMFSlightlyFixed.exe` and `data` are directly inside `assets`, and that the ZIP had the right checksum |
| No icon on the home screen | Check that ShadowMount is running and scans the folder you used |
| Buttons do the wrong thing | The options' control settings are made for a keyboard. Set the keys to: arrows to move, Z to jump, X to fire |

For anything else, [open an issue](https://github.com/mshivam019/NSMF2012-PS5/issues) with your firmware, what you were doing, and a screenshot if you can.

## What has been tested

Level 1-1, the first rooms, the map, saving and the menus. Later levels, bosses and the ending have not been played through. **EDIT LEVELS** and **WEBSITE** on the title screen are made for a PC and are untested.
