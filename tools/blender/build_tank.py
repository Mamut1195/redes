"""Bake a ground-standing cylindrical reservoir (agua.tanque / apoyado_cilindrico) to .glb.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_tank.py -- params.json

Data (from the project): interior diameter, height from the floor to the top of the roof (the
object's top minus its invert), wall and roof thickness and material. Shape (fixed by the
contract, for approval): the floor slab, as in the other tanks of the family, and the segments.
Ladders, hatches, vents and the overflow are not drawn: the design does not give them. Frame and
anchors: plant_units.py (round plan, anchors on the outer face of the wall).
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "agua.tanque"
SUBTYPE = "apoyado_cilindrico"


def validate(p):
    pu.require_positive(p, [
        "inner_diameter_m", "height_m", "wall_thickness_m", "roof_thickness_m",
        "floor_thickness_m", "segments",
    ])
    if p["roof_thickness_m"] >= p["height_m"]:
        sys.exit("roof_thickness_m must be smaller than height_m")
    pu.require_connections(p)


def disc(radius, z0, z1, segments):
    return pu.loft([(0.0, z0), (radius, z0), (radius, z1), (0.0, z1)], segments)


def build(p):
    r = p["inner_diameter_m"] / 2
    t, ft, seg = p["wall_thickness_m"], p["floor_thickness_m"], p["segments"]
    top = ft + p["height_m"]
    eaves = top - p["roof_thickness_m"]
    wall = pu.loft([(r, ft), (r + t, ft), (r + t, eaves), (r, eaves)], seg)
    unit = pu.Unit(FAMILY, SUBTYPE, ft, {
        "redes_diametro_interior_m": p["inner_diameter_m"],
        "redes_altura_m": p["height_m"],
        "redes_espesor_m": t,
    })
    unit.part("losa_fondo", [disc(r + t, 0.0, ft, seg)], p["body_material"])
    unit.part("muro", [wall], p["body_material"])
    unit.part("cubierta", [disc(r + t, eaves, top, seg)], p["body_material"])
    unit.connections(p["connections"], lambda a: pu.circle_exit(a, r + t))
    unit.link(
        "Baked by tools/blender/build_tank.py (docs/familias/F20-08b-cadena.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
