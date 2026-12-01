"""Bake a hypochlorite dosing unit (agua.desinfeccion / hipoclorito_sodio) to .glb.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_disinfection.py -- params.json

Data (from the project): the slab (length, width, thickness, material), the solution tank
(diameter, height, material) and the number of dosing pumps. The app never sizes the tank from
its capacity (D24, F20-08b): without its declared diameter and height the unit keeps the fallback
piece. Shape (fixed by the contract, for approval): the generic dosing pump drawn for each pump
(no manufacturer sheet), the clearance between pieces and the tank segments. The tank stands at
the -X end of the slab and the pumps in a row across the +X half.

Frame: Z up, metres, origin at the plan centre on the underside of the slab, which the viewer
sits on the object's invert (the slab stands on the ground). One anchor per pipe on the slab edge,
at the pipe invert (plant_units.py).
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "agua.desinfeccion"
SUBTYPE = "hipoclorito_sodio"


def validate(p):
    pu.require_positive(p, [
        "length_m", "width_m", "slab_thickness_m", "tank_diameter_m", "tank_height_m",
        "pump_length_m", "pump_width_m", "pump_height_m", "clearance_m", "segments",
    ])
    pumps = pu.require_count(p, "pump_count")
    c = p["clearance_m"]
    if p["tank_diameter_m"] + 2 * c > p["width_m"]:
        sys.exit("the solution tank does not fit across the slab")
    if p["tank_diameter_m"] + p["pump_length_m"] + 3 * c > p["length_m"]:
        sys.exit("the tank and the pumps do not fit along the slab")
    if pumps * p["pump_width_m"] + (pumps + 1) * c > p["width_m"]:
        sys.exit("the pumps do not fit across the slab")
    pu.require_connections(p)


def tank(p):
    r = p["tank_diameter_m"] / 2
    centre = (-p["length_m"] / 2 + p["clearance_m"] + r, 0.0)
    z0 = p["slab_thickness_m"]
    outline = [(0.0, z0), (r, z0), (r, z0 + p["tank_height_m"]), (0.0, z0 + p["tank_height_m"])]
    return pu.loft(outline, p["segments"], centre)


def pumps(p):
    count = pu.require_count(p, "pump_count")
    x1 = p["length_m"] / 2 - p["clearance_m"]
    x0 = x1 - p["pump_length_m"]
    hw = p["pump_width_m"] / 2
    z0 = p["slab_thickness_m"]
    centres = pu.even_centres(-p["width_m"] / 2, p["width_m"] / 2, count)
    return [pu.box(x0, x1, y - hw, y + hw, z0, z0 + p["pump_height_m"]) for y in centres]


def build(p):
    hx, hy = p["length_m"] / 2, p["width_m"] / 2
    slab = pu.box(-hx, hx, -hy, hy, 0.0, p["slab_thickness_m"])
    unit = pu.Unit(FAMILY, SUBTYPE, 0.0, {
        "redes_largo_m": p["length_m"],
        "redes_ancho_m": p["width_m"],
        "redes_diametro_tanque_m": p["tank_diameter_m"],
    })
    pump_shells = pumps(p)
    unit.part("losa", [slab], p["slab_material"])
    unit.part("tanque", [tank(p)], p["tank_material"], 1)
    unit.part("bombas", pump_shells, p["pump_material"], len(pump_shells))
    unit.connections(p["connections"], lambda a: pu.rect_exit(a, hx, hy))
    unit.link(
        "Baked by tools/blender/build_disinfection.py (docs/familias/F20-08b-cadena.md).\n"
        "Slab and tank are design data; the pumps are generic shapes of the recipe.\n"
    )


run(__file__, validate, build)
