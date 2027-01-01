"""Render seamless PBR ground textures from modelled patches of ground.

    blender -b --factory-startup --python tools/blender/make_ground.py -- [names...]

Each patch is a displaced, periodic height field with grass, stones or litter
scattered over it (wrapped at the borders so it tiles), rendered top-down in
Cycles. Writes to assets/textures/ground/:
    <name>_albedo.png   colour x contact shading (sRGB); alpha = height
    <name>_normal.png   tangent normal xy, roughness, occlusion
"""
import math
import os
import random
import sys
import tempfile

import bpy
import numpy as np
import OpenImageIO as oiio
from mathutils import Euler, Matrix, Vector

OUT = os.path.join(os.getcwd(), "assets", "textures", "ground")
RES = 1024
GRID = int(os.environ.get("GRID", 512))          # height field resolution
SIZE = 10.0         # patch width in Blender units


# --- periodic noise ----------------------------------------------------------

def perlin(freq, seed, n=GRID):
    rng = np.random.default_rng(seed)
    a = rng.uniform(0, 2 * np.pi, (freq, freq))
    gx, gy = np.cos(a), np.sin(a)
    t = np.arange(n) * freq / n
    x, y = np.meshgrid(t, t)
    xi, yi = x.astype(int), y.astype(int)
    xf, yf = x - xi, y - yi
    fade = lambda v: v * v * v * (v * (v * 6 - 15) + 10)
    def g(ix, iy, dx, dy):
        ix, iy = ix % freq, iy % freq
        return gx[iy, ix] * dx + gy[iy, ix] * dy
    u, v = fade(xf), fade(yf)
    top = g(xi, yi, xf, yf) * (1 - u) + g(xi + 1, yi, xf - 1, yf) * u
    bot = g(xi, yi + 1, xf, yf - 1) * (1 - u) + g(xi + 1, yi + 1, xf - 1, yf - 1) * u
    return (top * (1 - v) + bot * v) * 1.5


def fbm(freq, octaves, seed, gain=0.5, ridged=False):
    out, amp, tot = np.zeros((GRID, GRID)), 1.0, 0.0
    for o in range(octaves):
        f = freq * 2 ** o
        if f > GRID // 2:
            break
        p = perlin(f, seed + o * 17)
        out += amp * ((1 - 2 * np.abs(p)) if ridged else p)
        tot += amp
        amp *= gain
    return out / tot


def voronoi(cells, seed, warp=None):
    """Periodic worley noise: distance to nearest, edge distance, cell id."""
    rng = np.random.default_rng(seed)
    pts = rng.uniform(0, 1, (cells, cells, 2))
    ids = rng.uniform(0, 1, (cells, cells))
    t = np.arange(GRID) * cells / GRID
    x, y = np.meshgrid(t, t)
    if warp is not None:
        x, y = x + warp[0], y + warp[1]
    xi, yi = np.floor(x).astype(int), np.floor(y).astype(int)
    f1 = np.full(x.shape, 9.0); f2 = f1.copy(); cid = np.zeros(x.shape)
    for dy in range(-2, 3):
        for dx in range(-2, 3):
            cx, cy = xi + dx, yi + dy
            p = pts[cy % cells, cx % cells]
            d = np.hypot(cx + p[..., 0] - x, cy + p[..., 1] - y)
            near = d < f1
            f2 = np.where(near, f1, np.minimum(f2, d))
            cid = np.where(near, ids[cy % cells, cx % cells], cid)
            f1 = np.where(near, d, f1)
    return f1, f2 - f1, cid


def mix(a, b, t):
    t = np.clip(t, 0, 1)[..., None]
    return np.asarray(a) * (1 - t) + np.asarray(b) * t


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# --- scene --------------------------------------------------------------------

def attr_material(name="ground"):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    d = nt.nodes.new("ShaderNodeBsdfDiffuse")
    a = nt.nodes.new("ShaderNodeAttribute")
    a.attribute_name = "Col"
    info = nt.nodes.new("ShaderNodeObjectInfo")
    mul = nt.nodes.new("ShaderNodeMix")
    mul.data_type, mul.blend_type = "RGBA", "MULTIPLY"
    mul.inputs[0].default_value = 1.0
    nt.links.new(a.outputs["Color"], mul.inputs[6])
    nt.links.new(info.outputs["Color"], mul.inputs[7])
    nt.links.new(mul.outputs[2], d.inputs["Color"])
    nt.links.new(d.outputs[0], out.inputs[0])
    return m


