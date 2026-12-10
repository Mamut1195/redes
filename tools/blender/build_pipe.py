"""Bake one commercial pipe segment (bell and spigot, with its joint) to .glb, Blender headless.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_pipe.py -- params.json

params.json is one parameter set or {"jobs": [...]}; the names are listed in
build_pipe.receta.json (docs/familias/F17-04-tuberia.md).

A link is never baked whole: networks reach 20 000 links of any length. One segment is baked per
DN, wall, material and system, and the viewer lays it along the link (full segments plus a cut
one at the end, made by stretching the barrel, which is prismatic along the axis).

Measures come from the catalogue row of the link's network, material, DN and class (D22,
F20-00c): outside diameter, bore or wall, laying length and joint. Without a row, or where the
row declares a value not published, the recipe draws the link's bore and wall and its own shape
tables, and `specification` says so value by value («sin especificación de fabricante»).

Frame of the piece: X along the pipe axis, Z up, metres. The origin is the spigot end on the
axis; the next segment's spigot end sits at x = laying length, inside this segment's socket.
The empties "entrada" (x = 0) and "salida" (x = laying length) mark both ends of the axis.

Parts (each a closed solid of revolution with explicit vertices and faces):
- "cuerpo": barrel from the spigot end (with its chamfer) to where the bell starts. The viewer
  stretches only this part to draw the cut segment at the end of a link.
- "campana": bell (taper and socket, with the gasket groove).
- "cordon": the weld bead of a butt-fused pipe, which has no bell.
- "junta": the ring in the socket groove, only in a joint the catalogue declares elastomeric: a
  cemented socket has neither groove nor ring, and a socket whose joint nobody declared is drawn
  without one (council of 30/11 on F20-03). Its material is a product fact the catalogue does not
  carry yet, so it stays without one.
- "manguito": the coupler over a plain-ended joint: electrofusion sleeve or mechanical coupling
  (F20-03). Its material is the pipe's for electrofusion; a mechanical coupling's is a product
  fact the catalogue does not carry yet, so it stays without one.
- "bridas": a flanged pipe's two flanges, one at each end; bolts and flange gasket are not drawn.
The joint shapes have no source yet (docs/familias/fichas/tuberia.juntas.md): the contract marks
them `sin_fuente` and the viewer shows them amber.
Each part is one row of the segment's breakdown (D24); the viewer and `cantidades` multiply the
segment by the pipes of each link.
"""

import math
import os
import sys
import unicodedata

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from redes_bake import run  # noqa: E402

PIECE = "tuberia"
START_ANCHOR = "entrada"
END_ANCHOR = "salida"
SYSTEMS = {"agua", "saneamiento"}
JOINT_TYPES = {"campana_espiga", "elastomerica", "cementada", "termofusion", "electrofusion",
               "mecanica", "brida"}
# Plain-ended pipes joined by a coupler slid over both ends.
COUPLED_JOINTS = {"electrofusion", "mecanica"}
FLANGED_JOINT = "brida"
# Display name of a part whose material is a product fact the catalogue does not give (D22).
NO_MATERIAL = "sin_dato"
# Joints whose socket holds a ring. "campana_espiga" is the shape's socket whose joint nobody
# declared: it may be cemented (PVC E/C), so it gets no ring.
RING_JOINTS = {"elastomerica"}
OTHER_MATERIAL = "otro"

# Display colours (forma): the viewer reads baseColorFactor. Plastic pipes keep the colour the
# viewer gives each system (blue water, orange sewer), so the network still reads at a glance.
COLOURS = {
    ("agua", "pvc"): (0.34, 0.55, 0.82),
    ("saneamiento", "pvc"): (0.86, 0.47, 0.13),
    ("agua", "pead"): (0.16, 0.20, 0.30),
    ("saneamiento", "pead"): (0.14, 0.14, 0.15),
    ("agua", OTHER_MATERIAL): (0.34, 0.55, 0.82),
    ("saneamiento", OTHER_MATERIAL): (0.78, 0.62, 0.44),
}
MATERIAL_COLOURS = {
    "hormigon": (0.66, 0.63, 0.57),
    "gres": (0.62, 0.36, 0.22),
    "hierro_ductil": (0.24, 0.25, 0.28),
    "fundicion": (0.24, 0.25, 0.28),
    "acero": (0.55, 0.57, 0.60),
    "asbesto_cemento": (0.72, 0.72, 0.70),
}
NEUTRAL_GREY = (0.6, 0.6, 0.6)

