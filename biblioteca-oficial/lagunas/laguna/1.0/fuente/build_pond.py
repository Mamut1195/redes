"""Bake a stabilisation pond (saneamiento.laguna: facultativa, anaerobia, aerobia, maduracion,
lodos) to .glb.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_pond.py -- params.json

Data (from the project): length and width at the inner edge of the crest, depth from the bottom
to the crest, inner slope (horizontal per vertical), crest width, number of cells and the water
level. The cells follow each other along X, split by dikes with the crest width and the same
slope. Shape (fixed by the contract, for approval): the band of ground drawn under the bottom so
a cut reads as solid, the water sheet and the colours. The embankment is earthwork, out of scope
(D4): it is drawn, not counted. Lining, inlets and outlets are not in the design, so they are
`—` in the breakdown.

Frame: Z up, metres, origin at the plan centre on the underside of the drawn band; the bottom of
the pond (`cota_fondo`, the floor anchor) is at z = bed_thickness_m. One anchor per pipe on the
outer edge of the crest, at the pipe invert (plant_units.py).
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "saneamiento.laguna"
SUBTYPES = {"facultativa", "anaerobia", "aerobia", "maduracion", "lodos"}
# Display colours of what the pond draws that is not a building material.
COLOURS = {"tierra": (0.45, 0.36, 0.26), "agua": (0.20, 0.38, 0.52)}


def validate(p):
    pu.require_positive(p, [
        "length_m", "width_m", "depth_m", "slope", "crest_width_m", "bed_thickness_m",
        "water_sheet_m",
    ])
    if p["subtype"] not in SUBTYPES:
        sys.exit(f"subtype must be one of {sorted(SUBTYPES)}")
    if not 0 < p["water_rise_m"] < p["depth_m"]:
        sys.exit("the water level must lie between the bottom and the crest")
    run_out = 2 * p["slope"] * p["depth_m"]
    if cell_length(p) <= run_out or p["width_m"] <= run_out:
        sys.exit("the slopes meet before the bottom: no flat bottom is left")
    pu.require_connections(p)


def cell_length(p):
    cells = pu.require_count(p, "cell_count")
    return (p["length_m"] - (cells - 1) * p["crest_width_m"]) / cells


def cells(p):
    """(x0, x1) of each cell at the inner edge of the crest."""
    count, lc, cw = pu.require_count(p, "cell_count"), cell_length(p), p["crest_width_m"]
    x0 = -p["length_m"] / 2
    return [(x0 + k * (lc + cw), x0 + k * (lc + cw) + lc) for k in range(count)]


def inset(x0, x1, y0, y1, by):
    return pu.rect(x0 + by, x1 - by, y0 + by, y1 - by)


def embankment(p):
    """One block per cell with its basin dug in; neighbouring blocks meet on the dike axis."""
    cw, bed, depth = p["crest_width_m"], p["bed_thickness_m"], p["depth_m"]
    hy = p["width_m"] / 2
    spans = cells(p)
    blocks = []
    for k, (x0, x1) in enumerate(spans):
        left = x0 - (cw if k == 0 else cw / 2)
        right = x1 + (cw if k == len(spans) - 1 else cw / 2)
        outer = pu.rect(left, right, -hy - cw, hy + cw)
        top = pu.rect(x0, x1, -hy, hy)
        bottom = inset(x0, x1, -hy, hy, p["slope"] * depth)
        blocks.append(pu.hopper_block(outer, top, bottom, bed + depth, bed, 0.0))
    return blocks


def water(p):
    level = p["bed_thickness_m"] + p["water_rise_m"]
    by = p["slope"] * (p["depth_m"] - p["water_rise_m"])
    hy = p["width_m"] / 2
    return [pu.prism(inset(x0, x1, -hy, hy, by), level - p["water_sheet_m"], level)
            for x0, x1 in cells(p)]


def paint(unit):
    for name, colour in COLOURS.items():
        mat = unit.materials.get(name)
        if mat is None:
            continue
        mat.diffuse_color = (*colour, 1.0)
        principled = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
        if principled is not None:
            principled.inputs["Base Color"].default_value = (*colour, 1.0)


def build(p):
    hx = p["length_m"] / 2 + p["crest_width_m"]
    hy = p["width_m"] / 2 + p["crest_width_m"]
    unit = pu.Unit(FAMILY, p["subtype"], p["bed_thickness_m"], {
        "redes_largo_m": p["length_m"],
        "redes_ancho_m": p["width_m"],
        "redes_profundidad_m": p["depth_m"],
    })
    unit.part("bordos", embankment(p), "tierra")
    unit.part("agua", water(p), "agua")
    paint(unit)
    unit.connections(p["connections"], lambda a: pu.rect_exit(a, hx, hy))
    unit.link(
        "Baked by tools/blender/build_pond.py (docs/familias/F20-08b-cadena.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