def mesh_from(name, verts, faces, cols, mat):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    at = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    rgba = np.ones((len(verts), 4), np.float32)
    rgba[:, :3] = cols
    at.data.foreach_set("color", rgba.ravel())
    me.materials.append(mat)
    return me


def ground(height, color, mat):
    """Height field covering 1.5x the patch, so border shading is seamless."""
    pad = GRID // 4
    idx = np.arange(-pad, GRID + pad + 1)
    n = len(idx)
    ii = idx % GRID
    h = height[np.ix_(ii, ii)]
    c = color[np.ix_(ii, ii)]
    xs = idx / GRID * SIZE
    x, y = np.meshgrid(xs, xs)
    verts = np.stack([x, y, h], -1).reshape(-1, 3)
    k = np.arange(n * n).reshape(n, n)
    faces = np.stack([k[:-1, :-1], k[:-1, 1:], k[1:, 1:], k[1:, :-1]], -1).reshape(-1, 4)
    me = bpy.data.meshes.new("ground")
    me.vertices.add(n * n)
    me.vertices.foreach_set("co", verts.astype(np.float32).ravel())
    me.loops.add(faces.size)
    me.loops.foreach_set("vertex_index", faces.astype(np.int32).ravel())
    me.polygons.add(len(faces))
    me.polygons.foreach_set("loop_start", np.arange(0, faces.size, 4, dtype=np.int32))
    me.update(calc_edges=True)
    me.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
    at = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    rgba = np.ones((n * n, 4), np.float32)
    rgba[:, :3] = c.reshape(-1, 3)
    at.data.foreach_set("color", rgba.ravel())
    me.materials.append(mat)
    ob = bpy.data.objects.new("ground", me)
    bpy.context.scene.collection.objects.link(ob)


def tuft(rng, blades, length, spread, width, root, tip, mat, lean=0.9):
    verts, faces, cols = [], [], []
    for _ in range(blades):
        a = rng.uniform(0, math.tau)
        r = spread * math.sqrt(rng.random()) * 0.5
        bx, by = math.cos(a) * r, math.sin(a) * r
        d = a + rng.uniform(-1.2, 1.2)
        l = length * rng.uniform(0.5, 1.15)
        tilt = rng.uniform(0.15, lean)
        px, py = -math.sin(d) * width, math.cos(d) * width
        shade = rng.uniform(0.7, 1.3)
        base = len(verts)
        segs = 4
        for s in range(segs + 1):
            t = s / segs
            ang = tilt * (0.35 + t)
            ox = math.cos(d) * math.sin(ang) * l * t
            oy = math.sin(d) * math.sin(ang) * l * t
            z = math.cos(ang) * l * t - 0.01
            w = 1 - t * 0.85
            verts += [(bx + ox - px * w, by + oy - py * w, z), (bx + ox + px * w, by + oy + py * w, z)]
            c = [(root[i] * (1 - t) + tip[i] * t) * shade for i in range(3)]
            cols += [c, c]
        for s in range(segs):
            k = base + s * 2
            faces.append((k, k + 1, k + 3, k + 2))
    return mesh_from("tuft", verts, faces, np.array(cols), mat)


def stone(rng, col, mat):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=3, radius=1)
    ob = bpy.context.active_object
    me = ob.data
    planes = [(Vector([rng.gauss(0, 1) for _ in range(3)]).normalized(), rng.uniform(0.55, 0.9)) for _ in range(11)]
    for v in me.vertices:
        for n, d in planes:
            over = v.co.dot(n) - d
            if over > 0:
                v.co -= n * over
        v.co.z *= 0.62
    at = me.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    for v, a in zip(me.vertices, at.data):
        k = rng.uniform(0.88, 1.12)
        a.color = (col[0] * k, col[1] * k, col[2] * k, 1)
    me.materials.append(mat)
    for p in me.polygons:
        p.use_smooth = False
    bpy.data.objects.remove(ob)
    return me


