"""Write the project as IFC 4.3 for Bonsai (F19-02, D77) from the text Redes writes.

Usage (what `redes exportar ifc` runs):
    blender -b --factory-startup --python-exit-code 1 --python tools/blender/export_ifc.py -- params.json

params.json is `{"escena": <redes.escena_ifc/1 file>, "ifcopenshell": <folder or "">,
"resumen": <file>, "output": <file.ifc>}`, as the contract `export_ifc.escena.json` lists it.

The text already says everything. Its `escena` is the Blender scene of `exportar blender` (D75):
where each object goes in local coordinates, which baked `.glb` draws it or its fallback mesh, its
material, network, review state and every property with its source. Its `ifc` part adds the IFC
class of each object, the systems and the georeference (the project CRS and the local origin as
the map conversion) and the declared construction stages (F19-03): one `IfcGroup` per stage, with
its objects, for the 4D schedule built in Bonsai. Blender is here only to read the `.glb` pieces; IfcOpenShell writes the file.
Nothing is computed, defaulted or corrected (D16).

IfcOpenShell is looked for in the folder of `ifcopenshell` first, then in Blender's own Python,
where the Bonsai extension installs it. Without it the script prints `MISSING_MARKER` and stops
before writing anything.

After writing, the file is opened again with IfcOpenShell, validated against the schema and
counted; the counts go to `resumen`.
"""

import json
import math
import os
import sys
import uuid

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy  # noqa: E402
from mathutils import Euler  # noqa: E402

import redes_mallas  # noqa: E402
from redes_bake import check_names, read_jobs  # noqa: E402

IFC_SCHEMA = "redes.escena_ifc/1"
SCENE_SCHEMA = "redes.escena_blender/1"
CONTRACT_SUFFIX = ".escena.json"
MISSING_MARKER = "REDES_SIN_IFCOPENSHELL"
NO_MATERIAL = "sin_material"
TERRAIN_COLOUR_KEY = "color"
PRECISION = 4
PSET_BY_PREFIX = (
    ("redes_atributo_", "Redes_Atributos"),
    ("redes_dato_", "Redes_Datos"),
    ("redes_tramo_", "Redes_Tramo"),
    ("redes_observacion_", "Redes_Observaciones"),
)
OBJECT_PSET = "Redes_Objeto"
STAGE_OBJECT_TYPE = "ETAPA_CONSTRUCTIVA"
STAGE_SOURCE = "atributo etapa declarado en la entrega"


def contract_names():
    path = os.path.splitext(os.path.abspath(__file__))[0] + CONTRACT_SUFFIX
    with open(path, encoding="utf-8") as f:
        return set(json.load(f)["parametros"])


def import_ifcopenshell(folder):
    if folder:
        sys.path.insert(0, folder)
    try:
        import ifcopenshell  # noqa: F401
        import ifcopenshell.api.aggregate  # noqa: F401
        import ifcopenshell.api.context  # noqa: F401
        import ifcopenshell.api.group  # noqa: F401
        import ifcopenshell.api.material  # noqa: F401
        import ifcopenshell.api.project  # noqa: F401
        import ifcopenshell.api.pset  # noqa: F401
        import ifcopenshell.api.root  # noqa: F401
        import ifcopenshell.api.spatial  # noqa: F401
        import ifcopenshell.api.system  # noqa: F401
        import ifcopenshell.api.type  # noqa: F401
        import ifcopenshell.api.unit  # noqa: F401
        import ifcopenshell.guid  # noqa: F401
        import ifcopenshell.util.system  # noqa: F401
        import ifcopenshell.validate  # noqa: F401
    except ImportError as e:
        print(f"{MISSING_MARKER}: {e}", flush=True)
        sys.exit(f"{MISSING_MARKER}: {e}")
    return sys.modules["ifcopenshell"]


def read_doc(path):
    with open(path, encoding="utf-8") as f:
        doc = json.load(f)
    if doc.get("schema") != IFC_SCHEMA or doc["escena"].get("schema") != SCENE_SCHEMA:
        sys.exit(f"{path} is not {IFC_SCHEMA}")
    if len(doc["ifc"]["clases"]) != len(doc["escena"]["objetos"]):
        sys.exit(f"{path}: one IFC class per object is expected")
    return doc


def main():
    jobs = read_jobs(sys.argv)
    if len(jobs) != 1:
        sys.exit("expected one model per process")
    job = jobs[0]
    check_names(job, contract_names())
    ios = import_ifcopenshell(job["ifcopenshell"])
    doc = read_doc(job["escena"])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    writer = Writer(ios, doc)
    writer.build()
    writer.file.write(job["output"])
    summary = check(ios, job["output"], doc)
    with open(job["resumen"], "w", encoding="utf-8") as f:
        json.dump(summary, f, ensure_ascii=False, sort_keys=True)


