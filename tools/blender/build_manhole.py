"""Bake a parametric inspection manhole to .glb with Blender running headless.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_manhole.py -- params.json

params.json is one parameter set or {"jobs": [...]}; the names are listed in
build_manhole.receta.json (docs/17, sections F17-02 and F17-03). The measures and their sources
are in docs/familias/fichas/saneamiento.pozo.inspeccion.md.

Frame of the piece: Z up, metres, origin at the centre of the underside of the base slab. The
invert (top of the slab, bottom of the outlet channel) is at z = base_thickness_m and the rim at
z = base_thickness_m + depth_m. The empty "solera" marks the invert, so the viewer can sit the
piece on the invert elevation of the object (docs/17, section F17-03).

The body follows the construction system the design declares (D20, F20-02): cast in place, one
barrel and one cone; precast, a base, rings, a cone and an adjusting ring, each its own component
of the breakdown (D24). Without the datum the body is drawn in one piece, as cast in place, and
the rings are listed `—` with why: the system is never guessed. Every part is an explicit vertex
and face list; the cover is a Geometry Nodes modifier driven by group inputs, editable in the
review .blend. The bedding under the slab is not drawn (D4).
"""

import math
import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from redes_bake import run, undeclared_by_design  # noqa: E402

FAMILY = "saneamiento.pozo"
SUBTYPE = "inspeccion"
INVERT_ANCHOR = "solera"
CONE_TYPES = {"excentrico", "concentrico"}
CAST_IN_PLACE = "fundido"
PRECAST = "prefabricado"
CONSTRUCTION_SYSTEMS = {None, CAST_IN_PLACE, PRECAST}
# The recipe's shape for a precast base the design does not size: whatever whole rings leave.
BASE_FROM_WHOLE_RINGS = "resto_de_anillos_enteros"
# Display name of a part whose material the design does not give (D22: it is a product fact).
NO_MATERIAL = "sin_dato"

# Display colour of each named material: the viewer reads baseColorFactor, the names stay the
# data (docs/17, section 5). An unknown material keeps a neutral grey instead of failing.
MATERIAL_COLOURS = {
    "hormigon": (0.66, 0.63, 0.57),
    "hormigon_armado": (0.62, 0.60, 0.55),
    "fundicion": (0.24, 0.25, 0.28),
    "hierro": (0.42, 0.45, 0.52),
    "polipropileno": (0.86, 0.47, 0.13),
    "acero": (0.55, 0.57, 0.60),
}
NEUTRAL_GREY = (0.6, 0.6, 0.6)

POSITIVE = [
    "inner_diameter_m",
    "depth_m",
    "wall_thickness_m",
    "cover_diameter_mm",
    "base_thickness_m",
    "cone_min_depth_m",
    "cast_cone_height_m",
    "precast_cone_height_m",
    "precast_ring_height_m",
    "adjusting_ring_height_m",
    "top_slab_thickness_m",
    "frame_height_m",
    "frame_width_m",
    "frame_seat_m",
    "cover_thickness_m",
    "cover_clearance_m",
    "channel_depth_ratio",
    "step_spacing_m",
    "step_width_m",
    "step_projection_m",
    "step_bar_m",
]