def leaf(rng, col, mat):
    L, W = 1.0, rng.uniform(0.3, 0.5)
    v = [(0, 0, 0), (L * .35, W * .5, .12), (L * .35, -W * .5, .1), (L * .7, W * .38, .1), (L * .7, -W * .38, .14), (L, 0, .02), (L * .35, 0, 0), (L * .7, 0, .02)]
    f = [(0, 6, 1), (0, 2, 6), (6, 7, 3, 1), (6, 2, 4, 7), (7, 5, 3), (7, 4, 5)]
    return mesh_from("leaf", v, f, np.tile(col, (8, 1)), mat)


def scatter(rng, meshes, count, scale, height, density=None, flat=False, tints=((1, 1, 1),), sink=0.0):
    coll = bpy.context.scene.collection
    placed = tries = 0
    while placed < count and tries < count * 12:
        tries += 1
        x, y = rng.random(), rng.random()
        i, j = int(y * GRID) % GRID, int(x * GRID) % GRID
        if density is not None and rng.random() > density[i, j]:
            continue
        placed += 1
        s = scale[0] + (scale[1] - scale[0]) * rng.random() ** 2
        me = rng.choice(meshes)
        rot = Euler((rng.uniform(-.5, .5), rng.uniform(-.5, .5), rng.uniform(0, math.tau))) if flat else Euler((0, 0, rng.uniform(0, math.tau)))
        t = rng.choice(tints)
        k = rng.uniform(0.8, 1.2)
        z = height[i, j] - sink * s
        m = 0.8
        for ox in (-1, 0, 1):
            for oy in (-1, 0, 1):
                px, py = (x + ox) * SIZE, (y + oy) * SIZE
                if -m < px < SIZE + m and -m < py < SIZE + m:
                    ob = bpy.data.objects.new("i", me)
                    ob.matrix_world = Matrix.LocRotScale(Vector((px, py, z)), rot, Vector((s, s, s)))
                    ob.color = (t[0] * k, t[1] * k, t[2] * k, 1)
                    coll.objects.link(ob)


def use_gpu():
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "HIP", "ONEAPI", "METAL"):
        try:
            prefs.compute_device_type = kind
        except TypeError:
            continue
        prefs.get_devices()
        gpus = [d for d in prefs.devices if d.type == kind]
        if gpus:
            for d in prefs.devices:
                d.use = d.type == kind
            bpy.context.scene.cycles.device = "GPU"
            return


def read_passes(path):
    """Multilayer EXR -> {pass name: HxWxC array}."""
    out, k = {}, 0
    inp = oiio.ImageInput.open(path)
    while inp.seek_subimage(k, 0):
        name = inp.spec().getattribute("name").split(".")[-1]
        out[name] = inp.read_image(k, 0, 0, inp.spec().nchannels, oiio.FLOAT)
        k += 1
    inp.close()
    return out


