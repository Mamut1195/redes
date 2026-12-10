"""Bake a Parshall flume (comun.aforador / parshall) to .glb.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_parshall_flume.py -- params.json

Data (from the project): the row of the standard Parshall table the design chose, declared as it
is in the table (W, F, D, C, B, G, E, N, K: throat width and length, inlet and outlet width,
converging and diverging length, wall height, throat depression and outlet drop), the wall
thickness and the material. Nothing is worked out from the throat width: a missing value of the
row keeps the fallback piece. The flume runs along its inlet pipe, so the converging end faces it.
Shape (fixed by the contract, for approval): the floor slab. Frame: plant_units.py, with the
floor anchor on the crest (the floor of the converging section, `cota_umbral`).
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "comun.aforador"
SUBTYPE = "parshall"
INLET_PREFIX = "entrada__"


def validate(p):
    pu.require_positive(p, [
        "throat_width_m", "throat_length_m", "inlet_width_m", "outlet_width_m",
        "converging_length_m", "diverging_length_m", "wall_height_m", "throat_drop_m",
        "wall_thickness_m", "floor_thickness_m",
    ])
    if p["outlet_drop_m"] < 0:
        sys.exit("outlet_drop_m must not be negative")
    if p["inlet_width_m"] <= p["throat_width_m"] or p["outlet_width_m"] <= p["throat_width_m"]:
        sys.exit("the inlet and outlet must be wider than the throat")
    if p["outlet_drop_m"] >= p["throat_drop_m"]:
        sys.exit("the outlet floor must rise from the throat (K < N)")
    if p["throat_drop_m"] >= p["wall_height_m"]:
        sys.exit("wall_height_m must stand over the throat floor")
    pu.require_connections(p)
    inlets = [c for c in p["connections"] if c["name"].startswith(INLET_PREFIX)]
    if len(inlets) != 1:
        sys.exit("the flume needs exactly one inlet pipe to know which way it runs")


def hexahedron(corners):
    """Closed six-faced solid from its eight corners in the vertex order of pu.box
    (index = x_end + 2 * y_high + 4 * top): a box bent to a sloped floor or a tapered wall."""
    return list(corners), pu.box(0, 1, 0, 1, 0, 1)[1]


def sections(p):
    """(x, floor top, half width) at the ends of the converging, throat and diverging sections,
    with the flow along +X and the plan centred on the origin."""
    ft = p["floor_thickness_m"]
    b, f, g = p["converging_length_m"], p["throat_length_m"], p["diverging_length_m"]
    x0 = -(b + f + g) / 2
    return [
        (x0, ft, p["inlet_width_m"] / 2),
        (x0 + b, ft, p["throat_width_m"] / 2),
        (x0 + b + f, ft - p["throat_drop_m"], p["throat_width_m"] / 2),
        (x0 + b + f + g, ft - p["outlet_drop_m"], p["outlet_width_m"] / 2),
    ]


def floor_slabs(p):
    ft, t = p["floor_thickness_m"], p["wall_thickness_m"]
    slabs = []
    for (xa, za, ha), (xb, zb, hb) in zip(sections(p), sections(p)[1:]):
        corners = []
        for top in (False, True):
            for side in (-1, 1):
                for x, z, half in ((xa, za, ha), (xb, zb, hb)):
                    corners.append((x, side * (half + t), z if top else z - ft))
        slabs.append(hexahedron(corners))
    return slabs


def side_walls(p):
    t = p["wall_thickness_m"]
    crown = p["floor_thickness_m"] + p["wall_height_m"]
    walls = []
    for (xa, za, ha), (xb, zb, hb) in zip(sections(p), sections(p)[1:]):
        for side in (-1, 1):
            # Low y first, so the corners keep the vertex order of pu.box.
            offsets = (-t, 0.0) if side < 0 else (0.0, t)
            corners = []
            for top in (False, True):
                for dy in offsets:
                    for x, z, half in ((xa, za, ha), (xb, zb, hb)):
                        corners.append((x, side * half + dy, crown if top else z))
            walls.append(hexahedron(corners))
    return walls


def turned(shell, angle_deg):
    c, s = math.cos(math.radians(angle_deg)), math.sin(math.radians(angle_deg))
    verts, faces = shell
    return [(x * c - y * s, x * s + y * c, z) for x, y, z in verts], faces


def heading(p):
    """Turn that sets the converging end (local -X) towards the inlet pipe."""
    inlet = next(c for c in p["connections"] if c["name"].startswith(INLET_PREFIX))
    return inlet["azimuth_deg"] - 180.0


def build(p):
    turn = heading(p)
    hx = (p["converging_length_m"] + p["throat_length_m"] + p["diverging_length_m"]) / 2
    hy = max(p["inlet_width_m"], p["outlet_width_m"]) / 2 + p["wall_thickness_m"]
    unit = pu.Unit(FAMILY, SUBTYPE, p["floor_thickness_m"], {
        "redes_ancho_garganta_m": p["throat_width_m"],
        "redes_altura_m": p["wall_height_m"],
        "redes_espesor_m": p["wall_thickness_m"],
    })
    unit.part("losa_fondo", [turned(s, turn) for s in floor_slabs(p)], p["body_material"])
    unit.part("muros", [turned(s, turn) for s in side_walls(p)], p["body_material"])

    def exit_at(azimuth_deg):
        x, y = pu.rect_exit(azimuth_deg - turn, hx, hy)
        (point,), _ = turned(([(x, y, 0.0)], []), turn)
        return point[0], point[1]

    unit.connections(p["connections"], exit_at)
    unit.link(
        "Baked by tools/blender/build_parshall_flume.py (docs/familias/F20-08b-cadena.md).\n"
        "The sizes are the declared row of the standard table: edit them and bake again.\n"
    )


run(__file__, validate, build)
