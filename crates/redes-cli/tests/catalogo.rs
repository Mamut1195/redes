//! `redes importar catalogo` with the real binary (D22, F20-00a): the two demo catalogues
//! validate and are assigned to a network, an incomplete one fails with a non-zero exit code
//! naming field and DN, and `redes esquema` lists the command and its codes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn demo(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/catalogos")
        .join(name)
        .to_str()
        .unwrap()
        .to_string()
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-cli-cat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or(-1);
    let envelope = serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
    (code, envelope)
}

fn new_project(dir: &Path) -> String {
    let p = dir.join("p.redes").to_str().unwrap().to_string();
    let (code, _) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "t",
            "--crs",
            "EPSG:32717",
            "--salida",
            &p,
        ],
        dir,
    );
    assert_eq!(code, 0);
    p
}

const PVC: &str = "pvc-plastigama-presion-ec.catalogo.json";
const PEAD: &str = "pead-pavco-ntp-iso-4427.catalogo.json";

#[test]
fn the_demo_catalogues_validate_dry_and_then_are_assigned() {
    let d = tempdir("ok");
    let p = new_project(&d);
    let before = std::fs::read_to_string(&p).unwrap();
    for (file, material) in [(PVC, "pvc"), (PEAD, "pead")] {
        let (code, j) = run(
            &[
                "-p",
                &p,
                "--dry-run",
                "importar",
                "catalogo",
                "--archivo",
                &demo(file),
                "--red",
                "agua",
            ],
            &d,
        );
        assert_eq!((code, &j["ok"]), (0, &serde_json::json!(true)), "{j}");
        assert_eq!(j["data"]["catalogo"]["material"], material);
    }
    assert_eq!(
        std::fs::read_to_string(&p).unwrap(),
        before,
        "dry run writes nothing"
    );

    for file in [PVC, PEAD] {
        let (code, j) = run(
            &[
                "-p",
                &p,
                "importar",
                "catalogo",
                "--archivo",
                &demo(file),
                "--red",
                "agua",
            ],
            &d,
        );
        assert_eq!(code, 0, "{j}");
    }
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    let cats = info["data"]["catalogos"].as_array().unwrap();
    assert_eq!(cats.len(), 2, "{info}");
    assert!(cats.iter().all(|c| c["red"] == "agua"));
    let formats: Vec<_> = info["data"]["fuentes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["formato"] == "catalogo")
        .collect();
    assert_eq!(formats.len(), 2);
}

#[test]
fn an_incomplete_catalogue_fails_naming_field_and_dn() {
    let d = tempdir("falta");
    let p = new_project(&d);
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(demo(PVC)).unwrap()).unwrap();
    v["tubos"][11].as_object_mut().unwrap().remove("espesor_mm");
    let broken = d.join("roto.catalogo.json");
    std::fs::write(&broken, v.to_string()).unwrap();
    let before = std::fs::read_to_string(&p).unwrap();

    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "catalogo",
            "--archivo",
            broken.to_str().unwrap(),
            "--red",
            "agua",
        ],
        &d,
    );
    assert_ne!(code, 0, "ok:false needs a non-zero exit code");
    assert_eq!(j["ok"], false);
    assert_eq!(j["error"]["code"], "E_CATALOGO_FALTA", "{j}");
    let msg = j["error"]["message"].as_str().unwrap();
    assert!(
        msg.contains("DN 110") && msg.contains("`espesor_mm`"),
        "{msg}"
    );
    assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
}

