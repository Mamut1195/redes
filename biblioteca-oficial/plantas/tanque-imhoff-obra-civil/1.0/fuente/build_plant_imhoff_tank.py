"""Bake an Imhoff tank (saneamiento.sedimentador / imhoff) to .glb (F20-07b).

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_plant_imhoff_tank.py -- params.json

Data (from the project): interior length, width and height (altura_util, from the bottom of the
sludge hopper, the declared cota_fondo, to the top of the walls), water depth (tirante), sludge
pipe DN (diametro_purga), wall thickness and material, and the slope of the settler bottom and
of the hopper, the slot and the overlap when the design gives them. Shape (fixed by the
contract, for approval): one settler along the tank with vertical walls and a V bottom whose
sides end in a slot, one side running past the other so the gas does not rise into the settler
(OS.090 5.4.2.2); the scum and gas zone on both sides of it; the digester below, ending in an
inverted truncated pyramid (OS.090 5.4.2.3); a sludge pipe that takes the sludge 0.15 m over the
bottom (OS.090 5.4.2.5) and rises through the scum zone. The tank is open: no source read gives
a cover. Frame and anchors: see plant_units.py.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plant_units as pu  # noqa: E402
from redes_bake import run  # noqa: E402

FAMILY = "saneamiento.sedimentador"
SUBTYPE = "imhoff"


class Section:
    """The cross-section of the settler (Y across the tank, Z up): its sloped sides follow
    z = z_v - (distance from the vertical wall) * tan(angle), the right one ends at y_right and
    the left one runs on under it to y_left, leaving the slot between their lips."""

    def __init__(self, p):
        angle = math.radians(p["settler_side_angle_deg"])
        self.slope = math.tan(angle)
        # The plates keep their thickness across the slope, so it is taller measured vertically.
        self.plate = p["settler_wall_thickness_m"] / math.cos(angle)
        self.half_inner = p["width_m"] / 2 - p["scum_gap_m"] - p["settler_wall_thickness_m"]
        self.z_v = p["floor_thickness_m"] + p["water_depth_m"] - p["settler_wall_depth_m"]
        self.y_right = (p["slot_m"] + self.plate) / (2 * self.slope)
        self.y_left = self.y_right + p["overlap_m"]

    def left_z(self, y):
        return self.z_v - (y + self.half_inner) * self.slope

    def right_z(self, y):
        return self.z_v - (self.half_inner - y) * self.slope

    def lowest(self):
        return self.left_z(self.y_left) - self.plate


def hopper_rise(p):
    run_m = (p["width_m"] - p["hopper_bottom_m"]) / 2
    return run_m * math.tan(math.radians(p["hopper_wall_angle_deg"]))


def validate(p):
    pu.require_positive(p, [
        "length_m", "width_m", "height_m", "water_depth_m", "sludge_dn_mm", "wall_thickness_m",
        "settler_side_angle_deg", "slot_m", "overlap_m", "hopper_wall_angle_deg",
        "floor_thickness_m", "hopper_bottom_m", "scum_gap_m", "settler_wall_thickness_m",
        "settler_wall_depth_m", "sludge_intake_rise_m", "sludge_pipe_rise_m",
    ])
    for name in ("settler_side_angle_deg", "hopper_wall_angle_deg"):
        if p[name] >= 90:
            sys.exit(f"{name} must be below 90")
    if p["water_depth_m"] >= p["height_m"]:
        sys.exit("water_depth_m must be below the wall top (height_m)")
    if p["hopper_bottom_m"] >= p["width_m"]:
        sys.exit("hopper_bottom_m must be narrower than width_m")
    if p["length_m"] <= p["width_m"] - p["hopper_bottom_m"]:
        sys.exit("length_m is too short for a hopper with the same slope on its four walls")
    if p["settler_wall_depth_m"] >= p["water_depth_m"]:
        sys.exit("settler_wall_depth_m must be smaller than water_depth_m")
    s = Section(p)
    if s.half_inner <= 0:
        sys.exit("width_m leaves no room for the settler between the scum zones (scum_gap_m)")
    if s.y_left >= s.half_inner:
        sys.exit("the slot and the overlap (slot_m, overlap_m) do not fit in the settler width")
    if s.lowest() <= p["floor_thickness_m"] + hopper_rise(p):
        sys.exit("the settler bottom must stay above the hopper (height_m, the angles)")
    pu.require_connections(p)


def settler(p, hx):
    """The settler walls, extruded along the tank: two vertical walls and the two sloped sides."""
    s, tw = Section(p), p["settler_wall_thickness_m"]
    top = p["floor_thickness_m"] + p["height_m"]
    b = s.half_inner
    left = [
        (-b - tw, s.z_v),
        (-b - tw, s.left_z(-b - tw) - s.plate),
        (s.y_left, s.left_z(s.y_left) - s.plate),
        (s.y_left, s.left_z(s.y_left)),
        (-b, s.z_v),
    ]
    right = [
        (b, s.z_v),
        (s.y_right, s.right_z(s.y_right)),
        (s.y_right, s.right_z(s.y_right) - s.plate),
        (b + tw, s.right_z(b + tw) - s.plate),
        (b + tw, s.z_v),
    ]
    return [
        pu.box(-hx, hx, -b - tw, -b, s.z_v, top),
        pu.box(-hx, hx, b, b + tw, s.z_v, top),
        pu.prism_yz(left, -hx, hx),
        pu.prism_yz(right, -hx, hx),
    ]


def hopper(p, hx, hy):
    """The floor slab and the sludge hopper as one block: its cavity is the inverted truncated
    pyramid whose sides keep the same slope on all four walls."""
    t, ft = p["wall_thickness_m"], p["floor_thickness_m"]
    inset = (p["width_m"] - p["hopper_bottom_m"]) / 2
    z_top = ft + hopper_rise(p)
    block = pu.hopper_block(
        pu.rect(-hx - t, hx + t, -hy - t, hy + t),
        pu.rect(-hx, hx, -hy, hy),
        pu.rect(-hx + inset, hx - inset, -hy + inset, hy - inset),
        z_top,
        ft,
        0.0,
    )
    return block, z_top


def sludge_pipe(p, hy):
    """From the hopper bottom along its slope to the scum zone, then up past the wall top."""
    r = p["sludge_dn_mm"] / 2000.0
    ft, rise = p["floor_thickness_m"], p["sludge_intake_rise_m"] + r
    y_up = -(hy - p["scum_gap_m"] / 2)
    slope = math.tan(math.radians(p["hopper_wall_angle_deg"]))
    z_bend = ft + (-y_up - p["hopper_bottom_m"] / 2) * slope + rise
    z_end = ft + p["height_m"] + p["sludge_pipe_rise_m"]
    return [
        pu.cylinder((0.0, 0.0, ft + rise), (0.0, y_up, z_bend), r, p["segments"]),
        pu.cylinder((0.0, y_up, z_bend), (0.0, y_up, z_end), r, p["segments"]),
    ]


def build(p):
    hx, hy = p["length_m"] / 2, p["width_m"] / 2
    t, ft = p["wall_thickness_m"], p["floor_thickness_m"]
    block, walls_from = hopper(p, hx, hy)

    unit = pu.Unit(FAMILY, SUBTYPE, ft, {
        "redes_largo_m": p["length_m"],
        "redes_ancho_m": p["width_m"],
        "redes_altura_m": p["height_m"],
        "redes_espesor_m": t,
    })
    unit.part("tolva", [block], p["body_material"])
    unit.part("muros", pu.rect_walls(p["length_m"], p["width_m"], t, walls_from, ft + p["height_m"]),
              p["body_material"])
    unit.part("sedimentador", settler(p, hx), p["body_material"])
    unit.part("purga_lodos", sludge_pipe(p, hy), p["pipe_material"], 1)
    unit.connections(p["connections"], lambda a: pu.rect_exit(a, hx + t, hy + t))
    unit.link(
        "Baked by tools/blender/build_plant_imhoff_tank.py "
        "(docs/familias/fichas/saneamiento.sedimentador.md).\n"
        "Every part is explicit geometry: edit the parameters and bake again.\n"
    )


run(__file__, validate, build)
