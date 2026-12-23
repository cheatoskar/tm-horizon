"""OpenTMF's cover, page header, logo and pictures (public/store-art/opentmf) from its own repository.

    python -I apps/launcher/tools/make-opentmf-art.py <OpenTMF docs/images> <OpenTMF assets/brand> [Barlow Semi Condensed 700]

My own work throughout: screenshots rendered by OpenTMF and its icon. Needs Pillow.
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

shots, brand, ttf = sys.argv[1], sys.argv[2], sys.argv[3]
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'public', 'store-art', 'opentmf')
os.makedirs(OUT, exist_ok=True)


def shot(name):
    return Image.open(os.path.join(shots, name + '.jpg')).convert('RGB')


def save(im, name):
    im.convert('RGB').save(os.path.join(OUT, name), quality=86, optimize=True, progressive=True)


icon = Image.open(os.path.join(brand, 'opentmf-icon-1024.png')).convert('RGBA')

# Logo: icon and name, transparent (the page header writes it over the picture).
f = ImageFont.truetype(ttf, 168)
tw = int(ImageDraw.Draw(icon).textlength('OpenTMF', font=f))
logo = Image.new('RGBA', (180 + 40 + tw + 4, 180), (0, 0, 0, 0))
small = icon.resize((180, 180), Image.LANCZOS)
logo.paste(small, (0, 0), small)
ImageDraw.Draw(logo).text((220, 88), 'OpenTMF', font=f, fill=(255, 255, 255, 255), anchor='lm')
logo.save(os.path.join(OUT, 'logo.png'), optimize=True)

# Cover 2:3: the logo is the cover, the track only a dim background. Icon and name stay in the middle, so the wide tiles
# (Home), which cut the cover to its centre, show them too.
bg = ImageOps.fit(shot('race-stadium'), (600, 900), Image.LANCZOS, centering=(0.5, 0.5)).filter(ImageFilter.GaussianBlur(5))
c = Image.blend(bg, Image.new('RGB', bg.size, (24, 18, 52)), 0.72).convert('RGBA')
glow = Image.new('RGBA', c.size, (0, 0, 0, 0))
ImageDraw.Draw(glow).ellipse((60, 106, 540, 586), fill=(112, 88, 240, 120))
c = Image.alpha_composite(c, glow.filter(ImageFilter.GaussianBlur(90)))
s = icon.resize((264, 264), Image.LANCZOS)
c.alpha_composite(s, ((600 - 264) // 2, 214))
f = ImageFont.truetype(ttf, 136)
ImageDraw.Draw(c).text((300, 570), 'OpenTMF', font=f, fill=(255, 255, 255, 255), anchor='mm')
save(c, 'cover.jpg')

# The car sits right of the middle: the page writes the logo at the bottom left.
save(shot('stadium-jump').crop((0, 300, 1500, 784)).resize((1920, 620), Image.LANCZOS), 'hero.jpg')
for n in ('split-screen', 'race-bay', 'race-coast', 'tmvs-golden-hour'):
    save(ImageOps.fit(shot(n), (1280, 720), Image.LANCZOS), f'shot-{n}.jpg')
