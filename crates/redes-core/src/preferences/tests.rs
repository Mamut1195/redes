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