class Writer:
    def __init__(self, ios, doc):
        self.ios = ios
        self.api = ios.api
        self.doc = doc
        self.scene = doc["escena"]
        self.ifc = doc["ifc"]
        self.seed = self.ifc["proyecto"]["id"]
        self.file = self.api.project.create_file(version="IFC4X3")
        self.styles = {}
        self.materials = {}
        self.types = {}
        self.maps = {}
        self.guids = set()

    def build(self):
        self.project_and_site()
        self.georeference()
        templates = read_templates(self.scene["piezas"])
        self.representation_maps(templates)
        elements = self.objects()
        self.terrain()
        self.systems(elements)
        self.stages(elements)
        self.stable_guids(elements)

    # Project, site, units, contexts

    def project_and_site(self):
        f, api = self.file, self.api
        self.project = api.root.create_entity(f, ifc_class="IfcProject", name=self.ifc["proyecto"]["nombre"])
        units = [
            api.unit.add_si_unit(f, unit_type="LENGTHUNIT"),
            api.unit.add_si_unit(f, unit_type="AREAUNIT"),
            api.unit.add_si_unit(f, unit_type="VOLUMEUNIT"),
            api.unit.add_si_unit(f, unit_type="PLANEANGLEUNIT"),
        ]
        api.unit.assign_unit(f, units=units)
        self.metre = units[0]
        self.model = api.context.add_context(f, context_type="Model")
        self.body = api.context.add_context(
            f, context_type="Model", context_identifier="Body", target_view="MODEL_VIEW", parent=self.model
        )
        self.site = api.root.create_entity(f, ifc_class="IfcSite", name=self.ifc["proyecto"]["nombre"])
        api.aggregate.assign_object(f, products=[self.site], relating_object=self.project)
        self.site.ObjectPlacement = self.placement(None, [0.0, 0.0, 0.0], 0.0)
        self.add_psets(self.project, self.scene["propiedades"], "Redes_Proyecto")

    def georeference(self):
        g = self.ifc["georreferencia"]
        f = self.file
        crs = f.create_entity(
            "IfcProjectedCRS",
            Name=g["nombre"],
            Description=g["descripcion"],
            GeodeticDatum=g["datum_geodesico"],
            VerticalDatum=g.get("datum_vertical"),
            MapUnit=self.metre,
        )
        f.create_entity(
            "IfcMapConversion",
            SourceCRS=self.model,
            TargetCRS=crs,
            Eastings=float(g["este"]),
            Northings=float(g["norte"]),
            OrthogonalHeight=0.0,
            XAxisAbscissa=1.0,
            XAxisOrdinate=0.0,
            Scale=1.0,
        )

    # Geometry

    def placement(self, relative_to, at, turn_deg):
        f = self.file
        a = math.radians(turn_deg)
        axes = f.create_entity(
            "IfcAxis2Placement3D",
            Location=self.point(at),
            Axis=f.create_entity("IfcDirection", DirectionRatios=(0.0, 0.0, 1.0)),
            RefDirection=f.create_entity("IfcDirection", DirectionRatios=(round(math.cos(a), 12), round(math.sin(a), 12), 0.0)),
        )
        return f.create_entity("IfcLocalPlacement", PlacementRelTo=relative_to, RelativePlacement=axes)

    def point(self, q):
        return self.file.create_entity("IfcCartesianPoint", Coordinates=tuple(float(v) for v in q))

    def face_set(self, vertices, triangles, material, colour):
        f = self.file
        points = f.create_entity("IfcCartesianPointList3D", CoordList=vertices)
        index = [tuple(i + 1 for i in t) for t in triangles]
        mesh = f.create_entity("IfcTriangulatedFaceSet", Coordinates=points, CoordIndex=index)
        f.create_entity("IfcStyledItem", Item=mesh, Styles=[self.style(material, colour)])
        return mesh

    def style(self, name, colour, transparency=0.0):
        key = (name, tuple(round(c, 4) for c in colour), transparency)
        if key not in self.styles:
            f = self.file
            rgb = f.create_entity("IfcColourRgb", Red=key[1][0], Green=key[1][1], Blue=key[1][2])
            shading = f.create_entity("IfcSurfaceStyleShading", SurfaceColour=rgb, Transparency=transparency)
            self.styles[key] = f.create_entity("IfcSurfaceStyle", Name=name, Side="BOTH", Styles=[shading])
        return self.styles[key]

    def shape(self, kind, items):
        f = self.file
        rep = f.create_entity(
            "IfcShapeRepresentation",
            ContextOfItems=self.body,
            RepresentationIdentifier="Body",
            RepresentationType=kind,
            Items=items,
        )
        return f.create_entity("IfcProductDefinitionShape", Representations=[rep])

    def representation_maps(self, templates):
        """One map per piece with all its parts and, for pipes, one with the barrel alone."""
        f = self.file
        for piece_id, parts in templates.items():
            barrel_part = self.scene["piezas"][piece_id]["parte_cuerpo"]
            variants = {"entera": parts, "cuerpo": [p for p in parts if p["parte"] == barrel_part]}
            for variant, chosen in variants.items():
                if not chosen:
                    continue
                items = [self.face_set(p["vertices"], p["triangulos"], p["material"], p["color"]) for p in chosen]
                rep = f.create_entity(
                    "IfcShapeRepresentation",
                    ContextOfItems=self.body,
                    RepresentationIdentifier="Body",
                    RepresentationType="Tessellation",
                    Items=items,
                )
                origin = f.create_entity("IfcAxis2Placement3D", Location=self.point([0.0, 0.0, 0.0]))
                self.maps[(piece_id, variant)] = f.create_entity(
                    "IfcRepresentationMap", MappingOrigin=origin, MappedRepresentation=rep
                )

    def mapped(self, piece_id, variant, origin=(0.0, 0.0, 0.0), axes=None, scale_x=1.0):
        f = self.file
        if axes is None:
            operator = f.create_entity("IfcCartesianTransformationOperator3D", LocalOrigin=self.point(origin))
        else:
            operator = f.create_entity(
                "IfcCartesianTransformationOperator3DnonUniform",
                Axis1=f.create_entity("IfcDirection", DirectionRatios=axes[0]),
                Axis2=f.create_entity("IfcDirection", DirectionRatios=axes[1]),
                LocalOrigin=self.point(origin),
                Scale=float(scale_x),
                Axis3=f.create_entity("IfcDirection", DirectionRatios=axes[2]),
                Scale2=1.0,
                Scale3=1.0,
            )
        return f.create_entity("IfcMappedItem", MappingSource=self.maps[(piece_id, variant)], MappingTarget=operator)

    def drawing(self, o):
        d = o["dibujo"]
        kind = d["tipo"]
        if kind == "pieza":
            return self.shape("MappedRepresentation", [self.mapped(d["pieza"], "entera")])
        if kind == "segmentos":
            items = [self.laid(d["pieza"], laid) for laid in d["colocados"]]
            return self.shape("MappedRepresentation", items) if items else None
        if kind == "malla":
            vertices, triangles = indexed(d["vertices"])
            colour = list(redes_mallas.MATERIAL_COLOURS.get(o["material"].lower(), redes_mallas.NEUTRAL_GREY))
            return self.shape("Tessellation", [self.face_set(vertices, triangles, o["material"], colour)])
        return None

    def laid(self, piece_id, laid):
        """One commercial segment: stretched, tilted and turned as `build_scene.py` lays it."""
        turn = Euler((0.0, -math.radians(laid["inclinacion_deg"]), math.radians(laid["giro_deg"])), "XYZ").to_matrix()
        axes = [tuple(round(turn[r][c], 12) for r in range(3)) for c in range(3)]
        variant = "cuerpo" if laid["solo_cuerpo"] and (piece_id, "cuerpo") in self.maps else "entera"
        return self.mapped(piece_id, variant, laid["inicio"], axes, laid["escala_x"])

    # Objects

    def objects(self):
        elements = []
        for o, cls in zip(self.scene["objetos"], self.ifc["clases"]):
            elements.append((o, self.element(o, cls)))
        self.api.spatial.assign_container(self.file, products=[e for _, e in elements], relating_structure=self.site)
        return elements

    def element(self, o, cls):
        api, f = self.api, self.file
        e = api.root.create_entity(f, ifc_class=cls["entidad"], name=o["nombre"])
        e.PredefinedType = cls["tipo_predefinido"]
        if cls.get("tipo_objeto"):
            e.ObjectType = cls["tipo_objeto"]
        e.ObjectPlacement = self.placement(self.site.ObjectPlacement, o["ubicacion"], o["giro_deg"])
        e.Representation = self.drawing(o)
        props = dict(o["propiedades"])
        if cls.get("respaldo"):
            props["redes_clase_ifc_respaldo"] = cls["respaldo"]
        self.add_psets(e, props, OBJECT_PSET)
        if o["material"] != NO_MATERIAL:
            api.material.assign_material(f, products=[e], type="IfcMaterial", material=self.material(o["material"]))
        if o["dibujo"]["tipo"] in ("pieza", "segmentos"):
            self.type_of(e, cls, o["dibujo"]["pieza"])
        return e

    def material(self, name):
        if name not in self.materials:
            self.materials[name] = self.api.material.add_material(self.file, name=name)
        return self.materials[name]

    def type_of(self, e, cls, piece_id):
        """The piece as a type: every occurrence that uses it shares its representation maps."""
        key = (cls["entidad"], cls["tipo_predefinido"], cls.get("tipo_objeto"), piece_id)
        if key not in self.types:
            t = self.api.root.create_entity(self.file, ifc_class=cls["entidad"] + "Type", name=piece_id)
            t.PredefinedType = cls["tipo_predefinido"]
            if cls.get("tipo_objeto"):
                t.ElementType = cls["tipo_objeto"]
            t.RepresentationMaps = [m for (pid, _), m in self.maps.items() if pid == piece_id]
            self.types[key] = t
        self.api.type.assign_type(
            self.file, related_objects=[e], relating_type=self.types[key], should_map_representations=False
        )

    def add_psets(self, product, props, rest_name):
        groups = {}
        for key, value in props.items():
            name, prop = pset_of(key, rest_name)
            groups.setdefault(name, {})[prop] = str(value)
        for name, values in groups.items():
            pset = self.api.pset.add_pset(self.file, product=product, name=name)
            self.api.pset.edit_pset(self.file, pset=pset, properties=values)

    def terrain(self):
        t = self.scene["terreno"]
        if t is None:
            return
        f, api = self.file, self.api
        e = api.root.create_entity(f, ifc_class="IfcGeographicElement", name=f"terreno {t['nombre']}")
        e.PredefinedType = "TERRAIN"
        e.ObjectPlacement = self.placement(self.site.ObjectPlacement, [0.0, 0.0, 0.0], 0.0)
        flat = t["vertices"]
        vertices = [tuple(flat[i:i + 3]) for i in range(0, len(flat), 3)]
        tris = t["triangulos"]
        triangles = [tuple(tris[i:i + 3]) for i in range(0, len(tris), 3)]
        mesh = f.create_entity(
            "IfcTriangulatedFaceSet",
            Coordinates=f.create_entity("IfcCartesianPointList3D", CoordList=vertices),
            CoordIndex=[tuple(i + 1 for i in tri) for tri in triangles],
        )
        f.create_entity(
            "IfcStyledItem", Item=mesh, Styles=[self.style("terreno", t[TERRAIN_COLOUR_KEY], 1.0 - t["opacidad"])]
        )
        e.Representation = self.shape("Tessellation", [mesh])
        api.spatial.assign_container(f, products=[e], relating_structure=self.site)
        self.add_psets(e, t["propiedades"], "Redes_Superficie")
        self.terrain_element = e

    def systems(self, elements):
        f, api = self.file, self.api
        self.system_members = {}
        for network, spec in self.ifc["sistemas"].items():
            system = api.system.add_system(f, ifc_class="IfcDistributionSystem")
            system.Name = spec["nombre"]
            system.PredefinedType = spec["tipo_predefinido"]
            members = [e for o, e in elements if o["red"] == network]
            assignable = [e for e in members if self.ios.util.system.is_assignable(e, system)]
            if assignable:
                api.system.assign_system(f, products=assignable, system=system)
            self.add_psets(system, {"redes_red": network, "redes_fuera_del_sistema": str(len(members) - len(assignable))}, "Redes_Sistema")
            self.system_members[network] = (system, assignable)

    def stages(self, elements):
        """One group per declared construction stage (F19-03, D79), for the 4D schedule in Bonsai."""
        f = self.file
        self.stage_groups = {}
        for stage in self.ifc.get("etapas", []):
            group = self.api.root.create_entity(f, ifc_class=stage["entidad"], name=stage["nombre"])
            group.ObjectType = STAGE_OBJECT_TYPE
            members = [elements[i][1] for i in stage["miembros"]]
            self.api.group.assign_group(f, products=members, group=group)
            self.add_psets(group, {"redes_etapa": stage["nombre"], "redes_fuente": STAGE_SOURCE}, "Redes_Etapa")
            self.stage_groups[stage["nombre"]] = group

    def stable_guids(self, elements):
        """The same object keeps its GlobalId export after export: from the project id and its code."""
        named = {}
        for name, group in self.stage_groups.items():
            named[group.id()] = f"etapa:{name}"
        for o, e in elements:
            named[e.id()] = f"{o['propiedades'].get('redes_clase', '')}:{o['nombre']}"
        for i, root in enumerate(self.file.by_type("IfcRoot")):
            key = named.get(root.id()) or f"{root.is_a()}#{i}"
            root.GlobalId = self.guid(key)

    def guid(self, key):
        value = self.ios.guid.compress(uuid.uuid5(uuid.NAMESPACE_URL, f"redes:{self.seed}:{key}").hex)
        while value in self.guids:
            key += "'"
            value = self.ios.guid.compress(uuid.uuid5(uuid.NAMESPACE_URL, f"redes:{self.seed}:{key}").hex)
        self.guids.add(value)
        return value


