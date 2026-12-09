"""Build the project's Blender scene (F19-01, D75) from the scene text Redes writes.

Usage (what `redes exportar blender` runs):
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_scene.py -- params.json

params.json is `{"escena": <redes.escena_blender/1 file>, "output": <file.blend>}`, as the
contract `build_scene.escena.json` lists it (not a `.receta.json`: those are piece recipes).

The scene text already says everything: where each object goes in local coordinates (the origin
of the project is a property of the scene), which baked `.glb` draws it or the fallback mesh, its
material, network, family and review state, the cameras, the light and the render. This script
only turns it into Blender data; nothing is computed, defaulted or corrected here (D16). Meshes
are built from explicit vertices and faces, without bmesh operators that merge or reorder (D15).

Collections nest by network, family and review state (`agua`, `agua · agua.tuberia`,
`agua · agua.tuberia · aprobado`), so hiding a network hides all of it. Baked pieces are imported
once into the excluded collection `plantillas` and every object that uses one gets linked copies
of its meshes, so a thousand equal manholes share one mesh.

The render reads as a network (F19-01b, D76): every link also gets an emissive review curve along
its drawn axis, a few pixels wide in every camera (its radius is keyed on each camera's frame), and
every camera has a frame and a marker, so `-f 1` renders the iso view and `-a` all of them. The
curves are presentation only: the pipes keep their true geometry.

The scene's heights are measured from a height origin too (F19-01c, D95), so the network sits near
Z = 0: the scene text gives it with its notice, which goes to a `LEEME` text, an empty next to the
cameras and the scene's properties, and the view every 3D window of the file opens with.
"""

import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy  # noqa: E402
from mathutils import Matrix, Vector  # noqa: E402

import redes_mallas  # noqa: E402
from redes_bake import check_names, read_jobs  # noqa: E402

SCENE_SCHEMA = "redes.escena_blender/1"
CONTRACT_SUFFIX = ".escena.json"
TEMPLATES = "plantillas"
TERRAIN = "terreno"
CAMERAS = "cámaras y luz"
SEPARATOR = " · "
NOTICE_TEXT = "LEEME"
EEVEE_ENGINES = ("BLENDER_EEVEE", "BLENDER_EEVEE_NEXT")


def contract_names():
    path = os.path.splitext(os.path.abspath(__file__))[0] + CONTRACT_SUFFIX
    with open(path, encoding="utf-8") as f:
        return set(json.load(f)["parametros"])


def read_scene(path):
    with open(path, encoding="utf-8") as f:
        doc = json.load(f)
    if doc.get("schema") != SCENE_SCHEMA:
        sys.exit(f"{path} is not {SCENE_SCHEMA}")
    return doc


def main():
    jobs = read_jobs(sys.argv)
    if len(jobs) != 1:
        sys.exit("expected one scene per process")
    job = jobs[0]
    check_names(job, contract_names())
    doc = read_scene(job["escena"])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    build(doc)
    bpy.ops.wm.save_as_mainfile(filepath=job["output"], check_existing=False, compress=False)


def build(doc):
    scene = bpy.context.scene
    scene_properties(scene, doc)
    for name in doc["materiales"]:
        redes_mallas.material(name)
    templates = import_templates(scene, doc["piezas"])
    if doc["terreno"] is not None:
        terrain(scene, doc["terreno"])
    for o in doc["objetos"]:
        place_object(scene, o, templates, doc["piezas"])
    cameras(scene, doc["camaras"])
    review_lines(scene, doc["revision"], doc["camaras"])
    sun(scene, doc["luz"])
    world(scene, doc["mundo"])
    render(scene, doc["render"])
    if doc.get("coordenadas_locales"):
        local_notice(scene, doc["coordenadas_locales"])
    if doc.get("vista"):
        frame_views(doc["vista"])


def scene_properties(scene, doc):
    scene.name = doc["propiedades"].get("redes_proyecto") or scene.name
    for key, value in doc["propiedades"].items():
        scene[key] = value
    # The origin as doubles too: Blender keeps a float property in double precision. With a height
    # origin (D95) it is E, N and Z.
    local = doc.get("coordenadas_locales")
    origin = local["origen"] if local else doc["origen"]
    scene["redes_origen"] = [float(v) for v in origin]
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0


