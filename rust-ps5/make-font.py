"""make-font.py OUT: the font of the setup screen, for opengmk/gm8emulator/data/setup-font.dat

The format is that of arimo.dat there: for each character from 0x20 to 0x7f its step, left edge, width, height and grey
pixels, from the line's top. Needs Pillow and Liberation Sans.
"""
from PIL import Image, ImageDraw, ImageFont
import struct,sys
f=ImageFont.truetype("/usr/share/fonts/liberation/LiberationSans-Regular.ttf",84)
out=b""
for c in range(0x20,0x80):
    ch=chr(c) if c<0x7f else " "
    im=Image.new("L",(200,120)); ImageDraw.Draw(im).text((50,0),ch,font=f,fill=255)
    b=im.getbbox(); step=round(f.getlength(ch))
    if not b: out+=struct.pack("bbBB",step,0,0,0); continue
    g=im.crop((b[0],0,b[2],b[3])); out+=struct.pack("bbBB",step,b[0]-50,g.width,g.height)+g.tobytes()
open(sys.argv[1],"wb").write(out); print(len(out))
