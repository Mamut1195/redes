//! The binary glTF container (`.glb`): the vertex and triangle a mesh is made of and the writer
//! that packs them. It knows no project, so the piece library rewrites a model with it without
//! naming [`crate::gltf`], the project's exporter (F15-15b).

use std::collections::BTreeMap;

use crate::parts;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertice {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

/// Triángulo en coordenadas locales del proyecto (origen restado), listo para un motor 3D.
#[derive(Clone, Copy, Debug)]
pub struct Triangulo {
    pub pos: [[f32; 3]; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    /// Índice en `Malla::familias`.
    pub familia: u16,
}

/// The `.glb` would not fit the format: GLB lengths are `u32`, so 4 GiB at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlbTooLarge {
    pub bytes: u64,
}

impl std::fmt::Display for GlbTooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "el .glb pesaría {} MB y el formato admite 4 096 MB como máximo; exporte sin terreno o por partes",
            self.bytes.div_ceil(1024 * 1024)
        )
    }
}

impl std::error::Error for GlbTooLarge {}

/// Construye un `.glb` a partir de vértices ya agrupados por material/familia.
///
/// Lo usa el importador de la biblioteca para reescribir un modelo ya normalizado (Y-arriba,
/// origen en la base, escala) sin volver a pasar por el proyecto.
pub fn glb_desde_vertices(
    por_familia: &BTreeMap<String, Vec<Vertice>>,
) -> Result<Vec<u8>, GlbTooLarge> {
    let mut glb = GlbDocument::default();
    let primitives = por_familia
        .iter()
        .filter(|(_, verts)| !verts.is_empty())
        .map(|(family, verts)| glb.primitive(family, Source::Vertices(verts)))
        .collect();
    glb.root_mesh = Some(glb.add_mesh("redes", primitives));
    glb.write()
}

/// Where a primitive takes its vertices from. Writing reads the source again instead of keeping a
/// copy: the `.glb` is written once, with no intermediate buffers.
pub(crate) enum Source<'a> {
    Vertices(&'a [Vertice]),
    /// Static triangles, lowered by `z0`.
    Triangles(Vec<&'a Triangulo>, f64),
    /// A piece mesh in its local frame; its node carries the translation.
    Piece(&'a parts::Mesh),
}

impl Source<'_> {
    fn vertex_count(&self) -> usize {
        match self {
            Source::Vertices(v) => v.len(),
            Source::Triangles(t, _) => t.len() * 3,
            Source::Piece(m) => m.tris.len() * 3,
        }
    }

    fn for_each_vertex(&self, mut f: impl FnMut(&Vertice)) {
        match self {
            Source::Vertices(vertices) => vertices.iter().for_each(f),
            Source::Triangles(tris, z0) => {
                for t in tris {
                    for pos in t.pos {
                        let lowered = [pos[0], pos[1], (pos[2] as f64 - z0) as f32];
                        f(&Vertice {
                            pos: lowered,
                            normal: t.normal,
                            color: t.color,
                        });
                    }
                }
            }
            Source::Piece(mesh) => {
                for t in &mesh.tris {
                    let normal = normal_de(t.p);
                    let color = [t.color[0], t.color[1], t.color[2]];
                    for pos in t.p {
                        f(&Vertice { pos, normal, color });
                    }
                }
            }
        }
    }
}

pub(crate) struct GlbPrimitive<'a> {
    material: usize,
    source: Source<'a>,
}

struct GlbMesh<'a> {
    name: String,
    primitives: Vec<GlbPrimitive<'a>>,
}

pub(crate) struct GlbNode {
    pub(crate) name: String,
    pub(crate) mesh: usize,
    pub(crate) translation: [f32; 3],
}

struct GlbMaterial {
    name: String,
    colour_sum: [f64; 3],
    vertices: usize,
}

/// A `.glb` under construction: the root node (Z-up to Y-up, with the optional root mesh) and its
/// child nodes.
#[derive(Default)]
pub(crate) struct GlbDocument<'a> {
    materials: Vec<GlbMaterial>,
    material_of: BTreeMap<String, usize>,
    meshes: Vec<GlbMesh<'a>>,
    pub(crate) root_mesh: Option<usize>,
    pub(crate) nodes: Vec<GlbNode>,
}

const GLB_HEADER_BYTES: u64 = 12 + 8 + 8;

/// GLB lengths are `u32`: a larger file cannot be written.
fn check_glb_size(total: u64) -> Result<u32, GlbTooLarge> {
    u32::try_from(total).map_err(|_| GlbTooLarge { bytes: total })
}