def render(name, rough, ao_strength=0.75):
    sc = bpy.context.scene
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.ortho_scale = "ORTHO", SIZE
    co = bpy.data.objects.new("cam", cam)
    co.location = (SIZE / 2, SIZE / 2, 20)
    sc.collection.objects.link(co)
    sc.camera = co
    sc.render.engine = "CYCLES"
    use_gpu()
    sc.cycles.samples = 40
    sc.cycles.use_denoising = False
    sc.cycles.max_bounces = 0
    sc.world = bpy.data.worlds.new("w")
    sc.world.light_settings.distance = 0.9
    sc.render.resolution_x = sc.render.resolution_y = RES
    vl = sc.view_layers[0]
    vl.use_pass_diffuse_color = vl.use_pass_normal = vl.use_pass_z = vl.use_pass_ambient_occlusion = True
    st = sc.render.image_settings
    if hasattr(st, "media_type"):
        st.media_type = "MULTI_LAYER_IMAGE"
    st.file_format = "OPEN_EXR_MULTILAYER"
    st.color_depth = "32"
    path = os.path.join(tempfile.gettempdir(), f"hexground_{name}.exr")
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)

    passes = read_passes(path)
    col, nrm = passes["Diffuse Color"][..., :3], passes["Normal"]
    ao, z = passes["Ambient Occlusion"][..., 0], passes["Depth"][..., 0]
    os.remove(path)
    h = -z
    lo, hi = np.percentile(h, [0.5, 99.5])
    h = np.clip((h - lo) / max(hi - lo, 1e-4), 0, 1)
    ao = np.clip(ao / max(np.percentile(ao, 97), 1e-3), 0, 1)
    col = col * (1 - ao_strength + ao_strength * ao)[..., None]
    srgb = np.where(col <= 0.0031308, col * 12.92, 1.055 * np.maximum(col, 1e-6) ** (1 / 2.4) - 0.055)
    ln = np.maximum(np.linalg.norm(nrm, axis=-1, keepdims=True), 1e-3)
    nrm = nrm / ln
    os.makedirs(OUT, exist_ok=True)
    def save(suffix, arr):
        a = (np.clip(arr, 0, 1) * 255 + 0.5).astype(np.uint8)
        spec = oiio.ImageSpec(RES, RES, a.shape[-1], oiio.UINT8)
        spec.attribute("oiio:UnassociatedAlpha", 1)  # alpha is data, not opacity
        o = oiio.ImageBuf(spec)
        o.set_pixels(oiio.ROI(), a.copy())
        o.write(os.path.join(OUT, f"{name}_{suffix}.png"))
    save("albedo", np.dstack([srgb, h]))
    # Image rows run down while Blender +Y runs up; +v in the game is +row.
    save("normal", np.dstack([nrm[..., 0] * .5 + .5, -nrm[..., 1] * .5 + .5, np.full_like(h, rough) - 0.12 * h, ao]))
    print(f"GROUND {name} mean linear albedo {col.reshape(-1, 3).mean(0).round(3)}")


# --- patches ------------------------------------------------------------------

def soil(seed, a, b, amp=0.12):
    h = fbm(3, 7, seed) * amp * 2 + fbm(40, 3, seed + 5) * 0.02
    c = mix(a, b, fbm(5, 6, seed + 9) * 1.4 + 0.5) * (1 + fbm(60, 3, seed + 3) * 0.5)[..., None]
    return h, c


def grass(rng, mat):
    h, c = soil(1, (.075, .055, .032), (.12, .09, .05))
    ground(h, c, mat)
    d = np.clip(0.75 + fbm(4, 5, 21) * 1.7, 0.12, 1)
    greens = ((1, 1, 1), (.85, .95, .8), (1.25, 1.12, .9), (1.5, 1.2, .95), (.75, .85, .8))
    tufts = [tuft(rng, 26, .34, .3, .011, (.045, .065, .018), (.13, .175, .05), mat, 1.15) for _ in range(8)]
    dry = [tuft(rng, 18, .36, .3, .009, (.14, .11, .05), (.32, .27, .14), mat, 1.2) for _ in range(4)]
    scatter(rng, tufts, 11000, (.6, 1.25), h, d, tints=greens)
    scatter(rng, dry, 1100, (.5, 1.1), h, 1.1 - d)
    return 0.92


def steppe(rng, mat):
    h, c = soil(2, (.17, .125, .075), (.27, .205, .13))
    ground(h, c, mat)
    d = smooth(-.05, .35, fbm(5, 5, 31))
    tufts = [tuft(rng, 20, .3, .28, .009, (.12, .10, .045), (.30, .255, .13), mat, 1.2) for _ in range(6)]
    stones = [stone(rng, (.22, .19, .15), mat) for _ in range(6)]
    scatter(rng, tufts, 3800, (.5, 1.2), h, d, tints=((1, 1, 1), (.8, .9, .7), (1.15, 1.05, .95)))
    scatter(rng, stones, 1600, (.015, .1), h, 1 - d * .7, flat=True, sink=.2)
    return 0.93


def forest(rng, mat):
    h, c = soil(3, (.045, .032, .02), (.085, .06, .036))
    ground(h, c, mat)
    lv = [leaf(rng, cc, mat) for cc in ((.16, .09, .035), (.11, .065, .03), (.2, .13, .05), (.07, .075, .025))]
    scatter(rng, lv, 13000, (.07, .16), h, flat=True)
    moss = [tuft(rng, 22, .2, .3, .012, (.03, .05, .012), (.09, .13, .03), mat, 1.3) for _ in range(5)]
    scatter(rng, moss, 3800, (.6, 1.3), h, smooth(-.1, .3, fbm(4, 5, 41)))
    return 0.9


