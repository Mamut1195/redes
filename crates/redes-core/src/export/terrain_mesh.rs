//! The terrain's TIN in an export (F18-08, D67): its vertices and triangles as they are, moved
//! only to the CRS asked for. Nothing is smoothed, thinned or derived.

use std::fmt::Write as _;

use crate::crs::Reprojection;
use crate::terrain::Terrain;

use super::Dibujo;

/// DXF layer of the terrain's faces.
pub const TERRAIN_LAYER: &str = "TERRENO";
/// ACI colour of [`TERRAIN_LAYER`]: grey, under the network's colours.
const TERRAIN_COLOUR: i16 = 8;

/// A triangle of the TIN: its three vertices (E, N, Z) in the target CRS.
pub type Face = [[f64; 3]; 3];

/// The TIN of a terrain in the target CRS of an export.
#[derive(Clone, Copy)]
pub struct TerrainMesh<'a> {
    pub terrain: &'a Terrain,
    pub to: Option<&'a Reprojection>,
}

impl TerrainMesh<'_> {
    /// Every triangle with its three vertices in the TIN and finite: a triangle citing a vertex
    /// the TIN does not have is left out, never mended.
    pub fn faces(&self) -> impl Iterator<Item = Face> + '_ {
        let moved: Vec<[f64; 3]> = self
            .terrain
            .points
            .iter()
            .map(|q| {
                let (e, n) = self.to.map_or((q.e, q.n), |r| r.apply(q.e, q.n));
                [e, n, q.z]
            })
            .collect();
        self.terrain.tris.iter().filter_map(move |t| {
            let corner = |i: u32| moved.get(i as usize).copied();
            let face = [corner(t[0])?, corner(t[1])?, corner(t[2])?];
            face.iter().flatten().all(|v| v.is_finite()).then_some(face)
        })
    }

    /// The source of the survey behind the TIN, if the terrain kept it.
    pub fn source(&self) -> Option<&str> {
        self.terrain.survey.as_ref().map(|s| s.source.as_str())
    }
}

/// The TIN as 3DFACE entities on [`TERRAIN_LAYER`], the fourth corner repeating the third as R12
/// asks for a triangle. Returns the faces written.
pub(super) fn write_terrain_faces(d: &mut Dibujo, mesh: &TerrainMesh) -> usize {
    d.capa(TERRAIN_LAYER, TERRAIN_COLOUR);
    let mut written = 0;
    for face in mesh.faces() {
        write!(d.ent, "0\n3DFACE\n8\n{TERRAIN_LAYER}\n").ok();
        for (k, v) in face.iter().chain([&face[2]]).enumerate() {
            d.extension(v[0], v[1], v[2]);
            write!(
                d.ent,
                "1{k}\n{:.4}\n2{k}\n{:.4}\n3{k}\n{:.4}\n",
                v[0], v[1], v[2]
            )
            .ok();
        }
        written += 1;
    }
    written
}

/// The TIN as one GeoJSON feature: a MultiPolygon of its triangles with their Z, and what the
/// terrain declares as properties.
pub(super) fn terrain_feature(mesh: &TerrainMesh) -> (String, usize) {
    let mut polygons = String::new();
    let mut written = 0;
    for face in mesh.faces() {
        if written > 0 {
            polygons.push(',');
        }
        polygons.push_str("[[");
        for (k, v) in face.iter().chain([&face[0]]).enumerate() {
            if k > 0 {
                polygons.push(',');
            }
            write!(polygons, "[{},{},{}]", v[0], v[1], v[2]).ok();
        }
        polygons.push_str("]]");
        written += 1;
    }
    let t = mesh.terrain;
    let properties = serde_json::json!({
        "capa": "terreno",
        "nombre": t.name,
        "fuente": mesh.source(),
        "datum_vertical": t.vertical_datum,
        "vertices": t.points.len(),
        "triangulos": written,
    });
    let feature = format!(
        r#"{{"type":"Feature","geometry":{{"type":"MultiPolygon","coordinates":[{polygons}]}},"properties":{properties}}}"#
    );
    (feature, written)
}
