"""Checks that a scene `redes exportar blender` wrote opens looking at the network (F19-01c).

Usage (what the test `exportar_blender` runs):
    blender -b --factory-startup <scene.blend> --python-exit-code 1 --python comprobar_vista.py

For every 3D view of every screen of the file it prints one line `VISTA <json>` with its clipping,
its lens and whether the centre of the network's box falls inside its frustum, a line `CAJA <json>`
with that box and a line `AVISO <json>` with the local origin and where the scene says it (D95).
It never fails by itself: the test reads the lines and decides.
"""

import json
import math

import bpy
from mathutils import Vector

# The viewport's lens is measured against a 36 mm sensor and drawn at twice its zoom: a 50 mm
# viewport sees as narrow as a 100 mm camera. The check takes that narrower cone, so a centre it
# finds inside is inside whatever the window's shape.
SENSOR_MM = 36.0
VIEWPORT_ZOOM = 2.0


def network_box(scene):
    points = [ob.matrix_world.translation for ob in scene.objects if "redes_codigo" in ob]
    if not points:
        points = [ob.matrix_world.translation for ob in scene.objects]
    lo = Vector([min(p[k] for p in points) for k in range(3)])
    hi = Vector([max(p[k] for p in points) for k in range(3)])
    return lo, hi


def sees(space, centre):
    r3d = space.region_3d
    rotation = r3d.view_rotation
    eye = r3d.view_location + rotation @ Vector((0.0, 0.0, r3d.view_distance))
    forward = rotation @ Vector((0.0, 0.0, -1.0))
    right = rotation @ Vector((1.0, 0.0, 0.0))
    up = rotation @ Vector((0.0, 1.0, 0.0))
    d = centre - eye
    depth = d.dot(forward)
    if not (space.clip_start < depth < space.clip_end):
        return False, depth
    half = SENSOR_MM * 0.5 / (space.lens * VIEWPORT_ZOOM)
    inside = abs(d.dot(right)) <= half * depth and abs(d.dot(up)) <= half * depth
    return inside, depth


def main():
    scene = bpy.context.scene
    lo, hi = network_box(scene)
    centre = (lo + hi) * 0.5
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type != "VIEW_3D":
                    continue
                inside, depth = sees(space, centre)
                print("VISTA " + json.dumps({
                    "pantalla": screen.name,
                    "recorte_inicio": space.clip_start,
                    "recorte_fin": space.clip_end,
                    "lente_mm": space.lens,
                    "perspectiva": space.region_3d.view_perspective,
                    "distancia": space.region_3d.view_distance,
                    "profundidad_centro": depth,
                    "ve_el_centro": inside,
                }))
    print("CAJA " + json.dumps({
        "min": list(lo),
        "max": list(hi),
        "diagonal": (hi - lo).length,
        "centro": list(centre),
        "finita": all(math.isfinite(v) for v in (*lo, *hi)),
    }))
    note = bpy.data.texts.get("LEEME")
    markers = [ob.name for ob in scene.objects if ob.name.startswith("Coordenadas locales")]
    editors = [
        space.text.name if space.text else None
        for screen in bpy.data.screens
        for area in screen.areas
        for space in area.spaces
        if space.type == "TEXT_EDITOR"
    ]
    print("AVISO " + json.dumps({
        "redes_origen": [float(v) for v in scene.get("redes_origen", [])],
        "redes_origen_z": scene.get("redes_origen_z"),
        "redes_coordenadas": scene.get("redes_coordenadas"),
        "leeme": note.as_string() if note else None,
        "marcas": markers,
        "editores_de_texto": editors,
    }))


main()
