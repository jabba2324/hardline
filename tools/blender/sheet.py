"""Tile images into one contact sheet:
blender -b --python tools/blender/sheet.py -- out.png COLUMNS CELL a.png b.png ..."""
import sys
import numpy as np
import OpenImageIO as oiio
a = sys.argv[sys.argv.index("--") + 1:]
out, cols, cell, files = a[0], int(a[1]), int(a[2]), a[3:]
ims = []
for f in files:
    raw = oiio.ImageSpec()
    raw.attribute("oiio:UnassociatedAlpha", 1)
    b = oiio.ImageBuf(f, 0, 0, raw)
    w, h = b.spec().width, b.spec().height
    b = oiio.ImageBufAlgo.resize(b, roi=oiio.ROI(0, cell, 0, cell * h // w))
    ims.append(b.get_pixels(oiio.FLOAT)[..., :3])
h = ims[0].shape[0]
rows = -(-len(ims) // cols)
sheet = np.zeros((rows * h, cols * cell, 3), np.float32)
for i, im in enumerate(ims):
    r, c = divmod(i, cols)
    sheet[r * h:(r + 1) * h, c * cell:(c + 1) * cell] = im[:h]
o = oiio.ImageBuf(oiio.ImageSpec(sheet.shape[1], sheet.shape[0], 3, oiio.UINT8))
o.set_pixels(oiio.ROI(), sheet.copy())
o.write(out)
