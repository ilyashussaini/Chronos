"""Render only the checked-in synthetic corpus. Output directory is supplied by the caller."""
import json
from pathlib import Path
import sys
import textwrap
from PIL import Image, ImageDraw, ImageFont

output = Path(sys.argv[1])
output.mkdir(parents=True, exist_ok=True)
corpus = json.loads(Path(__file__).with_name("corpus.json").read_text())
for i, (key, text) in enumerate(corpus["documents"].items()):
    title, body = text.split("\n", 1)
    background, ink = [("#f9faf2","#20372d"),("#ffffff","#202432"),("#eef2fa","#292738")][i%3]
    image = Image.new("RGB",(1000,440),background)
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype("DejaVuSans.ttf",28)
    draw.rectangle((0,0,1000,12+i%3*7),fill=ink)
    draw.text((44,55),title,fill=ink,font=ImageFont.truetype("DejaVuSans.ttf",34))
    draw.multiline_text((44,150),textwrap.fill(body,53),fill=ink,font=font,spacing=12)
    image.save(output / (key+".png"))