def sand(rng, mat):
    x = np.linspace(0, 2 * np.pi, GRID, endpoint=False)
    w = fbm(3, 4, 50) * 3.2
    gx, gy = np.meshgrid(x, x)
    ripple = np.sin(gx * 5 + gy * 26 + w * 3.0)
    ripple = 1 - np.abs(ripple) ** 0.8
    h = fbm(3, 5, 51) * .16 + ripple * .035 * (.5 + smooth(-.2, .3, fbm(3, 3, 55))) + fbm(90, 2, 52) * .012
    c = mix((.36, .265, .165), (.47, .365, .24), fbm(4, 6, 53) + .5) * (1 + fbm(120, 2, 54) * .35)[..., None]
    ground(h, c, mat)
    scatter(rng, [stone(rng, (.28, .24, .19), mat) for _ in range(5)], 260, (.012, .05), h, flat=True, sink=.3)
    return 0.95


def gravel(rng, mat):
    h, c = soil(4, (.12, .092, .066), (.20, .155, .112), .16)
    ground(h, c, mat)
    st = [stone(rng, cc, mat) for cc in ((.2, .175, .145), (.25, .22, .19), (.16, .145, .125), (.27, .22, .165)) for _ in range(3)]
    d = np.clip(.55 + fbm(4, 5, 61) * 1.4, .08, 1)
    scatter(rng, st, 7500, (.018, .11), h, d, flat=True, sink=.25)
    scatter(rng, st, 90, (.1, .28), h, d, flat=True, sink=.35)
    tf = [tuft(rng, 16, .26, .24, .009, (.06, .065, .025), (.19, .185, .08), mat, 1.2) for _ in range(4)]
    scatter(rng, tf, 700, (.5, 1.1), h, 1 - d)
    return 0.92


def rock(rng, mat):
    warp = (fbm(4, 5, 70) * 1.6, fbm(4, 5, 71) * 1.6)
    _, e1, i1 = voronoi(5, 72, warp)
    _, e2, i2 = voronoi(14, 73, (warp[0] * 2.4, warp[1] * 2.4))
    crack = smooth(0, .09, e1) * .7 + smooth(0, .12, e2) * .3
    h = i1 * .55 + i2 * .16 + fbm(4, 7, 74, .55, True) * .32 + crack * .22 + fbm(50, 3, 75) * .035
    c = mix((.135, .125, .115), (.25, .235, .215), fbm(4, 7, 76) * 1.2 + i1 * .55 + i2 * .2)
    c = mix(c, np.broadcast_to((.17, .12, .08), c.shape), smooth(.1, .45, fbm(6, 6, 77)) * .55)
    c = c * (.45 + .55 * crack)[..., None] * (1 + fbm(70, 3, 78) * .45)[..., None]
    ground(h, c, mat)
    return 0.85


def snow(rng, mat):
    h = fbm(3, 5, 80) * .3 + fbm(12, 4, 81, .5, True) * .05 + fbm(110, 2, 82) * .008
    c = mix((.70, .74, .80), (.84, .86, .89), fbm(4, 5, 83) + .6)
    ground(h, c, mat)
    return 0.6