# Local coordinates and the window (F19-01c, D95)


def local_notice(scene, local):
    """Says where the scene's coordinates start, where the user looks: a `LEEME` text the
    Scripting workspace opens, an empty named with it next to the cameras, and the scene property."""
    note = bpy.data.texts.new(NOTICE_TEXT)
    note.write(local["aviso"] + "\n")
    marker = bpy.data.objects.new(local["rotulo"], None)
    marker.empty_display_size = 0.01
    marker.hide_render = True
    marker["redes_aviso"] = local["aviso"]
    child_collection(scene.collection, CAMERAS).objects.link(marker)
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type == "TEXT_EDITOR":
                    space.text = note


def frame_views(view):
    """Every 3D view of the file opens on the network from the iso direction, clipped to its size:
    the default view looks at the origin and clips at 1000 m (F19-01c)."""
    target = Vector(view["objetivo"])
    direction = target - Vector(view["posicion"])
    rotation = direction.to_track_quat("-Z", "Y")
    for screen in bpy.data.screens:
        for area in screen.areas:
            for space in area.spaces:
                if space.type != "VIEW_3D":
                    continue
                space.lens = view["lente_mm"]
                space.clip_start = view["recorte_inicio"]
                space.clip_end = view["recorte_fin"]
                r3d = space.region_3d
                r3d.view_perspective = "PERSP"
                r3d.view_location = target
                r3d.view_rotation = rotation
                r3d.view_distance = direction.length


# Collections


def child_collection(parent, name):
    found = bpy.data.collections.get(name)
    if found is None:
        found = bpy.data.collections.new(name)
        parent.children.link(found)
    return found


def object_collection(scene, o):
    network = child_collection(scene.collection, o["red"])
    family = child_collection(network, o["red"] + SEPARATOR + o["familia"])
    return child_collection(family, family.name + SEPARATOR + o["estado"])


def exclude(scene, collection):
    collection.hide_render = True
    for layer in scene.view_layers:
        found = find_layer_collection(layer.layer_collection, collection.name)
        if found is not None:
            found.exclude = True


def find_layer_collection(layer, name):
    if layer.name == name:
        return layer
    for child in layer.children:
        found = find_layer_collection(child, name)
        if found is not None:
            return found
    return None


# Baked pieces


def import_templates(scene, pieces):
    """Each baked `.glb` imported once into `plantillas`: its mesh objects by id."""
    holder = child_collection(scene.collection, TEMPLATES)
    templates = {}
    for piece_id in sorted(pieces):
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=pieces[piece_id]["glb"])
        new = sorted(set(bpy.data.objects) - before, key=lambda ob: ob.name)
        for ob in new:
            for c in list(ob.users_collection):
                c.objects.unlink(ob)
            holder.objects.link(ob)
            ob.name = piece_id + SEPARATOR + ob.name
            shared_materials(ob)
        templates[piece_id] = [ob for ob in new if ob.type == "MESH"]
    # The copies take each template's world matrix: evaluate it before the collection is excluded.
    bpy.context.view_layer.update()
    exclude(scene, holder)
    return templates


def shared_materials(ob):
    """A material the piece imports as `hormigon.001` is the scene's `hormigon`: one per material."""
    if ob.type != "MESH":
        return
    for slot in ob.material_slots:
        mat = slot.material
        if mat is None:
            continue
        base, _, suffix = mat.name.rpartition(".")
        if not (base and suffix.isdigit()):
            continue
        target = bpy.data.materials.get(base)
        if target is None:
            mat.name = base
        elif target is not mat:
            slot.material = target


def copy_parts(parts, parent, collection, code):
    for template in parts:
        part = template.copy()
        part.name = code + SEPARATOR + template.name.split(SEPARATOR, 1)[-1]
        collection.objects.link(part)
        part.parent = parent
        part.matrix_parent_inverse = Matrix.Identity(4)
        part.matrix_basis = template.matrix_world.copy()
        part["redes_codigo"] = code


