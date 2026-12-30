#!/usr/bin/env python3
"""Writes ui/src/lens.svg: the filters that bend what is behind a glass pane at its edge (`glass::Lens`).

A map says, for each point of a pane, which way and how far the light bends: strong at the rim, none inside. Two
pictures of it, pinned to the pane's two ends, fit a capsule of any width and a side bar of any height, so nothing is
measured at run time. Saturation is baked in, so there is one set for light and one for dark. Only Chromium draws an
SVG filter in `backdrop-filter`; `ui/css/glass.css` asks for it there alone, and everywhere else keeps a plain blur.
Needs numpy and Pillow. Run it again after changing a size here or in the CSS (`.side`, `.pane-36`)."""
import base64, io, pathlib
import numpy as np
from PIL import Image

SIDE_W, SIDE_H, SIDE_R = 212, 2600, 24  # the side bar: its width, taller than any window, its corners
CAP = 36  # the toolbar's capsules: their height
BLUR = {CAP: 2.5, "side": 3}
SAT = {"light": 1.8, "dark": 1.25}


def bend(w, h, r, bevel):
    y, x = np.mgrid[0:h, 0:w] + 0.5
    r = min(r, w / 2, h / 2)
    qx, qy = np.abs(x - w / 2) - (w / 2 - r), np.abs(y - h / 2) - (h / 2 - r)
    ox, oy = np.maximum(qx, 0), np.maximum(qy, 0)
    length = np.hypot(ox, oy)
    depth = r - (length + np.minimum(np.maximum(qx, qy), 0))
    corner = (ox > 0) & (oy > 0)
    nx = np.where(corner, ox / np.maximum(length, 1e-6), (qx >= qy) * 1.0) * np.sign(x - w / 2)
    ny = np.where(corner, oy / np.maximum(length, 1e-6), (qy > qx) * 1.0) * np.sign(y - h / 2)
    t = np.clip(depth / bevel, 0, 1)
    m = (1 - t) ** 2
    b = np.clip(1 - (t - 0.45) / 0.55, 0, 1)
    b = b * b * (3 - 2 * b)
    return np.dstack([128 - nx * m * 127, 128 - ny * m * 127, b * 255, np.full_like(m, 255)])


def png(a):
    out = io.BytesIO()
    Image.fromarray(a.round().astype("uint8")).save(out, "PNG", optimize=True)
    return base64.b64encode(out.getvalue()).decode()


def maps(kind):
    if kind == "side":
        a = bend(SIDE_W, SIDE_H, SIDE_R, 26)
        b = a.copy()
        b[:-60] = 0
        return (png(a), "xMidYMin"), (png(b), "xMidYMax")
    a = bend(900, kind, kind / 2, kind * 0.36)
    b = a.copy()
    b[:, : 900 - kind // 2] = 0
    return (png(a), "xMinYMid"), (png(b), "xMaxYMid")


def lens(name, kind, sat):
    # At most half the bevel, or the picture folds over itself.
    shift = 11 if kind == "side" else round(kind * 0.18, 1)
    images = "".join(
        f'<feImage href="data:image/png;base64,{d}" preserveAspectRatio="{at} slice" result="m{n}"/>'
        for n, (d, at) in enumerate(maps(kind))
    )
    return (
        f'<filter id="{name}" x="0" y="0" width="1" height="1" color-interpolation-filters="sRGB">{images}'
        '<feMerge result="m"><feMergeNode in="m0"/><feMergeNode in="m1"/></feMerge>'
        f'<feGaussianBlur in="SourceGraphic" stdDeviation="{BLUR[kind]}" result="soft"/>'
        '<feGaussianBlur in="SourceGraphic" stdDeviation=".7" result="near"/>'
        f'<feDisplacementMap in="near" in2="m" scale="{shift * 2}" xChannelSelector="R" yChannelSelector="G" result="bent"/>'
        '<feColorMatrix in="m" type="matrix" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0" result="rim"/>'
        '<feComposite in="bent" in2="rim" operator="in" result="edge"/>'
        '<feMerge result="all"><feMergeNode in="soft"/><feMergeNode in="edge"/></feMerge>'
        f'<feColorMatrix in="all" type="saturate" values="{sat}"/></filter>'
    )


filters = "".join(
    lens(f"lens-{'side' if kind == 'side' else 'cap'}-{mode}", kind, sat) for mode, sat in SAT.items() for kind in (CAP, "side")
)
out = pathlib.Path(__file__).parent.parent / "ui/src/lens.svg"
out.write_text(filters + "\n")
print(out, len(filters))
