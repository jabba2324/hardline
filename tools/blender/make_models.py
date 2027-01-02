"""Generate Hardline's models into assets/models.

    blender -b --factory-startup --python tools/blender/make_models.py -- [names...]

Without names, everything the game uses: scenery from kit.py, and each faction's
set from alliance.py (na_*) and federation.py (sf_*), with the infantry in men.py, the
animals in beasts.py and
the towns in towns.py, what can be
captured in posts.py. A name ending in * picks all
that start with it. The older faction-less models can be exported by name.
"""
import os
import random
import sys
import time

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import kit

SCENERY = {
    "rubble": kit.rubble, "scrap": kit.scrap, "rock": kit.rock, "boulder": kit.boulder, "ore_rock": kit.ore_rock,
    "conifer_a": lambda: kit.conifer(1), "conifer_b": lambda: kit.conifer(2),
    "broadleaf_a": lambda: kit.broadleaf(3), "broadleaf_b": lambda: kit.broadleaf(4, 1.15, 0.6, 58),
    "dead_tree": lambda: kit.broadleaf(5, 1.2, 0.5, 0, True), "shrub": kit.shrub,
}
OLD = ("mcv hq solar battery pump mine steelworks factory relay drone drone_rotor apc "
       "gunboat gunboat_turret barracks aircraft_factory "
       "shipyard supply_depot tank tank_turret academy").split()


def models():
    import alliance
    import beasts
    import city
    import federation
    import men
    import posts
    import towns
    out = dict(SCENERY)
    out.update({"na_" + n: f for n, f in alliance.MODELS.items()})
    out.update({"sf_" + n: f for n, f in federation.MODELS.items()})
    out.update(men.MODELS)
    out.update(men.elites.SHOTS)
    out.update(beasts.MODELS)
    out.update(towns.MODELS)
    out.update(city.models())
    out.update(posts.MODELS)
    return out


if __name__ == "__main__":
    want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    known = models()
    import beasts
    import men
    todo = {n: f for n, f in known.items() if not want or any(n == w or w.endswith("*") and n.startswith(w[:-1]) for w in want)}
    todo.update({n: getattr(kit, n) for n in OLD if n in want})
    for name, fn in todo.items():
        t = time.time()
        bpy.ops.wm.read_factory_settings(use_empty=True)
        kit.parts.clear()
        kit.remap.clear()
        random.seed(name)
        fn()
        kind = next((k for k in (men, beasts) if name in k.MODELS), None)
        if kind:
            kind.weigh()
            kind.shrink()
        kit.finish(name, kind and kind.armature)
        print(f"  {time.time() - t:.1f}s")