def paving(rng, mat):
    """Slabs, cracked and sunk, with weeds and grit in the joints."""
    n = 8
    at = np.arange(GRID) * n / GRID
    x, y = np.meshgrid(at, at)
    row = np.floor(y).astype(int) % n
    x = (x + .5 * (row % 2)) % n
    ids = np.random.default_rng(90).uniform(0, 1, (n, n))[row, np.floor(x).astype(int) % n]
    fx, fy = x % 1, y % 1
    edge = np.minimum(np.minimum(fx, 1 - fx), np.minimum(fy, 1 - fy))
    joint = smooth(.0, .035, edge)
    warp = (fbm(5, 5, 91) * 1.8, fbm(5, 5, 92) * 1.8)
    _, e, _ = voronoi(6, 93, warp)
    broken = smooth(.05, .3, fbm(3, 4, 94))
    crack = 1 - (1 - smooth(0, .04, e)) * broken
    tip = (ids - .5) * (fx - .5) * .12
    h = ids * .05 + tip + joint * .07 + crack * .05 + fbm(40, 4, 95) * .012
    c = mix((.15, .145, .14), (.235, .23, .215), ids * .55 + fbm(4, 6, 96) * .9 + .25)
    c = mix(c, np.broadcast_to((.10, .095, .085), c.shape), smooth(.05, .4, fbm(7, 5, 97)) * .5)
    c = mix(np.broadcast_to((.055, .05, .04), c.shape), c, joint * (.35 + .65 * crack))
    ground(h, c * (1 + fbm(90, 2, 98) * .3)[..., None], mat)
    st = [stone(rng, cc, mat) for cc in ((.2, .195, .185), (.15, .145, .14), (.2, .1, .07))]
    scatter(rng, st, 900, (.012, .05), h, .15 + broken * .85, flat=True, sink=.2)
    weeds = [tuft(rng, 16, .2, .2, .009, (.05, .06, .02), (.15, .17, .06), mat, 1.3) for _ in range(4)]
    scatter(rng, weeds, 420, (.4, 1.0), h, np.clip(1.15 - joint - .0, 0, 1) * smooth(-.1, .3, fbm(4, 3, 99)))
    return 0.86


def rubble(rng, mat):
    """Broken bricks and lumps of concrete in dust."""
    h, c = soil(6, (.135, .125, .115), (.215, .2, .185), .2)
    ground(h, c, mat)
    d = np.clip(.6 + fbm(4, 5, 101) * 1.5, .1, 1)
    def block(col, l, w, t):
        k = [(x, y, z) for z in (-t, t) for y in (-w, w) for x in (-l, l)]
        v = [tuple(a * rng.uniform(.82, 1.08) for a in p) for p in k]
        f = [(0, 2, 3, 1), (4, 5, 7, 6), (0, 1, 5, 4), (2, 6, 7, 3), (0, 4, 6, 2), (1, 3, 7, 5)]
        return mesh_from("block", v, f, np.tile(col, (8, 1)) * np.array([[rng.uniform(.85, 1.15)] for _ in range(8)]), mat)
    bricks = [block(cc, 1, .5, .34) for cc in ((.23, .095, .06), (.19, .085, .06), (.26, .13, .09)) for _ in range(2)]
    lumps = [stone(rng, cc, mat) for cc in ((.25, .245, .235), (.19, .185, .18), (.14, .135, .13)) for _ in range(3)]
    scatter(rng, lumps, 5200, (.02, .15), h, d, flat=True, sink=.2)
    scatter(rng, bricks, 1700, (.06, .1), h, d, flat=True, sink=.1)
    scatter(rng, lumps, 110, (.14, .36), h, d, flat=True, sink=.3)
    return 0.93


def hardpan(rng, mat):
    warp = (fbm(6, 5, 90) * 1.1, fbm(6, 5, 91) * 1.1)
    _, e, i = voronoi(11, 92, warp)
    keep = smooth(-.25, .15, fbm(3, 4, 93))
    crack = 1 - (1 - smooth(0, .08, e)) * keep
    h = crack * .11 + fbm(3, 6, 94) * .14 + i * .03 + fbm(80, 2, 95) * .012
    c = mix((.30, .20, .125), (.42, .30, .195), fbm(4, 6, 96) + .3 + i * .35)
    c = c * (.5 + .5 * crack)[..., None] * (1 + fbm(90, 3, 97) * .3)[..., None]
    ground(h, c, mat)
    st = [stone(rng, (.30, .22, .155), mat) for _ in range(6)]
    scatter(rng, st, 1500, (.012, .075), h, np.clip(fbm(4, 4, 98) * 1.5 + .3, 0, 1), flat=True, sink=.25)
    return 0.94


PATCHES = [grass, steppe, forest, sand, gravel, rock, snow, hardpan, paving, rubble]

if __name__ == "__main__":
    want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    for i, fn in enumerate(PATCHES):
        if want and fn.__name__ not in want:
            continue
        bpy.ops.wm.read_factory_settings(use_empty=True)
        rough = fn(random.Random(100 + i), attr_material())
        render(fn.__name__, rough)