POSITIVE = [
    "wall_thickness_m",
    "socket_depth_ratio",
    "socket_depth_min_m",
    "socket_clearance_m",
    "bell_wall_ratio",
    "bell_taper_ratio",
    "spigot_chamfer_ratio",
    "bead_width_ratio",
    "bead_height_ratio",
    "coupler_length_ratio",
    "coupler_wall_ratio",
    "flange_diameter_ratio",
    "flange_thickness_ratio",
]


def material_key(name):
    """Lower case, no accents, words joined by "_": "Hierro dúctil" -> "hierro_ductil"."""
    plain = unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode()
    return "_".join(plain.lower().replace("-", " ").split())


def by_material(value, material):
    """A catalogue value as it is, or the recipe's shape table looked up by material."""
    if not isinstance(value, dict):
        return value
    key = material_key(material)
    return value[key] if key in value else value[OTHER_MATERIAL]


def validate(p):
    for name in POSITIVE:
        if not p[name] > 0:
            sys.exit(f"{name} must be positive")
    if not isinstance(p["dn_mm"], int) or p["dn_mm"] <= 0:
        sys.exit("dn_mm must be a positive integer")
    if p["system"] not in SYSTEMS:
        sys.exit(f"system must be one of {sorted(SYSTEMS)}")
    for name in ("outside_diameter_m", "inner_diameter_m"):
        if p[name] is not None and not p[name] > 0:
            sys.exit(f"{name} must be positive or null")
    if p["outside_diameter_m"] is None and p["inner_diameter_m"] is None:
        sys.exit("outside_diameter_m or inner_diameter_m is needed to draw the section")
    for table in ("segment_length_m", "joint_type"):
        if isinstance(p[table], dict) and OTHER_MATERIAL not in p[table]:
            sys.exit(f"{table} needs an entry for {OTHER_MATERIAL!r}")
    if not isinstance(p["specification"].get("fuente"), str):
        sys.exit("specification must say where the measures come from (fuente)")
    if by_material(p["joint_type"], p["pipe_material"]) not in JOINT_TYPES:
        sys.exit(f"joint_type must be one of {sorted(JOINT_TYPES)}")
    start, end = p["gasket_span"]
    if not 0 < start < end < 1:
        sys.exit("gasket_span must be two fractions of the socket depth, 0 < start < end < 1")
    if p["segments"] < 8:
        sys.exit("segments must be at least 8")
    g = layout(p)
    if not 0 < g["ri"] < g["ro"]:
        sys.exit("the bore does not fit in the outside diameter")
    if g["barrel_end"] <= g["chamfer"]:
        sys.exit("segment_length_m is too short for the bell of this pipe")


def section_radii(p):
    """Outside and bore radii from the measures there are: the catalogue gives the outside
    diameter (and the bore or the wall); without it, the bore and wall of the link (D22)."""
    outside, bore, wall = p["outside_diameter_m"], p["inner_diameter_m"], p["wall_thickness_m"]
    if outside is not None:
        ro = outside / 2
        return ro, (bore / 2 if bore is not None else ro - wall)
    return bore / 2 + wall, bore / 2


def layout(p):
    """Radii and stations along X every part shares, derived from the parameters only."""
    ro, ri = section_radii(p)
    t = ro - ri
    length = by_material(p["segment_length_m"], p["pipe_material"])
    joint = by_material(p["joint_type"], p["pipe_material"])
    socket = max(p["socket_depth_min_m"], p["socket_depth_ratio"] * 2 * ro)
    rs = ro + p["socket_clearance_m"]
    rb = rs + p["bell_wall_ratio"] * t
    taper = p["bell_taper_ratio"] * (rb - ro)
    bead = p["bead_width_ratio"] * t
    fused = joint == "termofusion"
    coupled = joint in COUPLED_JOINTS
    flanged = joint == FLANGED_JOINT
    plain = fused or coupled or flanged
    if fused:
        barrel_end = length - bead
    elif plain:
        barrel_end = length
    else:
        barrel_end = length - taper
    return {
        "ri": ri,
        "t": t,
        "ro": ro,
        "length": length,
        "joint": joint,
        "fused": fused,
        "coupled": coupled,
        "flanged": flanged,
        # Half the coupler sits on each pipe end around the laying length.
        "coupler_half": 0.5 * p["coupler_length_ratio"] * 2 * ro,
        "coupler_ro": ro + p["socket_clearance_m"] + p["coupler_wall_ratio"] * t,
        "flange_ro": p["flange_diameter_ratio"] * ro,
        "flange_t": p["flange_thickness_ratio"] * t,
        "ring": joint in RING_JOINTS,
        "socket": socket,
        "rs": rs,
        "rb": rb,
        # The groove that holds the ring is cut halfway into the bell wall.
        "rg": rs + 0.5 * p["bell_wall_ratio"] * t,
        "taper": taper,
        "bead": bead,
        "bead_height": p["bead_height_ratio"] * t,
        # A butt-fused pipe stops under its bead, a coupled or flanged one runs to its end and a
        # socketed one stops where the taper starts.
        "barrel_end": barrel_end,
        # Plain ends are cut square; a spigot is chamfered to enter the ring.
        "chamfer": 0.0 if plain else p["spigot_chamfer_ratio"] * t,
    }