def validate(p):
    for name in POSITIVE:
        if not p[name] > 0:
            sys.exit(f"{name} must be positive")
    for name in ["base_projection_m", "bench_slope", "step_first_height_m",
                 "step_top_clearance_m", "step_embed_m", "top_slab_projection_m"]:
        if p[name] < 0:
            sys.exit(f"{name} cannot be negative")
    if p["construction_system"] not in CONSTRUCTION_SYSTEMS:
        sys.exit(f"construction_system must be one of {sorted(s for s in CONSTRUCTION_SYSTEMS if s)}")
    if p["cone_type"] not in CONE_TYPES:
        sys.exit(f"cone_type must be one of {sorted(CONE_TYPES)}")
    if p["channel_depth_ratio"] > 1:
        sys.exit("channel_depth_ratio cannot exceed 1")
    base = p["precast_base_height_m"]
    if base != BASE_FROM_WHOLE_RINGS and not (isinstance(base, (int, float)) and base > 0):
        sys.exit(f"precast_base_height_m must be positive or {BASE_FROM_WHOLE_RINGS}")
    opening = cover_radius(p) + p["cover_clearance_m"]
    if 2 * opening >= p["inner_diameter_m"]:
        sys.exit("cover_diameter_mm leaves no room inside inner_diameter_m")
    if p["connection_seal"] is not None and not isinstance(p["connection_seal"], str):
        sys.exit("connection_seal must be the joint the design declares, or null")
    if p["seal_thickness_m"] <= 0:
        sys.exit("seal_thickness_m must be positive")
    if p["frame_seat_m"] >= opening:
        sys.exit("frame_seat_m must be smaller than the opening radius")
    if p["cover_thickness_m"] >= p["frame_height_m"]:
        sys.exit("cover_thickness_m must be smaller than frame_height_m")
    if p["frame_height_m"] >= p["top_slab_thickness_m"]:
        sys.exit("frame_height_m must be smaller than top_slab_thickness_m")
    if p["depth_m"] <= p["top_slab_thickness_m"] + 0.1:
        sys.exit("depth_m is too small for the top slab")
    for c in p["connections"]:
        for key in ("name", "azimuth_deg", "invert_rise_m"):
            if key not in c:
                sys.exit(f"connection without {key}: {c}")


def cover_radius(p):
    return p["cover_diameter_mm"] / 2000.0


def layout(p):
    """Elevations and radii every part shares, derived from the parameters only."""
    ri = p["inner_diameter_m"] / 2
    t = p["wall_thickness_m"]
    rt = cover_radius(p) + p["cover_clearance_m"]
    invert = p["base_thickness_m"]
    rim = invert + p["depth_m"]
    slab_bottom = rim - p["top_slab_thickness_m"]
    precast = p["construction_system"] == PRECAST
    adjusting = p["adjusting_ring_height_m"] if precast else 0.0
    cone_height = p["precast_cone_height_m"] if precast else p["cast_cone_height_m"]
    cone_top = slab_bottom - adjusting
    cone_start = cone_top - cone_height
    # A cone is built only in a manhole deeper than cone_min_depth_m (ESSMAR §5.4.5) and when it
    # fits over the invert; otherwise the top slab closes the barrel.
    has_cone = p["depth_m"] > p["cone_min_depth_m"] and cone_start > invert
    eccentric = p["cone_type"] == "excentrico"
    if has_cone:
        offset = ri - rt if eccentric else 0.0
        barrel_top = cone_start
    else:
        # Kept off the barrel wall so the rim of the hole never meets the inner face.
        offset = max(0.0, ri - rt - t) if eccentric else 0.0
        barrel_top = slab_bottom
        cone_top = slab_bottom
    return {
        "ri": ri,
        "rt": rt,
        "t": t,
        "invert": invert,
        "rim": rim,
        "slab_bottom": slab_bottom,
        "cone_top": cone_top,
        "cone_start": cone_start if has_cone else slab_bottom,
        "barrel_top": barrel_top,
        "has_cone": has_cone,
        "precast": precast,
        # The opening sits towards -X, where the wall stays vertical and the rungs go; build()
        # then turns these parts so that side faces the outlet (opening_turn).
        "opening_x": -offset,
    }


# Each component of the breakdown (D24) is its own closed outline of (radius, z, centre x) rings:
# the parts touch but never overlap.


def tube_rings(r_in, r_out, z0, z1, cx=0.0):
    return [(r_in, z0, cx), (r_out, z0, cx), (r_out, z1, cx), (r_in, z1, cx)]


