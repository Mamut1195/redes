use super::*;

fn parse(json: &str) -> Result<SurveyPoints, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

const TWO: &str = r#"[
    {"numero": "P1", "e": 1.5, "n": 2.5, "z": 3.25, "descripcion": "TN", "clase": "terreno"},
    {"clase": "quiebre", "descripcion": "borde", "z": 4.0, "n": 5.0, "e": 6.0, "numero": "Q-7"},
    {"numero": "P3", "e": 7.0, "n": 8.0, "z": 9.0, "descripcion": "TN", "clase": "excluido"}
]"#;

#[test]
fn a_file_reads_into_columns_with_one_entry_per_description() {
    let points = parse(TWO).unwrap();
    assert_eq!(points.len(), 3);
    assert_eq!(
        points.get(1),
        SurveyPoint {
            number: "Q-7",
            e: 6.0,
            n: 5.0,
            z: 4.0,
            description: "borde",
            class: PointClass::Breakline,
        }
    );
    assert_eq!(points.number(2), "P3");
    assert_eq!(points.descriptions(), ["TN", "borde"]);
    assert_eq!(
        (0..3)
            .map(|i| points.description_index(i))
            .collect::<Vec<_>>(),
        [0, 1, 0]
    );
}

#[test]
fn reading_and_pushing_give_the_same_points() {
    let read = parse(TWO).unwrap();
    let mut pushed = SurveyPoints::default();
    for p in read.iter() {
        pushed.push(p);
    }
    assert_eq!(pushed, read);
}

#[test]
fn the_derived_errors_are_kept() {
    let unknown = parse(
        r#"[{"numero": "1", "e": 0, "n": 0, "z": 0, "descripcion": "", "clase": "terreno", "cota": 1}]"#,
    );
    assert!(unknown.unwrap_err().contains("unknown field `cota`"));
    let missing =
        parse(r#"[{"numero": "1", "e": 0, "n": 0, "descripcion": "", "clase": "terreno"}]"#);
    assert!(missing.unwrap_err().contains("missing field `z`"));
    let twice = parse(
        r#"[{"numero": "1", "numero": "2", "e": 0, "n": 0, "z": 0, "descripcion": "", "clase": "terreno"}]"#,
    );
    assert!(twice.unwrap_err().contains("duplicate field `numero`"));
    let twice_e = parse(
        r#"[{"numero": "1", "e": 0, "e": 5, "n": 0, "z": 0, "descripcion": "", "clase": "terreno"}]"#,
    );
    assert!(twice_e.unwrap_err().contains("duplicate field `e`"));
    let number =
        parse(r#"[{"numero": 1, "e": 0, "n": 0, "z": 0, "descripcion": "", "clase": "terreno"}]"#);
    assert!(number.unwrap_err().contains("invalid type"));
}

#[test]
fn a_number_list_reads_its_strings_back() {
    let list: NumberList = serde_json::from_str(r#"["10", "", "ä-3"]"#).unwrap();
    assert_eq!(list.iter().collect::<Vec<_>>(), ["10", "", "ä-3"]);
    assert_eq!(serde_json::to_string(&list).unwrap(), r#"["10","","ä-3"]"#);
}

#[test]
fn joining_keeps_the_order_and_the_first_description_table() {
    let a = parse(TWO).unwrap();
    let b = parse(
        r#"[{"numero": "X", "e": 0, "n": 0, "z": 0, "descripcion": "nuevo", "clase": "terreno"}]"#,
    )
    .unwrap();
    let joined = a.joined(&b);
    assert_eq!(joined.len(), 4);
    assert_eq!(joined.number(3), "X");
    assert_eq!(joined.descriptions(), ["TN", "borde", "nuevo"]);
}

#[test]
fn the_index_finds_each_number_and_lists_the_repeated_ones() {
    let mut points = SurveyPoints::default();
    for (i, n) in ["7", "8", "7", "9", "8"].iter().enumerate() {
        points.push(SurveyPoint {
            number: n,
            e: i as f64,
            n: 0.0,
            z: 0.0,
            description: "",
            class: PointClass::Ground,
        });
    }
    let index = NumberIndex::build(&points);
    assert_eq!(index.find(&points, "9"), Some(3));
    assert_eq!(index.find(&points, "7"), Some(0), "the first one");
    assert_eq!(index.find(&points, "6"), None);
    assert_eq!(index.repeated, [2, 4]);
}
