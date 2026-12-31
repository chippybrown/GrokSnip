from PIL import Image, ImageDraw, ImageFont
from pathlib import Path

OUT = Path(__file__).resolve().parent
REG = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"

def font(size, bold=False):
    return ImageFont.truetype(BOLD if bold else REG, size)

def icon(size=256):
    S = 1024
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((24, 24, 1000, 1000), radius=208, fill=(0, 157, 150, 255))
    w = (255, 255, 255, 255)
    a, b, t, L = 208, 816, 88, 208
    for x, y, sx, sy in [(a,a,1,1),(b,a,-1,1),(a,b,1,-1),(b,b,-1,-1)]:
        d.rectangle((min(x,x+sx*L), min(y,y+sy*t), max(x,x+sx*L), max(y,y+sy*t)), fill=w)
        d.rectangle((min(x,x+sx*t), min(y,y+sy*L), max(x,x+sx*t), max(y,y+sy*L)), fill=w)
    d.rectangle((480,376,544,648), fill=w)
    d.rectangle((376,480,648,544), fill=w)
    return im.resize((size,size), Image.Resampling.LANCZOS)

ic=icon()
ic.save(OUT/"GrokSnip.ico", format="ICO", sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])

banner=Image.new("RGB",(1280,400),(13,25,36))
d=ImageDraw.Draw(banner)
for x in range(1280):
    t=x/1279
    d.line((x,0,x,400),fill=(int(13+2*t),int(25+35*t),int(36+30*t)))
# decorative selection frame
d.rounded_rectangle((1000,-80,1390,300),radius=50,outline=(24,85,91),width=4)
d.rounded_rectangle((1050,-20,1450,360),radius=50,outline=(24,75,84),width=4)
banner.paste(icon(176),(84,112),icon(176))
d.text((304,91),"GrokSnip",font=font(100,True),fill="white")
d.text((310,220),"Drag a box. Paste a screenshot straight into Grok.",font=font(30),fill=(210,230,233))
d.text((310,282),"Windows   /   Chrome   /   Edge   /   Brave   /   Grok Bot",font=font(22),fill=(91,220,204))
banner.save(OUT/"banner.png")

def landscape(w,h):
    im=Image.new("RGB",(w,h),(151,207,226))
    q=ImageDraw.Draw(im)
    for y in range(h):
        t=y/h
        q.line((0,y,w,y),fill=(int(132+83*t),int(190+48*t),int(222+12*t)))
    q.ellipse((int(w*.72),int(h*.12),int(w*.72+h*.2),int(h*.32)),fill=(255,226,147))
    q.polygon([(0,h*.7),(w*.25,h*.28),(w*.48,h*.65),(w*.7,h*.38),(w,h*.75),(w,h),(0,h)],fill=(80,133,137))
    q.polygon([(0,h*.83),(w*.3,h*.57),(w*.6,h*.8),(w*.85,h*.6),(w,h*.7),(w,h),(0,h)],fill=(44,105,103))
    q.rectangle((0,h*.84,w,h),fill=(36,133,151))
    return im

def cursor(d,x,y):
    d.polygon([(x,y),(x,y+29),(x+8,y+22),(x+14,y+35),(x+20,y+32),(x+14,y+19),(x+25,y+19)],fill=(20,25,30),outline="white")

def frame(stage, progress=1):
    im=Image.new("RGB",(1200,700),(230,237,240))
    d=ImageDraw.Draw(im)
    d.text((40,24),"1   Select part of your screen",font=font(27,True),fill=(20,39,50))
    d.text((625,24),"2   Your snip appears in Grok",font=font(27,True),fill=(20,39,50))
    d.rounded_rectangle((35,80,560,610),radius=16,fill="white",outline=(195,207,213),width=2)
    d.text((60,99),"Weekend trip",font=font(24,True),fill=(30,45,55))
    d.line((35,145,560,145),fill=(222,229,232),width=2)
    pic=landscape(475,320)
    im.paste(pic,(60,170))
    d=ImageDraw.Draw(im)
    d.text((60,515),"Mountain lake",font=font(23,True),fill=(30,45,55))
    d.text((60,553),"A place to visit this weekend.",font=font(18),fill=(90,105,115))
    if stage == 0:
        x0,y0=95,205
        x1=int(x0+(500-x0)*progress); y1=int(y0+(455-y0)*progress)
        if progress>0:
            ov=Image.new("RGBA",im.size,(0,0,0,0))
            od=ImageDraw.Draw(ov)
            od.rectangle((x0,y0,x1,y1),fill=(30,130,240,55),outline=(20,110,230,255),width=4)
            im=Image.alpha_composite(im.convert("RGBA"),ov).convert("RGB")
            d=ImageDraw.Draw(im)
        cursor(d,x1,y1)

    d.rounded_rectangle((615,80,1165,610),radius=16,fill=(22,29,36),outline=(60,74,85),width=2)
    d.rounded_rectangle((635,95,780,137),radius=8,fill=(42,53,63))
    d.text((655,104),"Grok",font=font(20,True),fill="white")
    d.line((615,145,1165,145),fill=(60,74,85),width=2)
    d.text((650,185),"Hello! What would you like",font=font(25,True),fill=(240,244,246))
    d.text((650,220),"to ask?",font=font(25,True),fill=(240,244,246))
    d.rounded_rectangle((640,345,1140,580),radius=15,fill=(40,50,59),outline=(82,100,110),width=2)
    if stage==1:
        thumb=pic.crop((35,35,440,285)).resize((230,142),Image.Resampling.LANCZOS)
        im.paste(thumb,(660,363))
        d=ImageDraw.Draw(im)
        d.text((660,527),"Add your question here...",font=font(20),fill=(180,193,201))
        d.text((650,280),"Screenshot attached.",font=font(22),fill=(91,220,204))
        d.text((650,309),"Nothing has been sent.",font=font(19),fill=(180,193,201))
    else:
        d.text((660,527),"Ask Grok anything...",font=font(20),fill=(180,193,201))
    d.ellipse((1078,515,1120,557),fill=(75,90,100))
    d.line((1099,547,1099,525),fill="white",width=3)
    d.line((1099,525,1090,535),fill="white",width=3)
    d.line((1099,525,1108,535),fill="white",width=3)

    caption="Hold the right mouse button and drag a box" if stage==0 else "Release the button: the image is pasted, ready for your comment"
    d.text((40,644),caption,font=font(23,True),fill=(20,60,65))
    d.text((1010,650),"Illustration",font=font(18),fill=(85,100,110))
    return im

frames=[frame(0,p) for p in [0,.2,.4,.6,.8,1]]
final=frame(1)
frames.append(final)
durations=[700,160,160,160,160,1100,3500]
pal=[f.convert("P",palette=Image.Palette.ADAPTIVE,colors=128) for f in frames]
pal[0].save(OUT/"snip-illustration.gif",save_all=True,append_images=pal[1:],duration=durations,loop=0,disposal=2,optimize=True)
final.save(OUT/"snip-illustration.png")