def base_slab_rings(p, g):
    """Bottom slab, as wide as the inner diameter plus base_projection_m on each side."""
    rs = g["ri"] + p["base_projection_m"]
    rs = max(rs, g["ri"] + g["t"])
    return [(0.0, 0.0, 0.0), (rs, 0.0, 0.0), (rs, g["invert"], 0.0), (0.0, g["invert"], 0.0)]


def precast_stack(p, g):
    """Heights of the precast base and rings from the invert to the barrel top.

    Rings are precast_ring_height_m tall. The base is the design's altura_base; without it, the
    recipe's unsourced shape: the base takes what whole rings leave, between one and two ring
    heights. A design base that leaves a gap no whole ring fills is refused, never stretched.
    """
    height = g["barrel_top"] - g["invert"]
    ring = p["precast_ring_height_m"]
    base = p["precast_base_height_m"]
    if base == BASE_FROM_WHOLE_RINGS:
        count = max(0, math.floor(height / ring + 1e-9) - 1)
        return height - count * ring, [ring] * count
    rest = height - base
    count = max(0, math.floor(rest / ring + 1e-9))
    if rest < -1e-9 or abs(rest - count * ring) > 1e-6:
        sys.exit(f"precast_base_height_m {base} leaves {rest - count * ring:.3f} m that no whole "
                 f"ring of {ring} m fills")
    return base, [ring] * count


def cone_rings(g):
    ri, rt, t, ox = g["ri"], g["rt"], g["t"], g["opening_x"]
    return [(ri, g["cone_start"], 0.0), (ri + t, g["cone_start"], 0.0),
            (rt + t, g["cone_top"], ox), (rt, g["cone_top"], ox)]


def top_slab_rings(p, g):
    """Top slab with the frame set into it: a ring around the opening over a cone, or a disc
    that closes the barrel of a shallow manhole."""
    rt, ox = g["rt"], g["opening_x"]
    collar = rt + p["frame_width_m"]
    frame_bottom = g["rim"] - p["frame_height_m"]
    # Never narrower than the body (council of 30/11): over a cone it overhangs the barrel by
    # top_slab_projection_m; without a cone it closes the barrel flush.
    outer, outer_x = g["ri"] + g["t"], 0.0
    if g["has_cone"]:
        outer += p["top_slab_projection_m"]
    return [
        (rt, g["slab_bottom"], ox),
        (outer, g["slab_bottom"], outer_x),
        (outer, g["rim"], outer_x),
        (collar, g["rim"], ox),
        (collar, frame_bottom, ox),
        (rt, frame_bottom, ox),
    ]


def frame_rings(p, g):
    """L-shaped ring of the frame: outer collar plus the seat the cover rests on."""
    rt, ox = g["rt"], g["opening_x"]
    seat = rt - p["frame_seat_m"]
    outer = rt + p["frame_width_m"]
    bottom = g["rim"] - p["frame_height_m"]
    seat_top = g["rim"] - p["cover_thickness_m"]
    return [
        (seat, bottom, ox),
        (outer, bottom, ox),
        (outer, g["rim"], ox),
        (rt, g["rim"], ox),
        (rt, seat_top, ox),
        (seat, seat_top, ox),
    ]


def loft(outline, segments):
    """Vertices and outward faces of a closed outline of circles stacked along Z.

    Each ring is (radius, z, centre x); radius 0 is a single point on the axis. Built by hand
    instead of with bmesh.ops.spin + remove_doubles: those emit faces in an order that changes
    between runs, so the .glb was not byte-identical (docs/17, section F17-01).
    """
    verts, rings = [], []
    for r, z, cx in outline:
        if r == 0.0:
            rings.append([len(verts)] * segments)
            verts.append((cx, 0.0, z))
            continue
        rings.append(list(range(len(verts), len(verts) + segments)))
        for k in range(segments):
            angle = 2 * math.pi * k / segments
            verts.append((cx + r * math.cos(angle), r * math.sin(angle), z))
    faces = []
    for i in range(len(outline)):
        a, b = rings[i], rings[(i + 1) % len(outline)]
        for k in range(segments):
            n = (k + 1) % segments
            quad = [a[k], a[n], b[n], b[k]]
            corners = [v for j, v in enumerate(quad) if v != quad[j - 1]]
            if len(corners) >= 3:
                faces.append(corners)
    return verts, faces