def barrel_outline(g):
    """(radius, x) outline of the barrel, counter-clockwise: outward faces once revolved."""
    if g["chamfer"] == 0.0:
        return [(g["ri"], 0.0), (g["ro"], 0.0), (g["ro"], g["barrel_end"]),
                (g["ri"], g["barrel_end"])]
    return [
        (g["ri"], 0.0),
        (g["ro"] - 0.5 * g["t"], 0.0),
        (g["ro"], g["chamfer"]),
        (g["ro"], g["barrel_end"]),
        (g["ri"], g["barrel_end"]),
    ]


def bell_outline(p, g):
    """Taper, socket and gasket groove; the socket floor is at the laying length."""
    x0, floor = g["barrel_end"], g["length"]
    mouth = floor + g["socket"]
    start, end = p["gasket_span"]
    groove0, groove1 = floor + start * g["socket"], floor + end * g["socket"]
    if not g["ring"]:
        return [(g["ri"], x0), (g["ro"], x0), (g["rb"], floor), (g["rb"], mouth),
                (g["rs"], mouth), (g["rs"], floor), (g["ri"], floor)]
    return [
        (g["ri"], x0),
        (g["ro"], x0),
        (g["rb"], floor),
        (g["rb"], mouth),
        (g["rs"], mouth),
        (g["rs"], groove1),
        (g["rg"], groove1),
        (g["rg"], groove0),
        (g["rs"], groove0),
        (g["rs"], floor),
        (g["ri"], floor),
    ]


def bead_outline(g):
    """Weld bead of a butt-fused joint, half on each segment around the laying length."""
    x0, x1 = g["barrel_end"], g["length"] + g["bead"]
    return [(g["ri"], x0), (g["ro"] + g["bead_height"], x0),
            (g["ro"] + g["bead_height"], x1), (g["ri"], x1)]


def coupler_outline(g):
    """Coupler slid over the joint: half over the end of this pipe, half over the next one."""
    x0, x1 = g["length"] - g["coupler_half"], g["length"] + g["coupler_half"]
    r0 = g["ro"] + (g["coupler_ro"] - g["ro"]) / 3
    return [(r0, x0), (g["coupler_ro"], x0), (g["coupler_ro"], x1), (r0, x1)]


def flange_outlines(g):
    """The two flanges of a flanged pipe, each a ring on the barrel at one end."""
    ft, ro, rf = g["flange_t"], g["ro"], g["flange_ro"]
    return [[(ro, x0), (rf, x0), (rf, x0 + ft), (ro, x0 + ft)]
            for x0 in (0.0, g["length"] - ft)]


def gasket_outline(p, g):
    start, end = p["gasket_span"]
    floor = g["length"]
    x0, x1 = floor + start * g["socket"], floor + end * g["socket"]
    return [(g["ro"], x0), (g["rg"], x0), (g["rg"], x1), (g["ro"], x1)]


def revolve(outline, segments):
    """Vertices and faces of a closed (radius, x) outline revolved about the X axis.

    Built by hand instead of with bmesh.ops.spin: its face order changes between runs and the
    .glb would not be byte-identical (docs/17, section F17-01).
    """
    verts, rings = [], []
    for r, x in outline:
        rings.append(list(range(len(verts), len(verts) + segments)))
        for k in range(segments):
            angle = 2 * math.pi * k / segments
            verts.append((x, r * math.cos(angle), r * math.sin(angle)))
    faces = []
    for i in range(len(outline)):
        a, b = rings[i], rings[(i + 1) % len(outline)]
        for k in range(segments):
            n = (k + 1) % segments
            faces.append([a[k], a[n], b[n], b[k]])
    return verts, faces


