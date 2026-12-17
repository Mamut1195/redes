//! Contrato del CLI: todo comando responde un sobre JSON y un código de salida estable.
//!
//! Estas pruebas ejecutan el binario real (`CARGO_BIN_EXE_redes`), así que cubren lo que un agente
//! ve: `stdout`, `stderr` y el código de salida.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_redes")
}

struct Salida {
    codigo: i32,
    stdout: String,
    stderr: String,
}

fn corre(args: &[&str], dir: &Path) -> Salida {
    let out = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("ejecuta el binario");
    Salida {
        codigo: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

fn sobre(s: &Salida) -> serde_json::Value {
    serde_json::from_str(&s.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout no es un sobre JSON ({e}): {:?} / stderr {:?}",
            s.stdout, s.stderr
        )
    })
}

#[test]
fn todo_sobre_declara_su_esquema_y_su_ok() {
    let d = scratch_dir("esquema");
    let s = corre(&["esquema"], &d);
    let j = sobre(&s);
    assert_eq!(j["schema"], "redes.envelope/1");
    assert_eq!(j["ok"], true);
    assert_eq!(j["command"], "esquema");
    assert_eq!(s.codigo, 0);
    // Los formatos de salida incluyen el acta (F13-04) y las cantidades.
    let salida: Vec<&str> = j["data"]["formatos"]["salida"]
        .as_array()
        .expect("formatos.salida")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    for f in [
        "dxf",
        "geojson",
        "glb",
        "svg",
        "csv (cantidades)",
        "csv (acta)",
        "html (acta)",
    ] {
        assert!(salida.contains(&f), "falta {f} en formatos.salida");
    }
}

#[test]
fn capacidades_publica_el_registro_completo() {
    let d = scratch_dir("capacidades");
    let j = sobre(&corre(&["capacidades"], &d));
    let familias = j["data"]["familias"].as_array().expect("familias");
    assert_eq!(familias.len(), 47, "el registro tiene 47 familias");
    let subtipos: usize = familias
        .iter()
        .map(|f| f["subtipos"].as_array().map(|s| s.len()).unwrap_or(0))
        .sum();
    // The council of 30/11 removed four subtypes without a source (F20-02); RD-I5 added the
    // storm tank; RD-M9 (D81) the dismantling joint, the flange adapter and the road culvert;
    // F20-07b (D87 e, D90) the trickling filter with the six load classes of RAS table E.4.20.
    assert_eq!(subtipos, 321, "y 321 subtipos");
}

/// Every `familia:subtipo` an ingestion or catalogue skill cites, as written in its tables
/// (`saneamiento.bombeo:camara_humeda`). Placeholders (`:<pregunta>`, `colector_<sistema>`) are
/// left out: they name no subtype.
fn subtypes_cited_in_skills() -> Vec<(String, String, String)> {
    let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
    let mut pending = vec![skills];
    let mut cited = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("skills folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                let text = std::fs::read_to_string(&path).expect("skill text");
                for (family, subtype) in family_subtype_pairs(&text) {
                    cited.push((path.display().to_string(), family, subtype));
                }
            }
        }
    }
    cited
}

fn family_subtype_pairs(text: &str) -> Vec<(String, String)> {
    let is_key = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let mut pairs = Vec::new();
    for domain in ["agua.", "saneamiento.", "comun."] {
        for (at, _) in text.match_indices(domain) {
            if text[..at].chars().next_back().is_some_and(is_key) {
                continue;
            }
            let rest = &text[at + domain.len()..];
            let name_len = rest.find(|c: char| !is_key(c)).unwrap_or(rest.len());
            let Some(after) = rest[name_len..].strip_prefix(':') else {
                continue;
            };
            let sub_len = after.find(|c: char| !is_key(c)).unwrap_or(after.len());
            if sub_len == 0 || after[sub_len..].starts_with('<') {
                continue;
            }
            pairs.push((
                format!("{domain}{}", &rest[..name_len]),
                after[..sub_len].to_string(),
            ));
        }
    }
    pairs
}

/// RD-I5: a reviewer found by hand a subtype the SWMM reference cited and the registry did not
/// have, so the objects were discarded. Every one the skills cite must be in `redes esquema`.
#[test]
fn every_subtype_the_skills_cite_is_in_the_schema() {
    let d = scratch_dir("subtipos-skills");
    let schema = sobre(&corre(&["esquema"], &d));
    let registry: std::collections::BTreeSet<(String, String)> = schema["data"]["familias"]
        .as_array()
        .expect("familias")
        .iter()
        .flat_map(|f| {
            let family = f["clave"].as_str().unwrap_or_default().to_string();
            f["subtipos"]
                .as_array()
                .into_iter()
                .flatten()
                .map(move |t| {
                    (
                        family.clone(),
                        t["clave"].as_str().unwrap_or_default().into(),
                    )
                })
        })
        .collect();
    let cited = subtypes_cited_in_skills();
    assert!(cited.len() > 30, "only {} citations read", cited.len());
    // `plan.md` cites this retired key as the example of what is discarded (docs/20 §8.1).
    let cited_as_retired = [("agua.captacion".to_string(), "toma_rio".to_string())];
    let missing: Vec<_> = cited
        .iter()
        .filter(|(_, f, s)| {
            let key = (f.clone(), s.clone());
            !registry.contains(&key) && !cited_as_retired.contains(&key)
        })
        .collect();
    assert!(missing.is_empty(), "not in the registry: {missing:?}");
}

#[test]
fn sin_proyecto_el_error_es_e_proj_not_found_y_codigo_4() {
    let d = scratch_dir("sinproyecto");
    // El CLI busca `*.redes` hacia arriba; un resto de pruebas anteriores en %TEMP% haría que este
    // caso pasara por la razón equivocada. Se limpian solo los de la carpeta temporal.
    if let Some(Ok(entradas)) = d.parent().map(std::fs::read_dir) {
        for e in entradas.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "redes") {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    let s = corre(&["objeto", "lista"], &d);
    let j = sobre(&s);
    assert_eq!(j["ok"], false);
    assert_eq!(j["diagnostics"][0]["code"], "E_PROJ_NOT_FOUND");
    assert_eq!(s.codigo, 4);
}

#[test]
fn un_proyecto_nuevo_se_crea_y_se_puede_leer() {
    let d = scratch_dir("nuevo");
    let ruta = d.join("p.redes");
    let j = sobre(&corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "Prueba",
            "--crs",
            "EPSG:32717",
            "--salida",
            ruta.to_str().unwrap(),
        ],
        &d,
    ));
    assert_eq!(j["ok"], true);
    assert!(ruta.exists(), "el archivo se escribió");
    let j = sobre(&corre(
        &["-p", ruta.to_str().unwrap(), "proyecto", "info"],
        &d,
    ));
    assert_eq!(j["ok"], true);
    assert_eq!(j["project"]["name"], "Prueba");
}

