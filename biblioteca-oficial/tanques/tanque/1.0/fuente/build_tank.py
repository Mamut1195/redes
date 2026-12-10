"""Bake a ground-standing cylindrical reservoir (agua.tanque / apoyado_cilindrico) to .glb.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_tank.py -- params.json

Data (from the project): interior diameter, height from the floor to the top of the roof (the
object's top minus its invert), wall and roof thickness and material, the overflow level. Shape
(fixed by the contract, for approval): the floor slab and the layout of the accessories.

Accessories (F20-08): the exterior ladder, the access hatch, the vent, the overflow and the drain
are drawn, and the level indicator is counted, only when the design declares them
(material_escalera, lado_tapa_acceso, dn_ventilacion, dn_rebose, dn_desague, indicador_nivel).
Without them the breakdown lists each one as `—` with its reason: the app never adds an
accessory the design does not have. Frame and anchors: plant_units.py.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import counted_without_shape, run, undeclared_by_design  # noqa: E402

FAMILY = "agua.tanque"
SUBTYPE = "apoyado_cilindrico"


def validate(p):
    pu.require_positive(p, [
        "inner_diameter_m", "height_m", "wall_thickness_m", "roof_thickness_m",
        "floor_thickness_m", "segments",
    ])
    if p["roof_thickness_m"] >= p["height_m"]:
        sys.exit("roof_thickness_m must be smaller than height_m")
    for name in ["ladder_width_m", "ladder_standoff_m", "ladder_rail_m", "rung_spacing_m",
                 "rung_bar_m", "ladder_above_roof_m", "hatch_curb_height_m",
                 "hatch_curb_wall_m", "hatch_cover_m", "hatch_margin_m", "vent_above_roof_m",
                 "vent_reach_m"]:
        pu.require_positive(p, [name])
    for name in ["hatch_side_mm", "vent_dn_mm", "overflow_dn_mm", "drain_dn_mm"]:
        if p[name] is not None and p[name] <= 0:
            sys.exit(f"{name} must be positive when the design declares it")
    if p["hatch_side_mm"] is not None:
        side = p["hatch_side_mm"] / 1000
        if side + 2 * p["hatch_curb_wall_m"] + p["hatch_margin_m"] >= p["inner_diameter_m"] / 2:
            sys.exit("the access hatch does not fit on the roof")
    pu.require_connections(p)


def disc(radius, z0, z1, segments):
    return pu.loft([(0.0, z0), (radius, z0), (radius, z1), (0.0, z1)], segments)


def turned(shell, azimuth_deg):
    """A shell built along +X, turned to face that azimuth in plan; a round one stays round, so
    the rungs and wall pipes shade smooth like the wall (F24-01)."""
    verts, faces = shell
    a = math.radians(azimuth_deg)
    c, s = math.cos(a), math.sin(a)
    placed = [(x * c - y * s, x * s + y * c, z) for x, y, z in verts]
    if isinstance(shell, pu.RoundShell):
        return pu.RoundShell(placed, faces, shell.ring_edges)
    return placed, faces


class Frame:
    """The levels and radii every accessory is placed from."""

    def __init__(self, p):
        self.r = p["inner_diameter_m"] / 2
        self.outer = self.r + p["wall_thickness_m"]
        self.floor = p["floor_thickness_m"]
        self.top = self.floor + p["height_m"]
        self.eaves = self.top - p["roof_thickness_m"]


def ladder_shells(p, f):
    """Exterior ladder against the wall: two rails from the ground to above the roof and a rung
    every spacing, built along +X and turned to the ladder's azimuth."""
    x0 = f.outer + p["ladder_standoff_m"]
    rail, half = p["ladder_rail_m"], p["ladder_width_m"] / 2
    z_top = f.top + p["ladder_above_roof_m"]
    shells = [
        pu.box(x0, x0 + rail, -half - rail, -half, 0.0, z_top),
        pu.box(x0, x0 + rail, half, half + rail, 0.0, z_top),
    ]
    rungs = rung_heights(p, z_top)
    bar = p["rung_bar_m"] / 2
    for z in rungs:
        shells.append(pu.cylinder((x0 + rail / 2, -half, z), (x0 + rail / 2, half, z), bar, 8))
    return [turned(s, p["accessory_azimuth_deg"]) for s in shells], len(rungs)


def rung_heights(p, z_top):
    spacing = p["rung_spacing_m"]
    count = int(math.floor((z_top - spacing / 2) / spacing))
    return [spacing * (k + 1) for k in range(count)]