def laid_holder(code, index, laid, root, collection):
    """An empty that stretches, tilts and turns one commercial segment, as the viewer lays it."""
    holder = bpy.data.objects.new(f"{code}{SEPARATOR}{index:03d}", None)
    holder.empty_display_size = 0.1
    collection.objects.link(holder)
    holder.parent = root
    holder.location = laid["inicio"]
    holder.rotation_mode = "XYZ"
    holder.rotation_euler = (0.0, -math.radians(laid["inclinacion_deg"]), math.radians(laid["giro_deg"]))
    holder.scale = (laid["escala_x"], 1.0, 1.0)
    return holder


def is_barrel(ob, barrel_part):
    return ob.get("redes_parte") == barrel_part


# Objects


def place_object(scene, o, templates, pieces):
    collection = object_collection(scene, o)
    drawing = o["dibujo"]
    kind = drawing["tipo"]
    if kind == "malla":
        root = fallback_mesh(o, drawing["vertices"])
    else:
        root = bpy.data.objects.new(o["nombre"], None)
        root.empty_display_size = 0.25
    collection.objects.link(root)
    root.location = o["ubicacion"]
    root.rotation_euler = (0.0, 0.0, math.radians(o["giro_deg"]))
    for key, value in o["propiedades"].items():
        root[key] = value
    if kind == "pieza":
        copy_parts(templates[drawing["pieza"]], root, collection, o["nombre"])
    elif kind == "segmentos":
        parts = templates[drawing["pieza"]]
        barrel_part = pieces[drawing["pieza"]]["parte_cuerpo"]
        barrel = [ob for ob in parts if is_barrel(ob, barrel_part)]
        for index, laid in enumerate(drawing["colocados"], start=1):
            holder = laid_holder(o["nombre"], index, laid, root, collection)
            copy_parts(barrel if laid["solo_cuerpo"] else parts, holder, collection, o["nombre"])


def fallback_mesh(o, flat):
    vertices = [tuple(flat[i:i + 3]) for i in range(0, len(flat), 3)]
    faces = [(i, i + 1, i + 2) for i in range(0, len(vertices), 3)]
    mesh = bpy.data.meshes.new(o["nombre"])
    mesh.from_pydata(vertices, [], faces)
    mesh.materials.append(bpy.data.materials[o["material"]])
    mesh.update()
    return bpy.data.objects.new(o["nombre"], mesh)


def terrain(scene, t):
    flat = t["vertices"]
    vertices = [tuple(flat[i:i + 3]) for i in range(0, len(flat), 3)]
    tris = t["triangulos"]
    faces = [tuple(tris[i:i + 3]) for i in range(0, len(tris), 3)]
    mesh = bpy.data.meshes.new(TERRAIN)
    mesh.from_pydata(vertices, [], faces)
    mat = bpy.data.materials.get(TERRAIN) or bpy.data.materials.new(TERRAIN)
    paint(mat, t["color"])
    see_through(mat, t["opacidad"])
    mesh.materials.append(mat)
    mesh.update()
    ob = bpy.data.objects.new(f"{TERRAIN} {t['nombre']}", mesh)
    child_collection(scene.collection, TERRAIN).objects.link(ob)
    for key, value in t["propiedades"].items():
        ob[key] = value


def paint(mat, colour):
    mat.diffuse_color = (*colour, 1.0)
    principled = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
    if principled is not None:
        principled.inputs["Base Color"].default_value = (*colour, 1.0)


def see_through(mat, opacity):
    """Partial opacity, so the buried pipes and manholes show through the terrain in the render."""
    principled = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
    if principled is not None:
        principled.inputs["Alpha"].default_value = opacity
    if hasattr(mat, "surface_render_method"):
        mat.surface_render_method = "BLENDED"
    elif hasattr(mat, "blend_method"):
        mat.blend_method = "BLEND"
    mat.diffuse_color = (*mat.diffuse_color[:3], opacity)


# Cameras, light, world and render


