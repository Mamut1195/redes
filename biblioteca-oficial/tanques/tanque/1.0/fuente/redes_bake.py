"""Shared driver for family recipes: one Blender process bakes one or many parameter sets.

A recipe `X.py` lists its parameters in `X.receta.json` (the contract the CLI also reads,
docs/17 section F17-02) and calls `run(__file__, validate, build)`. The params file is either
one parameter set or `{"jobs": [set, ...]}`; every set carries its own `output` path and, if it
also has `blend`, the scene is saved there for review in Blender (with the parameters on it).

There are no default values on purpose: a missing parameter stops the bake instead of being
filled in (D16), so the CLI reports it and the viewer keeps the fallback piece.

Next to every `.glb` the driver writes `<name>.despiece.json`, the breakdown of the piece (D24,
F20-10): one row per component the contract `despiece` of the recipe declares, measured from the
objects the recipe tagged with that `redes_parte`. A drawn part the contract does not declare, or
a declared one the recipe did not draw, stops the bake. A component the design declares and no
source gives a shape for is counted without a part (`counted_without_shape`).
"""

import json
import os
import sys

import bpy

OUTPUT_KEYS = {"output", "blend"}
BREAKDOWN_SCHEMA = "redes.despiece/1"
BREAKDOWN_SUFFIX = ".despiece.json"
MEASURED_UNITS = {"volumen": "m3", "piezas": "u"}
FROM_CATALOGUE = "catálogo"

# Optional components of the current set that the recipe could not draw because the design does
# not say whether the piece has them: each gets a `—` row with the contract's reason.
_undeclared = set()


# Components of the current set the design declares and the breakdown counts, with no part drawn
# because no source gives their shape (council of 30/11 on F20-03): name -> (pieces, material).
_counted_without_shape = {}


def undeclared_by_design(name):
    """Called by a recipe's build: the design leaves this optional component undecided."""
    _undeclared.add(name)


def counted_without_shape(name, pieces, material_name):
    """Called by a recipe's build: the design declares `pieces` of this component, counted in the
    breakdown and not drawn."""
    _counted_without_shape[name] = (pieces, material_name)


def recipe_contract(script_path):
    recipe = os.path.splitext(script_path)[0] + ".receta.json"
    with open(recipe, encoding="utf-8") as f:
        return json.load(f)


def recipe_param_names(contract):
    return set(contract["parametros"])


def read_jobs(argv):
    if "--" not in argv:
        sys.exit("expected: -- <params.json>")
    # utf-8-sig: PowerShell 5.1 writes JSON with a BOM.
    with open(argv[argv.index("--") + 1], encoding="utf-8-sig") as f:
        given = json.load(f)
    if isinstance(given, dict) and "jobs" in given:
        return given["jobs"]
    return [given]


def check_names(job, names):
    missing = sorted(names - set(job))
    if "output" not in job:
        missing.append("output")
    if missing:
        sys.exit(f"missing params: {missing}")
    unknown = sorted(set(job) - names - OUTPUT_KEYS)
    if unknown:
        sys.exit(f"unknown params: {unknown}")


def export_glb(path):
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        export_apply=True,
        export_extras=True,
        export_yup=True,
        export_materials="EXPORT",
    )


def run(script_path, validate, build):
    contract = recipe_contract(script_path)
    names = recipe_param_names(contract)
    jobs = read_jobs(sys.argv)
    # Every set is checked before the first bake, so a bad set never leaves half a batch behind.
    for job in jobs:
        check_names(job, names)
        validate(job)
    for job in jobs:
        # Each set starts from an empty scene: datablock names stay the same as in a
        # one-set process, which keeps batch output byte-identical to single bakes.
        bpy.ops.wm.read_factory_settings(use_empty=True)
        _undeclared.clear()
        _counted_without_shape.clear()
        build(job)
        breakdown = piece_breakdown(job, contract, script_path)
        export_glb(job["output"])
        write_breakdown(job["output"], breakdown)
        if "blend" in job:
            save_review_blend(job, script_path)


def breakdown_path(glb_path):
    return os.path.splitext(glb_path)[0] + BREAKDOWN_SUFFIX