/// F15-11c (D51): `densidad` is optional; when present it is whole, positive and in t/m3 or kg/m3,
/// and the report repeats it.
#[test]
fn the_catalogue_may_declare_its_material_density_with_its_reference() {
    let d = tempdir("densidad");
    let p = new_project(&d);
    let import = |density: serde_json::Value| {
        let mut v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(demo(PVC)).unwrap()).unwrap();
        v["densidad"] = density;
        let file = d.join("densidad.catalogo.json");
        std::fs::write(&file, v.to_string()).unwrap();
        run(
            &[
                "-p",
                &p,
                "--dry-run",
                "importar",
                "catalogo",
                "--archivo",
                file.to_str().unwrap(),
                "--red",
                "agua",
            ],
            &d,
        )
    };
    let declared = serde_json::json!({"valor": 1400, "unidad": "kg/m3", "referencia": "ficha de prueba, p. 2"});
    let (code, j) = import(declared.clone());
    assert_eq!(code, 0, "{j}");
    let reported = &j["data"]["catalogo"]["densidad"];
    assert_eq!(reported["valor"].as_f64(), Some(1400.0), "{j}");
    assert_eq!(reported["unidad"], declared["unidad"]);
    assert_eq!(reported["referencia"], declared["referencia"]);

    for (density, error) in [
        (
            serde_json::json!({"valor": 0, "unidad": "t/m3", "referencia": "p. 2"}),
            "E_CATALOGO_VALOR",
        ),
        (
            serde_json::json!({"valor": 1.4, "unidad": "lb/ft3", "referencia": "p. 2"}),
            "E_CATALOGO_VALOR",
        ),
        (
            serde_json::json!({"valor": 1.4, "unidad": "t/m3"}),
            "E_CATALOGO_FALTA",
        ),
    ] {
        let (code, j) = import(density.clone());
        assert_ne!(code, 0, "{density}: {j}");
        assert_eq!(j["error"]["code"], error, "{density}: {j}");
    }
    let (_, j) = import(serde_json::json!({"valor": 1.4, "unidad": "t/m3", "referencia": " "}));
    assert!(
        j["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("`densidad.referencia`")),
        "{j}"
    );
}

/// The `redes.catalogo/1` blocks of the worked examples in `skills/redes-catalogo` (F20-00b).
fn skill_examples() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/redes-catalogo/references");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("the skill has references") {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for block in text.split("```json").skip(1) {
            let json = block.split("```").next().unwrap();
            if json.contains("redes.catalogo/1") {
                let name = path.file_name().unwrap().to_string_lossy().to_string();
                out.push((name, json.to_string()));
            }
        }
    }
    out
}

#[test]
fn following_the_skill_gives_catalogues_the_cli_accepts() {
    let d = tempdir("skill");
    let p = new_project(&d);
    let examples = skill_examples();
    let mut materials = Vec::new();
    for (i, (from, json)) in examples.iter().enumerate() {
        let file = d.join(format!("ejemplo-{i}.catalogo.json"));
        std::fs::write(&file, json).unwrap();
        let (code, j) = run(
            &[
                "-p",
                &p,
                "--dry-run",
                "importar",
                "catalogo",
                "--archivo",
                file.to_str().unwrap(),
                "--red",
                "agua",
            ],
            &d,
        );
        assert_eq!(code, 0, "{from}: {j}");
        materials.push(
            j["data"]["catalogo"]["material"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }
    materials.sort();
    assert_eq!(
        materials,
        ["pead", "pvc"],
        "one worked example per material"
    );
}

#[test]
fn an_unknown_network_is_an_argument_error() {
    let d = tempdir("red");
    let p = new_project(&d);
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "catalogo",
            "--archivo",
            &demo(PVC),
            "--red",
            "riego",
        ],
        &d,
    );
    assert_eq!(code, 2, "{j}");
    assert_eq!(j["error"]["code"], "E_ARG_INVALID");
}

#[test]
fn the_schema_lists_the_command_and_its_codes() {
    let d = tempdir("esquema");
    let (_, j) = run(&["esquema"], &d);
    let text = j.to_string();
    for needle in [
        "importar catalogo",
        "redes.catalogo/1",
        "E_CATALOGO_FALTA",
        "E_CATALOGO_VALOR",
        "E_CATALOGO_DUPLICADO",
        "E_CATALOGO_ASIGNACION",
        "E_ZONA",
    ] {
        assert!(text.contains(needle), "{needle} is not in the schema");
    }
}