def box(x0, x1, y0, y1, z0, z1):
    """Closed axis-aligned box as vertices and outward quads."""
    verts = [(x, y, z) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
    faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ]
    return verts, faces


def merge(shells):
    verts, faces = [], []
    for v, f in shells:
        base = len(verts)
        verts += v
        faces += [[base + i for i in face] for face in f]
    return verts, faces


def inner_wall_x(g, z):
    """X of the inner wall on the -X side at height z: where the rungs are anchored."""
    if not g["has_cone"] or z <= g["cone_start"]:
        return -g["ri"]
    s = (z - g["cone_start"]) / (g["cone_top"] - g["cone_start"])
    radius = g["ri"] + (g["rt"] - g["ri"]) * s
    return g["opening_x"] * s - radius


def bench_top(p, g):
    """Top of the bench at the channel edge: channel_depth_ratio times the outlet DN over the
    outlet invert, or the invert when there is no outlet DN (and so no bench)."""
    out = next((c for c in outlets(p) if c.get("dn_mm")), None)
    if out is None or out["dn_mm"] / 1000.0 >= 2 * g["ri"]:
        return None
    return g["invert"] + out["invert_rise_m"] + p["channel_depth_ratio"] * out["dn_mm"] / 1000.0


def rung_heights(p, g):
    """From step_first_height_m over the channel (the bench top, ESSMAR §5.4.4) every
    step_spacing_m up to step_top_clearance_m under the cone top."""
    floor = bench_top(p, g)
    z = (g["invert"] if floor is None else floor) + p["step_first_height_m"]
    top = g["cone_top"] - p["step_top_clearance_m"]
    heights = []
    while z <= top + 1e-9:
        heights.append(round(z, 6))
        z += p["step_spacing_m"]
    return heights


def rung_shells(p, g):
    """U-shaped rungs: a tread parallel to the wall and two legs set into it."""
    s = p["step_bar_m"] / 2
    w = p["step_width_m"] / 2
    shells = []
    for z in rung_heights(p, g):
        wall = inner_wall_x(g, z)
        tread = wall + p["step_projection_m"]
        shells.append(box(tread - s, tread + s, -w, w, z - s, z + s))
        for y in (-w, w):
            shells.append(box(wall - p["step_embed_m"], tread - s, y - s, y + s, z - s, z + s))
    return shells


def outlets(p):
    return sorted((c for c in p["connections"] if c["name"].startswith("salida")),
                  key=lambda c: c["name"])


def opening_turn(p):
    """Turn about Z (radians) that takes the opening from -X to the first outlet.

    The body, frame, cover and rungs are built with the opening towards -X; turning them puts
    the vertical wall and the rungs over the outlet. Without an outlet they stay at -X.
    """
    out = outlets(p)
    if not out:
        return 0.0
    return math.radians(out[0]["azimuth_deg"]) - math.pi


def channels(p, g):
    """One channel per pipe with a DN: (start xy, end xy, start z, end z, radius).

    The outlet channel runs from the centre to the wall at the outlet invert; each inlet channel
    runs from its pipe at the wall down to the centre, where it meets the outlet.
    """
    with_dn = [c for c in outlets(p) if c.get("dn_mm")]
    if not with_dn:
        return [], None
    out = with_dn[0]
    ri = g["ri"]
    out_z = g["invert"] + out["invert_rise_m"]
    found = []
    for c in sorted(p["connections"], key=lambda c: c["name"]):
        if not c.get("dn_mm"):
            continue
        a = math.radians(c["azimuth_deg"])
        wall = (ri * math.cos(a), ri * math.sin(a))
        z = g["invert"] + c["invert_rise_m"]
        if c is out:
            found.append(((0.0, 0.0), wall, out_z, z, c["dn_mm"] / 2000.0))
        else:
            found.append((wall, (0.0, 0.0), z, out_z, c["dn_mm"] / 2000.0))
    return found, out