def write_breakdown(glb_path, breakdown):
    with open(breakdown_path(glb_path), "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(breakdown, indent=2, ensure_ascii=False) + "\n")


def piece_breakdown(p, contract, script_path):
    """The rows of the piece's breakdown, in the order the contract declares its components."""
    items = contract["despiece"]
    parts = drawn_parts()
    undeclared = sorted(set(parts) - set(items))
    if undeclared:
        sys.exit(f"parts drawn but not declared in despiece: {undeclared}")
    rows = []
    for name, item in items.items():
        measure = item["medida"]
        if measure == "no_se_cuenta":
            continue
        if measure == "sin_dato":
            rows.append(missing_row(name, item, p, item["unidad"]))
            continue
        objects = parts.get(name, [])
        if objects and name in _undeclared:
            sys.exit(f"{name} is drawn and also undeclared by the design")
        if name in _counted_without_shape:
            if objects or measure != "piezas":
                sys.exit(f"{name} is counted without shape: it must count pieces and not be drawn")
            rows.append(shapeless_row(name, item, p, contract))
            continue
        if not objects:
            if name in _undeclared:
                if not (item.get("opcional") and item.get("motivo")):
                    sys.exit(f"{name} is undeclared by the design but not optional with a motivo")
                rows.append(missing_row(name, item, p, MEASURED_UNITS[measure]))
                continue
            if item.get("opcional"):
                continue
            sys.exit(f"despiece declares {name} but the recipe drew no part with that name")
        source = source_text(item["fuente"], p, contract)
        for (material_name, dn, pipe_class), group in grouped(objects):
            rows.append({
                "componente": name,
                "descripcion": item["descripcion"],
                "cantidad": quantity(measure, group, name),
                "unidad": MEASURED_UNITS[measure],
                "material": material_name,
                "dn_mm": dn,
                "clase": pipe_class,
                "fuente": source,
                "motivo": None,
            })
    return {
        "schema": BREAKDOWN_SCHEMA,
        "receta": os.path.splitext(os.path.basename(script_path))[0],
        "componentes": rows,
    }


def drawn_parts():
    """Mesh objects by `redes_parte`, sorted by object name; empties are anchors, not parts."""
    parts = {}
    for obj in sorted(bpy.data.objects, key=lambda o: o.name):
        if obj.type == "MESH" and "redes_parte" in obj:
            parts.setdefault(obj["redes_parte"], []).append(obj)
    return parts


def grouped(objects):
    groups = {}
    for obj in objects:
        key = (obj.get("redes_material"), plain(obj.get("redes_dn_mm")), obj.get("redes_clase"))
        groups.setdefault(key, []).append(obj)
    return sorted(groups.items(), key=lambda kv: json.dumps(kv[0]))


def plain(value):
    """A whole number as an int, so the JSON reads 200 and not 200.0."""
    if isinstance(value, float) and value.is_integer():
        return int(value)
    return value


def quantity(measure, objects, name):
    if measure == "volumen":
        return round(sum(abs(mesh_volume(o.data)) for o in objects), 4)
    counts = [o.get("redes_piezas") for o in objects]
    if any(c is None for c in counts):
        sys.exit(f"{name} counts pieces but an object has no redes_piezas")
    return sum(int(c) for c in counts)


def mesh_volume(mesh):
    """Signed volume of a closed mesh from its faces, fanned into triangles."""
    total = 0.0
    verts = mesh.vertices
    for poly in mesh.polygons:
        ids = list(poly.vertices)
        a = verts[ids[0]].co
        for i in range(1, len(ids) - 1):
            b, c = verts[ids[i]].co, verts[ids[i + 1]].co
            total += a.dot(b.cross(c))
    return total / 6.0


def shapeless_row(name, item, p, contract):
    pieces, material_name = _counted_without_shape[name]
    return {
        "componente": name,
        "descripcion": item["descripcion"],
        "cantidad": pieces,
        "unidad": MEASURED_UNITS["piezas"],
        "material": material_name,
        "dn_mm": None,
        "clase": None,
        "fuente": source_text(item["fuente"], p, contract),
        "motivo": None,
    }


def missing_row(name, item, p, unit):
    """A component the piece has but whose quantity no datum gives: shown `—`, with why."""
    dn_param = item.get("dn_de")
    return {
        "componente": name,
        "descripcion": item["descripcion"],
        "cantidad": None,
        "unidad": unit,
        "material": None,
        "dn_mm": plain(p[dn_param]) if dn_param else None,
        "clase": None,
        "fuente": None,
        "motivo": item["motivo"],
    }


def source_text(sources, p, contract):
    """Where the quantity comes from: the design, the recipe's shape, or a catalogue value."""
    spec_name = next(
        (n for n, s in contract["parametros"].items() if s["desde"] == "especificacion"), None
    )
    words = []
    for source in sources:
        if isinstance(source, str):
            words.append(source)
            continue
        spec = p[spec_name]
        given = spec[source["especificacion"]]
        if given == FROM_CATALOGUE:
            # The row's source line already reads «catálogo <manufacturer> · <line>; <sheet>».
            words.append(spec["fuente"])
        else:
            words.append(f"receta ({given})")
    return " + ".join(words)


def save_review_blend(job, script_path):
    # Only after the export: scene custom properties would otherwise reach the .glb as extras.
    params = {k: v for k, v in sorted(job.items()) if k not in OUTPUT_KEYS}
    scene = bpy.context.scene
    scene["redes_receta"] = os.path.basename(script_path)
    scene["redes_parametros"] = json.dumps(params, sort_keys=True)
    for name, value in params.items():
        scene[f"redes_{name}"] = value
    note = bpy.data.texts.new("redes_receta.txt")
    note.write(review_note(script_path, params))
    # The .blend embeds timestamps: it is for review only, never part of the cache key.
    bpy.ops.wm.save_as_mainfile(filepath=job["blend"], compress=False)


def review_note(script_path, params):
    return (
        f"Baked by tools/blender/{os.path.basename(script_path)} (docs/17, section F17-02).\n"
        "The cover is a Geometry Nodes modifier: its inputs can be edited in the modifier panel.\n"
        "The body is explicit geometry: to change it, edit the parameters and bake again with\n"
        "  blender -b --factory-startup --python-exit-code 1 --python "
        f"tools/blender/{os.path.basename(script_path)} -- params.json\n\n"
        f"params.json:\n{json.dumps(params, indent=2, sort_keys=True)}\n"
    )
