"""Bake a flanged dismantling joint (comun.accesorio / junta_desmontaje) to .glb with Blender
running headless (RD-M9).

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_dismantling_joint.py -- params.json

The names are listed in build_dismantling_joint.receta.json.

Data (from the project): DN, material, face-to-face length and flange diameter; the flange
thickness when the design gives it. The body between the flanges and the gland ring where the
sleeve slides are shapes of the recipe, without a source (amber). Tie rods and gaskets are the
catalogue's: `—` in the breakdown.

Frame of the piece: Z up, metres, the axis along X at z = DN/2 over the origin (the bore invert
under the centre, empty "solera"). One flange face is on each port.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from redes_bake import run  # noqa: E402
from redes_mallas import Piece, check_ports, check_positive, lathe  # noqa: E402

FAMILY = "comun.accesorio"
SUBTYPE = "junta_desmontaje"
X = (1.0, 0.0, 0.0)
UP = (0.0, 0.0, 1.0)


def validate(p):
    check_positive(p, ["dn_mm", "length_m", "flange_od_mm", "flange_thickness_mm", "body_od_dn",
                       "gland_od_dn", "gland_length_dn", "segments"])
    check_ports(p["ports"], 2)
    flange = p["flange_thickness_mm"] / 1000.0
    if 2 * flange + p["gland_length_dn"] * p["dn_mm"] / 1000.0 >= p["length_m"]:
        raise SystemExit("the flanges and the gland do not fit in the face-to-face length")
    if not p["flange_od_mm"] > p["gland_od_dn"] * p["dn_mm"] > p["body_od_dn"] * p["dn_mm"]:
        raise SystemExit("the flange must be wider than the gland, and the gland than the body")


def build(p):
    dn = p["dn_mm"] / 1000.0
    seg = p["segments"]
    axis_z = dn / 2
    half = p["length_m"] / 2
    flange_r, flange_t = p["flange_od_mm"] / 2000.0, p["flange_thickness_mm"] / 1000.0
    body_r, bore_r = p["body_od_dn"] * dn / 2, dn / 2
    gland_r, gland_l = p["gland_od_dn"] * dn / 2, p["gland_length_dn"] * dn
    start = (-half, 0.0, axis_z)

    # The body is hollow so the bore shows through each flange face.
    inner = half - flange_t
    body = lathe(start, X, UP, [
        (bore_r, 0.0), (body_r, 0.0), (body_r, 2 * half), (bore_r, 2 * half),
    ], seg)
    flanges = [
        lathe(start, X, UP, [(body_r, 0.0), (flange_r, 0.0), (flange_r, flange_t),
                             (body_r, flange_t)], seg),
        lathe((inner, 0.0, axis_z), X, UP, [(body_r, 0.0), (flange_r, 0.0),
                                            (flange_r, flange_t), (body_r, flange_t)], seg),
    ]
    gland = lathe((-gland_l / 2, 0.0, axis_z), X, UP, [
        (body_r, 0.0), (gland_r, 0.0), (gland_r, gland_l), (body_r, gland_l),
    ], seg)

    piece = Piece(FAMILY, SUBTYPE, f"DN{p['dn_mm']:g}xL{p['length_m'] * 1000:g}", {
        "redes_dn_mm": p["dn_mm"],
        "redes_longitud_m": p["length_m"],
    })
    piece.part("cuerpo", [body], p["material"], 1)
    piece.part("bridas", flanges, p["material"], 2)
    piece.part("anillo_prensa", [gland], p["material"], 1)
    piece.invert_anchor()
    for i, (port, x) in enumerate(zip(p["ports"], (-half, half)), start=1):
        piece.port_anchor(port, (x, 0.0, axis_z), i)


run(__file__, validate, build)
