//! Contrato de `redes validar` (F13-01) con el binario real: es un informe (`ok:true` aunque haya
//! hallazgos), con resumen por regla; solo falla por argumentos o por un archivo de reglas malo.

use std::path::{Path, PathBuf};
use std::process::Command;

fn corre(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("ejecuta el binario");
    let texto = String::from_utf8_lossy(&out.stdout).to_string();
    let j = serde_json::from_str(&texto).unwrap_or_else(|e| {
        panic!(
            "stdout no es un sobre ({e}): {texto:?} / {:?}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.code().unwrap_or(-1), j)
}

fn tempdir(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-validar-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("carpeta temporal");
    d
}

/// Proyecto con el fixture de validación importado.
fn proyecto(d: &Path) -> String {
    let ruta = d.join("v.redes");
    let r = ruta.to_str().unwrap().to_string();
    let plan = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../redes-core/tests/fixtures/validar.plan.json");
    let (c, _) = corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "v",
            "--crs",
            "EPSG:32717",
            "--salida",
            &r,
        ],
        d,
    );
    assert_eq!(c, 0);
    let (c, j) = corre(
        &[
            "-p",
            &r,
            "importar",
            "plan",
            "--archivo",
            plan.to_str().unwrap(),
        ],
        d,
    );
    assert_eq!(c, 0, "{j}");
    r
}

fn regla<'a>(j: &'a serde_json::Value, r: &str) -> &'a serde_json::Value {
    j["data"]["resumen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["regla"] == r)
        .unwrap_or_else(|| panic!("sin regla {r}"))
}

/// The skill's worked SWMM example declares every conduit's length as `datos.longitud_origen`
/// (`skills/redes-ingesta/references/plan.md` §7): the rule reads it on all of them (F18-03b).
#[test]
fn the_length_rule_reads_the_length_the_ingestion_skill_writes() {
    let d = tempdir("longitud-origen");
    let r = d.join("s.redes").to_str().unwrap().to_string();
    let (c, j) = corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "s",
            "--crs",
            "EPSG:32717",
            "--salida",
            &r,
        ],
        &d,
    );
    assert_eq!(c, 0, "{j}");
    let plan = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../redes-core/tests/fixtures/swmm_si_cms.plan.json");
    let (c, j) = corre(
        &[
            "-p",
            &r,
            "importar",
            "plan",
            "--archivo",
            plan.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(c, 0, "{j}");
    let (c, j) = corre(&["-p", &r, "validar", "--solo", "longitud"], &d);
    assert_eq!(c, 0, "{j}");
    let rule = regla(&j, "longitud");
    assert_eq!(rule["evaluados"], 4, "{j}");
    assert_eq!(rule["no_evaluables"], 0, "{j}");
}

#[test]
fn validar_es_un_informe_con_resumen_y_hallazgos() {
    let d = tempdir("informe");
    let r = proyecto(&d);
    let (c, j) = corre(&["-p", &r, "validar"], &d);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["schema"], "redes.envelope/1");
    assert_eq!(j["ok"], true, "es un informe aunque haya hallazgos");
    assert_eq!(j["command"], "validar");
    assert_eq!(j["data"]["fuente_umbrales"], "referencia");
    assert_eq!(regla(&j, "contrapendiente")["incumplen"], 1);
    assert_eq!(regla(&j, "longitud")["no_evaluables"], 1);
    let hallazgos = j["data"]["hallazgos"].as_array().unwrap();
    let h = hallazgos
        .iter()
        .find(|h| h["regla"] == "contrapendiente")
        .unwrap();
    assert_eq!(h["severidad"], "grave");
    assert_eq!(h["objetos"][0], "CL-2");
    assert!(h["ubicacion"][0].as_f64().unwrap() > 758_000.0);
    assert!(h["mensaje"].as_str().unwrap().contains("CL-2"));
    assert!(j["data"]["total"]["incumplen"].as_u64().unwrap() >= 8);

    // --solo limita el informe.
    let (c, j) = corre(&["-p", &r, "validar", "--solo", "pendiente,separacion"], &d);
    assert_eq!(c, 0);
    assert_eq!(j["data"]["resumen"].as_array().unwrap().len(), 2);
    assert!(
        j["data"]["hallazgos"]
            .as_array()
            .unwrap()
            .iter()
            .all(|h| h["regla"] == "pendiente" || h["regla"] == "separacion")
    );
}

