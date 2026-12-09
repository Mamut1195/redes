"""Bake a septic tank (saneamiento.sedimentador / septico) to .glb (F20-07b).

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_plant_septic_tank.py -- params.json

Data (from the project): interior length, width and height (altura_util, floor to the underside
of the cover), water depth (tirante: the outlet invert), number of compartments, wall thickness
and material, and the inlet and outlet DN when the design gives them. Shape (fixed by the
contract, for approval): two compartments 2W and W (OPS/CEPIS/05.163), a partition with a window
under the water and a vent gap under the cover, inlet and outlet tees, the cover slab and an
inspection port over each tee. The 2 % floor slope towards the inlet is not drawn. Frame and
anchors: see plant_units.py.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "saneamiento.sedimentador"
SUBTYPE = "septico"
# The read sources only give the split of two compartments (first 2W, second W).
DRAWN_COMPARTMENTS = 2


def validate(p):
    pu.require_positive(p, [
        "length_m", "width_m", "height_m", "water_depth_m", "wall_thickness_m", "inlet_dn_mm",
        "outlet_dn_mm", "floor_thickness_m", "cover_thickness_m", "partition_thickness_m",
        "first_compartment_share", "vent_gap_m", "partition_window_width_m",
        "partition_window_height_m", "partition_window_rise_m", "tee_offset_m",
        "tee_submergence_m", "tee_rise_m", "inlet_above_outlet_m", "inspection_port_dn_mm",
        "inspection_port_rise_m",
    ])
    if pu.require_count(p, "compartment_count") != DRAWN_COMPARTMENTS:
        sys.exit("compartment_count: only two compartments are drawn (OPS/CEPIS 2W and W)")
    if p["water_depth_m"] >= p["height_m"] - p["vent_gap_m"]:
        sys.exit("water_depth_m must stay below the partition top (height_m - vent_gap_m)")
    if not p["first_compartment_share"] < 1:
        sys.exit("first_compartment_share must be below 1")
    if p["partition_window_width_m"] >= p["width_m"]:
        sys.exit("partition_window_width_m must be narrower than width_m")
    if p["partition_window_rise_m"] + p["partition_window_height_m"] >= p["water_depth_m"]:
        sys.exit("the partition window must stay under the water (water_depth_m)")
    if p["tee_submergence_m"] >= p["water_depth_m"]:
        sys.exit("tee_submergence_m must be smaller than water_depth_m")
    inlet_axis = p["water_depth_m"] + p["inlet_above_outlet_m"] + p["inlet_dn_mm"] / 2000.0
    if inlet_axis + p["tee_rise_m"] >= p["height_m"]:
        sys.exit("the tees must end under the cover (height_m)")
    second = (p["length_m"] - p["partition_thickness_m"]) * (1 - p["first_compartment_share"])
    if p["tee_offset_m"] >= second:
        sys.exit("tee_offset_m is too large for the second compartment")
    pu.require_connections(p)


def partition(p, x0, hy):
    """The wall between the compartments: open at the window under the water and at the vent gap
    under the cover, so liquid and gas pass while scum and sludge stay."""
    ft = p["floor_thickness_m"]
    x1 = x0 + p["partition_thickness_m"]
    top = ft + p["height_m"] - p["vent_gap_m"]
    w0 = ft + p["partition_window_rise_m"]
    w1 = w0 + p["partition_window_height_m"]
    half = p["partition_window_width_m"] / 2
    return [
        pu.box(x0, x1, -hy, hy, ft, w0),
        pu.box(x0, x1, -hy, hy, w1, top),
        pu.box(x0, x1, -hy, -half, w0, w1),
        pu.box(x0, x1, half, hy, w0, w1),
    ]


def tee(p, x_wall, x_tee, invert_z, dn_mm):
    """A vertical pipe dipping under the water, with its stub to the inner face of the wall."""
    r = dn_mm / 2000.0
    axis_z = invert_z + r
    riser = pu.cylinder((x_tee, 0.0, axis_z - p["tee_submergence_m"]),
                        (x_tee, 0.0, axis_z + p["tee_rise_m"]), r, p["segments"])
    stub = pu.cylinder((x_wall, 0.0, axis_z), (x_tee, 0.0, axis_z), r, p["segments"])
    return [riser, stub]


def inspection_port(p, x, cover_bottom, cover_top):
    r = p["inspection_port_dn_mm"] / 2000.0
    return pu.cylinder((x, 0.0, cover_bottom), (x, 0.0, cover_top + p["inspection_port_rise_m"]),
                       r, p["segments"])


def build(p):
    hx, hy = p["length_m"] / 2, p["width_m"] / 2
    t, ft = p["wall_thickness_m"], p["floor_thickness_m"]
    top = ft + p["height_m"]
    cover_top = top + p["cover_thickness_m"]
    water_z = ft + p["water_depth_m"]
    first = (p["length_m"] - p["partition_thickness_m"]) * p["first_compartment_share"]
    x_inlet, x_outlet = -hx + p["tee_offset_m"], hx - p["tee_offset_m"]

    unit = pu.Unit(FAMILY, SUBTYPE, ft, {
        "redes_largo_m": p["length_m"],
        "redes_ancho_m": p["width_m"],
        "redes_altura_m": p["height_m"],
        "redes_espesor_m": t,
    })
    unit.part("losa_fondo", [pu.box(-hx - t, hx + t, -hy - t, hy + t, 0.0, ft)],
              p["body_material"])
    unit.part("muros", pu.rect_walls(p["length_m"], p["width_m"], t, ft, top), p["body_material"])
    unit.part("tabique", partition(p, -hx + first, hy), p["body_material"], 1)
    unit.part("losa_cubierta", [pu.box(-hx - t, hx + t, -hy - t, hy + t, top, cover_top)],
              p["body_material"])
    tees = (tee(p, -hx, x_inlet, water_z + p["inlet_above_outlet_m"], p["inlet_dn_mm"])
            + tee(p, hx, x_outlet, water_z, p["outlet_dn_mm"]))
    unit.part("tees", tees, p["tee_material"], 2)
    unit.part("registros", [inspection_port(p, x, top, cover_top) for x in (x_inlet, x_outlet)],
              p["port_material"], 2)
    unit.connections(p["connections"], lambda a: pu.rect_exit(a, hx + t, hy + t))
    unit.link(
        "Baked by tools/blender/build_plant_septic_tank.py "
        "(docs/familias/fichas/saneamiento.sedimentador.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