def pset_of(key, rest_name):
    for prefix, name in PSET_BY_PREFIX:
        if key.startswith(prefix):
            return name, key[len(prefix):]
    return rest_name, key[len("redes_"):] if key.startswith("redes_") else key


def indexed(flat):
    """A triangle soup as shared vertices and index triples, in the order they first appear."""
    index = {}
    vertices = []
    triangles = []
    corners = []
    for i in range(0, len(flat), 3):
        q = tuple(round(float(v), PRECISION) for v in flat[i:i + 3])
        if q not in index:
            index[q] = len(vertices)
            vertices.append(q)
        corners.append(index[q])
        if len(corners) == 3:
            if len(set(corners)) == 3:
                triangles.append(tuple(corners))
            corners = []
    return vertices, triangles


# Baked pieces, read with Blender's glTF importer


def read_templates(pieces):
    """Each baked `.glb`: its mesh parts in the piece's frame, as `build_scene.py` copies them."""
    templates = {}
    for piece_id in sorted(pieces):
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=pieces[piece_id]["glb"])
        bpy.context.view_layer.update()
        new = sorted(set(bpy.data.objects) - before, key=lambda ob: ob.name)
        templates[piece_id] = [part(ob) for ob in new if ob.type == "MESH" and len(ob.data.polygons) > 0]
    return templates