#[test]
fn una_regla_desconocida_es_error_de_argumento() {
    let d = tempdir("solo");
    let r = proyecto(&d);
    let (c, j) = corre(&["-p", &r, "validar", "--solo", "pendiente,hidraulica"], &d);
    assert_eq!(c, 2);
    assert_eq!(j["ok"], false);
    assert_eq!(j["error"]["code"], "E_ARG_INVALID");
    assert!(
        j["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("recubrimiento")
    );
}

#[test]
fn los_umbrales_salen_del_archivo_y_se_pueden_guardar() {
    let d = tempdir("reglas");
    let r = proyecto(&d);
    let archivo = d.join("reglas.json");
    std::fs::write(&archivo, r#"{ "profundidad_max_pozo_m": 8.0 }"#).unwrap();
    let a = archivo.to_str().unwrap();
    let (c, j) = corre(
        &[
            "-p",
            &r,
            "validar",
            "--reglas",
            a,
            "--solo",
            "profundidad_pozo",
        ],
        &d,
    );
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["data"]["fuente_umbrales"], "archivo");
    assert_eq!(regla(&j, "profundidad_pozo")["incumplen"], 0);
    assert_eq!(j["data"]["umbrales"]["separacion_horizontal_min_m"], 3.0);

    // --dry-run no guarda.
    let (_, j) = corre(
        &["-p", &r, "--dry-run", "validar", "--reglas", a, "--guardar"],
        &d,
    );
    assert_eq!(j["data"]["umbrales_guardados"], false, "{j}");
    let (_, j) = corre(&["-p", &r, "validar"], &d);
    assert_eq!(j["data"]["fuente_umbrales"], "referencia");
    // --guardar los deja en el proyecto.
    let (c, j) = corre(&["-p", &r, "validar", "--reglas", a, "--guardar"], &d);
    assert_eq!(c, 0);
    assert_eq!(j["data"]["umbrales_guardados"], true);
    let (_, j) = corre(&["-p", &r, "validar", "--solo", "profundidad_pozo"], &d);
    assert_eq!(j["data"]["fuente_umbrales"], "proyecto");
    assert_eq!(regla(&j, "profundidad_pozo")["incumplen"], 0);

    // Un campo mal escrito no se ignora.
    std::fs::write(&archivo, r#"{ "profundidad_maxima": 8.0 }"#).unwrap();
    let (c, j) = corre(&["-p", &r, "validar", "--reglas", a], &d);
    assert_eq!(c, 7);
    assert_eq!(j["error"]["code"], "E_FMT_CAMPO");
    // Ni un umbral sin sentido.
    std::fs::write(
        &archivo,
        r#"{ "pendiente_sanitario": { "min": 0.2, "max": 0.1 } }"#,
    )
    .unwrap();
    let (c, j) = corre(&["-p", &r, "validar", "--reglas", a], &d);
    assert_eq!(c, 7);
    assert_eq!(j["error"]["code"], "E_FMT_PARSE");
}

#[test]
fn validar_aparece_en_el_esquema() {
    let d = tempdir("esquema");
    let (_, j) = corre(&["esquema"], &d);
    let comandos = j["data"]["comandos"].as_array().unwrap();
    assert!(comandos.iter().any(|c| c["nombre"] == "validar"));
    let codigos = j["data"]["codigos_error"].to_string();
    assert!(codigos.contains("E_ARG_INVALID"));
}

/// A project with three manholes that declare their cover and not their ground, and a flat
/// survey at 100.0 m from E 758 000 to 758 030 imported after them: PZ-A's cover sits on it,
/// PZ-B's 0.5 m under it and PZ-C lies 50 m east of its edge (F18-07).
fn project_on_a_survey(d: &Path) -> String {
    let path = d.join("t.redes").to_str().unwrap().to_string();
    let (c, j) = corre(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "t",
            "--crs",
            "EPSG:32717",
            "--salida",
            &path,
        ],
        d,
    );
    assert_eq!(c, 0, "{j}");
    let manhole = |code: &str, e: f64, cover: f64| {
        serde_json::json!({ "tipo": "nodo", "codigo": code, "familia": "saneamiento.pozo",
            "subtipo": "inspeccion", "e": e, "n": 9_797_010.0, "cota": 98.0,
            "cota_tapa": cover })
    };
    let plan = serde_json::json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "t", "crs": "EPSG:32717" },
        "objetos": [
            manhole("PZ-A", 758_005.0, 100.0),
            manhole("PZ-B", 758_025.0, 99.5),
            manhole("PZ-C", 758_080.0, 100.0),
        ],
    });
    let plan_path = d.join("t.plan.json");
    std::fs::write(&plan_path, plan.to_string()).unwrap();
    let (c, j) = corre(
        &[
            "-p",
            &path,
            "importar",
            "plan",
            "--archivo",
            plan_path.to_str().unwrap(),
        ],
        d,
    );
    assert_eq!(c, 0, "{j}");
    let mut puntos = Vec::new();
    for i in 0..4 {
        for k in 0..4 {
            puntos.push(serde_json::json!({
                "numero": format!("{i}-{k}"), "e": 758_000.0 + f64::from(i) * 10.0,
                "n": 9_797_000.0 + f64::from(k) * 10.0, "z": 100.0,
                "descripcion": "TN", "clase": "terreno"
            }));
        }
    }
    let survey = serde_json::json!({
        "schema": "redes.topografia/1", "nombre": "lev", "crs": "EPSG:32717",
        "datum_vertical": "egm2008", "puntos": puntos
    });
    let survey_path = d.join("lev.topografia.json");
    std::fs::write(&survey_path, survey.to_string()).unwrap();
    let (c, j) = corre(
        &[
            "-p",
            &path,
            "importar",
            "topografia",
            "--archivo",
            survey_path.to_str().unwrap(),
        ],
        d,
    );
    assert_eq!(c, 0, "{j}");
    path
}

