"""The pointer: a slim blade of dark iron with one red stone in its hilt. There are two of it, one
for everywhere and one whose stone is lit, for what can be pressed.

It is 32 points wide and high, and its point is 1.5 points from the top and from the left."""

import os
import sys

import numpy as np
from PIL import Image
from scipy import ndimage
from shapely import affinity
from shapely.geometry import Point, Polygon
from shapely.ops import unary_union

import glass
import smith
from smith import Relief, filled, leaf

SIDE = 32
ROOM = (0, -SIDE, SIDE, 0)
TIP = (1.5, -1.5)
# How far it leans to the left of upright, in degrees.
LEAN = 33
SIZE = 1.1
STONE = (0, -21.4)


def set_down(shape):
    """From upright with its point at 0 to its place in the picture."""
    own = affinity.scale(shape, SIZE, SIZE, origin=(0, 0))
    return affinity.translate(affinity.rotate(own, LEAN, origin=(0, 0)), *TIP)


def pointer(name, lit):
    smith.scene(1.25)
    own = Relief(*ROOM, 20)
    blade = Polygon([(0, 0), (4.3, -15.2), (2.6, -19.0), (-2.6, -19.0), (-4.3, -15.2)])
    wings = [Polygon(leaf((side * 0.6, -19.4), (side * 8.4, -15.4), side * -1.6, 4.6, 0.8)).buffer(0)
             for side in (1, -1)]
    grip = [Point(STONE).buffer(3.5), Polygon(leaf((0, -23), (0, -31.4), 0, 4.4, 0.8)).buffer(0)]
    shape = set_down(filled(unary_union([blade, *wings, *grip]), 0.4))
    far = own.inside(list(shape.exterior.coords))
    own.plate(far, 2.6, 2.6, 0.3, "flat")
    # A ridge runs down the middle of the blade, and the stone sits in a ring.
    ridge = [set_down(Point(0, -at)).coords[0] for at in (0.6, 17.5)]
    own.add(0.9 * own.stroke(ridge, 3.4, (0.3, 1.0)) * (far > 0))
    x, y = set_down(Point(STONE)).coords[0]
    near = np.hypot(own.x - x, own.y - y)
    own.bead(near - 3.0, 0.7, 1.0)
    own.sink(2.5 - near, 0.4, 0.6)
    own.soften(1.2)
    own.mesh(smith.metal("blade", (0.27, 0.245, 0.24), (0.88, 0.82, 0.78), rough=0.22, spot=6.0,
                         hollow=1.2), wear=0.7, worn=1.3)
    smith.render(name, *ROOM, SIDE * 2, 260)
    color = (255, 58, 40) if lit else (150, 14, 12)
    glass.set_in(name, ROOM, lambda px, py: 2.5 - np.hypot(px - x, py - y), 2.5, 3, 8, color=color)
    seen(name, (x, y) if lit else None)


def seen(name, light):
    """An edge that is dark, so that it is seen on light grounds, and the light of the stone."""
    path = os.path.join(smith.OUT, name + ".png")
    front = Image.open(path).convert("RGBA")
    alpha = np.asarray(front)[..., 3] / 255
    points = front.width / SIDE
    edge = np.clip(ndimage.gaussian_filter(alpha, 0.55 * points) * 2.6, 0, 1) * 0.9
    out = np.zeros((*alpha.shape, 4))
    out[..., :3], out[..., 3] = (9, 6, 6), edge
    if light:
        x, y = glass.places(*ROOM, points)
        far = np.hypot(x - light[0], y - light[1])
        glow = 0.85 * np.exp(-((far / 5.2) ** 2))
        out[..., :3] += (np.array((226, 28, 20)) - out[..., :3]) * (glow / np.maximum(edge, glow))[..., None]
        out[..., 3] = np.maximum(edge, glow)
    out[..., 3] *= 255
    under = Image.fromarray((np.clip(out, 0, 255) + 0.5).astype(np.uint8), "RGBA")
    under.alpha_composite(front)
    under.save(path, optimize=True)


PIECES = {"pointer": lambda: pointer("pointer", False), "lit": lambda: pointer("pointer-lit", True)}

if __name__ == "__main__":
    for piece in sys.argv[1:] or PIECES:
        PIECES[piece]()
