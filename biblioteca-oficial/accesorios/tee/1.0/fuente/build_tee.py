"""Bake a pipe tee (comun.accesorio / tee) to .glb with Blender running headless.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_tee.py -- params.json

The names are listed in build_tee.receta.json (docs/familias/F17-05-accesorios.md).

Frame of the piece: Z up, metres, the run along X with its axis at z = DN/2 over the origin (the
bore invert under the centre, empty "solera"). The reference port is one end of the run (-X); of
the other two, the one closest to +X is the other end and the third is the branch, drawn at the
angle its pipe has. All three axes are at one height.

A branch without a pipe comes as a port with "free": true, at the side the contract fixes
(`ramal_libre_deg`): it is drawn as an open outlet, its socket hollow down to the bore.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from redes_bake import run  # noqa: E402
from redes_mallas import (  # noqa: E402
    Piece, check_ports, check_positive, cylinder, lathe, plan_direction, scale,
)

FAMILY = "comun.accesorio"
SUBTYPE = "tee"
UP = (0.0, 0.0, 1.0)


def validate(p):
    check_positive(p, ["dn_mm", "branch_dn_mm", "body_od_dn", "socket_od_dn",
                       "socket_length_dn", "segments"])
    check_ports(p["ports"], 3)
    given = p["insertion_m"]
    if given is not None and sorted(given) != sorted(q["name"] for q in p["ports"]):
        raise SystemExit("insertion_m must give every port by name, or be null")
    if not isinstance(p["specification"].get("fuente"), str):
        raise SystemExit("specification must say where the measures come from (fuente)")
    _, branch = run_and_branch(p["ports"])
    if any(is_open(q) for q in p["ports"] if q is not branch):
        raise SystemExit("only the branch of a tee can be an open outlet")


def socket_length(p, port, dn):
    """Insertion depth the catalogue gives this port, else the recipe's proportion of the DN."""
    given = p["insertion_m"]
    return given[port["name"]] if given is not None else p["socket_length_dn"] * dn


def is_open(port):
    return port.get("free") is True


def run_and_branch(ports):
    """The far end of the run (closest to +X) and the branch, of the two non-reference ports."""
    a, b = ports[1], ports[2]
    if abs(b["azimuth_deg"]) < abs(a["azimuth_deg"]):
        a, b = b, a
    return a, b


def build(p):
    run_dn, branch_dn = p["dn_mm"] / 1000.0, p["branch_dn_mm"] / 1000.0
    seg = p["segments"]
    axis_z = run_dn / 2
    run_r, branch_r = p["body_od_dn"] * run_dn / 2, p["body_od_dn"] * branch_dn / 2
    reference = p["ports"][0]
    far, branch = run_and_branch(p["ports"])
    sockets_by_port = {
        reference["name"]: socket_length(p, reference, run_dn),
        far["name"]: socket_length(p, far, run_dn),
        branch["name"]: socket_length(p, branch, branch_dn),
    }
    # Each outlet clears the other pipe's body before its socket starts.
    back_reach = branch_r + sockets_by_port[reference["name"]]
    far_reach = branch_r + sockets_by_port[far["name"]]
    branch_reach = run_r + sockets_by_port[branch["name"]]
    branch_dir = plan_direction(branch["azimuth_deg"])
    # An open outlet shows its bore: the branch body stops at the socket floor, not at the mouth.
    branch_body = branch_reach - sockets_by_port[branch["name"]] if is_open(branch) else branch_reach

    body = [
        cylinder((-back_reach, 0.0, axis_z), (1.0, 0.0, 0.0), UP, back_reach + far_reach, run_r,
                 seg),
        cylinder((0.0, 0.0, axis_z), branch_dir, UP, branch_body, branch_r, seg),
    ]
    run_socket_r = p["socket_od_dn"] * run_dn / 2
    ends = {
        reference["name"]: ((-1.0, 0.0, 0.0), back_reach, run_socket_r),
        far["name"]: ((1.0, 0.0, 0.0), far_reach, run_socket_r),
        branch["name"]: (branch_dir, branch_reach, p["socket_od_dn"] * branch_dn / 2),
    }
    open_ports = {q["name"] for q in p["ports"] if is_open(q)}
    sockets = []
    mouths = {}
    for name, (direction, reach, radius) in ends.items():
        mouth = (direction[0] * reach, direction[1] * reach, axis_z)
        mouths[name] = mouth
        inward = scale(direction, -1.0)
        depth = sockets_by_port[name]
        if name in open_ports:
            bore = branch_dn / 2
            sockets.append(lathe(mouth, inward, UP, [(bore, 0.0), (radius, 0.0), (radius, depth),
                                                     (bore, depth)], seg))
        else:
            sockets.append(cylinder(mouth, inward, UP, depth, radius, seg))

    piece = Piece(FAMILY, SUBTYPE, f"DN{p['dn_mm']:g}x{p['branch_dn_mm']:g}", {
        "redes_dn_mm": p["dn_mm"],
        "redes_dn_ramal_mm": p["branch_dn_mm"],
        "redes_fuente": p["specification"]["fuente"],
    })
    piece.part("cuerpo", body, p["material"], 1)
    piece.part("embocaduras", sockets, p["material"])
    piece.invert_anchor()
    for i, port in enumerate(p["ports"], start=1):
        piece.port_anchor(port, mouths[port["name"]], i)


run(__file__, validate, build)
