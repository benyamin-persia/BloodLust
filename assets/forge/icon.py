"""The icon of the program: a crest of polished iron that points down, with fangs over red glass.

From 128 pixels on it has all its thorns. 48 and 64 are forged with horns, wings and fangs only, and
16, 24 and 32 are drawn on their own: an outline, two fangs, and red. The one-colour signs for the
tray and for the lists of the desktop come from the same drawing."""

import io
import os
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage
from shapely import affinity
from shapely.geometry import Polygon
from shapely.ops import unary_union

import smith
from smith import Pen, Relief, filled, leaf

ICONS = os.path.abspath(os.environ.get("FORGE_OUT", os.path.join(smith.HERE, "..", "icon")))
SMALL, MIDDLE, LARGE = (16, 24, 32), (48, 64), (128, 256, 512)
HALF = 128


def flip(shape):
    return affinity.scale(shape, -1, 1, origin=(0, 0))


def thorns(*places):
    """Thorns from start to end, each bent and as wide as it says, and their mirror images."""
    own = unary_union([Polygon(leaf(*place)).buffer(0) for place in places])
    return unary_union([own, flip(own)])


def crest():
    """The outline of the metal, and of the glass under it."""
    body = Polygon(Pen(0, 66).curve((14, 58), (26, 50), (44, 54)).curve((64, 58), (82, 56), (100, 46))
                   .curve((100, 20), (98, -8), (82, -36)).curve((66, -64), (34, -88), (0, -123))
                   .mirrored())
    window = Polygon(Pen(0, 44).curve((12, 44), (22, 36), (40, 38)).curve((58, 40), (70, 40), (83, 33))
                     .curve((84, 14), (80, -10), (66, -32)).curve((52, -52), (26, -70), (0, -95))
                     .mirrored())
    outside = thorns(
        # Two horns, a low point between them, and wings that grow smaller towards the foot.
        ((38, 36), (54, 125), 9, 36, 0.75), ((0, 36), (0, 96), 0, 30, 0.7),
        ((70, 30), (126, 84), -11, 42, 0.8), ((80, 2), (125, 26), -8, 31, 0.8),
        ((70, -28), (112, -30), -8, 26, 0.8), ((48, -58), (80, -88), 7, 24, 0.8))
    fangs = thorns(
        # The two that bite, and small ones beside them.
        ((35, 56), (25, -60), -8, 36, 0.62), ((69, 48), (60, -20), -5, 19, 0.7),
        ((64, -46), (50, -17), 4, 14, 0.7))
    metal = filled(unary_union([body, outside]).difference(window), 2.6)
    metal = filled(unary_union([metal, fangs]), 1.6)
    return metal, body.buffer(-4)


def plain_crest():
    """The crest without its small thorns, and all that is left is thicker."""
    body = Polygon(Pen(0, 70).curve((14, 64), (26, 56), (44, 60)).curve((64, 64), (82, 62), (104, 52))
                   .curve((110, 20), (108, -8), (90, -38)).curve((72, -68), (38, -94), (0, -126))
                   .mirrored())
    window = Polygon(Pen(0, 38).curve((12, 38), (22, 30), (40, 32)).curve((58, 34), (68, 34), (79, 28))
                     .curve((82, 10), (78, -10), (64, -30)).curve((50, -50), (26, -66), (0, -88))
                     .mirrored())
    outside = thorns(((40, 36), (60, 126), 10, 46, 0.8), ((70, 26), (122, 94), -9, 54, 0.85))
    fangs = thorns(((40, 56), (30, -56), -8, 46, 0.62))
    metal = filled(unary_union([body, outside]).difference(window), 2.6)
    return filled(unary_union([metal, fangs]), 1.6), body.buffer(-4)


def rings(shape):
    return [ring for part in getattr(shape, "geoms", [shape])
            for ring in (part.exterior, *part.interiors)]


def forged(shapes, wide):
    metal, bed = shapes
    smith.scene(1.15)
    own = Relief(-HALF, -HALF, HALF, HALF, 6)
    far = own.inside(*[list(ring.coords) for ring in rings(metal)])
    # It swells like metal that ran and grew cold: high in the middle of what is wide.
    own.plate(far, 13.0, 15.0, 0.6)
    own.soften(5.0)
    own.high = np.where(far > 0, own.high, -1.0)
    own.mesh(smith.metal("polished", (0.40, 0.385, 0.39), (0.86, 0.83, 0.82), rough=0.15, spot=60.0,
                         patina=0.55, hollow=5.0), wear=2.4, worn=0.8)
    smith.render("crest", -HALF, -HALF, HALF, HALF, wide, 220)
    path = os.path.join(smith.OUT, "crest.png")
    front = Image.open(path).convert("RGBA")
    os.remove(path)
    size = front.width
    under = Image.new("L", (size, size), 0)
    ImageDraw.Draw(under).polygon(
        [((x + HALF) * size / 256, (HALF - y) * size / 256) for x, y in bed.exterior.coords], fill=255)
    red = Image.fromarray(enamel(size, np.asarray(front)[..., 3] / 255), "RGB").convert("RGBA")
    red.putalpha(under)
    return Image.alpha_composite(red, front)


