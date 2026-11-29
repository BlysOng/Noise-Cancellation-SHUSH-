"""Generates the Shush logo: a waveform that gets 'hushed' from loud bars down to a dot."""
from PIL import Image, ImageDraw
import io
import os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "icons")
IMG = os.path.join(HERE, "images")
os.makedirs(OUT, exist_ok=True)
os.makedirs(IMG, exist_ok=True)


def out(name):
    return os.path.join(OUT, name)


TOP, BOT = (91, 63, 217), (25, 181, 165)          # indigo -> teal
HEIGHTS = [0.52, 0.40, 0.28, 0.17, 0.07]           # fraction of icon height, left -> right
ALPHAS  = [255, 240, 220, 190, 160]
BAR_W, GAP, RADIUS = 0.09, 0.045, 0.22

def render(size, ss=4):
    S = size * ss
    # diagonal gradient
    grad = Image.new("RGB", (S, S))
    px = grad.load()
    for y in range(S):
        for x in range(S):
            t = (x + y) / (2 * (S - 1))
            px[x, y] = tuple(int(TOP[i] + (BOT[i] - TOP[i]) * t) for i in range(3))
    # rounded-square mask
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=int(S * RADIUS), fill=255)
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    img.paste(grad, (0, 0), mask)
    # bars
    over = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(over)
    total = len(HEIGHTS) * BAR_W + (len(HEIGHTS) - 1) * GAP
    x0 = (1 - total) / 2
    for i, (h, a) in enumerate(zip(HEIGHTS, ALPHAS)):
        x = x0 + i * (BAR_W + GAP)
        top, bot = 0.5 - h / 2, 0.5 + h / 2
        d.rounded_rectangle([x * S, top * S, (x + BAR_W) * S, bot * S],
                            radius=int(BAR_W * S / 2), fill=(255, 255, 255, a))
    img = Image.alpha_composite(img, over)
    return img.resize((size, size), Image.LANCZOS)

master = render(512)
master.resize((256, 256), Image.LANCZOS).save(out("icon.png"))
render(256).save(out("icon.ico"), sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
open(out("tray32.rgba"), "wb").write(render(32).tobytes())
open(out("window64.rgba"), "wb").write(render(64).tobytes())

# matching SVG
bars = []
total = len(HEIGHTS) * BAR_W + (len(HEIGHTS) - 1) * GAP
x0 = (1 - total) / 2
for i, (h, a) in enumerate(zip(HEIGHTS, ALPHAS)):
    x = (x0 + i * (BAR_W + GAP)) * 512
    bars.append(f'  <rect x="{x:.1f}" y="{(0.5-h/2)*512:.1f}" width="{BAR_W*512:.1f}" height="{h*512:.1f}" rx="{BAR_W*256:.1f}" fill="#fff" fill-opacity="{a/255:.2f}"/>')
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
  <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="rgb{TOP}"/><stop offset="1" stop-color="rgb{BOT}"/></linearGradient></defs>
  <rect width="512" height="512" rx="{RADIUS*512:.0f}" fill="url(#g)"/>
{chr(10).join(bars)}
</svg>
'''
open(out("shush-logo.svg"), "w").write(svg)

# ---- README banner (assets/images/banner.png)
from PIL import ImageFont


def font(size, bold=True):
    names = (["DejaVuSans-Bold.ttf", "segoeuib.ttf", "arialbd.ttf"] if bold
             else ["DejaVuSans.ttf", "segoeui.ttf", "arial.ttf"])
    for n in names:
        try:
            return ImageFont.truetype(n, size)
        except OSError:
            pass
    return ImageFont.load_default()


banner = Image.new("RGBA", (1280, 640), (15, 17, 21, 255))
banner.alpha_composite(master.resize((240, 240), Image.LANCZOS), (170, 200))
d = ImageDraw.Draw(banner)
d.text((460, 208), "Shush", font=font(120), fill=(230, 232, 238, 255))
d.text((466, 352), "Hush the noise, keep your voice.", font=font(36, bold=False), fill=(138, 144, 160, 255))
d.text((466, 410), "Real-time microphone noise cancellation for Windows", font=font(26, bold=False), fill=(25, 181, 165, 255))
banner.convert("RGB").save(os.path.join(IMG, "banner.png"))
print("ok")
