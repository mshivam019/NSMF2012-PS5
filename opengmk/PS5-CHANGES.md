Base: https://github.com/Elrn3/OpenGMK (branch iwannaopen, f2233f9e)
Changes since then, newest first:
- sprite_set_offset moves the origin that drawing uses
- Draw the finished picture instead of blitting it, in the PS5's colour order
- Save layer: no deadlock when a save fails while renaming or deleting, log every message once
- SXMS: skip zeros before an MP3, and clip like FMOD's mixer
- Test the save layer, also with a save folder that can't be listed
- WIP: SDL2 for window, input, sound and OpenGL, and gm8_run for the PS5
- Damaged and missing files don't break sprites, backgrounds or saves
- SXMS.dll, implemented natively
- Vendor the ramen and udon forks