def colour(system, material):
    key = material_key(material)
    if (system, key) in COLOURS:
        return COLOURS[(system, key)]
    if key in MATERIAL_COLOURS:
        return MATERIAL_COLOURS[key]
    return COLOURS[(system, OTHER_MATERIAL)]


def material(name, rgb):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*rgb, 1.0)
    principled = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
    if principled is not None:
        principled.inputs["Base Color"].default_value = (*rgb, 1.0)
    return mat


def shade_round(mesh, segments):
    """Smooth around the axis, with every ring sharp: each point of an outline is a corner (a
    rim, a chamfer, a socket step), so the barrel reads as one round surface with crisp edges
    (F24-01). Vertex v lies on ring v // segments; only shading flags change (D15)."""
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    for edge in mesh.edges:
        a, b = edge.vertices
        if a // segments == b // segments:
            edge.use_edge_sharp = True


def mesh_object(part, outlines, segments, mat):
    verts, faces = [], []
    for outline in outlines:
        v, f = revolve(outline, segments)
        faces += [[len(verts) + i for i in face] for face in f]
        verts += v
    mesh = bpy.data.meshes.new(part)
    mesh.from_pydata(verts, [], faces)
    mesh.validate()
    shade_round(mesh, segments)
    mesh.materials.append(mat)
    return bpy.data.objects.new(f"{PIECE}__{part}", mesh)


def anchor(name, x, props):
    empty = bpy.data.objects.new(name, None)
    empty.location = (x, 0.0, 0.0)
    for key, value in props.items():
        empty[key] = value
    return empty


def tag(obj, p, g, part, mat_name, pieces):
    obj["redes_pieza"] = PIECE
    obj["redes_parte"] = part
    if mat_name:
        obj["redes_material"] = mat_name
    obj["redes_dn_mm"] = p["dn_mm"]
    obj["redes_diametro_exterior_m"] = round(2 * g["ro"], 6)
    obj["redes_diametro_interior_m"] = round(2 * g["ri"], 6)
    obj["redes_espesor_m"] = round(g["t"], 6)
    obj["redes_largo_tendido_m"] = g["length"]
    obj["redes_junta"] = g["joint"]
    obj["redes_fuente"] = p["specification"]["fuente"]
    # One baked segment is one pipe, bell or joint (two flanges): the run multiplies them (D24).
    obj["redes_piezas"] = pieces


def build(p):
    g = layout(p)
    seg = p["segments"]
    pipe_mat = material(material_key(p["pipe_material"]),
                        colour(p["system"], p["pipe_material"]))
    parts = [("cuerpo", [barrel_outline(g)], pipe_mat, p["pipe_material"], 1)]
    if g["fused"]:
        parts.append(("cordon", [bead_outline(g)], pipe_mat, p["pipe_material"], 1))
    elif g["coupled"]:
        if g["joint"] == "electrofusion":
            parts.append(("manguito", [coupler_outline(g)], pipe_mat, p["pipe_material"], 1))
        else:
            parts.append(("manguito", [coupler_outline(g)],
                          material(NO_MATERIAL, NEUTRAL_GREY), None, 1))
    elif g["flanged"]:
        parts.append(("bridas", flange_outlines(g), pipe_mat, p["pipe_material"], 2))
    else:
        parts.append(("campana", [bell_outline(p, g)], pipe_mat, p["pipe_material"], 1))
    if g["ring"]:
        ring_name = p["gasket_material"]
        ring = material(ring_name or NO_MATERIAL, MATERIAL_COLOURS.get(ring_name, NEUTRAL_GREY))
        parts.append(("junta", [gasket_outline(p, g)], ring, ring_name, 1))

    root = bpy.data.objects.new(f"{PIECE}__DN{p['dn_mm']}", None)
    scene = bpy.context.scene
    scene.collection.objects.link(root)
    for part, outlines, mat, mat_name, pieces in parts:
        obj = mesh_object(part, outlines, seg, mat)
        tag(obj, p, g, part, mat_name, pieces)
        obj.parent = root
        scene.collection.objects.link(obj)
    for name, x in [(START_ANCHOR, 0.0), (END_ANCHOR, g["length"])]:
        empty = anchor(name, x, {"redes_parte": name, "redes_largo_tendido_m": g["length"]})
        empty.parent = root
        scene.collection.objects.link(empty)


run(__file__, validate, build)