impl<'a> GlbDocument<'a> {
    pub(crate) fn primitive(&mut self, family: &str, source: Source<'a>) -> GlbPrimitive<'a> {
        let material = match self.material_of.get(family) {
            Some(m) => *m,
            None => {
                self.materials.push(GlbMaterial {
                    name: family.to_string(),
                    colour_sum: [0.0; 3],
                    vertices: 0,
                });
                self.material_of
                    .insert(family.to_string(), self.materials.len() - 1);
                self.materials.len() - 1
            }
        };
        GlbPrimitive { material, source }
    }

    pub(crate) fn add_mesh(&mut self, name: &str, primitives: Vec<GlbPrimitive<'a>>) -> usize {
        self.meshes.push(GlbMesh {
            name: name.to_string(),
            primitives,
        });
        self.meshes.len() - 1
    }

    /// Lays out the binary chunk, writes the JSON and then streams every vertex straight into the
    /// output: one copy of the geometry instead of three.
    pub(crate) fn write(mut self) -> Result<Vec<u8>, GlbTooLarge> {
        let mut views = Vec::new();
        let mut accessors = Vec::new();
        let mut meshes = Vec::new();
        let mut bin_len = 0u64;
        for mesh in &self.meshes {
            let mut primitives = Vec::new();
            for prim in &mesh.primitives {
                let count = prim.source.vertex_count();
                let (min, max) =
                    bounds_and_colour(&prim.source, &mut self.materials[prim.material]);
                let base = accessors.len();
                for (k, extra) in [Some((min, max)), None, None].into_iter().enumerate() {
                    let bytes = count as u64 * 12;
                    views.push(format!(
                        r#"{{"buffer":0,"byteOffset":{bin_len},"byteLength":{bytes},"target":34962}}"#
                    ));
                    bin_len += bytes;
                    let range = extra
                        .map(|(mn, mx)| {
                            format!(
                                r#","min":[{},{},{}],"max":[{},{},{}]"#,
                                mn[0], mn[1], mn[2], mx[0], mx[1], mx[2]
                            )
                        })
                        .unwrap_or_default();
                    accessors.push(format!(
                        r#"{{"bufferView":{},"componentType":5126,"count":{count},"type":"VEC3"{range}}}"#,
                        base + k
                    ));
                }
                primitives.push(format!(
                    r#"{{"attributes":{{"POSITION":{base},"NORMAL":{},"COLOR_0":{}}},"material":{},"mode":4}}"#,
                    base + 1,
                    base + 2,
                    prim.material
                ));
            }
            meshes.push(format!(
                r#"{{"name":{},"primitives":[{}]}}"#,
                json_string(&mesh.name),
                primitives.join(",")
            ));
        }
        let mut json = self.json(&meshes, &accessors, &views, bin_len).into_bytes();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let total = check_glb_size(GLB_HEADER_BYTES + json.len() as u64 + bin_len)?;

        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&0x4654_6C67u32.to_le_bytes()); // "glTF"
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&total.to_le_bytes());
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // "JSON"
        out.extend_from_slice(&json);
        out.extend_from_slice(&(bin_len as u32).to_le_bytes());
        out.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // "BIN\0"
        for prim in self.meshes.iter().flat_map(|m| &m.primitives) {
            let attributes: [fn(&Vertice) -> [f32; 3]; 3] = [|v| v.pos, |v| v.normal, |v| v.color];
            for attribute in attributes {
                prim.source.for_each_vertex(|v| {
                    for c in attribute(v) {
                        out.extend_from_slice(&c.to_le_bytes());
                    }
                });
            }
        }
        debug_assert_eq!(out.len(), total as usize);
        Ok(out)
    }

    fn json(
        &self,
        meshes: &[String],
        accessors: &[String],
        views: &[String],
        bin_len: u64,
    ) -> String {
        let mut root = r#"{"name":"Redes""#.to_string();
        if let Some(mesh) = self.root_mesh {
            root.push_str(&format!(r#","mesh":{mesh}"#));
        }
        root.push_str(r#","rotation":[-0.7071068,0.0,0.0,0.7071068]"#);
        if !self.nodes.is_empty() {
            let children: Vec<String> = (1..=self.nodes.len()).map(|i| i.to_string()).collect();
            root.push_str(&format!(r#","children":[{}]"#, children.join(",")));
        }
        root.push('}');
        let nodes = std::iter::once(root).chain(self.nodes.iter().map(|n| {
            let [x, y, z] = n.translation;
            format!(
                r#"{{"name":{},"mesh":{},"translation":[{x},{y},{z}]}}"#,
                json_string(&n.name),
                n.mesh
            )
        }));
        let materials = self.materials.iter().map(|m| {
            let c = m.colour_sum.map(|s| (s / m.vertices.max(1) as f64) as f32);
            format!(
                r#"{{"name":{},"pbrMetallicRoughness":{{"baseColorFactor":[{},{},{},1.0],"metallicFactor":0.0,"roughnessFactor":0.9}},"doubleSided":true,"extensions":{{"KHR_materials_unlit":{{}}}}}}"#,
                json_string(&m.name),
                c[0],
                c[1],
                c[2]
            )
        });
        format!(
            r#"{{"asset":{{"version":"2.0","generator":"Redes"}},"extensionsUsed":["KHR_materials_unlit"],"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{}],"meshes":[{}],"materials":[{}],"accessors":[{}],"bufferViews":[{}],"buffers":[{{"byteLength":{bin_len}}}]}}"#,
            nodes.collect::<Vec<_>>().join(","),
            meshes.join(","),
            materials.collect::<Vec<_>>().join(","),
            accessors.join(","),
            views.join(","),
        )
    }
}

fn bounds_and_colour(source: &Source<'_>, material: &mut GlbMaterial) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    source.for_each_vertex(|v| {
        for k in 0..3 {
            min[k] = min[k].min(v.pos[k]);
            max[k] = max[k].max(v.pos[k]);
            material.colour_sum[k] += v.color[k] as f64;
        }
        material.vertices += 1;
    });
    (min, max)
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

/// The unit normal of a triangle (counter-clockwise front).
pub(crate) fn normal_de(tri: [[f32; 3]; 3]) -> [f32; 3] {
    let u = [
        tri[1][0] - tri[0][0],
        tri[1][1] - tri[0][1],
        tri[1][2] - tri[0][2],
    ];
    let v = [
        tri[2][0] - tri[0][0],
        tri[2][1] - tri[0][1],
        tri[2][2] - tri[0][2],
    ];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
    [n[0] / l, n[1] / l, n[2] / l]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glb_over_4_gib_is_an_error() {
        assert_eq!(check_glb_size(1_000), Ok(1_000));
        assert_eq!(check_glb_size(u32::MAX as u64), Ok(u32::MAX));
        let too_large = check_glb_size(u32::MAX as u64 + 1).expect_err("over 4 GiB");
        assert!(too_large.to_string().contains("4 096 MB"), "{too_large}");
    }
}
