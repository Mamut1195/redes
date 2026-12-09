"""Bake a road culvert (comun.cruce / alcantarilla_vial) to .glb with Blender running headless
(RD-M9).

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_road_culvert.py -- params.json

Data (from the project): length under the road, bore, material and the azimuth of its axis
(degrees clockwise from north, as surveyors give it); the barrel wall when the design gives it,
else a shape of the recipe without a source (amber). The headwalls are drawn only when the design
gives their width, height and thickness, in their declared material (grey and out of the
breakdown without one). Wingwalls are not in the design: `—` in the breakdown.

Frame: Z up, metres, origin at the bore invert under the centre of the barrel (the floor
anchor), the axis turned to its declared azimuth.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run, undeclared_by_design  # noqa: E402
from redes_mallas import lathe, turned  # noqa: E402

FAMILY = "comun.cruce"
SUBTYPE = "alcantarilla_vial"
X = (1.0, 0.0, 0.0)
UP = (0.0, 0.0, 1.0)
HEADWALL = ("headwall_width_m", "headwall_height_m", "headwall_thickness_m")


def validate(p):
    pu.require_positive(p, ["length_m", "bore_mm", "wall_thickness_m", "segments"])
    given = [p[name] for name in HEADWALL]
    if any(v is not None for v in given) and not all(v is not None and v > 0 for v in given):
        sys.exit("the headwalls need their width, height and thickness, or none of them")
    if all(v is not None for v in given):
        bore = p["bore_mm"] / 1000.0
        outer = bore + 2 * p["wall_thickness_m"]
        if p["headwall_width_m"] <= outer or p["headwall_height_m"] <= bore:
            sys.exit("the barrel does not fit in the headwall")


def headwall(x0, x1, half_width, bottom, top, bore):
    """A wall across the axis with a square opening of the bore, as boxes that never overlap."""
    r = bore / 2
    return [
        pu.box(x0, x1, -half_width, -r, bottom, top),
        pu.box(x0, x1, r, half_width, bottom, top),
        pu.box(x0, x1, -r, r, bottom, 0.0),
        pu.box(x0, x1, -r, r, bore, top),
    ]


def build(p):
    length, bore, wall = p["length_m"], p["bore_mm"] / 1000.0, p["wall_thickness_m"]
    r = bore / 2
    turn = 90.0 - p["axis_azimuth_deg"]
    barrel = lathe((-length / 2, 0.0, r), X, UP, [
        (r, 0.0), (r + wall, 0.0), (r + wall, length), (r, length),
    ], p["segments"])
    unit = pu.Unit(FAMILY, SUBTYPE, 0.0, {
        "redes_longitud_m": length,
        "redes_diametro_mm": p["bore_mm"],
        "redes_azimut_deg": p["axis_azimuth_deg"],
    })
    unit.part("barril", [turned(barrel, turn)], p["material"])
    if p["headwall_width_m"] is None:
        undeclared_by_design("cabezales")
    else:
        half, t = p["headwall_width_m"] / 2, p["headwall_thickness_m"]
        top, end = p["headwall_height_m"], length / 2
        walls = headwall(end, end + t, half, -wall, top, bore)
        walls += headwall(-end - t, -end, half, -wall, top, bore)
        unit.part("cabezales", [turned(s, turn) for s in walls], p["headwall_material"])
    unit.link(
        "Baked by tools/blender/build_road_culvert.py (RD-M9).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
