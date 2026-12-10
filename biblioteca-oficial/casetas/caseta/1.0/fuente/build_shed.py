"""Bake a process shed (comun.caseta, any subtype) to .glb.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_shed.py -- params.json

Data (from the project): interior length and width, height from the floor to the top of the
roof, wall and roof thickness and material. Doors, windows and the floor slab are not drawn: the
design does not give them, so the breakdown lists them as `—` with the reason. Frame: Z up,
metres, origin at the plan centre on the floor (`cota_piso`, the floor anchor); plan sizes are
interior, the walls stand outside them (plant_units.py).
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "comun.caseta"


def validate(p):
    pu.require_positive(p, [
        "length_m", "width_m", "height_m", "wall_thickness_m", "roof_thickness_m",
    ])
    if p["roof_thickness_m"] >= p["height_m"]:
        sys.exit("roof_thickness_m must be smaller than height_m")


def build(p):
    t = p["wall_thickness_m"]
    eaves = p["height_m"] - p["roof_thickness_m"]
    hx, hy = p["length_m"] / 2 + t, p["width_m"] / 2 + t
    walls = pu.rect_walls(p["length_m"], p["width_m"], t, 0.0, eaves)
    roof = pu.box(-hx, hx, -hy, hy, eaves, p["height_m"])
    unit = pu.Unit(FAMILY, p["subtype"], 0.0, {
        "redes_largo_m": p["length_m"],
        "redes_ancho_m": p["width_m"],
        "redes_altura_m": p["height_m"],
        "redes_espesor_m": t,
    })
    unit.part("muros", walls, p["body_material"])
    unit.part("cubierta", [roof], p["body_material"])
    unit.link(
        "Baked by tools/blender/build_shed.py (docs/familias/F20-08b-cadena.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
