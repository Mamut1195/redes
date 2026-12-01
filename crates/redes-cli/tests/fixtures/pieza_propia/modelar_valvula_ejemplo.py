"""Test fixture of F20-15, not a product recipe: a user's own piece modelled the way the
`skills/redes-modelado` skill teaches, so `redes biblioteca importar` can be tested on it.

The valve and its measures are an example made up for the test (no real product): every
dimension comes from the table EXAMPLE_DESIGN below, cited in the breakdown as such.

    blender -b --factory-startup --python-exit-code 1 --python
        crates/redes-cli/tests/fixtures/pieza_propia/modelar_valvula_ejemplo.py -- <output folder>

writes `valvula_compuerta_ejemplo.glb` and `valvula_compuerta_ejemplo.despiece.json` there.
"""

import json
import math
import os
import sys

import bmesh
import bpy

NAME = "valvula_compuerta_ejemplo"
SOURCE = "diseño de ejemplo de la prueba F20-15 (no es un producto real)"

# The example design: metres, flow along X, Z up.
EXAMPLE_DESIGN = {
    "dn_mm": 100,
    "axis_height_m": 0.11,
    "body_length_m": 0.20,
    "body_width_m": 0.14,
    "body_height_m": 0.22,
    "flange_radius_m": 0.11,
    "flange_thickness_m": 0.02,
    "stem_radius_m": 0.012,
    "stem_top_m": 0.39,
    "handwheel_radius_m": 0.10,
    "handwheel_thickness_m": 0.02,
}
SEGMENTS = 32


def output_folder():
    if "--" not in sys.argv:
        sys.exit("expected: -- <output folder>")
    return sys.argv[sys.argv.index("--") + 1]


def material(name, rgb):
    m = bpy.data.materials.new(name)
    m.diffuse_color = (*rgb, 1.0)
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*rgb, 1.0)
    return m


def tag(obj, name, part, material_name, materials, pieces=None):
    obj.name = name
    obj.data.name = name
    obj["redes_parte"] = part
    obj["redes_material"] = material_name
    if pieces is not None:
        obj["redes_piezas"] = pieces
    obj.data.materials.append(materials[material_name])
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    return obj


def cylinder_x(radius, length, x, z):
    bpy.ops.mesh.primitive_cylinder_add(
        vertices=SEGMENTS, radius=radius, depth=length,
        location=(x, 0.0, z), rotation=(0.0, math.pi / 2, 0.0),
    )
    return bpy.context.active_object


def cylinder_z(radius, z0, z1):
    bpy.ops.mesh.primitive_cylinder_add(
        vertices=SEGMENTS, radius=radius, depth=z1 - z0, location=(0.0, 0.0, (z0 + z1) / 2),
    )
    return bpy.context.active_object


def anchor(name, x, z):
    bpy.ops.object.empty_add(type="PLAIN_AXES", location=(x, 0.0, z))
    bpy.context.active_object.name = name


def build():
    d = EXAMPLE_DESIGN
    materials = {
        "hierro_ductil": material("hierro_ductil", (0.18, 0.22, 0.32)),
        "acero": material("acero", (0.55, 0.55, 0.58)),
        "agua": material("agua", (0.35, 0.6, 0.9)),
    }
    axis = d["axis_height_m"]
    half = d["body_length_m"] / 2
    bpy.ops.mesh.primitive_cube_add(
        size=1.0, location=(0.0, 0.0, d["body_height_m"] / 2),
        scale=(d["body_length_m"], d["body_width_m"], d["body_height_m"]),
    )
    tag(bpy.context.active_object, "cuerpo", "cuerpo", "hierro_ductil", materials)
    t = d["flange_thickness_m"]
    for side, x in (("entrada", -half - t / 2), ("salida", half + t / 2)):
        flange = cylinder_x(d["flange_radius_m"], t, x, axis)
        tag(flange, f"brida_{side}", "bridas", "hierro_ductil", materials)
    stem = cylinder_z(d["stem_radius_m"], d["body_height_m"], d["stem_top_m"])
    tag(stem, "vastago", "vastago", "acero", materials)
    top = d["stem_top_m"]
    wheel = cylinder_z(d["handwheel_radius_m"], top, top + d["handwheel_thickness_m"])
    tag(wheel, "volante", "volante", "acero", materials)
    water = cylinder_x(d["dn_mm"] / 2000, d["body_length_m"] + 2 * t, 0.0, axis)
    tag(water, "agua", "agua", "agua", materials)
    invert = axis - d["dn_mm"] / 2000
    anchor("entrada", -half - t, invert)
    anchor("salida", half + t, invert)
    anchor("solera", 0.0, invert)


def volume(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bm.transform(obj.matrix_world)
    v = bm.calc_volume(signed=False)
    bm.free()
    return v


def objects_of(part):
    return [o for o in sorted(bpy.data.objects, key=lambda o: o.name)
            if o.type == "MESH" and o.get("redes_parte") == part]


def volume_row(part, description, material_name):
    return row(part, description, round(sum(volume(o) for o in objects_of(part)), 6),
               "m3", material_name)


def pieces_row(part, description, material_name):
    return row(part, description, len(objects_of(part)), "u", material_name)


def row(part, description, quantity, unit, material_name):
    return {
        "componente": part,
        "descripcion": description,
        "cantidad": quantity,
        "unidad": unit,
        "material": material_name,
        "dn_mm": EXAMPLE_DESIGN["dn_mm"] if part in ("cuerpo", "bridas") else None,
        "clase": None,
        "fuente": SOURCE,
        "motivo": None,
    }


def breakdown():
    return {
        "schema": "redes.despiece/1",
        "pieza": NAME,
        "unidades": "m",
        "componentes": [
            volume_row("cuerpo", "cuerpo de la válvula", "hierro_ductil"),
            pieces_row("bridas", "bridas de conexión", "hierro_ductil"),
            volume_row("vastago", "vástago", "acero"),
            pieces_row("volante", "volante de maniobra", "acero"),
            {
                "componente": "pernos",
                "descripcion": "pernos de las bridas",
                "cantidad": None,
                "unidad": "u",
                "material": None,
                "dn_mm": None,
                "clase": None,
                "fuente": None,
                "motivo": "el diseño de ejemplo no da el número de pernos",
            },
        ],
        "no_se_cuenta": [
            {"componente": "agua", "motivo": "el agua del paso se dibuja para leer la sección; no es material"},
        ],
    }


def main():
    folder = output_folder()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    build()
    glb = os.path.join(folder, NAME + ".glb")
    bpy.ops.export_scene.gltf(
        filepath=glb,
        export_format="GLB",
        export_extras=True,
        export_yup=True,
        export_apply=True,
        export_materials="EXPORT",
    )
    with open(os.path.join(folder, NAME + ".despiece.json"), "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(breakdown(), indent=2, ensure_ascii=False) + "\n")


main()
