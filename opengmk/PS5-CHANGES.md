Base: https://github.com/Elrn3/OpenGMK (branch iwannaopen, f2233f9e)
Changes since then, newest first:
- PS5: download and install New Super Mario Forever from the app if it isn't there
- gm8run plays the game next to it, says what is missing, and leaves full screen to the game on a desktop
- New Super Mario Forever: holding Escape at the save slots goes back to the title screen
- New Super Mario Forever: draw the Polish letters
- New Super Mario Forever: destroy the particle systems of explosions once they're empty
- NSMF extras: keep a power-up from an item at once, save the lives after a game over once all are there
- New Super Mario Forever: remember the language, checkpoint and power-up, Escape goes back instead of ending the game, always widescreen
- Find the four files that the game asks for under a wrong name
- sprite_set_offset moves the origin that drawing uses
- Draw the finished picture instead of blitting it, in the PS5's colour order
- Save layer: no deadlock when a save fails while renaming or deleting, log every message once
- SXMS: skip zeros before an MP3, and clip like FMOD's mixer
- Test the save layer, also with a save folder that can't be listed
- WIP: SDL2 for window, input, sound and OpenGL, and gm8_run for the PS5
- Damaged and missing files don't break sprites, backgrounds or saves
- SXMS.dll, implemented natively
- Vendor the ramen and udon forks