def distance_along(point, start, end):
    """Distance from a point to a segment in plan and where along it (0..1) the closest is."""
    dx, dy = end[0] - start[0], end[1] - start[1]
    length2 = dx * dx + dy * dy
    s = 0.0
    if length2 > 0:
        s = ((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / length2
        s = min(1.0, max(0.0, s))
    cx, cy = start[0] + s * dx, start[1] + s * dy
    return math.hypot(point[0] - cx, point[1] - cy), s


# The channel sides rise to the bench over this width instead of in a vertical step: a height
# field sampled on a polar grid turns a step into saw teeth (first F20-02 render).
CHANNEL_SIDE_WIDTH_M = 0.03


def floor_height(p, g, chans, top, point):
    """Top of the bench at a point: the bench sloping up from the nearest channel edge, cut by
    every semicircular channel whose bottom passes below it (ESSMAR §5.4.2)."""
    nearest_edge = math.inf
    groove = math.inf
    for start, end, z0, z1, radius in chans:
        d, s = distance_along(point, start, end)
        nearest_edge = min(nearest_edge, d - radius - CHANNEL_SIDE_WIDTH_M)
        axis = z0 + (z1 - z0) * s + radius
        if d < radius:
            groove = min(groove, axis - math.sqrt(radius * radius - d * d))
        elif d < radius + CHANNEL_SIDE_WIDTH_M:
            rise = (d - radius) / CHANNEL_SIDE_WIDTH_M
            groove = min(groove, axis + (top - axis) * rise)
    bench = top + p["bench_slope"] * max(0.0, nearest_edge)
    return max(g["invert"], min(bench, groove))


def bench_shell(p, g):
    """Bench with its channels as one closed solid: a height field over the inner disc.

    The bench stands channel_depth_ratio times the outlet DN over the outlet invert, so each
    channel is a half pipe whose sides rise to that height (3/4 D in ESSMAR §5.4.2) over
    CHANNEL_SIDE_WIDTH_M. The floor is sampled on a polar grid, finer around than outwards.
    Without an outlet DN there is no channel to draw, so there is no bench.
    """
    top = bench_top(p, g)
    if top is None:
        return None
    chans, _ = channels(p, g)
    ri = g["ri"]
    around = 2 * p["segments"]
    # Channels run along radii, so the floor needs fine steps around and coarser ones outwards.
    rings = max(8, round(ri / 0.04))
    verts = [(0.0, 0.0, floor_height(p, g, chans, top, (0.0, 0.0)))]
    ring_ids = []
    for i in range(1, rings + 1):
        r = ri * i / rings
        ids = []
        for k in range(around):
            a = 2 * math.pi * k / around
            x, y = r * math.cos(a), r * math.sin(a)
            ids.append(len(verts))
            verts.append((x, y, floor_height(p, g, chans, top, (x, y))))
        ring_ids.append(ids)
    bottom_centre = len(verts)
    verts.append((0.0, 0.0, g["invert"]))
    bottom = []
    for k in range(around):
        a = 2 * math.pi * k / around
        bottom.append(len(verts))
        verts.append((ri * math.cos(a), ri * math.sin(a), g["invert"]))
    faces = []
    for k in range(around):
        n = (k + 1) % around
        faces.append([0, ring_ids[0][k], ring_ids[0][n]])
        for inner, outer in zip(ring_ids, ring_ids[1:]):
            faces.append([inner[k], outer[k], outer[n]])
            faces.append([inner[k], outer[n], inner[n]])
        top = ring_ids[-1]
        faces.append([bottom[k], bottom[n], top[n]])
        faces.append([bottom[k], top[n], top[k]])
        faces.append([bottom_centre, bottom[n], bottom[k]])
    return verts, faces


def material(name):
    mat = bpy.data.materials.new(name)
    colour = MATERIAL_COLOURS.get(name, NEUTRAL_GREY)
    mat.diffuse_color = (*colour, 1.0)
    principled = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
    if principled is not None:
        principled.inputs["Base Color"].default_value = (*colour, 1.0)
    return mat


def mesh_object(name, shells, mat):
    verts, faces = merge(shells)
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    mesh.materials.append(mat)
    return bpy.data.objects.new(f"{FAMILY.replace('.', '_')}__{SUBTYPE}__{name}", mesh)


def cover_node_tree(mat):
    tree = bpy.data.node_groups.new("manhole_cover", "GeometryNodeTree")
    for name, kind in [
        ("Radius", "NodeSocketFloat"),
        ("Thickness", "NodeSocketFloat"),
        ("Elevation", "NodeSocketFloat"),
        ("Offset X", "NodeSocketFloat"),
        ("Segments", "NodeSocketInt"),
    ]:
        tree.interface.new_socket(name, in_out="INPUT", socket_type=kind)
    tree.interface.new_socket("Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")

    nodes, links = tree.nodes, tree.links
    group_in = nodes.new("NodeGroupInput")
    group_out = nodes.new("NodeGroupOutput")
    cylinder = nodes.new("GeometryNodeMeshCylinder")
    half = nodes.new("ShaderNodeMath")
    half.operation = "MULTIPLY"
    half.inputs[1].default_value = 0.5
    lift = nodes.new("ShaderNodeMath")
    lift.operation = "SUBTRACT"
    offset = nodes.new("ShaderNodeCombineXYZ")
    move = nodes.new("GeometryNodeTransform")
    triangulate = nodes.new("GeometryNodeTriangulate")

    links.new(group_in.outputs["Radius"], cylinder.inputs["Radius"])
    links.new(group_in.outputs["Thickness"], cylinder.inputs["Depth"])
    links.new(group_in.outputs["Segments"], cylinder.inputs["Vertices"])
    # Mesh Cylinder is centred on its origin; "Elevation" is the top face, flush with the rim.
    links.new(group_in.outputs["Thickness"], half.inputs[0])
    links.new(group_in.outputs["Elevation"], lift.inputs[0])
    links.new(half.outputs[0], lift.inputs[1])
    links.new(lift.outputs[0], offset.inputs["Z"])
    links.new(group_in.outputs["Offset X"], offset.inputs["X"])
    links.new(cylinder.outputs["Mesh"], move.inputs["Geometry"])
    links.new(offset.outputs[0], move.inputs["Translation"])
    links.new(move.outputs["Geometry"], triangulate.inputs["Mesh"])
    # Generated faces carry no material unless the tree sets one.
    set_material = nodes.new("GeometryNodeSetMaterial")
    set_material.inputs["Material"].default_value = mat
    links.new(triangulate.outputs["Mesh"], set_material.inputs["Geometry"])
    links.new(set_material.outputs["Geometry"], group_out.inputs["Geometry"])
    return tree


def cover_object(p, g, mat):
    mesh = bpy.data.meshes.new("tapa")
    obj = bpy.data.objects.new(f"{FAMILY.replace('.', '_')}__{SUBTYPE}__tapa", mesh)
    modifier = obj.modifiers.new("cover", "NODES")
    tree = cover_node_tree(mat)
    modifier.node_group = tree
    inputs = {
        "Radius": cover_radius(p),
        "Thickness": p["cover_thickness_m"],
        "Elevation": g["rim"],
        "Offset X": g["opening_x"],
        "Segments": p["segments"],
    }
    for item in tree.interface.items_tree:
        if item.item_type == "SOCKET" and item.in_out == "INPUT":
            modifier[item.identifier] = inputs[item.name]
    return obj


def anchor(name, location, props):
    empty = bpy.data.objects.new(name, None)
    empty.location = location
    for key, value in props.items():
        empty[key] = value
    return empty


def connection_anchors(p, g):
    """One empty per pipe that reaches the manhole, on the outer face of the barrel.

    Its height is the pipe invert at the manhole, taken from the project (invert_rise_m above
    the manhole invert); a pipe without that datum has no entry here (the CLI reports it).
    """
    r = g["ri"] + g["t"]
    out = []
    for c in sorted(p["connections"], key=lambda c: c["name"]):
        a = math.radians(c["azimuth_deg"])
        props = {
            "redes_tramo": c["name"].split("__", 1)[-1],
            "redes_azimut_deg": c["azimuth_deg"],
            "redes_sobre_solera_m": c["invert_rise_m"],
            "redes_eje": [round(math.cos(a), 6), round(math.sin(a), 6), 0.0],
        }
        if c.get("dn_mm"):
            props["redes_dn_mm"] = c["dn_mm"]
        location = (r * math.cos(a), r * math.sin(a), g["invert"] + c["invert_rise_m"])
        out.append(anchor(c["name"], location, props))
    return out


def radial_collar(g, c, thickness, segments):
    """A collar around one pipe through the barrel wall: a tube along the pipe's azimuth from the
    inner to the outer face, hugging the pipe (its DN, the only size the plan gives)."""
    a = math.radians(c["azimuth_deg"])
    u, v = (math.cos(a), math.sin(a), 0.0), (-math.sin(a), math.cos(a), 0.0)
    r_in = c["dn_mm"] / 2000.0
    r_out = r_in + thickness
    zc = g["invert"] + c["invert_rise_m"] + r_in
    verts = []
    outline = [(r_in, g["ri"]), (r_out, g["ri"]), (r_out, g["ri"] + g["t"]), (r_in, g["ri"] + g["t"])]
    for r, s in outline:
        for k in range(segments):
            angle = 2 * math.pi * k / segments
            cy, cz = r * math.cos(angle), r * math.sin(angle)
            verts.append((s * u[0] + cy * v[0], s * u[1] + cy * v[1], zc + cz))
    faces = []
    for i in range(len(outline)):
        b0, b1 = i * segments, ((i + 1) % len(outline)) * segments
        for k in range(segments):
            n = (k + 1) % segments
            faces.append([b0 + k, b1 + k, b1 + n, b0 + n])
    return verts, faces


def connection_collars(p, g):
    """The pipe-to-manhole joint the design declares (F20-03): one collar per pipe with a DN.
    Without the datum nothing is drawn nor counted: the joint is never guessed."""
    if not p["connection_seal"]:
        return []
    return [radial_collar(g, c, p["seal_thickness_m"], p["segments"] // 2)
            for c in sorted(p["connections"], key=lambda c: c["name"]) if c.get("dn_mm")]


def counted(obj, pieces):
    """How many units the object stands for in the breakdown (the rungs drawn as one mesh)."""
    obj["redes_piezas"] = pieces
    return obj


def classed(obj, cover_class):
    """The cover's load class goes to the breakdown when the design gives it."""
    if cover_class:
        obj["redes_clase"] = cover_class
    return obj


def body_parts(p, g, mat):
    """(part, object) of the body: the system the design declares, or one piece without it."""
    seg = p["segments"]
    ri, t, invert = g["ri"], g["t"], g["invert"]
    parts = [("losa_fondo", mesh_object("losa_fondo", [loft(base_slab_rings(p, g), seg)], mat))]
    if g["precast"]:
        base, rings = precast_stack(p, g)
        parts.append(("base_prefabricada", counted(mesh_object(
            "base_prefabricada", [loft(tube_rings(ri, ri + t, invert, invert + base), seg)], mat),
            1)))
        z = invert + base
        for i, height in enumerate(rings, start=1):
            parts.append(("anillos", counted(mesh_object(
                f"anillo_{i}", [loft(tube_rings(ri, ri + t, z, z + height), seg)], mat), 1)))
            z += height
        if g["has_cone"]:
            parts.append(("cono_prefabricado", counted(
                mesh_object("cono_prefabricado", [loft(cone_rings(g), seg)], mat), 1)))
            rt, ox = g["rt"], g["opening_x"]
            parts.append(("ajuste", counted(mesh_object("ajuste", [loft(
                tube_rings(rt, rt + t, g["cone_top"], g["slab_bottom"], ox), seg)], mat), 1)))
    else:
        if p["construction_system"] is None:
            undeclared_by_design("anillos")
        parts.append(("cuerpo", mesh_object(
            "cuerpo", [loft(tube_rings(ri, ri + t, invert, g["barrel_top"]), seg)], mat)))
        if g["has_cone"]:
            parts.append(("cono", mesh_object("cono", [loft(cone_rings(g), seg)], mat)))
    parts.append(("losa_superior", mesh_object(
        "losa_superior", [loft(top_slab_rings(p, g), seg)], mat)))
    return parts


def build(p):
    g = layout(p)
    body_mat = material(p["body_material"])
    cover_mat = material(p["cover_material"])
    step_mat = material(p["step_material"] or NO_MATERIAL)
    seg = p["segments"]
    parts = [(part, obj, p["body_material"]) for part, obj in body_parts(p, g, body_mat)]
    frame = mesh_object("marco", [loft(frame_rings(p, g), seg)], cover_mat)
    parts.append(("marco", classed(counted(frame, 1), p["cover_class"]), p["cover_material"]))
    cover = classed(counted(cover_object(p, g, cover_mat), 1), p["cover_class"])
    parts.append(("tapa", cover, p["cover_material"]))
    rungs = rung_shells(p, g)
    if rungs:
        step_count = len(rung_heights(p, g))
        parts.append(("escalones", counted(mesh_object("escalones", rungs, step_mat), step_count),
                      p["step_material"]))
    collars = connection_collars(p, g)
    if collars:
        seal = material(p["connection_seal"])
        parts.append(("junta_conexion", counted(mesh_object("junta_conexion", collars, seal),
                                                len(collars)), p["connection_seal"]))
    bench = bench_shell(p, g)
    if bench:
        parts.append(("banqueta", mesh_object("banqueta", [bench], body_mat), p["body_material"]))

    root = bpy.data.objects.new(
        f"{FAMILY.replace('.', '_')}__{SUBTYPE}__DI{round(p['inner_diameter_m'] * 1000)}", None
    )
    scene = bpy.context.scene
    scene.collection.objects.link(root)
    turn = opening_turn(p)
    for part, obj, mat_name in parts:
        tag(obj, p, part, mat_name)
        # The bench, the collars and the anchors are already laid along the pipes' azimuths.
        if part not in ("banqueta", "junta_conexion"):
            obj.rotation_euler = (0.0, 0.0, turn)
        obj.parent = root
        scene.collection.objects.link(obj)
    invert = anchor(INVERT_ANCHOR, (0.0, 0.0, g["invert"]), {"redes_parte": "solera"})
    for empty in [invert] + connection_anchors(p, g):
        empty.parent = root
        scene.collection.objects.link(empty)


def tag(obj, p, part, mat_name):
    obj["redes_familia"] = FAMILY
    obj["redes_subtipo"] = SUBTYPE
    obj["redes_parte"] = part
    if mat_name:
        obj["redes_material"] = mat_name
    obj["redes_diametro_interior_m"] = p["inner_diameter_m"]
    obj["redes_altura_m"] = p["depth_m"]
    obj["redes_espesor_m"] = p["wall_thickness_m"]


run(__file__, validate, build)