def cameras(scene, specs):
    """Each camera with a marker on its frame, so `-f N` renders camera N and `-a` all of them."""
    holder = child_collection(scene.collection, CAMERAS)
    for spec in specs:
        data = bpy.data.cameras.new(spec["nombre"])
        if spec["ortografica"]:
            data.type = "ORTHO"
            data.ortho_scale = spec["escala_orto"]
        else:
            data.lens = spec["lente_mm"]
        data.sensor_fit = "HORIZONTAL"
        data.sensor_width = spec["sensor_mm"]
        data.clip_start = 0.05
        data.clip_end = spec["recorte_fin"]
        cam = bpy.data.objects.new(spec["nombre"], data)
        holder.objects.link(cam)
        cam.location = spec["posicion"]
        direction = Vector(spec["objetivo"]) - Vector(spec["posicion"])
        cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        marker = scene.timeline_markers.new(spec["nombre"], frame=spec["fotograma"])
        marker.camera = cam


def review_lines(scene, review, camera_specs):
    """The drawn axis of every link as an emissive curve, a few pixels wide in every camera (D76).

    Presentation only: the pipes keep their true geometry. The radius is keyed on each camera's
    frame, so the lines read at the scale of the network and hide inside the pipe up close.
    """
    holder = child_collection(scene.collection, review["coleccion"])
    holder["redes_presentacion"] = review["nota"]
    materials = {
        network: line_material(review["coleccion"] + SEPARATOR + network, colour, review["emision"])
        for network, colour in sorted(review["colores"].items())
    }
    for line in review["ejes"]:
        curve = bpy.data.curves.new(line["codigo"], "CURVE")
        curve.dimensions = "3D"
        curve.bevel_resolution = 2
        curve.use_fill_caps = True
        spline = curve.splines.new("POLY")
        spline.points.add(len(line["puntos"]) - 1)
        for point, q in zip(spline.points, line["puntos"]):
            point.co = (q[0], q[1], q[2], 1.0)
        curve.materials.append(materials[line["red"]])
        for spec in camera_specs:
            curve.bevel_depth = spec["radio_eje_m"]
            curve.keyframe_insert("bevel_depth", frame=spec["fotograma"])
        ob = bpy.data.objects.new("eje" + SEPARATOR + line["codigo"], curve)
        holder.objects.link(ob)
        ob["redes_eje_de"] = line["codigo"]
        ob["redes_red"] = line["red"]
        ob["redes_presentacion"] = review["nota"]


def line_material(name, colour, strength):
    mat = bpy.data.materials.new(name)
    if mat.node_tree is None and hasattr(mat, "use_nodes"):
        mat.use_nodes = True
    nodes = mat.node_tree.nodes
    nodes.clear()
    emission = nodes.new("ShaderNodeEmission")
    emission.inputs["Color"].default_value = (*colour, 1.0)
    emission.inputs["Strength"].default_value = strength
    output = nodes.new("ShaderNodeOutputMaterial")
    mat.node_tree.links.new(emission.outputs["Emission"], output.inputs["Surface"])
    mat.diffuse_color = (*colour, 1.0)
    return mat


def sun(scene, spec):
    data = bpy.data.lights.new("sol", type="SUN")
    data.energy = spec["energia"]
    ob = bpy.data.objects.new("sol", data)
    child_collection(scene.collection, CAMERAS).objects.link(ob)
    ob.rotation_euler = tuple(math.radians(a) for a in spec["rotacion_deg"])


def world(scene, colour):
    w = bpy.data.worlds.new("redes")
    w.color = colour
    if w.node_tree is None and hasattr(w, "use_nodes"):
        w.use_nodes = True
    background = w.node_tree.nodes.get("Background") if w.node_tree else None
    if background is not None:
        background.inputs["Color"].default_value = (*colour, 1.0)
    scene.world = w


def render(scene, spec):
    scene.camera = bpy.data.objects[spec["camara"]]
    scene.frame_start = 1
    scene.frame_end = spec["fotogramas"]
    scene.frame_set(scene.timeline_markers[spec["camara"]].frame)
    scene.render.resolution_x, scene.render.resolution_y = spec["resolucion"]
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.engine = render_engine(spec["motor"])
    scene.view_settings.view_transform = spec["vista"]


def render_engine(name):
    """The engine id the scene asks for in this Blender: Eevee was `BLENDER_EEVEE_NEXT` in 4.2–4.4."""
    available = {item.identifier for item in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items}
    wanted = EEVEE_ENGINES if name == "eevee" else (name,)
    for engine in wanted:
        if engine in available:
            return engine
    sys.exit(f"render engine {name} is not in this Blender: {sorted(available)}")


main()