def part(ob):
    mesh = ob.data
    mesh.calc_loop_triangles()
    world = ob.matrix_world
    vertices = [tuple(round(c, PRECISION) for c in world @ v.co) for v in mesh.vertices]
    triangles = [tuple(t.vertices) for t in mesh.loop_triangles]
    material = mesh.materials[0] if len(mesh.materials) and mesh.materials[0] is not None else None
    name = material.name.rpartition(".")[0] if material and material.name.rpartition(".")[2].isdigit() else (material.name if material else NO_MATERIAL)
    colour = list(material.diffuse_color[:3]) if material else list(redes_mallas.NEUTRAL_GREY)
    return {
        "parte": ob.get("redes_parte"),
        "vertices": vertices,
        "triangulos": triangles,
        "material": name,
        "color": colour,
    }


# Reading the file back


def check(ios, path, doc):
    """The written file opened again with IfcOpenShell: what it holds and whether it validates."""
    g = ios.open(path)
    entities = {}
    for e in g.by_type("IfcElement"):
        entities[e.is_a()] = entities.get(e.is_a(), 0) + 1
    crs = g.by_type("IfcProjectedCRS")
    conversion = g.by_type("IfcMapConversion")
    systems = {}
    for s in g.by_type("IfcDistributionSystem"):
        systems[s.Name] = sum(len(r.RelatedObjects) for r in s.IsGroupedBy)
    stages = {}
    for s in g.by_type("IfcGroup"):
        if s.is_a() == "IfcGroup" and s.ObjectType == STAGE_OBJECT_TYPE:
            stages[s.Name] = sum(len(r.RelatedObjects) for r in s.IsGroupedBy)
    logger = ValidationLog()
    ios.validate.validate(g, logger)
    return {
        "esquema_ifc": g.schema_identifier,
        "entidades": entities,
        "elementos": sum(entities.values()),
        "tipos": len(g.by_type("IfcTypeObject")),
        "sistemas": systems,
        "etapas": stages,
        "materiales": sorted(m.Name for m in g.by_type("IfcMaterial")),
        "crs": crs[0].Name if crs else None,
        "este": conversion[0].Eastings if conversion else None,
        "norte": conversion[0].Northings if conversion else None,
        "psets": len(g.by_type("IfcPropertySet")),
        "errores_validacion": logger.errors[:20],
        "n_errores_validacion": len(logger.errors),
    }


class ValidationLog:
    """What `ifcopenshell.validate` reports, as text."""

    def __init__(self):
        self.errors = []

    def error(self, message, *args):
        self.errors.append(str(message) % args if args else str(message))

    def warning(self, *args):
        pass

    def info(self, *args):
        pass

    def debug(self, *args):
        pass


main()
