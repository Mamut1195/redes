"""Bake a round trickling filter (saneamiento.filtro_percolador, any subtype) to .glb (F20-07b).

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_plant_trickling_filter.py -- params.json

Data (from the project): the subtype (the load class of RAS 2000 table E.4.20, which does not
change what is drawn), interior diameter, wall height over the floor (altura_util), depth of
the bed over the drains (profundidad_lecho), wall thickness and material, and the false floor
height and the number of distributor arms when the design gives them. Shape (fixed by the
contract, for approval): the floor slab, the false floor of drain blocks with slots between them
and a central channel along X, the bed with its first 0.30 m laid by hand (RAS 2000 E.4.6.3.3.2),
the central column and the rotating arms over the bed. When the design says how many ventilation
wells the filter has, they stand against the wall: the first two at the ends of the central
channel (OS.090 5.5.4.10, p. 52), the others spread around the periphery; their size and walls
are shapes without a source. The floor slope to the drains and the feed to the column are not
drawn. Frame and anchors: see plant_units.py.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run, undeclared_by_design  # noqa: E402

FAMILY = "saneamiento.filtro_percolador"
# Points along the wall arc of each drain block's outer end.
ARC_POINTS = 6


def validate(p):
    pu.require_positive(p, [
        "inner_diameter_m", "height_m", "bed_depth_m", "wall_thickness_m", "underdrain_height_m",
        "hand_placed_depth_m", "arm_clearance_m", "floor_thickness_m", "channel_width_m",
        "block_width_m", "slot_width_m", "column_dn_mm", "arm_dn_mm", "arm_tip_gap_m",
        "column_rise_m", "vent_well_size_m", "vent_well_wall_m",
    ])
    pu.require_count(p, "arm_count")
    if p["vent_well_count"] is not None:
        pu.require_count(p, "vent_well_count", minimum=0)
    if p["hand_placed_depth_m"] >= p["bed_depth_m"]:
        sys.exit("hand_placed_depth_m must be smaller than bed_depth_m")
    if arm_axis_z(p) + p["arm_dn_mm"] / 2000.0 > p["floor_thickness_m"] + p["height_m"]:
        sys.exit("the arms must stay under the wall top (height_m)")
    ri = apothem(p)
    if p["column_dn_mm"] / 2000.0 >= p["channel_width_m"] / 2:
        sys.exit("the column must fit in the central channel (channel_width_m)")
    if p["channel_width_m"] / 2 + p["block_width_m"] >= ri:
        sys.exit("the drain blocks do not fit between the channel and the wall")
    if p["column_dn_mm"] / 2000.0 + p["arm_tip_gap_m"] >= ri:
        sys.exit("the arms do not fit inside the wall")
    pu.require_connections(p)


def apothem(p):
    """The inner face of the drawn wall is a polygon: what stands inside it stops at its sides."""
    return p["inner_diameter_m"] / 2 * math.cos(math.pi / p["segments"])


def arm_axis_z(p):
    bed_top = p["floor_thickness_m"] + p["underdrain_height_m"] + p["bed_depth_m"]
    return bed_top + p["arm_clearance_m"] + p["arm_dn_mm"] / 2000.0


def block_columns(p, ri):
    """(x0, x1) of each drain block row across X, the slots between them, centred on the axis."""
    reach = math.sqrt(ri * ri - (p["channel_width_m"] / 2 + p["slot_width_m"]) ** 2)
    pitch = p["block_width_m"] + p["slot_width_m"]
    count = int((2 * reach + p["slot_width_m"]) // pitch)
    start = -(count * pitch - p["slot_width_m"]) / 2
    return [(start + k * pitch, start + k * pitch + p["block_width_m"]) for k in range(count)]


def drain_block(x0, x1, y_inner, ri, z0, z1, side):
    """A block from the channel edge to the wall, its outer end on the wall arc. `side` is +1 for
    the blocks north of the channel and -1 for those south of it."""
    arc = []
    for k in range(ARC_POINTS + 1):
        x = x1 + (x0 - x1) * k / ARC_POINTS
        arc.append((x, math.sqrt(max(ri * ri - x * x, 0.0))))
    polygon = [(x0, y_inner), (x1, y_inner)] + arc
    if side < 0:
        polygon = [(x, -y) for x, y in reversed(polygon)]
    return pu.prism(polygon, z0, z1)


def false_floor(p, ri):
    ft = p["floor_thickness_m"]
    top = ft + p["underdrain_height_m"]
    y_inner = p["channel_width_m"] / 2
    shells = []
    for x0, x1 in block_columns(p, ri):
        if math.sqrt(ri * ri - max(x0 * x0, x1 * x1)) <= y_inner + p["slot_width_m"]:
            continue
        for side in (1, -1):
            shells.append(drain_block(x0, x1, y_inner, ri, ft, top, side))
    return shells


def distributor(p, ri):
    r_col = p["column_dn_mm"] / 2000.0
    axis = arm_axis_z(p)
    seg = p["segments"] // 2
    shells = [pu.cylinder((0.0, 0.0, p["floor_thickness_m"]),
                          (0.0, 0.0, axis + p["column_rise_m"]), r_col, seg)]
    count = pu.require_count(p, "arm_count")
    for k in range(count):
        a = 2 * math.pi * k / count
        c, s = math.cos(a), math.sin(a)
        tip = ri - p["arm_tip_gap_m"]
        shells.append(pu.cylinder((r_col * c, r_col * s, axis), (tip * c, tip * s, axis),
                                  p["arm_dn_mm"] / 2000.0, seg))
    return shells


def vent_well_azimuths(count):
    """Where each ventilation well stands, in degrees from +X: the ends of the central channel
    first (OS.090 5.5.4.10, p. 52), then the rest spread over the north and south halves of the
    periphery, which no source places."""
    ends = [0.0, 180.0][:count]
    rest = count - len(ends)
    north = (rest + 1) // 2
    south = rest - north
    return (ends
            + [180.0 * (k + 1) / (north + 1) for k in range(north)]
            + [-180.0 * (k + 1) / (south + 1) for k in range(south)])


def vent_well(p, ro, top, azimuth_deg):
    """A hollow square shaft against the outer face of the wall, from the slab underside to the
    wall top, turned to its azimuth."""
    size, wall = p["vent_well_size_m"], p["vent_well_wall_m"]
    centre = ro + wall + size / 2
    walls = pu.rect_walls(size, size, wall, 0.0, top)
    a = math.radians(azimuth_deg)
    c, s = math.cos(a), math.sin(a)
    turned = []
    for verts, faces in walls:
        moved = [((x + centre) * c - y * s, (x + centre) * s + y * c, z) for x, y, z in verts]
        turned.append((moved, faces))
    return turned


def vent_wells(p, unit, ro, top):
    count = p["vent_well_count"]
    if count is None:
        undeclared_by_design("pozos_ventilacion")
        return
    shells = [s for a in vent_well_azimuths(int(count)) for s in vent_well(p, ro, top, a)]
    unit.part("pozos_ventilacion", shells, p["vent_well_material"])


def build(p):
    ri_design = p["inner_diameter_m"] / 2
    ri = apothem(p)
    t, ft = p["wall_thickness_m"], p["floor_thickness_m"]
    ro = ri_design + t
    top = ft + p["height_m"]
    seg = p["segments"]
    r_col = p["column_dn_mm"] / 2000.0
    bed_bottom = ft + p["underdrain_height_m"]
    hand_top = bed_bottom + p["hand_placed_depth_m"]
    bed_top = bed_bottom + p["bed_depth_m"]

    def ring(z0, z1):
        return pu.loft([(r_col, z0), (ri_design, z0), (ri_design, z1), (r_col, z1)], seg)

    unit = pu.Unit(FAMILY, p["subtype"], ft, {
        "redes_diametro_interior_m": p["inner_diameter_m"],
        "redes_altura_m": p["height_m"],
        "redes_espesor_m": t,
    })
    unit.part("losa_fondo", [pu.loft([(0.0, 0.0), (ro, 0.0), (ro, ft), (0.0, ft)], seg)],
              p["body_material"])
    unit.part("muros", [pu.loft([(ri_design, ft), (ro, ft), (ro, top), (ri_design, top)], seg)],
              p["body_material"])
    unit.part("falso_fondo", false_floor(p, ri), p["underdrain_material"])
    unit.part("medio_a_mano", [ring(bed_bottom, hand_top)], p["media_material"])
    unit.part("medio_filtrante", [ring(hand_top, bed_top)], p["media_material"])
    unit.part("distribuidor", distributor(p, ri), p["distributor_material"], 1)
    vent_wells(p, unit, ro, top)
    unit.connections(p["connections"], lambda a: pu.circle_exit(a, ro))
    unit.link(
        "Baked by tools/blender/build_plant_trickling_filter.py "
        "(docs/familias/fichas/saneamiento.filtro_percolador.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
