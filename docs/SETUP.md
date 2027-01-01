# Setup guide

The app does not include the game. It can download it for you on the PS5: it is a free fan game.

## What you need

- A PS5 that can run homebrew folder apps, with kstuff and ShadowMount running. Tested on firmware 9.00 only.
- The PS5 connected to the internet for the first start. Without internet, [copy the game's files yourself](#another-way-copy-the-games-files-yourself). Once the game is there, it never needs a connection.
- About 200 MB of free space on the PS5.
- A way to put the app on the PS5: a store on the PS5, or a computer with an FTP program such as FileZilla.

## 1. Install the app

From a store on the PS5, install **New Super Mario Forever 2012**, and go on with step 2.

With a computer:

1. Download `PPSA99650.zip` from the [latest release](https://github.com/mshivam019/NSMF2012-PS5/releases/latest) and unzip it.
2. Copy the whole `PPSA99650` folder to a folder that ShadowMount scans, for example `/data/homebrew/`. Give it another name while it is copied, such as `copying`, and rename it to `PPSA99650` at the end. ShadowMount can otherwise pick it up half finished.
3. Wait until **New Super Mario Forever** appears on the home screen.

## 2. Start it and press Cross

The app says that the game is missing and asks whether to download it (101 MB). Press **Cross**, and keep the app open until it is done. The game then starts by itself. Circle closes the app without downloading anything.

The first start loads about 380 pictures. Then choose your language with left and right and confirm with Cross.

The game comes from [the Slightly-Fixed Edition's release page](https://github.com/CST1229/NSMF2012SlightlyFixed/releases/tag/v1.1.1) and from nowhere else. The app checks the file before it uses it. If the download stops halfway, nothing is installed, and the app asks again.

## Another way: copy the game's files yourself

For a PS5 without internet, or to [add the missing music](#optional-music-in-five-places).

1. Download `NSMFSlightlyFixed-v1.1.1.zip` from **[the Slightly-Fixed Edition's release page](https://github.com/CST1229/NSMF2012SlightlyFixed/releases/tag/v1.1.1)**. Use no other source: fake versions of this game contain malware.
2. Check the file.
   - Windows: open a command prompt in the download folder and run `certutil -hashfile NSMFSlightlyFixed-v1.1.1.zip SHA256`
   - Linux: `sha256sum NSMFSlightlyFixed-v1.1.1.zip`
   - Mac: `shasum -a 256 NSMFSlightlyFixed-v1.1.1.zip`

   The result must be `27205401a6d5bdaf17ecde2c9fc75486da237d7e20474caac907fca553d8bb81`. If it differs, delete the file.
3. Unzip it. **Do not start the program in it**; the PS5 only reads its files.
4. Copy the files into the `assets` folder of the app, before you copy the app to the PS5 or over FTP afterwards:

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

`NSMFSlightlyFixed.exe` has to be directly inside `assets`, not in another folder. If it is there, the app uses these files and does not offer the download. Your saves are the same either way.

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

Deleting the app from the home screen deletes the saves too, and the downloaded game.

## Updating

Close the game, then replace the app's files. Saves and the downloaded game are stored elsewhere on the PS5 and stay.

If you copied the game's files into `assets` yourself, keep them there. If an update removed them, the app offers the download.

## Optional: music in five places

Boss fights, the ending and three bonus rooms use music in a PlayStation format that the engine can't play, so they are silent. To hear it, copy the game's files yourself as described above, convert the files in `assets/data/m/` to OGG Vorbis and put the result next to them. The new name is the old one plus `.ogg`:

`boss.psf.ogg`, `theeng.psf.ogg`, `bonus_toad_house_1.PSF.ogg`, `bonus_toad_house_2.psf.ogg`, `bonus_armaten_shooten.psf2.ogg`

[Audacious](https://audacious-media-player.org/) can play them and write them to files with its FileWriter output.

## If something goes wrong

| Problem | What to do |
| --- | --- |
| "The download did not work" | Check that the PS5 is online and that its date and time are right, then press Cross. If it keeps failing, copy the game's files yourself. An error code on the screen helps if you report it |
| "The downloaded file is not the right one" | Press Cross to try again. Some networks replace downloads with a page of their own; try another network |
| "There is not enough free space" | Delete something on the PS5, then press Cross |
| The app does not open at all | Version 1.1.0 loads the PS5's network parts, also when it does not use them. If that is the cause, [version 1.0.0](https://github.com/mshivam019/NSMF2012-PS5/releases/tag/v1.0.0) works without them, with the game's files copied by yourself. Please report it |
| The app closes right after it starts | If you copied the files yourself, check that `NSMFSlightlyFixed.exe` and `data` are directly inside `assets`, and that the ZIP had the right checksum |
| No icon on the home screen | Check that ShadowMount is running and scans the folder you used |
| Buttons do the wrong thing | The options' control settings are made for a keyboard. Set the keys to: arrows to move, Z to jump, X to fire |

For anything else, [open an issue](https://github.com/mshivam019/NSMF2012-PS5/issues) with your firmware, what you were doing, and a screenshot if you can.

## What has been tested

On a PS5: level 1-1, the first rooms, the map, saving and the menus. Later levels, bosses and the ending have not been played through. **EDIT LEVELS** and **WEBSITE** on the title screen are made for a PC and are untested.

The download inside the app is new in version 1.1.0. It was tested on a PC with the same code, except for the part that connects to the internet, which only exists on the PS5. **It has not been tried on a PS5 yet.**