def hatch_shells(p, f):
    """Raised curb around the opening and its cover, on the roof by the ladder."""
    side = p["hatch_side_mm"] / 1000
    wall, curb_top = p["hatch_curb_wall_m"], f.top + p["hatch_curb_height_m"]
    centre = f.r - p["hatch_margin_m"] - wall - side / 2
    h = side / 2
    x0, x1, y0, y1 = centre - h, centre + h, -h, h
    curb = [
        pu.box(x0 - wall, x1 + wall, y0 - wall, y0, f.top, curb_top),
        pu.box(x0 - wall, x1 + wall, y1, y1 + wall, f.top, curb_top),
        pu.box(x0 - wall, x0, y0, y1, f.top, curb_top),
        pu.box(x1, x1 + wall, y0, y1, f.top, curb_top),
    ]
    cover = pu.box(x0 - wall, x1 + wall, y0 - wall, y1 + wall, curb_top,
                   curb_top + p["hatch_cover_m"])
    a = p["accessory_azimuth_deg"]
    return [turned(s, a) for s in curb], [turned(cover, a)]


def vent_shells(p, f):
    """Inverted-U vent at the centre of the roof: up, across and down, its mouth facing the roof
    from vent_above_roof_m over it."""
    radius = p["vent_dn_mm"] / 2000
    reach = p["vent_reach_m"]
    mouth = f.top + p["vent_above_roof_m"]
    rise = mouth + reach
    return [
        pu.cylinder((0.0, 0.0, f.eaves), (0.0, 0.0, rise), radius, 16),
        pu.cylinder((-radius, 0.0, rise), (reach + radius, 0.0, rise), radius, 16),
        pu.cylinder((reach, 0.0, rise), (reach, 0.0, mouth), radius, 16),
    ]


def wall_pipe(p, f, dn_mm, rise, azimuth_deg):
    """A pipe through the wall at that height above the floor, out past the wall."""
    radius = dn_mm / 2000
    z = f.floor + max(rise, radius)
    return turned(pu.cylinder((f.r - radius, 0.0, z), (f.outer + pu.STUB_PAST_WALL_M, 0.0, z),
                              radius, 16), azimuth_deg)


def draw_or_say_undeclared(unit, name, shells, material_name, pieces, dn_mm=None):
    if not shells:
        undeclared_by_design(name)
        return
    unit.part(name, shells, material_name, pieces=pieces)
    if dn_mm is not None:
        unit.parts[-1]["redes_dn_mm"] = dn_mm


def build(p):
    f = Frame(p)
    t, ft, seg = p["wall_thickness_m"], p["floor_thickness_m"], p["segments"]
    wall = pu.loft([(f.r, ft), (f.outer, ft), (f.outer, f.eaves), (f.r, f.eaves)], seg)
    unit = pu.Unit(FAMILY, SUBTYPE, ft, {
        "redes_diametro_interior_m": p["inner_diameter_m"],
        "redes_altura_m": p["height_m"],
        "redes_espesor_m": t,
    })
    unit.part("losa_fondo", [disc(f.outer, 0.0, ft, seg)], p["body_material"])
    unit.part("muro", [wall], p["body_material"])
    unit.part("cubierta", [disc(f.outer, f.eaves, f.top, seg)], p["body_material"])

    ladder = ladder_shells(p, f) if p["ladder_material"] else ([], 0)
    draw_or_say_undeclared(unit, "escalera", ladder[0], p["ladder_material"], 1)

    if p["hatch_side_mm"] is not None:
        curb, cover = hatch_shells(p, f)
        unit.part("brocal", curb, p["body_material"])
        unit.part("tapa_acceso", cover, p["hatch_cover_material"], pieces=1)
    else:
        undeclared_by_design("brocal")
        undeclared_by_design("tapa_acceso")

    vent = vent_shells(p, f) if p["vent_dn_mm"] is not None else []
    draw_or_say_undeclared(unit, "ventilacion", vent, p["pipe_material"], 1, p["vent_dn_mm"])

    away = p["accessory_azimuth_deg"] + 180.0
    overflow = ([wall_pipe(p, f, p["overflow_dn_mm"], p["overflow_rise_m"], away)]
                if p["overflow_dn_mm"] is not None else [])
    draw_or_say_undeclared(unit, "rebose", overflow, p["pipe_material"], 1, p["overflow_dn_mm"])
    drain = [wall_pipe(p, f, p["drain_dn_mm"], 0.0, away + p["drain_offset_deg"])] \
        if p["drain_dn_mm"] is not None else []
    draw_or_say_undeclared(unit, "desague", drain, p["pipe_material"], 1, p["drain_dn_mm"])

    if p["level_indicator"]:
        counted_without_shape("indicador_nivel", 1, None)
    else:
        undeclared_by_design("indicador_nivel")

    unit.connections(p["connections"], lambda a: pu.circle_exit(a, f.outer))
    unit.link(
        "Baked by tools/blender/build_tank.py (docs/familias/fichas/agua.tanque.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
