"""Bake a purge (blow-off) valve on its line (agua.valvula / purga) to .glb with Blender running
headless.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_purge_valve.py -- params.json

The names are listed in build_purge_valve.receta.json (docs/familias/F20-08b-cadena.md). The
piece is the air valve's frame (build_air_valve.py) with the outlet at the bottom: a tee on the
main and a gate valve with the valve's own DN on a horizontal branch whose invert is the main's,
so the line drains. The plan does not say which side the branch leaves on: the contract fixes it
(`branch_azimuth_deg`). The drain pipe beyond the valve and its chamber are not in the design.

Frame of the piece: Z up, metres. The line runs along X with its axis at z = main DN/2 over the
origin (the main's invert, empty "solera"); the main's DN is the reference pipe's.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from redes_bake import run  # noqa: E402
from redes_mallas import (  # noqa: E402
    Piece, box, check_ports, check_positive, cylinder, lathe, turned,
)

FAMILY = "agua.valvula"
SUBTYPE = "purga"
X = (1.0, 0.0, 0.0)
Y = (0.0, 1.0, 0.0)
UP = (0.0, 0.0, 1.0)


def validate(p):
    check_positive(p, ["dn_mm", "tee_od_main", "tee_length_dn", "branch_m", "flange_od_dn",
                       "flange_thickness_m", "body_length_dn", "body_od_dn",
                       "bonnet_height_dn", "stem_height_m", "stem_diameter_m", "nut_m",
                       "segments"])
    check_ports(p["ports"], 2)
    if not p["ports"][0].get("dn_mm"):
        raise SystemExit("the reference port has no dn_mm")
    if p["dn_mm"] > p["ports"][0]["dn_mm"]:
        raise SystemExit("the purge cannot be wider than its main")


def build(p):
    dn = p["dn_mm"] / 1000.0
    main = p["ports"][0]["dn_mm"] / 1000.0
    seg = p["segments"]
    axis_z = main / 2
    tee_r = p["tee_od_main"] * main / 2
    tee_len = p["tee_length_dn"] * dn + main
    branch_z = dn / 2
    run_sleeve = cylinder((-tee_len / 2, 0.0, axis_z), X, UP, tee_len, tee_r, seg)
    branch_end = tee_r + p["branch_m"]
    branch = cylinder((0.0, 0.0, branch_z), Y, UP, branch_end, dn * 0.6, seg)

    flange_r = p["flange_od_dn"] * dn / 2 + 0.03
    ft = p["flange_thickness_m"]
    length = p["body_length_dn"] * dn + 2 * ft
    y0 = branch_end
    flanges = [cylinder((0.0, y, branch_z), Y, UP, ft, flange_r, seg)
               for y in (y0, y0 + length - ft)]
    body_r = p["body_od_dn"] * dn / 2
    body = lathe((0.0, y0, branch_z), Y, UP,
                 [(0.0, 0.0), (dn * 0.6, 0.0), (body_r, length * 0.25), (body_r, length * 0.75),
                  (dn * 0.6, length), (0.0, length)], seg)
    mid = y0 + length / 2
    bonnet_top = branch_z + p["bonnet_height_dn"] * dn
    bonnet = lathe((0.0, mid, branch_z), UP, X,
                   [(0.0, 0.0), (body_r, 0.0), (body_r / 2, bonnet_top - branch_z),
                    (0.0, bonnet_top - branch_z)], seg)
    stem = cylinder((0.0, mid, bonnet_top), UP, X, p["stem_height_m"], p["stem_diameter_m"] / 2, 12)
    n = p["nut_m"] / 2
    nut_z = bonnet_top + p["stem_height_m"]
    nut = box(-n, n, mid - n, mid + n, nut_z, nut_z + p["nut_m"])

    def to_side(shells):
        return [turned(s, p["branch_azimuth_deg"] - 90.0) for s in shells]

    piece = Piece(FAMILY, SUBTYPE, f"DN{p['dn_mm']:g}_en_DN{p['ports'][0]['dn_mm']:g}", {
        "redes_dn_mm": p["dn_mm"],
        "redes_dn_tuberia_mm": p["ports"][0]["dn_mm"],
    })
    piece.part("te", [run_sleeve] + to_side([branch]), p["tee_material"], 1)
    piece.part("cuerpo", to_side([body, bonnet] + flanges), p["material"], 1)
    piece.part("accionamiento", to_side([stem, nut]), p["operator_material"], 1)
    piece.invert_anchor()
    for i, (port, x) in enumerate(zip(p["ports"], (-tee_len / 2, tee_len / 2)), start=1):
        piece.port_anchor(port, (x, 0.0, axis_z), i)


run(__file__, validate, build)