#[test]
fn aprobar_un_objeto_inexistente_devuelve_e_state_not_found() {
    let d = scratch_dir("aprobar");
    let ruta = d.join("c.redes");
    corre(
        &[
            "proyecto",
            "catalogo",
            "--salida",
            ruta.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    let s = corre(
        &[
            "-p",
            ruta.to_str().unwrap(),
            "objeto",
            "aprobar",
            "--codigo",
            "NO-EXISTE",
        ],
        &d,
    );
    let j = sobre(&s);
    assert_eq!(j["ok"], false);
    assert_eq!(j["diagnostics"][0]["code"], "E_STATE_NOT_FOUND");
    assert_eq!(s.codigo, 4);
}

#[test]
fn un_archivo_ilegible_da_e_io_not_found_y_codigo_7() {
    let d = scratch_dir("ilegible");
    let ruta = d.join("p.redes");
    corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "x",
            "--crs",
            "EPSG:32717",
            "--salida",
            ruta.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    let s = corre(
        &[
            "-p",
            ruta.to_str().unwrap(),
            "importar",
            "plan",
            "--archivo",
            d.join("no-existe.json").to_str().unwrap(),
        ],
        &d,
    );
    let j = sobre(&s);
    assert_eq!(j["ok"], false);
    assert_eq!(j["diagnostics"][0]["code"], "E_IO_NOT_FOUND");
    assert_eq!(s.codigo, 7);
}

#[test]
fn dry_run_no_escribe_ni_un_archivo() {
    let d = scratch_dir("dry");
    let ruta = d.join("c.redes");
    corre(
        &[
            "proyecto",
            "catalogo",
            "--salida",
            ruta.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    let dxf = d.join("salida.dxf");
    let j = sobre(&corre(
        &[
            "-p",
            ruta.to_str().unwrap(),
            "--dry-run",
            "exportar",
            "dxf",
            "--salida",
            dxf.to_str().unwrap(),
        ],
        &d,
    ));
    assert_eq!(j["ok"], true);
    assert_eq!(j["data"]["dry_run"], true);
    assert!(!dxf.exists(), "con --dry-run no se escribe");
}

#[test]
fn quiet_no_imprime_nada_y_pretty_indenta() {
    let d = scratch_dir("salidas");
    let ruta = d.join("c.redes");
    let s = corre(
        &[
            "proyecto",
            "catalogo",
            "--salida",
            ruta.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    assert_eq!(s.codigo, 0);
    assert!(s.stdout.trim().is_empty(), "--quiet no imprime");

    let s = corre(
        &["-p", ruta.to_str().unwrap(), "--pretty", "proyecto", "info"],
        &d,
    );
    assert!(s.stdout.contains("\n  "), "--pretty indenta");
    assert!(sobre(&s)["ok"].as_bool().unwrap());
}

#[test]
fn el_dxf_sale_y_vuelve_por_el_cli() {
    let d = scratch_dir("dxf");
    let ruta = d.join("c.redes");
    corre(
        &[
            "proyecto",
            "catalogo-total",
            "--salida",
            ruta.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    let dxf = d.join("c.dxf");
    let j = sobre(&corre(
        &[
            "-p",
            ruta.to_str().unwrap(),
            "exportar",
            "dxf",
            "--salida",
            dxf.to_str().unwrap(),
        ],
        &d,
    ));
    assert_eq!(j["ok"], true, "exporta: {j}");
    assert!(dxf.exists());

    let vuelta = d.join("v.redes");
    corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "vuelta",
            "--crs",
            "EPSG:32717",
            "--salida",
            vuelta.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    let j = sobre(&corre(
        &[
            "-p",
            vuelta.to_str().unwrap(),
            "importar",
            "dxf",
            "--archivo",
            dxf.to_str().unwrap(),
        ],
        &d,
    ));
    assert_eq!(j["ok"], true, "importa: {j}");
    assert!(j["data"]["nodos"].as_u64().unwrap() >= 40);
    assert_eq!(j["data"]["descartados"].as_u64().unwrap(), 0);
}

#[test]
fn cantidades_publica_filas_y_totales() {
    let d = scratch_dir("cantidades");
    let ruta = d.join("cad.redes");
    corre(
        &[
            "proyecto",
            "cadena",
            "--salida",
            ruta.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    let j = sobre(&corre(&["-p", ruta.to_str().unwrap(), "cantidades"], &d));
    assert_eq!(j["ok"], true);
    let filas = j["data"]["filas"].as_array().expect("filas");
    assert!(!filas.is_empty());
    let totales = j["data"]["totales"].as_array().expect("totales");
    assert!(totales.iter().any(|t| t["unidad"] == "m"));
}

/// The template's three manholes with declared volumes and areas: one in m³ with its source,
/// one area without source and one volume in litres. Returns the project path.
fn template_with_declared_measures(d: &Path) -> PathBuf {
    let ruta = d.join("p.redes");
    corre(
        &[
            "proyecto",
            "plantilla",
            "--salida",
            ruta.to_str().unwrap(),
            "--quiet",
        ],
        d,
    );
    let mut j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    let datos = [
        ("PZ-001", "volumen_m3", 2.0, "m3", "SWMM"),
        ("PZ-002", "area_m2", 9.0, "m2", ""),
        ("PZ-003", "volumen_m3", 3400.0, "L", "SWMM"),
    ];
    for (code, key, valor, unidad, fuente) in datos {
        let node = j["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|n| n["code"] == code)
            .unwrap_or_else(|| panic!("the template has {code}"));
        node["datos"][key] =
            serde_json::json!({ "valor": valor, "unidad": unidad, "fuente": fuente });
    }
    std::fs::write(&ruta, serde_json::to_string_pretty(&j).unwrap()).unwrap();
    ruta
}

/// Audit PRU-11: what `cantidades` publishes for the declared measures (docs/04): a figure Redes
/// does not read is `—` with why in `medidas_ilegibles`, and a row that adds part of a family says
/// how many of how many objects and names its real source.
#[test]
fn quantities_publish_unreadable_measures_and_partial_rows() {
    let d = scratch_dir("cantidades-contrato-medidas");
    let ruta = template_with_declared_measures(&d);
    let project: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    let manholes = project["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["family"] == "saneamiento.pozo" && n["deleted"] == false)
        .count();
    let j = sobre(&corre(&["-p", ruta.to_str().unwrap(), "cantidades"], &d));
    assert_eq!(j["ok"], true, "{j}");
    assert_eq!(
        j["data"]["medidas_ilegibles"],
        serde_json::json!([
            {
                "objeto": "PZ-002",
                "grupo": "area",
                "cantidad": "—",
                "motivo": "área declarada que Redes no lee: un número ≥ 0 en m2 con su fuente",
            },
            {
                "objeto": "PZ-003",
                "grupo": "volumen",
                "cantidad": "—",
                "motivo": "volumen declarado que Redes no lee: un número ≥ 0 en m3 con su fuente",
            },
        ])
    );
    let volumes: Vec<_> = j["data"]["filas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["grupo"] == "volumen")
        .collect();
    assert_eq!(volumes.len(), 1, "{volumes:?}");
    assert_eq!(
        volumes[0]["clave"],
        format!("saneamiento.pozo · 1 de {manholes} objetos")
    );
    assert_eq!(volumes[0]["fuente"], "SWMM");
    assert_eq!(volumes[0]["unidad"], "m3");
    assert_eq!(volumes[0]["cantidad"], 2.0);
}

/// Audit ING-10: `--grupo volumen` or `--grupo area` gives both declared measures, as
/// `quantity_rows` does, so no unreadable measure is lost by the filter.
#[test]
fn the_volume_and_area_groups_list_every_unreadable_measure() {
    let d = scratch_dir("cantidades-ilegibles-grupo");
    let ruta = template_with_declared_measures(&d);
    for grupo in ["volumen", "area"] {
        let j = sobre(&corre(
            &["-p", ruta.to_str().unwrap(), "cantidades", "--grupo", grupo],
            &d,
        ));
        assert_eq!(j["ok"], true, "{j}");
        let objects: Vec<_> = j["data"]["medidas_ilegibles"]
            .as_array()
            .expect("medidas_ilegibles")
            .iter()
            .map(|m| (m["objeto"].as_str().unwrap(), m["grupo"].as_str().unwrap()))
            .collect();
        assert_eq!(
            objects,
            vec![("PZ-002", "area"), ("PZ-003", "volumen")],
            "--grupo {grupo}"
        );
    }
    let j = sobre(&corre(
        &[
            "-p",
            ruta.to_str().unwrap(),
            "cantidades",
            "--grupo",
            "longitud",
        ],
        &d,
    ));
    assert_eq!(j["data"]["medidas_ilegibles"], serde_json::json!([]));
}

#[test]
fn una_familia_inexistente_no_rompe_el_esquema() {
    let d = scratch_dir("familia");
    let j = sobre(&corre(&["esquema"], &d));
    // `esquema` no filtra por familia: publica el registro y no falla.
    assert_eq!(j["ok"], true);
    assert!(
        j["data"]["familias"]
            .as_array()
            .is_some_and(|f| !f.is_empty())
    );
}

/// Un atributo de lista publica sus valores admitidos: el agente no los adivina (F12-15).
#[test]
fn el_esquema_lista_los_valores_de_los_atributos_de_lista() {
    let d = scratch_dir("valores");
    let j = sobre(&corre(&["esquema", "--familia", "saneamiento.tuberia"], &d));
    let fam = j["data"]["familias"]
        .as_array()
        .and_then(|f| f.iter().find(|x| x["clave"] == "saneamiento.tuberia"))
        .expect("familia");
    let attr = |k: &str| {
        fam["atributos"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["clave"] == k))
            .cloned()
            .expect(k)
    };
    let seccion = attr("seccion");
    assert_eq!(seccion["tipo"], "enum");
    let valores: Vec<&str> = seccion["valores"]
        .as_array()
        .expect("valores")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(valores.contains(&"ovoide") && valores.contains(&"circular"));
    assert!(
        attr("rugosidad_n")["valores"].is_null(),
        "un número no tiene lista"
    );
}

/// `--dry-run` de `importar plan` valida de verdad: el mismo informe que la importación (altas,
/// descartes con motivo, avisos y errores) y el proyecto intacto (F12-15).
#[test]
fn importar_plan_en_seco_da_el_informe_completo_sin_escribir() {
    let d = scratch_dir("plan-seco");
    let ruta = d.join("p.redes");
    let r = ruta.to_str().unwrap();
    corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "x",
            "--crs",
            "EPSG:32717",
            "--salida",
            r,
            "--quiet",
        ],
        &d,
    );
    let antes = std::fs::read_to_string(&ruta).unwrap();
    let plan = d.join("plan.json");
    std::fs::write(
        &plan,
        serde_json::json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "x", "crs": "EPSG:32717" },
            "objetos": [
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota": 2500.0 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796000.0 },
                { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "desde": "P1", "hasta": "P9", "diametro_mm": 200 }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let p = plan.to_str().unwrap();
    let seco = sobre(&corre(
        &["-p", r, "--dry-run", "importar", "plan", "--archivo", p],
        &d,
    ));
    assert_eq!(seco["ok"], true, "{seco}");
    let datos = &seco["data"];
    assert_eq!(datos["dry_run"], true);
    assert_eq!(datos["guardado"], false);
    assert_eq!(datos["nodos"], 1);
    assert_eq!(datos["arcos"], 0);
    let descartes = datos["detalle_descartes"].to_string();
    assert!(
        descartes.contains("P2") && descartes.contains("sin ninguna cota"),
        "{descartes}"
    );
    assert!(
        descartes.contains("C1") && descartes.contains("P9"),
        "{descartes}"
    );
    assert!(datos["avisos"].as_u64().unwrap() > 0, "{datos}");
    assert_eq!(
        std::fs::read_to_string(&ruta).unwrap(),
        antes,
        "el proyecto no se toca"
    );
    // La importación real da el mismo informe.
    let real = sobre(&corre(&["-p", r, "importar", "plan", "--archivo", p], &d));
    for k in ["nodos", "arcos", "detalle_descartes", "detalle_avisos"] {
        assert_eq!(real["data"][k], datos[k], "{k}");
    }
    assert_ne!(std::fs::read_to_string(&ruta).unwrap(), antes);

    // Un plan roto falla igual en seco: E_FMT_CAMPO con la sugerencia, código 7.
    std::fs::write(
        &plan,
        r#"{"schema":"redes.plan/1","proyecto":{"nombre":"x","crs":"EPSG:32717"},
            "objetos":[{"tipo":"nodo","codigo":"P1","familia":"saneamiento.pozo","e":760000.0,"n":9796000.0,"solera":2500.0}]}"#,
    )
    .unwrap();
    let s = corre(
        &["-p", r, "--dry-run", "importar", "plan", "--archivo", p],
        &d,
    );
    let j = sobre(&s);
    assert_eq!(j["ok"], false, "{j}");
    assert_eq!(j["diagnostics"][0]["code"], "E_FMT_CAMPO");
    assert!(
        j["diagnostics"][0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("«solera» (¿quiso decir «cota»?)")),
        "{j}"
    );
    assert_eq!(s.codigo, 7);
}

/// RD-M5b, D30: `objeto lista` says what each link length measures, with the plan one beside.
#[test]
fn the_object_list_says_what_each_length_measures() {
    let d = scratch_dir("lista-longitudes");
    let ruta = d.join("cad.redes");
    let r = ruta.to_str().unwrap();
    corre(&["proyecto", "cadena", "--salida", r, "--quiet"], &d);
    let lista = sobre(&corre(&["-p", r, "objeto", "lista"], &d));
    let links: Vec<&serde_json::Value> = lista["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter(|i| i.get("longitud_m").is_some())
        .collect();
    assert!(!links.is_empty());
    let along_slope = links.iter().any(|l| {
        l["longitud_medida"]
            .as_str()
            .is_some_and(|m| m.starts_with("3D"))
            && l["longitud_m"].as_f64() > l["longitud_planta_m"].as_f64()
    });
    assert!(along_slope, "the chain demo has links in slope");
    for l in links {
        let measure = l["longitud_medida"].as_str().unwrap_or_default();
        assert!(
            measure.starts_with("3D de cuadrícula")
                || measure.starts_with("en planta de cuadrícula"),
            "{l}"
        );
        let (main, plan) = (l["longitud_m"].as_f64(), l["longitud_planta_m"].as_f64());
        assert!(main.is_some() && plan.is_some(), "{l}");
        if measure.starts_with("en planta") {
            assert_eq!(main, plan, "{l}");
        }
    }
}

#[test]
fn aprobar_el_proyecto_con_observados_devuelve_e_state_observed() {
    let d = scratch_dir("aprobar-obs");
    let ruta = d.join("cad.redes");
    let r = ruta.to_str().unwrap();
    corre(&["proyecto", "cadena", "--salida", r, "--quiet"], &d);
    let lista = sobre(&corre(&["-p", r, "objeto", "lista"], &d));
    let codigos: Vec<String> = lista["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| i["codigo"].as_str().unwrap().to_string())
        .collect();
    assert!(codigos.len() > 1);
    for (i, c) in codigos.iter().enumerate() {
        let mut args = vec!["-p", r, "objeto"];
        if i == 0 {
            args.extend(["observar", "--codigo", c, "--texto", "Revisar"]);
        } else {
            args.extend(["aprobar", "--codigo", c]);
        }
        let j = sobre(&corre(&args, &d));
        assert_eq!(j["ok"], true, "{args:?}: {j}");
    }
    let s = corre(&["-p", r, "proyecto", "aprobar"], &d);
    let j = sobre(&s);
    assert_eq!(j["ok"], false, "{j}");
    assert_eq!(j["diagnostics"][0]["code"], "E_STATE_OBSERVED");
    assert_eq!(s.codigo, 3);
    // Resuelto el observado (cerrando su observación al aprobar), el proyecto sí se aprueba.
    let j = sobre(&corre(
        &[
            "-p",
            r,
            "objeto",
            "aprobar",
            "--codigo",
            &codigos[0],
            "--cerrar-todas",
            "Corregido",
        ],
        &d,
    ));
    assert_eq!(j["ok"], true, "{j}");
    // With --dry-run the rule answers and nothing is written.
    let antes = std::fs::read_to_string(&ruta).unwrap();
    let j = sobre(&corre(&["--dry-run", "-p", r, "proyecto", "aprobar"], &d));
    assert_eq!(j["ok"], true, "{j}");
    assert_eq!(j["data"]["dry_run"], true, "{j}");
    assert_eq!(std::fs::read_to_string(&ruta).unwrap(), antes);
    let j = sobre(&corre(&["-p", r, "proyecto", "aprobar"], &d));
    assert_eq!(j["ok"], true, "{j}");
    assert_eq!(j["data"]["estado"], "aprobado", "{j}");
    // El diario anota el comando completo: qué objeto se aprobó y la aprobación del proyecto.
    let comandos = journal_commands(&ruta);
    assert!(
        comandos.contains(&serde_json::json!({"op": "aprobar_objeto", "codigo": codigos[1]})),
        "{comandos:?}"
    );
    assert_eq!(
        comandos.last().unwrap(),
        &serde_json::json!({"op": "aprobar_proyecto"})
    );
}

/// The commands of the saved journal, as JSON (F15-14a).
fn journal_commands(project: &std::path::Path) -> Vec<serde_json::Value> {
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap();
    saved["journal"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["comando"].clone())
        .collect()
}

/// F13-03: las observaciones se añaden (no se sobrescriben), se cierran por id, se listan con su
/// historial; aprobar con abiertas falla con `E_STATE_OBS_ABIERTAS` y el journal anota código e id.
#[test]
fn las_observaciones_tienen_historial() {
    let d = scratch_dir("observaciones");
    let ruta = d.join("obs.redes");
    let r = ruta.to_str().unwrap();
    corre(&["proyecto", "demo", "--salida", r, "--quiet"], &d);
    let p: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    let pz = p["nodes"][0]["code"].as_str().unwrap().to_string();
    let cl = p["links"][0]["code"].as_str().unwrap().to_string();
    let (pz, cl) = (pz.as_str(), cl.as_str());
    let ok = |args: &[&str]| {
        let mut v = vec!["-p", r, "objeto"];
        v.extend_from_slice(args);
        let s = corre(&v, &d);
        let j = sobre(&s);
        assert_eq!(j["ok"], true, "{v:?}: {j}");
        assert_eq!(s.codigo, 0);
        j
    };
    let falla = |args: &[&str], codigo: &str, salida: i32| {
        let mut v = vec!["-p", r, "objeto"];
        v.extend_from_slice(args);
        let s = corre(&v, &d);
        let j = sobre(&s);
        assert_eq!(j["ok"], false, "{v:?}: {j}");
        assert_eq!(j["error"]["code"], codigo, "{j}");
        assert_eq!(s.codigo, salida, "{j}");
    };

    // Dos objetos observados, cada uno con su observación #1 abierta.
    ok(&[
        "observar",
        "--codigo",
        pz,
        "--texto",
        "Tapa desplazada 0,5 m respecto al plano",
    ]);
    ok(&["observar", "--codigo", cl, "--texto", "Revisar pendiente"]);
    let j = ok(&["observaciones", "--codigo", pz]);
    assert_eq!(j["data"]["abiertas"], 1);
    assert_eq!(
        j["data"]["observaciones"][0]["texto"],
        "Tapa desplazada 0,5 m respecto al plano"
    );
    // Observar añade la #2 con ubicación.
    let j = ok(&[
        "observar",
        "--codigo",
        pz,
        "--texto",
        "Falta escalera",
        "--ubicacion",
        "758010,9797010,2499.5",
    ]);
    assert_eq!(j["data"]["id"], 2);
    falla(&["observar", "--codigo", pz], "E_ARG_MISSING", 2);
    // Aprobar con abiertas falla y no cambia nada.
    falla(&["aprobar", "--codigo", pz], "E_STATE_OBS_ABIERTAS", 3);
    falla(&["reabrir", "--codigo", pz], "E_STATE_OBS_ABIERTAS", 3);
    // Cerrar la #1; la #2 sigue abierta y el objeto, observado.
    let j = ok(&[
        "cerrar-observacion",
        "--codigo",
        pz,
        "--id",
        "1",
        "--texto",
        "Corregido en Civil 3D",
    ]);
    assert_eq!(j["data"]["estado"], "observado");
    falla(
        &["cerrar-observacion", "--codigo", pz, "--id", "1"],
        "E_STATE_OBS_CERRADA",
        3,
    );
    falla(
        &["cerrar-observacion", "--codigo", pz, "--id", "9"],
        "E_STATE_NOT_FOUND",
        4,
    );
    // Cerrar la última deja el objeto pendiente; después se aprueba.
    let j = ok(&["cerrar-observacion", "--codigo", pz, "--id", "2"]);
    assert_eq!(j["data"]["estado"], "pendiente");
    let j = ok(&["aprobar", "--codigo", pz]);
    assert_eq!(j["data"]["estado"], "aprobado");
    // El historial conserva las dos, cerradas, con su cierre y la ubicación.
    let j = ok(&["observaciones", "--codigo", pz]);
    let obs = j["data"]["observaciones"].as_array().unwrap();
    assert_eq!(obs.len(), 2);
    assert!(obs.iter().all(|o| o["estado"] == "cerrada"), "{obs:?}");
    assert_eq!(obs[0]["cierre"], "Corregido en Civil 3D");
    assert_eq!(obs[1]["ubicacion"]["z"], 2499.5);
    assert!(obs[1].get("autor").is_none(), "D2: sin autor por defecto");
    // Aprobar cerrando todas en el mismo acto.
    let j = ok(&["aprobar", "--codigo", cl, "--cerrar-todas", "Resuelto"]);
    assert_eq!(j["data"]["cerradas"], serde_json::json!([1]));

    let guardado = std::fs::read_to_string(&ruta).unwrap();
    assert!(guardado.contains("\"redes.project/11\""));
    let comandos = journal_commands(&ruta);
    for esperado in [
        serde_json::json!({
            "op": "observar",
            "codigo": pz,
            "texto": "Falta escalera",
            "ubicacion": {"x": 758010.0, "y": 9797010.0, "z": 2499.5}
        }),
        serde_json::json!({
            "op": "cerrar_observacion",
            "codigo": pz,
            "id": 1,
            "texto": "Corregido en Civil 3D"
        }),
        serde_json::json!({"op": "aprobar_objeto", "codigo": cl, "cerrar_todas": "Resuelto"}),
    ] {
        assert!(
            comandos.contains(&esperado),
            "{esperado} not in {comandos:?}"
        );
    }
    // Registrados en `redes esquema`.
    let e = sobre(&corre(&["esquema"], &d)).to_string();
    for c in [
        "objeto cerrar-observacion",
        "objeto observaciones",
        "E_STATE_OBS_ABIERTAS",
    ] {
        assert!(e.contains(c), "{c} no está en el esquema");
    }
}

#[test]
fn un_dxf_ajeno_da_e_fmt_not_redes_sin_tocar_el_proyecto() {
    let d = scratch_dir("dxf-ajeno");
    let ruta = d.join("p.redes");
    let r = ruta.to_str().unwrap();
    corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "x",
            "--crs",
            "EPSG:32717",
            "--salida",
            r,
            "--quiet",
        ],
        &d,
    );
    let antes = std::fs::read_to_string(&ruta).unwrap();
    let dxf = d.join("civil3d.dxf");
    std::fs::write(
        &dxf,
        "0\nSECTION\n2\nENTITIES\n0\nPOINT\n8\nPOZOS\n10\n1.0\n20\n2.0\n30\n3.0\n0\nENDSEC\n0\nEOF\n",
    )
    .unwrap();
    let s = corre(
        &[
            "-p",
            r,
            "importar",
            "dxf",
            "--archivo",
            dxf.to_str().unwrap(),
        ],
        &d,
    );
    let j = sobre(&s);
    assert_eq!(j["ok"], false, "{j}");
    assert_eq!(j["diagnostics"][0]["code"], "E_FMT_NOT_REDES");
    assert!(
        j["diagnostics"][0]["hint"]
            .as_str()
            .is_some_and(|h| h.contains("redes-ingesta")),
        "la pista lleva a la skill: {j}"
    );
    assert_eq!(s.codigo, 7);
    assert_eq!(
        std::fs::read_to_string(&ruta).unwrap(),
        antes,
        "el proyecto no se toca"
    );
}

#[test]
fn proyecto_diff_reporta_altas_bajas_y_cambios_y_escribe_csv() {
    use redes_core::project_io::{load, save};
    let d = scratch_dir("diff");
    let a = d.join("a.redes");
    let b = d.join("b.redes");
    corre(
        &[
            "proyecto",
            "demo",
            "--salida",
            a.to_str().unwrap(),
            "--quiet",
        ],
        &d,
    );
    let mut p = load(&a).expect("carga la demo");
    let baja = p.links.pop().expect("un tramo").code;
    let mut nuevo = p.nodes[0].clone();
    nuevo.code = "PZ-NUEVO".into();
    nuevo.id = redes_core::model::ElementId::new(9000, 1);
    p.nodes.push(nuevo);
    p.nodes[1].z_invert -= 0.25;
    p.nodes[2].pos.x += 0.004; // por debajo de la tolerancia: no se reporta
    let li = p.links.iter().position(|l| l.dn().is_some()).unwrap();
    p.links[li].d_mm += 100;
    let ni = p.nodes.iter().position(|n| !n.datos.is_empty()).unwrap();
    let clave = p.nodes[ni].datos.keys().next().unwrap().clone();
    p.nodes[ni].datos.remove(&clave);
    let cod_mov = p.nodes[2].code.clone();
    save(&p, &b).expect("guarda B");

    let csv = d.join("diff.csv");
    let s = corre(
        &[
            "proyecto",
            "diff",
            "--a",
            a.to_str().unwrap(),
            "--b",
            b.to_str().unwrap(),
            "--salida",
            csv.to_str().unwrap(),
        ],
        &d,
    );
    let j = sobre(&s);
    assert_eq!(j["ok"], true, "{j}");
    assert_eq!(j["command"], "proyecto.diff");
    assert_eq!(s.codigo, 0);
    let r = &j["data"]["resumen"];
    assert_eq!(r["altas"], 1);
    assert_eq!(r["bajas"], 1);
    assert_eq!(j["data"]["bajas"][0]["codigo"], baja.as_str());
    assert_eq!(r["modificados"], 3, "{j}");
    let mods = j["data"]["modificados"].to_string();
    assert!(mods.contains("cota_solera") && mods.contains("\"dn\"") && mods.contains("datos."));
    assert!(!mods.contains(&cod_mov), "0,004 m < tolerancia");
    let texto = std::fs::read_to_string(&csv).unwrap();
    assert!(texto.starts_with('\u{feff}'));
    assert_eq!(texto.lines().count(), 1 + 2 + 3);

    // Con tolerancia fina aparece el movimiento; --solo revision lo deja vacio.
    let fino = sobre(&corre(
        &[
            "proyecto",
            "diff",
            "--a",
            a.to_str().unwrap(),
            "--b",
            b.to_str().unwrap(),
            "--tolerancia-pos",
            "0.001",
        ],
        &d,
    ));
    assert!(fino["data"]["modificados"].to_string().contains(&cod_mov));
    let rev = sobre(&corre(
        &[
            "proyecto",
            "diff",
            "--a",
            a.to_str().unwrap(),
            "--b",
            b.to_str().unwrap(),
            "--solo",
            "revision",
        ],
        &d,
    ));
    assert_eq!(rev["data"]["resumen"]["sin_cambios"], true);

    // CRS distinto: error claro.
    let mut q = load(&a).unwrap();
    q.crs = "EPSG:32718".into();
    let c = d.join("c.redes");
    save(&q, &c).unwrap();
    let s = corre(
        &[
            "proyecto",
            "diff",
            "--a",
            a.to_str().unwrap(),
            "--b",
            c.to_str().unwrap(),
        ],
        &d,
    );
    let j = sobre(&s);
    assert_eq!(j["ok"], false);
    assert_eq!(j["diagnostics"][0]["code"], "E_STATE_CRS_DISTINTO");
    assert_ne!(s.codigo, 0);
    // El esquema lo registra.
    let esq = corre(&["esquema"], &d).stdout;
    assert!(esq.contains("proyecto diff") && esq.contains("E_STATE_CRS_DISTINTO"));
}

/// D10 (F15-01): solo se abre `redes.project/11`; un `/4` da `E_PROJ_SCHEMA` (código 4) con la
/// pista de regenerarlo, y un plan que no es `redes.plan/1` da `E_FMT_VERSION` (código 7).
#[test]
fn solo_abre_la_version_vigente_del_proyecto_y_del_plan() {
    let d = scratch_dir("version");
    let ruta = d.join("v2.redes");
    let r = ruta.to_str().unwrap();
    assert_eq!(
        corre(&["proyecto", "catalogo", "--salida", r], &d).codigo,
        0
    );
    let actual = std::fs::read_to_string(&ruta).unwrap();
    assert!(actual.contains("\"redes.project/11\""));
    std::fs::write(
        &ruta,
        actual.replacen("\"redes.project/11\"", "\"redes.project/4\"", 1),
    )
    .unwrap();
    let s = corre(&["-p", r, "proyecto", "info"], &d);
    let j = sobre(&s);
    assert_eq!(j["ok"], false, "{j}");
    assert_eq!(s.codigo, 4);
    let diag = &j["diagnostics"][0];
    assert_eq!(diag["code"], "E_PROJ_SCHEMA");
    let msg = diag["message"].as_str().unwrap();
    assert!(
        msg.contains("redes.project/4") && msg.contains("redes.project/11"),
        "{msg}"
    );
    assert!(
        diag["hint"]
            .as_str()
            .is_some_and(|h| h.contains("importar")),
        "{diag}"
    );

    // Plan /2 sobre un proyecto vigente: no se importa nada y el proyecto no se toca.
    let ok = d.join("ok.redes");
    let o = ok.to_str().unwrap();
    let nuevo = [
        "proyecto",
        "nuevo",
        "--nombre",
        "x",
        "--crs",
        "EPSG:32717",
        "--salida",
        o,
    ];
    assert_eq!(corre(&nuevo, &d).codigo, 0);
    let antes = std::fs::read_to_string(&ok).unwrap();
    let plan = d.join("plan.json");
    std::fs::write(
        &plan,
        r#"{"schema":"redes.plan/2","proyecto":{"nombre":"x","crs":"EPSG:32717"},
            "objetos":[{"tipo":"nodo","codigo":"P1","familia":"saneamiento.pozo","e":760000.0,"n":9796000.0,"cota":2500.0}]}"#,
    )
    .unwrap();
    let p = plan.to_str().unwrap();
    let s = corre(&["-p", o, "importar", "plan", "--archivo", p], &d);
    let j = sobre(&s);
    assert_eq!(j["ok"], false, "{j}");
    assert_eq!(s.codigo, 7);
    assert_eq!(j["diagnostics"][0]["code"], "E_FMT_VERSION");
    assert!(
        j["diagnostics"][0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("redes.plan/2") && m.contains("redes.plan/1")),
        "{j}"
    );
    assert_eq!(std::fs::read_to_string(&ok).unwrap(), antes);

    // Ambos códigos están en `redes esquema`; el antiguo E_PROJ_SCHEMA_TOO_NEW se fundió.
    let codigos = sobre(&corre(&["esquema"], &d))["data"]["codigos_error"].to_string();
    assert!(codigos.contains("\"E_PROJ_SCHEMA\""), "{codigos}");
    assert!(codigos.contains("\"E_FMT_VERSION\""), "{codigos}");
    assert!(!codigos.contains("E_PROJ_SCHEMA_TOO_NEW"), "{codigos}");
}

/// Los proyectos versionados en `demo/` son de la versión vigente y abren con el binario real.
#[test]
fn los_proyectos_de_demo_abren() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let d = scratch_dir("demos");
    let mut vistos = 0;
    for e in std::fs::read_dir(raiz.join("demo")).unwrap().flatten() {
        let ruta = e.path();
        if ruta.extension().is_none_or(|x| x != "redes") {
            continue;
        }
        let s = corre(&["-p", ruta.to_str().unwrap(), "proyecto", "info"], &d);
        let j = sobre(&s);
        assert_eq!(j["ok"], true, "{}: {j}", ruta.display());
        assert_eq!(s.codigo, 0);
        vistos += 1;
    }
    assert!(
        vistos >= 4,
        "se esperaban los 4 .redes de demo; hubo {vistos}"
    );
}

/// The binary in `dir` with its three library layers under `dir` and without `APPDATA`: no test
/// reads or writes the user's real profile.
fn corre_en_capas(args: &[&str], dir: &Path) -> Salida {
    let out = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .env("REDES_BIBLIOTECA_OFICIAL", dir.join("oficial"))
        .env("REDES_BIBLIOTECA", dir.join("empresa"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario"))
        .env_remove("APPDATA")
        .output()
        .expect("ejecuta el binario");
    Salida {
        codigo: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

/// `biblioteca fijar` with an element whose model declares connections leaves every vertex of the
/// design where it was (D46 P1, F15-14e, F25-06): the anchors only change where the pipe is drawn
/// from, and the command reports no `conexiones_ancladas`.
#[test]
fn biblioteca_fijar_no_mueve_los_vertices_del_diseno() {
    let d = scratch_dir("fijar-anclas");
    let proyecto = d.join("p.redes");
    let proyecto = proyecto.to_str().unwrap();
    assert_eq!(
        corre(&["proyecto", "demo", "--salida", proyecto], &d).codigo,
        0
    );
    let pozo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/blender/piloto/b386f193f8810ef07b0b4cf409d939d6.glb");
    let importar = corre_en_capas(
        &[
            "biblioteca",
            "importar",
            "--glb",
            pozo.to_str().unwrap(),
            "--familia",
            "saneamiento.pozo",
            "--nombre",
            "pozo_piloto",
            "--capa",
            "usuario",
            "--licencia",
            "MIT",
            "--autor",
            "prueba F25-06",
        ],
        &d,
    );
    assert_eq!(importar.codigo, 0, "{}", importar.stdout);
    let referencia = sobre(&importar)["data"]["referencia"]
        .as_str()
        .unwrap()
        .to_string();
    // Every vertex of every link, to the micrometre: saving again may round the last digit of a
    // UTM coordinate, an anchor moved an end by decimetres.
    let links = |path: &str| -> Vec<[i64; 3]> {
        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        doc["links"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|l| l["path"].as_array().unwrap().clone())
            .map(|q| ["x", "y", "z"].map(|k| (q[k].as_f64().unwrap() * 1e6).round() as i64))
            .collect()
    };
    let designed = links(proyecto);
    let fijar = corre_en_capas(
        &[
            "-p",
            proyecto,
            "biblioteca",
            "fijar",
            "--elemento",
            &referencia,
            "--familia",
            "saneamiento.pozo",
        ],
        &d,
    );
    let j = sobre(&fijar);
    assert_eq!(fijar.codigo, 0, "{j}");
    assert!(j["data"]["aplicados"].as_u64().unwrap() > 0, "{j}");
    assert!(j["data"].get("conexiones_ancladas").is_none(), "{j}");
    assert_eq!(links(proyecto), designed, "the design's vertices stay");
    let _ = std::fs::remove_dir_all(&d);
}

/// A JSON value that keeps its object keys in the order the binary wrote them: `serde_json::Value`
/// sorts them, and the order is part of what a reader of the envelope sees.
enum Ordered {
    Object(Vec<(String, Ordered)>),
    Array(Vec<Ordered>),
    Scalar(serde_json::Value),
}

impl<'de> serde::Deserialize<'de> for Ordered {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Ordered, D::Error> {
        d.deserialize_any(OrderedVisitor)
    }
}

struct OrderedVisitor;

impl<'de> serde::de::Visitor<'de> for OrderedVisitor {
    type Value = Ordered;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("JSON")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Ordered, E> {
        Ok(Ordered::Scalar(v.into()))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Ordered, E> {
        Ok(Ordered::Scalar(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Ordered, E> {
        Ok(Ordered::Scalar(v.into()))
    }
    fn visit_f64<E>(self, v: f64) -> Result<Ordered, E> {
        Ok(Ordered::Scalar(v.into()))
    }
    fn visit_str<E>(self, v: &str) -> Result<Ordered, E> {
        Ok(Ordered::Scalar(v.into()))
    }
    fn visit_unit<E>(self) -> Result<Ordered, E> {
        Ok(Ordered::Scalar(serde_json::Value::Null))
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Ordered, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(Ordered::Array(items))
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
        let mut fields = Vec::new();
        while let Some(field) = map.next_entry()? {
            fields.push(field);
        }
        Ok(Ordered::Object(fields))
    }
}

impl Ordered {
    fn field(&self, name: &str) -> &Ordered {
        match self {
            Ordered::Object(fields) => fields
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v)
                .unwrap_or_else(|| panic!("no field {name}")),
            _ => panic!("{name} asked of a value that is not an object"),
        }
    }

    fn at(&self, i: usize) -> &Ordered {
        match self {
            Ordered::Array(items) => &items[i],
            _ => panic!("item {i} asked of a value that is not a list"),
        }
    }

    /// The kind of value, as the contract names it.
    fn kind(&self) -> &'static str {
        match self {
            Ordered::Object(_) => "objeto",
            Ordered::Array(_) => "lista",
            Ordered::Scalar(serde_json::Value::Null) => "nulo",
            Ordered::Scalar(serde_json::Value::Bool(_)) => "booleano",
            Ordered::Scalar(serde_json::Value::Number(_)) => "número",
            Ordered::Scalar(_) => "texto",
        }
    }

    /// Asserts that the object has exactly `contract`'s fields, in its order, each of one of the
    /// kinds it admits (`texto|nulo`).
    fn holds(&self, what: &str, contract: &[(&str, &str)]) {
        let Ordered::Object(fields) = self else {
            panic!("{what} is not an object");
        };
        let names: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        let expected: Vec<&str> = contract.iter().map(|(k, _)| *k).collect();
        assert_eq!(names, expected, "{what}: names and order");
        for ((name, value), (_, kinds)) in fields.iter().zip(contract) {
            assert!(
                kinds.split('|').any(|k| k == value.kind()),
                "{what}.{name} is {} and the contract says {kinds}",
                value.kind()
            );
        }
    }
}

fn ordered(s: &Salida) -> Ordered {
    serde_json::from_str(&s.stdout)
        .unwrap_or_else(|e| panic!("stdout is not an envelope ({e}): {:?}", s.stdout))
}

const OBJECT_LIST: &[(&str, &str)] = &[("items", "lista"), ("total", "número")];

const LISTED_NODE: &[(&str, &str)] = &[
    ("codigo", "texto"),
    ("cota_solera", "número|nulo"),
    ("e", "número"),
    ("estado", "texto"),
    ("familia", "texto"),
    ("n", "número"),
    ("nota", "texto|nulo"),
    ("red", "texto"),
    ("subtipo", "texto"),
];

const LISTED_LINK: &[(&str, &str)] = &[
    ("codigo", "texto"),
    ("diametro_mm", "número|nulo"),
    ("dibujo_como_linea", "texto|nulo"),
    ("estado", "texto"),
    ("familia", "texto"),
    ("longitud_m", "número"),
    ("longitud_medida", "texto"),
    ("longitud_planta_m", "número"),
    ("nota", "texto|nulo"),
    ("red", "texto"),
    ("referencia_z", "texto|nulo"),
    ("subtipo", "texto"),
];

const PROJECT_INFO: &[(&str, &str)] = &[
    ("archivo", "texto"),
    ("arcos", "número"),
    ("bbox", "lista"),
    ("capas", "objeto"),
    ("catalogos", "lista"),
    ("copias_danadas", "lista"),
    ("cota_max", "número"),
    ("cota_min", "número"),
    ("crs", "texto"),
    ("crs_nombre", "texto|nulo"),
    ("datum_vertical_red", "texto"),
    ("estado", "texto"),
    ("fuentes", "lista"),
    ("nodos", "número"),
    ("nombre", "texto"),
    ("objetos", "número"),
    ("ortofoto", "objeto|nulo"),
    ("revision", "número"),
    ("revision_objetos", "objeto"),
    ("terreno", "objeto|nulo"),
    ("zonas", "lista"),
];

const PROJECT_REVIEW: &[(&str, &str)] = &[
    ("aprobados", "número"),
    ("observados", "número"),
    ("pendientes", "número"),
];

/// Added by Paridad CLI–app (ticket 08): the objects of each layer, as the app's «Capas» list.
const PROJECT_LAYERS: &[(&str, &str)] = &[
    ("agua", "número"),
    ("comun", "número"),
    ("saneamiento", "número"),
];

const PROJECT_TERRAIN: &[(&str, &str)] = &[
    ("contorno", "booleano"),
    ("datum_vertical", "texto"),
    ("huecos", "número"),
    ("nodos_malla", "número|nulo"),
    ("nombre", "texto"),
    ("puntos", "número"),
    ("puntos_levantamiento", "número|nulo"),
    ("quiebres", "número|nulo"),
    ("triangulos", "número"),
];

const PROJECT_CATALOGUE: &[(&str, &str)] = &[
    ("accesorios", "número"),
    ("archivo", "texto|nulo"),
    ("asignacion", "objeto|texto"),
    ("documento", "texto"),
    ("fabricante", "texto"),
    ("linea", "texto"),
    ("material", "texto"),
    ("nivel", "texto"),
    ("norma", "texto|nulo"),
    ("red", "texto"),
    ("tubos", "número"),
];

const PROJECT_SOURCE: &[(&str, &str)] = &[
    ("app", "texto"),
    ("archivo", "texto"),
    ("crs", "texto|nulo"),
    ("formato", "texto"),
    ("importado_en", "texto"),
    ("reproyeccion", "objeto|nulo"),
];

/// CA-26 (Paridad CLI–app): `objeto lista` and `proyecto info` keep the names, kinds and order of
/// the fields they had before the change; the ones the change adds are written into these
/// contracts in their place, so a field that disappears, changes kind or moves fails here.
#[test]
fn ca26_objeto_lista_y_proyecto_info_keep_their_fields() {
    let d = scratch_dir("contrato-lista-info");
    let ruta = d.join("cad.redes");
    let r = ruta.to_str().unwrap();
    corre(&["proyecto", "cadena", "--salida", r, "--quiet"], &d);

    let lista = ordered(&corre(&["-p", r, "objeto", "lista"], &d));
    let data = lista.field("data");
    data.holds("objeto lista", OBJECT_LIST);
    let Ordered::Array(items) = data.field("items") else {
        panic!("items is a list");
    };
    let is_link =
        |i: &&Ordered| matches!(i, Ordered::Object(f) if f.iter().any(|(k, _)| k == "longitud_m"));
    let (links, nodes): (Vec<&Ordered>, Vec<&Ordered>) = items.iter().partition(is_link);
    assert!(!nodes.is_empty() && !links.is_empty());
    for node in nodes {
        node.holds("objeto lista, nodo", LISTED_NODE);
    }
    for link in links {
        link.holds("objeto lista, tramo", LISTED_LINK);
    }

    let info = ordered(&corre(&["-p", r, "proyecto", "info"], &d));
    let data = info.field("data");
    data.holds("proyecto info", PROJECT_INFO);
    data.field("revision_objetos")
        .holds("proyecto info, revision_objetos", PROJECT_REVIEW);
    data.field("capas")
        .holds("proyecto info, capas", PROJECT_LAYERS);
    data.field("terreno")
        .holds("proyecto info, terreno", PROJECT_TERRAIN);
    data.field("catalogos")
        .at(0)
        .holds("proyecto info, catalogos", PROJECT_CATALOGUE);
    data.field("fuentes")
        .at(0)
        .holds("proyecto info, fuentes", PROJECT_SOURCE);
}

/// A pilot `.glb` with every node's transform cut short, written to `dir`.
fn glb_with_short_transforms(dir: &Path) -> PathBuf {
    let pilot = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/blender/piloto/b386f193f8810ef07b0b4cf409d939d6.glb");
    let bytes = std::fs::read(&pilot).expect("pilot glb");
    let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    let mut json: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("glb json");
    for node in json["nodes"].as_array_mut().expect("nodes") {
        node["rotation"] = serde_json::json!([0.0]);
        node["translation"] = serde_json::json!([]);
    }
    let mut text = json.to_string().into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let rest = &bytes[20 + json_len..];
    let mut glb = Vec::new();
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&((20 + text.len() + rest.len()) as u32).to_le_bytes());
    glb.extend_from_slice(&(text.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&text);
    glb.extend_from_slice(rest);
    let path = dir.join("corto.glb");
    std::fs::write(&path, glb).expect("writes the glb");
    path
}

/// F15-10: a `.glb` whose node transforms are shorter than glTF says made `biblioteca revisar`
/// panic (exit 101, no envelope); now it answers with an envelope like any other.
#[test]
fn a_malformed_glb_gets_an_envelope_not_a_panic() {
    let d = scratch_dir("glb-corto");
    let glb = glb_with_short_transforms(&d);
    let s = corre(
        &["biblioteca", "revisar", "--glb", glb.to_str().unwrap()],
        &d,
    );
    assert_ne!(s.codigo, 101, "panicked: {}", s.stderr);
    let j = sobre(&s);
    assert_eq!(j["ok"].as_bool() == Some(true), s.codigo == 0, "{j}");
    let _ = std::fs::remove_dir_all(&d);
}
