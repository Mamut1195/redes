use super::*;
use crate::error::ErrorCode;
use crate::storage::MemoryStorage;
use std::path::PathBuf;

fn file() -> PathBuf {
    PathBuf::from("Redes/preferencias.json")
}

fn held(text: &str) -> MemoryStorage {
    MemoryStorage::new().with(file(), text.as_bytes().to_vec())
}

/// CA-19: no file yet is the first launch, with the halo on and nothing to say.
#[test]
fn ca19_an_absent_file_gives_the_halo_on() {
    let read = read_preferences(&MemoryStorage::new(), &file()).unwrap();
    assert_eq!(read, AppPreferences { halo: true });
}

/// CA-19: an empty file (or only blanks) is no preference at all, not an unreadable one.
#[test]
fn ca19_an_empty_file_gives_the_halo_on() {
    for text in ["", "  \r\n\t"] {
        assert_eq!(
            read_preferences(&held(text), &file()).unwrap(),
            AppPreferences::default(),
            "{text:?}"
        );
    }
}

/// CA-19: an unreadable file is an error that names the file and says why, never a halo off.
#[test]
fn ca19_an_unreadable_file_is_an_error_with_its_cause() {
    for (text, why) in [
        (
            "{\"schema\": \"redes.preferencias/1\", \"halo\": fal",
            "JSON",
        ),
        ("\u{feff}{}", "JSON"),
        ("[true]", "objeto"),
        ("{\"halo\": false}", PREFERENCES_SCHEMA),
        (
            "{\"schema\": \"redes.preferencias/2\", \"halo\": false}",
            PREFERENCES_SCHEMA,
        ),
        (
            "{\"schema\": \"redes.preferencias/1\", \"halo\": \"no\"}",
            "halo",
        ),
    ] {
        let err = read_preferences(&held(text), &file()).unwrap_err();
        assert_eq!(err.code(), ErrorCode::FormatParse, "{text}");
        let message = err.message();
        assert!(message.contains("preferencias.json"), "{message}");
        assert!(message.contains(why), "{text}: {message}");
    }
}

/// SEG: a file past the cap is not read whole: it is an error, whatever it holds.
#[test]
fn seg_a_file_past_the_cap_is_refused() {
    let padding = " ".repeat(PREFERENCES_MAX_BYTES as usize);
    let text = format!("{{\"schema\": \"{PREFERENCES_SCHEMA}\", \"halo\": false}}{padding}");
    let err = read_preferences(&held(&text), &file()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::FormatParse);
    assert!(err.message().contains("4096"), "{}", err.message());

    let at_the_cap = format!("{{\"schema\": \"{PREFERENCES_SCHEMA}\", \"halo\": false}}");
    let at_the_cap = format!(
        "{at_the_cap}{}",
        " ".repeat(PREFERENCES_MAX_BYTES as usize - at_the_cap.len())
    );
    assert_eq!(at_the_cap.len() as u64, PREFERENCES_MAX_BYTES);
    assert_eq!(
        read_preferences(&held(&at_the_cap), &file()).unwrap(),
        AppPreferences { halo: false }
    );
}

/// SEG: keys the app does not know are ignored; a missing `halo` is the halo on.
#[test]
fn seg_unknown_keys_are_ignored_and_a_missing_halo_is_on() {
    let text = format!(
        "{{\"schema\": \"{PREFERENCES_SCHEMA}\", \"halo\": false, \"ruta\": \"C:/x\", \"otra\": [1]}}"
    );
    assert_eq!(
        read_preferences(&held(&text), &file()).unwrap(),
        AppPreferences { halo: false }
    );
    let text = format!("{{\"schema\": \"{PREFERENCES_SCHEMA}\"}}");
    assert_eq!(
        read_preferences(&held(&text), &file()).unwrap(),
        AppPreferences { halo: true }
    );
}

/// CA-19 and SEG: what is written reads back, and holds only `schema` and `halo`.
#[test]
fn ca19_what_is_written_reads_back_with_only_schema_and_halo() {
    let storage = MemoryStorage::new();
    for halo in [false, true] {
        write_preferences(&storage, &file(), &AppPreferences { halo }).unwrap();
        assert_eq!(
            read_preferences(&storage, &file()).unwrap(),
            AppPreferences { halo }
        );
        let written: serde_json::Value =
            serde_json::from_slice(&storage.get(&file()).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({ "schema": PREFERENCES_SCHEMA, "halo": halo })
        );
    }
    assert_eq!(storage.paths(), [file()], "one file, nothing else");
}

/// B1 of Vista de cerca's review (`dat/proyecto-danado`, r1-adv-3): nothing is written over a
/// file that does not read as `redes.preferencias/1`: it keeps every byte and the write is an
/// `E_FMT_PARSE` naming it. An absent or empty file is the first launch, written.
#[test]
fn b1_nothing_is_written_over_a_file_not_read_as_preferences() {
    let foreign: [Vec<u8>; 5] = [
        format!(
            "{{\"schema\":\"redes.proyecto/9\",\"nodos\":[{}]}}",
            "1,".repeat(70_000) + "1"
        )
        .into_bytes(),
        format!(
            "{{\"schema\":\"otra.cosa/1\",\"datos\":\"{}\"}}",
            "x".repeat(6000)
        )
        .into_bytes(),
        b"{\"schema\":\"otra.app/3\",\"usuario\":\"ana\"}".to_vec(),
        b"esto no es json".to_vec(),
        b"{\"schema\": \"redes.preferencias/1\", \"halo\": \"no\"}".to_vec(),
    ];
    for bytes in foreign {
        let storage = MemoryStorage::new().with(file(), bytes.clone());
        let err = write_preferences(&storage, &file(), &AppPreferences { halo: false })
            .expect_err("a foreign file is not written");
        assert_eq!(err.code(), ErrorCode::FormatParse);
        assert!(
            err.message().contains("preferencias.json"),
            "{}",
            err.message()
        );
        assert_eq!(
            storage.get(&file()),
            Some(bytes),
            "the file keeps every byte"
        );
    }
    for start in [None, Some(Vec::new())] {
        let storage = match start {
            None => MemoryStorage::new(),
            Some(empty) => MemoryStorage::new().with(file(), empty),
        };
        write_preferences(&storage, &file(), &AppPreferences { halo: false }).unwrap();
        assert_eq!(
            read_preferences(&storage, &file()).unwrap(),
            AppPreferences { halo: false }
        );
    }
}

/// Observation 1 of the review (r1-adv-5): the cause is said in Spanish, with the line and the
/// column of a JSON that does not read, and never copies a value of the file (a U+202E in it
/// turned the status bar's text around).
#[test]
fn obs1_the_cause_is_in_spanish_and_copies_nothing_of_the_file() {
    let err = read_preferences(&held("esto no es json"), &file()).unwrap_err();
    let message = err.message();
    assert!(message.contains("línea 1, columna 1"), "{message}");
    assert!(!message.contains("expected"), "in Spanish: {message}");

    let hostile = format!(
        "{{\"schema\": \"{PREFERENCES_SCHEMA}\", \"halo\": \"ABC{}XYZ\"}}",
        "\u{202e}".repeat(1300)
    );
    let message = read_preferences(&held(&hostile), &file())
        .unwrap_err()
        .message()
        .to_string();
    assert!(message.contains("halo"), "{message}");
    assert!(
        !message.contains('\u{202e}') && !message.contains("ABC"),
        "copies nothing of the file: {message:?}"
    );
}
