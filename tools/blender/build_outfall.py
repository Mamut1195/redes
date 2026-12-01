"""Bake the outfall headwall where a sewer reaches its receiving water (saneamiento.descarga:
emisario_muro) to .glb. The headwall is sewer works; the river itself is comun.cuerpo_receptor
and has no recipe (council of 30/11, Q5).

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_outfall.py -- params.json

Data (from the project): headwall width, height over the apron, thickness and material, apron
length and thickness, and the one pipe that ends there (its direction, invert and DN). The wall
faces that pipe and leaves a square opening of the pipe's DN at its invert; the apron runs on the
other side, towards the water. Wingwalls and bed protection are not in the design: `—` in the
breakdown.

Frame: Z up, metres, origin on the apron top under the wall face, which is the outfall invert
(the floor anchor). The pipe's anchor is on the back face of the wall at its invert.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "saneamiento.descarga"
SUBTYPES = {"emisario_muro"}
INLET_PREFIX = "entrada__"


def validate(p):
    pu.require_positive(p, [
        "headwall_width_m", "headwall_height_m", "headwall_thickness_m", "apron_length_m",
        "apron_thickness_m",
    ])
    if p["subtype"] not in SUBTYPES:
        sys.exit(f"subtype must be one of {sorted(SUBTYPES)}")
    pu.require_connections(p)
    pipes = p["connections"]
    if len(pipes) != 1 or not pipes[0]["name"].startswith(INLET_PREFIX):
        sys.exit("an outfall takes exactly one pipe that ends at it")
    if not pipes[0].get("dn_mm"):
        sys.exit("the pipe that reaches the outfall has no dn_mm")
    rise, dn = pipes[0]["invert_rise_m"], pipes[0]["dn_mm"] / 1000.0
    if rise < 0 or rise + dn >= p["headwall_height_m"] or dn >= p["headwall_width_m"]:
        sys.exit("the pipe opening does not fit in the headwall")


def wall_around(x0, x1, y0, y1, z0, z1, opening):
    """A wall across Y with a rectangular opening (oy0, oy1, oz0, oz1), as boxes that never overlap."""
    oy0, oy1, oz0, oz1 = opening
    shells = []
    for by0, by1, bz0, bz1 in [
        (y0, oy0, z0, z1),
        (oy1, y1, z0, z1),
        (oy0, oy1, z0, oz0),
        (oy0, oy1, oz1, z1),
    ]:
        if by1 - by0 > 1e-9 and bz1 - bz0 > 1e-9:
            shells.append(pu.box(x0, x1, by0, by1, bz0, bz1))
    return shells


def turned(shell, angle_deg):
    c, s = math.cos(math.radians(angle_deg)), math.sin(math.radians(angle_deg))
    verts, faces = shell
    return [(x * c - y * s, x * s + y * c, z) for x, y, z in verts], faces


def build(p):
    pipe = p["connections"][0]
    # The pipe arrives along local -X: the wall stands across it and the apron runs to +X.
    turn = pipe["azimuth_deg"] - 180.0
    hw, t = p["headwall_width_m"] / 2, p["headwall_thickness_m"]
    below = p["apron_thickness_m"]
    rise, r = pipe["invert_rise_m"], pipe["dn_mm"] / 2000.0
    wall = wall_around(-t, 0.0, -hw, hw, -below, p["headwall_height_m"],
                       (-r, r, rise, rise + 2 * r))
    apron = pu.box(0.0, p["apron_length_m"], -hw, hw, -below, 0.0)
    unit = pu.Unit(FAMILY, p["subtype"], 0.0, {
        "redes_ancho_m": p["headwall_width_m"],
        "redes_altura_m": p["headwall_height_m"],
        "redes_espesor_m": t,
    })
    unit.part("cabezal", [turned(s, turn) for s in wall], p["body_material"])
    unit.part("zampeado", [turned(apron, turn)], p["body_material"])
    (back,), _ = turned(([(-t, 0.0, 0.0)], []), turn)
    unit.connections(p["connections"], lambda a: (back[0], back[1]))
    unit.link(
        "Baked by tools/blender/build_outfall.py (docs/familias/F20-08b-cadena.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
