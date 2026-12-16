use super::*;
use redes_core::api::MemoryStorage;
use std::ffi::OsString;

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// An environment with the variable and `%APPDATA%` both set, as on a user's machine.
fn both_set(key: &str) -> Option<OsString> {
    match key {
        PREFERENCES_ENV => Some("D:/prueba/preferencias.json".into()),
        "APPDATA" => Some("C:/Users/x/AppData/Roaming".into()),
        _ => None,
    }
}

/// CA-18: `--snap`, `--video` and `--script` (and a bare `--tree`) never read nor write the saved
/// preference, wherever the environment puts it; only a file handed by hand is theirs.
#[test]
fn ca18_captures_never_reach_the_saved_preference() {
    for capture in [
        &["--snap", "x.png"][..],
        &["--video", "x.mp4"][..],
        &["--script", "x.json"][..],
        &["--tree", "x.json"][..],
    ] {
        assert_eq!(
            file_at_launch(&args(capture), &[], both_set),
            None,
            "{capture:?}"
        );
        let mut by_hand = args(capture);
        by_hand.extend(args(&[PREFERENCES_OPTION, "rota.json"]));
        let extra = args(&[PREFERENCES_OPTION, "rota.json"]);
        assert_eq!(
            file_at_launch(&by_hand, &extra, both_set),
            Some(PathBuf::from("rota.json")),
            "{by_hand:?}"
        );
    }
}

/// CA-19: the window finds the file from `REDES_PREFERENCIAS`, else under `%APPDATA%\Redes` (beside
/// the user's library layer, D142), else keeps none; an empty variable is no variable.
#[test]
fn ca19_the_window_finds_the_file_from_the_variable_else_under_appdata() {
    assert_eq!(
        file_at_launch(&[], &[], both_set),
        Some(PathBuf::from("D:/prueba/preferencias.json"))
    );
    let appdata_only = |key: &str| match key {
        PREFERENCES_ENV => Some(OsString::new()),
        _ => both_set(key),
    };
    assert_eq!(
        file_at_launch(&[], &[], appdata_only),
        Some(
            PathBuf::from("C:/Users/x/AppData/Roaming")
                .join("Redes")
                .join("preferencias.json")
        )
    );
    assert_eq!(file_at_launch(&[], &[], |_| None), None);
    assert_eq!(
        file_at_launch(&[], &args(&[PREFERENCES_OPTION]), both_set),
        None,
        "the option without its file names none"
    );
}

/// CA-19: absent and empty files start with the halo and say nothing; an unreadable one starts
/// with the halo and says so, naming the file and why, and is left as it was.
#[test]
fn ca19_an_unreadable_file_starts_with_the_halo_and_says_so() {
    let file = PathBuf::from("Redes/preferencias.json");
    let absent = Remembered::read(&MemoryStorage::new(), Some(file.clone()));
    assert!(absent.preferences.halo && absent.notice.is_none());
    assert_eq!(absent.file.as_deref(), Some(file.as_path()));

    let empty = MemoryStorage::new().with(file.clone(), Vec::new());
    let empty = Remembered::read(&empty, Some(file.clone()));
    assert!(empty.preferences.halo && empty.notice.is_none());

    let garbage = b"{\"schema\": \"redes.preferencias/1\", \"halo\": ".to_vec();
    let storage = MemoryStorage::new().with(file.clone(), garbage.clone());
    let unreadable = Remembered::read(&storage, Some(file.clone()));
    assert!(
        unreadable.preferences.halo,
        "an unreadable file never turns the halo off"
    );
    let notice = unreadable.notice.unwrap_or_default();
    assert!(notice.contains("ilegible"), "{notice}");
    assert!(notice.contains("preferencias.json"), "{notice}");
    assert!(notice.contains("JSON"), "the cause: {notice}");
    assert_eq!(
        storage.get(&file),
        Some(garbage),
        "the file is left as it was"
    );

    let none = Remembered::read(&MemoryStorage::new(), None);
    assert!(none.preferences.halo && none.notice.is_none() && none.file.is_none());
}

/// FIA: a preference that cannot be kept says why; with no file (a capture) nothing is written.
#[test]
fn fia_a_preference_that_cannot_be_kept_says_why() {
    let storage = MemoryStorage::new();
    assert_eq!(remember_halo(&storage, None, false), None);
    assert!(storage.paths().is_empty(), "a capture writes nothing");

    let file = PathBuf::from("Redes/preferencias.json");
    assert_eq!(remember_halo(&storage, Some(&file), false), None);
    assert_eq!(
        read_preferences(&storage, &file).unwrap(),
        AppPreferences { halo: false }
    );
}

/// Two notices at launch are both shown, the first one first.
#[test]
fn notices_at_launch_are_joined() {
    assert_eq!(joined(None, None), None);
    assert_eq!(joined(Some("a".into()), None).as_deref(), Some("a"));
    assert_eq!(joined(None, Some("b".into())).as_deref(), Some("b"));
    assert_eq!(
        joined(Some("a".into()), Some("b".into())).as_deref(),
        Some("a · b")
    );
}
