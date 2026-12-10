"""Rasterize the workshop's watchtower mark at Windows icon sizes."""
import io
import struct
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw

root = Path(__file__).resolve().parent
scale = 4
canvas = 256 * scale

def render(size):
    im = Image.new("RGBA", (canvas, canvas))
    pen = ImageDraw.Draw(im)
    def poly(points, fill):
        pen.polygon([(x*scale, y*scale) for x,y in points], fill)
    def plate(inset, cut, top, bottom):
        a,b = inset,256-inset
        points=[(a+cut,a),(b-cut,a),(b,a+cut),(b,b-cut),(b-cut,b),(a+cut,b),(a,b-cut),(a,a+cut)]
        mask=Image.new("L", im.size)
        ImageDraw.Draw(mask).polygon([(x*scale,y*scale) for x,y in points], fill=255)
        ramp=Image.new("RGB",(1,canvas))
        ramp.putdata([tuple(round(p+(q-p)*y/(canvas-1)) for p,q in zip(top,bottom)) for y in range(canvas)])
        im.paste(ramp.resize(im.size), (0,0), mask)
    plate(6,42,(255,223,136),(173,108,27))
    plate(13,38,(67,70,56),(23,29,25))
    if size>=32:
        plate(18,34,(43,47,38),(23,29,25))
    # The lookout and the splayed legs remain distinct even at 16 px.
    gold="#FFD15C"
    poly([(40,90),(122,43),(210,84),(207,95),(124,64),(48,101)],gold)
    poly([(62,99),(79,93),(79,125),(114,125),(114,80),(131,74),(131,125),(170,125),(170,91),(189,98),(189,140),(62,140)],gold)
    poly([(50,133),(201,133),(195,149),(54,149)],"#FFC146")
    poly([(82,146),(103,146),(82,211),(60,211)],"#F8B743")
    poly([(151,146),(172,146),(197,211),(174,211)],"#F8B743")
    poly([(91,151),(108,151),(163,192),(169,209)],"#EDAE3D")
    poly([(153,151),(168,151),(90,209),(83,211),(88,190)],"#FFD15C")
    if size>=48:
        # Twin inset registration marks in the industrial frame.
        for x,y in [(38,37),(218,219)]:
            poly([(x-7,y+6),(x+3,y-4),(x+9,y-4),(x-1,y+6)],"#9B8C63")
    return im.resize((size,size),Image.Resampling.LANCZOS)

frames=[]
for size in [16,20,24,32,40,48,64,96,128,256]:
    image=render(size)
    data=io.BytesIO()
    image.save(data, format="PNG")
    frames.append((size,data.getvalue()))
offset=6+16*len(frames)
header=bytearray(struct.pack("<HHH",0,1,len(frames)))
for size,data in frames:
    header.extend(struct.pack("<BBBBHHII",size%256,size%256,0,0,1,32,len(data),offset))
    offset+=len(data)
(root/"workshop.ico").write_bytes(header+b"".join(data for _,data in frames))
render(256).save(root/"workshop-mark.png")
