"""Bake a flange–spigot adapter (comun.accesorio / adaptador_brida_espiga) to .glb with Blender
running headless (RD-M9).

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_flange_adapter.py -- params.json

The names are listed in build_flange_adapter.receta.json.

Data (from the project): DN, material, face-to-face length and flange diameter; the flange
thickness when the design gives it. The body and the share of the length that is the plain
spigot are shapes of the recipe, without a source (amber). Bolts and the gasket are the
catalogue's: `—` in the breakdown.

Frame of the piece: Z up, metres, the axis along X at z = DN/2 over the origin (the bore invert
under the centre, empty "solera"). The flange faces the reference port (-X) and the spigot the
other one: which pipe meets the flange the plan does not say, so the contract fixes it as a
drawing convention, as the free branch of a tee.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from redes_bake import run  # noqa: E402
from redes_mallas import Piece, check_ports, check_positive, lathe  # noqa: E402

FAMILY = "comun.accesorio"
SUBTYPE = "adaptador_brida_espiga"
X = (1.0, 0.0, 0.0)
UP = (0.0, 0.0, 1.0)


def validate(p):
    check_positive(p, ["dn_mm", "length_m", "flange_od_mm", "flange_thickness_mm", "body_od_dn",
                       "spigot_od_dn", "spigot_share", "segments"])
    check_ports(p["ports"], 2)
    if not p["spigot_share"] < 1:
        raise SystemExit("spigot_share must be a share of the length, under 1")
    flange = p["flange_thickness_mm"] / 1000.0
    if flange >= p["length_m"] * (1 - p["spigot_share"]):
        raise SystemExit("the flange does not fit before the spigot")
    if not p["flange_od_mm"] > p["body_od_dn"] * p["dn_mm"] > p["spigot_od_dn"] * p["dn_mm"]:
        raise SystemExit("the flange must be wider than the body, and the body than the spigot")


def build(p):
    dn = p["dn_mm"] / 1000.0
    seg = p["segments"]
    axis_z = dn / 2
    length = p["length_m"]
    half = length / 2
    flange_r, flange_t = p["flange_od_mm"] / 2000.0, p["flange_thickness_mm"] / 1000.0
    body_r, spigot_r, bore_r = p["body_od_dn"] * dn / 2, p["spigot_od_dn"] * dn / 2, dn / 2
    body_end = length * (1 - p["spigot_share"])
    start = (-half, 0.0, axis_z)

    # One hollow lathe: body, then the thinner spigot, the bore through both.
    body = lathe(start, X, UP, [
        (bore_r, 0.0), (body_r, 0.0), (body_r, body_end), (spigot_r, body_end),
        (spigot_r, length), (bore_r, length),
    ], seg)
    flange = lathe(start, X, UP, [
        (body_r, 0.0), (flange_r, 0.0), (flange_r, flange_t), (body_r, flange_t),
    ], seg)

    piece = Piece(FAMILY, SUBTYPE, f"DN{p['dn_mm']:g}xL{length * 1000:g}", {
        "redes_dn_mm": p["dn_mm"],
        "redes_longitud_m": length,
    })
    piece.part("cuerpo", [body], p["material"], 1)
    piece.part("brida", [flange], p["material"], 1)
    piece.invert_anchor()
    for i, (port, x) in enumerate(zip(p["ports"], (-half, half)), start=1):
        piece.port_anchor(port, (x, 0.0, axis_z), i)


run(__file__, validate, build)