def enamel(size, metal):
    """The glass behind the fangs: black above, red below, with the shadow of the metal on it."""
    down = np.linspace(0, 1, size)[:, None] * np.ones((1, size))
    steps = [0.28, 0.40, 0.55, 0.70, 0.86]
    colors = [(12, 2, 3), (40, 3, 4), (112, 7, 7), (184, 14, 12), (226, 28, 20)]
    own = np.stack([np.interp(down, steps, [c[k] for c in colors]) for k in range(3)], -1)
    unit = size / 256
    shade = ndimage.gaussian_filter(np.roll(metal, (int(3 * unit), int(1.5 * unit)), (0, 1)), 2.6 * unit)
    own *= (1 - 0.80 * np.clip(shade * 1.2, 0, 1))[..., None]
    return np.clip(own, 0, 255).astype(np.uint8)


def small():
    """The drawing for a few pixels, on a grid of 24 with y down: outline, window, and fangs."""
    outline = Polygon([(12, 4.6), (14.9, 6.2), (17.6, 0), (19.4, 5.2), (24, 2.6), (23.5, 11),
                       (20.6, 16.6), (12, 24), (3.4, 16.6), (0.5, 11), (0, 2.6), (4.6, 5.2),
                       (6.4, 0), (9.1, 6.2)])
    window = Polygon([(12, 8.2), (21.2, 7.8), (20.8, 11), (18.4, 15.2), (12, 20.7), (5.6, 15.2),
                      (3.2, 11), (2.8, 7.8)])
    fang = Polygon([(13.2, 6.6), (19.2, 6.6), (15.6, 15.8)])
    return outline, window, unary_union([fang, affinity.scale(fang, -1, 1, origin=(12, 0))])


def mask(shape, size, more=16):
    """How much of each pixel a shape on the grid of 24 covers."""
    picture = Image.new("L", (size * more, size * more))
    pen = ImageDraw.Draw(picture)
    for part in getattr(shape, "geoms", [shape]):
        for ring, fill in ((part.exterior, 255), *((hole, 0) for hole in part.interiors)):
            pen.polygon([(x * size * more / 24, y * size * more / 24) for x, y in ring.coords], fill=fill)
    return picture.resize((size, size), Image.Resampling.BOX)


def drawn(size):
    """The small icon at its own size. The light comes from above, on the metal and in the glass, and
    a dark edge holds it together on light grounds."""
    outline, window, fangs = small()
    down = np.arange(size) / size
    iron = np.interp(down, [0.1, 0.5, 1.0], [226, 186, 128])
    glass = np.interp(down, [0.34, 0.50, 0.80], [44, 150, 226])
    metal = outline.buffer(-14 / size, join_style="mitre")
    layers = ((outline, np.tile([58.0, 46.0, 47.0], (size, 1))),
              (metal, np.stack([iron, iron * 0.97, iron * 0.96], -1)),
              (window, np.stack([glass, glass * 0.09, glass * 0.08], -1)),
              (fangs.intersection(metal), np.tile([244.0, 238.0, 234.0], (size, 1))))
    picture = Image.new("RGBA", (size, size))
    for shape, colors in layers:
        color = np.repeat(colors[:, None], size, 1).astype(np.uint8)
        own = Image.fromarray(color, "RGB").convert("RGBA")
        own.putalpha(mask(shape, size))
        picture = Image.alpha_composite(picture, own)
    return picture


def bitten():
    """Outline and fangs as one shape, for a sign of one colour."""
    outline, window, fangs = small()
    return outline.difference(window).union(fangs)


def one_colour(size):
    """The sign for a tray: white, and nothing where the window is."""
    own = Image.new("RGBA", (size, size), (255, 255, 255, 0))
    own.putalpha(mask(bitten(), size))
    return own


def path_of(shape):
    def say(value):
        return f"{value:.2f}".rstrip("0").rstrip(".")

    return "".join("M" + "L".join(f"{say(x)} {say(y)}" for x, y in list(ring.coords)[:-1]) + "Z"
                   for ring in rings(shape))


def vectors():
    symbolic = ('<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24">'
                f'<path fill-rule="evenodd" d="{path_of(bitten())}"/></svg>\n')
    metal, bed = (affinity.affine_transform(own, (1, 0, 0, -1, HALF, HALF)).simplify(0.15)
                  for own in crest())
    picture = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">
