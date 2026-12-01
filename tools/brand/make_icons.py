# Regenerates every Atlas icon (Android launcher layers, Windows icon.png/icon.ico, in-app brand) from tools/brand/atlas-logo.jpg.
# Usage: python3 tools/brand/make_icons.py tools/brand/atlas-logo.jpg . /tmp/preview.png
import sys, numpy as np
from PIL import Image, ImageDraw, ImageFilter
src, repo, out = sys.argv[1], sys.argv[2], sys.argv[3]
im = Image.open(src).convert('RGB')
x0, x1, y0, y1 = 164, 859, 163, 859
S = max(x1 - x0, y1 - y0) + 1
tile = im.crop((x0, y0, x0 + S, y0 + S))                      # the rounded-square tile, with dark page corners
R = int(S * 0.165)                                            # its corner radius

def rmask(size, inset=0):
    m = Image.new('L', (size * 4, size * 4), 0)
    ImageDraw.Draw(m).rounded_rectangle((inset * 4, inset * 4, size * 4 - 1 - inset * 4, size * 4 - 1 - inset * 4), radius=int(R * size / S) * 4, fill=255)
    return m.resize((size, size), Image.LANCZOS)

# transparent rounded tile (Windows, in-app brand)
tile_rgba = tile.convert('RGBA'); tile_rgba.putalpha(rmask(S, inset=2))

# star alpha: the star is dark and grey, the tile is saturated blue/violet
a = np.asarray(tile).astype(float)
sat = a.max(2) - a.min(2)
star = np.clip((70 - sat) / 40, 0, 1)                        # sat<30 -> 1, sat>70 -> 0
yy, xx = np.mgrid[0:S, 0:S]; inner = ((xx > S*0.06) & (xx < S*0.94) & (yy > S*0.06) & (yy < S*0.94))
star = (star * inner * (np.asarray(rmask(S, inset=int(S*0.07))).astype(float)/255) * 255).astype('uint8')

# Android adaptive icon: background = the tile's gradient without the star (normalised blur over non-star pixels),
# stretched full-bleed; foreground = the star itself (its own shading) sized so its tips sit inside the safe zone.
L = 432
w = 1 - star.astype(float) / 255
w *= np.asarray(rmask(S, inset=int(S*0.06))).astype(float) / 255      # ignore the tile's edge and page corners
rgb = np.asarray(tile).astype(float)
def nblur(arr, r):
    return np.asarray(Image.fromarray(np.clip(arr, 0, 255).astype('uint8')).filter(ImageFilter.GaussianBlur(r))).astype(float)
num = np.stack([np.asarray(Image.fromarray((rgb[..., c] * w).astype('uint8')).filter(ImageFilter.GaussianBlur(40))).astype(float) for c in range(3)], 2)
den = np.asarray(Image.fromarray((w * 255).astype('uint8')).filter(ImageFilter.GaussianBlur(40))).astype(float)[..., None] / 255
grad = np.clip(num / np.maximum(den, 1e-3), 0, 255).astype('uint8')
g = Image.fromarray(grad).crop((int(S*.08), int(S*.08), int(S*.92), int(S*.92)))
bg = g.resize((L, L), Image.LANCZOS).filter(ImageFilter.GaussianBlur(6)).convert('RGBA')
T = int(L * 78 / 108)                                   # star tips land inside the 66dp safe circle
star_rgba = tile.convert('RGBA'); star_rgba.putalpha(Image.fromarray(star))
fg = Image.new('RGBA', (L, L), (0, 0, 0, 0)); fg.alpha_composite(star_rgba.resize((T, T), Image.LANCZOS), ((L - T)//2, (L - T)//2))
mono_full = Image.new('L', (L, L), 0); mono_full.paste(Image.fromarray(star).resize((T, T), Image.LANCZOS), ((L-T)//2, (L-T)//2))
small = None
dens = {'mdpi': 108, 'hdpi': 162, 'xhdpi': 216, 'xxhdpi': 324, 'xxxhdpi': 432}
res = f'{repo}/app/src/main/res'
for d, px in dens.items():
    bg.convert('RGB').resize((px, px), Image.LANCZOS).save(f'{res}/mipmap-{d}/ic_launcher_bg.png', optimize=True)
    fg.resize((px, px), Image.LANCZOS).save(f'{res}/mipmap-{d}/ic_launcher_fg.png', optimize=True)
    m = Image.new('RGBA', (px, px), (255, 255, 255, 0)); m.putalpha(mono_full.resize((px, px), Image.LANCZOS))
    m.save(f'{res}/mipmap-{d}/ic_launcher_mono.png', optimize=True)

# Windows: app/tray/window icon (png) + installer/exe icon (ico) + the in-app brand mark
tile_rgba.resize((512, 512), Image.LANCZOS).save(f'{repo}/desktop/build/icon.png', optimize=True)
tile_rgba.resize((256, 256), Image.LANCZOS).save(f'{repo}/desktop/build/icon.ico', sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
tile_rgba.resize((128, 128), Image.LANCZOS).save(f'{repo}/desktop/renderer/icon.png', optimize=True)

# previews for checking
prev = Image.new('RGBA', (900, 300), (30, 32, 40, 255))
full = bg.copy(); full.alpha_composite(fg); sq = full.resize((256, 256), Image.LANCZOS); cm = Image.new('L', (256, 256), 0); ImageDraw.Draw(cm).ellipse((43, 43, 213, 213), fill=255)  # circle mask, visible ~72dp
sq2 = sq.copy(); sq2.putalpha(cm.point(lambda v: v)); prev.alpha_composite(sq2, (10, 20))
rr = sq.copy(); rr.putalpha(rmask(256)); prev.alpha_composite(rr.crop((0,0,256,256)), (300, 20))
mono_prev = Image.new('RGBA', (256, 256), (60, 70, 120, 255)); w = Image.new('RGBA', (256,256), (230,235,255,255)); w.putalpha(mono_full.resize((256,256))); mono_prev.alpha_composite(w); prev.alpha_composite(mono_prev, (590, 20))
for i, s in enumerate([16, 32, 48]):
    prev.alpha_composite(tile_rgba.resize((s, s), Image.LANCZOS), (880 - 60, 20 + i * 60))
prev.save(out)
print('ok', S, R, T)