/// F20-00e: the delivery assigns a catalogue to a zone of its plan or to some links, and the
/// assignment the project cannot honour fails with a non-zero exit code.
#[test]
fn the_delivery_assigns_catalogues_by_zone_and_by_link() {
    let d = tempdir("asignacion");
    let p = new_project(&d);
    let node = |code: &str, e: f64| {
        serde_json::json!({ "tipo": "nodo", "codigo": code, "familia": "comun.accesorio",
            "subtipo": "union", "e": e, "n": 9_796_000.0, "cota": 2500.0 })
    };
    let link = |code: &str, from: &str, to: &str, material: &str| {
        serde_json::json!({ "tipo": "arco", "codigo": code, "familia": "agua.tuberia",
            "desde": from, "hasta": to, "diametro_mm": 110, "attrs": { "material": material } })
    };
    let plan = serde_json::json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "t", "crs": "EPSG:32717" },
        "objetos": [node("U1", 760_000.0), node("U2", 760_100.0), node("U3", 760_200.0),
                    link("TB-01", "U1", "U2", "PVC"), link("TB-02", "U2", "U3", "PEAD")],
        "zonas": [{ "nombre": "Alta", "codigos": ["TB-01"] }],
    });
    let plan_file = d.join("plan.json");
    std::fs::write(&plan_file, plan.to_string()).unwrap();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "plan",
            "--archivo",
            plan_file.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");

    let import = |extra: &[&str], file: &str| {
        let mut args = vec![
            "-p",
            p.as_str(),
            "importar",
            "catalogo",
            "--archivo",
            file,
            "--red",
            "agua",
        ];
        args.extend_from_slice(extra);
        run(&args, &d)
    };
    let (code, j) = import(&["--zona", "Alta"], &demo(PVC));
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["catalogo"]["asignacion"]["nivel"], "zona");
    let (code, j) = import(&["--tramos", "TB-02"], &demo(PEAD));
    assert_eq!(code, 0, "{j}");
    assert_eq!(
        j["data"]["catalogo"]["asignacion"]["codigos"],
        serde_json::json!(["TB-02"])
    );

    let (code, j) = import(&["--tramos", "TB-01,TB-02"], &demo(PEAD));
    assert_ne!(code, 0, "{j}");
    assert_eq!(j["error"]["code"], "E_CATALOGO_ASIGNACION");
    assert!(
        j["error"]["message"]
            .as_str()
            .unwrap()
            .contains("TB-01 declara material «PVC»")
    );
    let (code, j) = import(&["--zona", "Baja"], &demo(PVC));
    assert_ne!(code, 0);
    assert_eq!(j["error"]["code"], "E_CATALOGO_ASIGNACION");

    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    let levels: Vec<&str> = info["data"]["catalogos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["nivel"].as_str().unwrap())
        .collect();
    assert_eq!(levels, ["zona «Alta»", "tramo"], "{info}");
    assert_eq!(info["data"]["zonas"][0]["nombre"], "Alta");
}

/// F20-00f: the plan names the catalogue of a zone and of a link, relative to itself; importing
/// it assigns them as the CLI would, and a catalogue it cannot use fails the plan with its own
/// code and leaves the project as it was.
#[test]
fn the_plan_names_its_catalogues_and_fails_whole_if_one_cannot_be_used() {
    let d = tempdir("plan-catalogos");
    let p = new_project(&d);
    std::fs::create_dir_all(d.join("cat")).unwrap();
    for name in [PVC, PEAD] {
        std::fs::copy(demo(name), d.join("cat").join(name)).unwrap();
    }
    let plan = |zone_catalogue: &str| {
        let node = |code: &str, e: f64| {
            serde_json::json!({ "tipo": "nodo", "codigo": code, "familia": "comun.accesorio",
                "subtipo": "union", "e": e, "n": 9_796_000.0, "cota": 2500.0 })
        };
        serde_json::json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "t", "crs": "EPSG:32717" },
            "objetos": [node("U1", 760_000.0), node("U2", 760_100.0), node("U3", 760_200.0),
                { "tipo": "arco", "codigo": "TB-01", "familia": "agua.tuberia", "desde": "U1",
                  "hasta": "U2", "diametro_mm": 110, "attrs": { "material": "PVC" } },
                { "tipo": "arco", "codigo": "TB-02", "familia": "agua.tuberia", "desde": "U2",
                  "hasta": "U3", "diametro_mm": 110, "attrs": { "material": "PEAD" },
                  "catalogo": format!("cat/{PEAD}") }],
            "zonas": [{ "nombre": "Alta", "codigos": ["TB-01"],
                        "catalogos": [{ "archivo": zone_catalogue, "red": "agua" }] }],
        })
        .to_string()
    };
    let import = |text: String| {
        let file = d.join("plan.json");
        std::fs::write(&file, text).unwrap();
        run(
            &[
                "-p",
                &p,
                "importar",
                "plan",
                "--archivo",
                file.to_str().unwrap(),
            ],
            &d,
        )
    };

    let (code, j) = import(plan("cat/falta.catalogo.json"));
    assert_ne!(code, 0, "{j}");
    assert_eq!(j["error"]["code"], "E_IO_NOT_FOUND", "{j}");
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    assert_eq!(info["data"]["objetos"], 0, "nothing imported: {info}");

    let (code, j) = import(plan(&format!("cat/{PVC}")));
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["catalogos"], 2, "{j}");
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    let levels: Vec<&str> = info["data"]["catalogos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["nivel"].as_str().unwrap())
        .collect();
    assert_eq!(levels, ["zona «Alta»", "tramo"], "{info}");
}