<defs>
<linearGradient id="red" x2="0" y2="1"><stop offset=".12" stop-color="#0c0203"/>\
<stop offset=".5" stop-color="#700707"/><stop offset="1" stop-color="#e21c14"/></linearGradient>
<linearGradient id="iron" x2="0" y2="1"><stop stop-color="#f1ebe8"/>\
<stop offset=".5" stop-color="#8f8886"/><stop offset="1" stop-color="#3f3a3b"/></linearGradient>
</defs>
<path fill="url(#red)" d="{path_of(bed)}"/>
<path fill="url(#iron)" stroke="#1b1718" stroke-width="1.5" fill-rule="evenodd" d="{path_of(metal)}"/>
</svg>
"""
    for name, text in (("symbolic.svg", symbolic), ("icon.svg", picture)):
        with open(os.path.join(ICONS, name), "w", encoding="utf-8") as file:
            file.write(text)


def png(picture):
    out = io.BytesIO()
    picture.save(out, "PNG", optimize=True)
    return out.getvalue()


def ico(pictures):
    """An icon file for Windows. Each picture in it is a PNG."""
    head = struct.pack("<HHH", 0, 1, len(pictures))
    at, body = 6 + 16 * len(pictures), b""
    for picture in pictures:
        own = png(picture)
        side = picture.width % 256
        head += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(own), at + len(body))
        body += own
    return head + body


def icns(pictures):
    """An icon file for macOS: names of four letters, each with a PNG."""
    names = {16: ["icp4"], 32: ["icp5", "ic11"], 64: ["icp6", "ic12"], 128: ["ic07"],
             256: ["ic08", "ic13"], 512: ["ic14"], 1024: ["ic10"]}
    body = b""
    for picture in pictures:
        own = png(picture)
        for name in names.get(picture.width, []):
            body += name.encode() + struct.pack(">I", len(own) + 8) + own
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def lesser(whole, size):
    """A forged crest at a smaller size, with its edges kept."""
    own = whole.resize((size, size), Image.Resampling.LANCZOS)
    if size > 128:
        return own
    values = np.asarray(own).astype(float)
    soft = ndimage.gaussian_filter(values[..., :3], (0.8, 0.8, 0))
    values[..., :3] = np.clip(values[..., :3] + 0.22 * (values[..., :3] - soft), 0, 255)
    return Image.fromarray(values.astype(np.uint8), "RGBA")


def on_tile(crest_of, size):
    """The icon for macOS, which sets every icon on a tile and gives a grey one to those that have
    none: a slab of our dark marble with the margins that are usual there, and the crest on it."""
    more = max(1, 1024 // size)
    count = size * more
    margin, corner = round(count * 100 / 1024), round(count * 185 / 1024)
    room = Image.new("L", (count, count))
    ImageDraw.Draw(room).rounded_rectangle((margin, margin, count - margin - 1, count - margin - 1), corner,
                                           fill=255)
    marble = Image.open(os.path.join(smith.HERE, "..", "forged", "ground-marble.png")).convert("L")
    marble = marble.crop((0, 0, 512, 512)).resize((count, count), Image.Resampling.LANCZOS)
    down = np.linspace(1.25, 0.6, count)[:, None]
    grain = np.asarray(marble).astype(float)
    grain = (13 + 24 * grain / grain.max()) * down
    # An edge that catches the light at the top.
    solid = np.asarray(room) / 255
    inner = ndimage.gaussian_filter(solid, count / 340)
    edge = np.clip((1 - inner) * 2, 0, 1) * solid * np.linspace(90, 14, count)[:, None]
    shades = np.stack([(grain + edge) * tint for tint in (1.04, 0.98, 0.99)] + [solid * 255], -1)
    tile = Image.fromarray(np.clip(shades, 0, 255).astype(np.uint8), "RGBA")
    tile = tile.resize((size, size), Image.Resampling.LANCZOS)
    wide = round(size * 0.74)
    own = crest_of(wide)
    at = (size - wide) // 2
    tile.alpha_composite(own, (at, at))
    return tile


def main():
    os.makedirs(ICONS, exist_ok=True)
    whole, middle = forged(crest(), 1024), forged(plain_crest(), 512)

    def at(size):
        if size < MIDDLE[0]:
            return drawn(size)
        return lesser(middle if size <= MIDDLE[-1] else whole, size)

    every = {size: at(size) for size in SMALL + MIDDLE + LARGE}
    for size, picture in every.items():
        picture.save(os.path.join(ICONS, f"{size}.png"), optimize=True)
    for name, size in (("tray", 32), ("tray-2x", 64)):
        one_colour(size).save(os.path.join(ICONS, f"{name}.png"), optimize=True)
    vectors()
    windows = ico([every[size] for size in (*SMALL, *MIDDLE, 128, 256)])
    mac = icns([on_tile(at, size) for size in (16, 32, 64, 128, 256, 512, 1024)])
    for name, own in (("bloodlust.ico", windows), ("bloodlust.icns", mac)):
        with open(os.path.join(ICONS, name), "wb") as file:
            file.write(own)
    print("made", ICONS, file=sys.stderr)


if __name__ == "__main__":
    main()
