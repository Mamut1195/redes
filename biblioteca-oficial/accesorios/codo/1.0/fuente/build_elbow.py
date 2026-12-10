"""Bake a pipe elbow (comun.accesorio / codo) to .glb with Blender running headless.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_elbow.py -- params.json

The names are listed in build_elbow.receta.json (docs/familias/F17-05-accesorios.md).

Frame of the piece: Z up, metres, the pipe axes meet over the origin at z = DN/2, so the bore
invert under the meeting point is the origin (empty "solera"). The reference port points to -X;
the other one points where its pipe goes, so the bend angle is the one the pipes are drawn with.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from redes_bake import run  # noqa: E402
from redes_mallas import (  # noqa: E402
    Piece, bent_tube, check_ports, check_positive, cylinder, plan_direction, scale,
)

FAMILY = "comun.accesorio"
SUBTYPE = "codo"
UP = (0.0, 0.0, 1.0)
STRAIGHT_BELOW_DEG = 0.5


def validate(p):
    check_positive(p, ["dn_mm", "body_od_dn", "socket_od_dn", "socket_length_dn",
                       "bend_radius_dn", "max_arm_dn", "segments", "steps_per_quarter"])
    check_ports(p["ports"], 2)
    check_catalogue(p)


def check_catalogue(p):
    if p["angle_deg"] is not None and not 0 < p["angle_deg"] <= 180:
        raise SystemExit("angle_deg must be in (0, 180] or null")
    given = p["insertion_m"]
    if given is not None and sorted(given) != sorted(q["name"] for q in p["ports"]):
        raise SystemExit("insertion_m must give every port by name, or be null")
    if not isinstance(p["specification"].get("fuente"), str):
        raise SystemExit("specification must say where the measures come from (fuente)")


def socket_length(p, port, dn):
    """Insertion depth the catalogue gives this port, else the recipe's proportion of the DN."""
    given = p["insertion_m"]
    return given[port["name"]] if given is not None else p["socket_length_dn"] * dn


def bend_angle_deg(p):
    """The catalogue elbow's angle, turned the way the pipes go; without a row, the drawn one."""
    drawn = p["ports"][1]["azimuth_deg"]
    if p["angle_deg"] is None:
        return drawn
    return math.copysign(p["angle_deg"], drawn)


def layout(p):
    """Bend angle, bend radius and arm lengths, from the ports, the catalogue and the shape."""
    dn = p["dn_mm"] / 1000.0
    turn = math.radians(bend_angle_deg(p))
    sockets = [socket_length(p, port, dn) for port in p["ports"]]
    radius = p["bend_radius_dn"] * dn
    half = abs(turn) / 2
    tangent = radius * math.tan(half)
    # Near a U-turn the tangent runs to infinity: the bend tightens so an arm never passes
    # max_arm_dn diameters (a shape rule, docs/familias/F17-05-accesorios.md).
    if tangent > p["max_arm_dn"] * dn:
        tangent = p["max_arm_dn"] * dn
        radius = tangent / math.tan(half)
    return {"dn": dn, "turn": turn, "radius": radius, "tangent": tangent, "sockets": sockets}


def build(p):
    g = layout(p)
    dn, seg = g["dn"], p["segments"]
    axis_z = dn / 2
    body_r = p["body_od_dn"] * dn / 2
    socket_r = p["socket_od_dn"] * dn / 2
    s_in, s_out = g["sockets"]
    reaches = [g["tangent"] + s_in, g["tangent"] + s_out]
    start = (-reaches[0], 0.0, axis_z)
    if abs(math.degrees(g["turn"])) >= STRAIGHT_BELOW_DEG:
        legs = [("straight", s_in), ("bend", g["turn"], g["radius"]), ("straight", s_out)]
    else:
        legs = [("straight", sum(reaches))]
    (body, _, _) = bent_tube(start, (1.0, 0.0, 0.0), UP, body_r, legs, seg,
                             p["steps_per_quarter"])

    outlet = plan_direction(bend_angle_deg(p))
    inlet = (-1.0, 0.0, 0.0)
    ends = [(inlet, (1.0, 0.0, 0.0)), (outlet, scale(outlet, -1.0))]
    sockets = []
    for (direction, inward), reach, length in zip(ends, reaches, g["sockets"]):
        mouth = (direction[0] * reach, direction[1] * reach, axis_z)
        sockets.append(cylinder(mouth, inward, UP, length, socket_r, seg))

    piece = Piece(FAMILY, SUBTYPE, f"DN{p['dn_mm']:g}", {
        "redes_dn_mm": p["dn_mm"],
        "redes_angulo_deg": round(math.degrees(g["turn"]), 6),
        "redes_fuente": p["specification"]["fuente"],
    })
    piece.part("cuerpo", [body], p["material"], 1)
    piece.part("embocaduras", sockets, p["material"])
    piece.invert_anchor()
    for i, (port, (direction, _), reach) in enumerate(zip(p["ports"], ends, reaches), start=1):
        location = (direction[0] * reach, direction[1] * reach, axis_z)
        piece.port_anchor(port, location, i)


run(__file__, validate, build)