/// F18-07: the cover against the reference surface, with the user's tolerance, and the objects
/// off the surface; without the tolerance the rule is not evaluable and no value is made up.
#[test]
fn covers_and_objects_are_checked_against_the_reference_surface() {
    let d = tempdir("terreno");
    let r = project_on_a_survey(&d);
    let only = "tapa_terreno,fuera_terreno";
    let (c, j) = corre(&["-p", &r, "validar", "--solo", only], &d);
    assert_eq!(c, 0, "{j}");
    assert_eq!(j["ok"], true);
    let cover = findings_of(&j, "tapa_terreno");
    assert_eq!(cover.len(), 1, "{j}");
    assert_eq!(cover[0]["severidad"], "no_evaluable");
    assert!(
        cover[0]["falta"]
            .as_str()
            .unwrap()
            .contains("tapa_terreno_tolerancia_m"),
        "{j}"
    );
    assert!(j["data"]["umbrales"]["tapa_terreno_tolerancia_m"].is_null());
    let off = findings_of(&j, "fuera_terreno");
    assert_eq!(off.len(), 1, "{j}");
    assert_eq!(off[0]["objetos"][0], "PZ-C");
    assert_eq!(off[0]["severidad"], "aviso");

    let rules = d.join("tolerancia.json");
    std::fs::write(&rules, r#"{ "tapa_terreno_tolerancia_m": 0.10 }"#).unwrap();
    let (c, j) = corre(
        &[
            "-p",
            &r,
            "validar",
            "--solo",
            only,
            "--reglas",
            rules.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(c, 0, "{j}");
    assert_eq!(regla(&j, "tapa_terreno")["evaluados"], 2, "{j}");
    assert_eq!(regla(&j, "tapa_terreno")["incumplen"], 1, "{j}");
    assert_eq!(regla(&j, "tapa_terreno")["no_evaluables"], 1, "{j}");
    let failed: Vec<_> = findings_of(&j, "tapa_terreno")
        .into_iter()
        .filter(|h| h["severidad"] == "aviso")
        .collect();
    assert_eq!(failed.len(), 1, "{j}");
    assert_eq!(failed[0]["objetos"][0], "PZ-B");
    assert!((failed[0]["medido"].as_f64().unwrap() + 0.5).abs() < 1e-6);
    assert!(
        failed[0]["mensaje"]
            .as_str()
            .unwrap()
            .contains("tapa 99.50 m"),
        "{j}"
    );
    assert_eq!(failed[0]["umbral"], 0.10);
    assert_eq!(
        failed[0]["fuente_umbral"],
        "archivo de reglas «tolerancia.json» (--reglas)"
    );

    // A negative tolerance is refused like any other threshold.
    std::fs::write(&rules, r#"{ "tapa_terreno_tolerancia_m": -0.1 }"#).unwrap();
    let (c, j) = corre(
        &["-p", &r, "validar", "--reglas", rules.to_str().unwrap()],
        &d,
    );
    assert_eq!(c, 7, "{j}");
    assert_eq!(j["ok"], false);
    assert_eq!(j["error"]["code"], "E_FMT_PARSE");
}

/// Without any surface both rules say once that the project has none.
#[test]
fn without_a_surface_the_ground_rules_are_not_evaluable() {
    let d = tempdir("sin-terreno");
    let r = proyecto(&d);
    let (c, j) = corre(
        &["-p", &r, "validar", "--solo", "tapa_terreno,fuera_terreno"],
        &d,
    );
    assert_eq!(c, 0, "{j}");
    for rule in ["tapa_terreno", "fuera_terreno"] {
        let found = findings_of(&j, rule);
        assert_eq!(found.len(), 1, "{rule}: {j}");
        assert_eq!(found[0]["severidad"], "no_evaluable");
        assert!(found[0]["objetos"].as_array().unwrap().is_empty());
        assert!(
            found[0]["falta"]
                .as_str()
                .unwrap()
                .contains("superficie de referencia"),
            "{j}"
        );
    }
}

/// Findings of `rule` in the report.
fn findings_of<'a>(j: &'a serde_json::Value, rule: &str) -> Vec<&'a serde_json::Value> {
    j["data"]["hallazgos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|h| h["regla"] == rule)
        .collect()
}

/// D28 (RD-I8): every finding says where its threshold comes from: Redes' reference, which is
/// not a norm, or the `--reglas` file that set it, also after saving it in the project.
#[test]
fn each_finding_names_the_source_of_its_threshold() {
    let d = tempdir("fuente-umbral");
    let r = proyecto(&d);
    let (c, j) = corre(&["-p", &r, "validar"], &d);
    assert_eq!(c, 0, "{j}");
    let all = j["data"]["hallazgos"].as_array().unwrap();
    assert!(!all.is_empty());
    for h in all {
        let source = h["fuente_umbral"].as_str().unwrap_or_default();
        assert!(!source.is_empty(), "finding without threshold source: {h}");
    }
    let reference: Vec<_> = ["pendiente", "recubrimiento", "salto_pozo", "longitud"]
        .iter()
        .flat_map(|rule| findings_of(&j, rule))
        .collect();
    assert!(!reference.is_empty(), "{j}");
    for h in reference {
        assert_eq!(h["fuente_umbral"], "referencia de Redes, no norma", "{h}");
    }
    for h in findings_of(&j, "contrapendiente") {
        assert_eq!(
            h["fuente_umbral"],
            "sin umbral ajustable: comparación geométrica entre datos"
        );
    }

    let archivo = d.join("umbral-bajo.json");
    std::fs::write(&archivo, r#"{ "profundidad_max_pozo_m": 0.1 }"#).unwrap();
    let a = archivo.to_str().unwrap();
    let from_file = "archivo de reglas «umbral-bajo.json» (--reglas)";
    let (c, j) = corre(&["-p", &r, "validar", "--reglas", a, "--guardar"], &d);
    assert_eq!(c, 0, "{j}");
    let deep = findings_of(&j, "profundidad_pozo");
    assert!(
        deep.iter().any(|h| h["severidad"] == "aviso"),
        "a 0.1 m maximum flags the manholes: {j}"
    );
    for h in deep {
        assert_eq!(h["fuente_umbral"], from_file, "{h}");
    }
    for h in findings_of(&j, "pendiente") {
        assert_eq!(h["fuente_umbral"], "referencia de Redes, no norma");
    }

    // Saved in the project, the threshold still names its file.
    let (_, j) = corre(&["-p", &r, "validar", "--solo", "profundidad_pozo"], &d);
    let deep = findings_of(&j, "profundidad_pozo");
    assert!(!deep.is_empty());
    for h in deep {
        assert_eq!(h["fuente_umbral"], from_file, "{h}");
    }
}
