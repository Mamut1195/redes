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
            Ok(None),
            "{capture:?}"
        );
        let mut by_hand = args(capture);
        by_hand.extend(args(&[PREFERENCES_OPTION, "rota.json"]));
        let extra = args(&[PREFERENCES_OPTION, "rota.json"]);
        assert_eq!(
            file_at_launch(&by_hand, &extra, both_set),
            Ok(Some(PathBuf::from("rota.json"))),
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
        Ok(Some(PathBuf::from("D:/prueba/preferencias.json")))
    );
    let appdata_only = |key: &str| match key {
        PREFERENCES_ENV => Some(OsString::new()),
        _ => both_set(key),
    };
    assert_eq!(
        file_at_launch(&[], &[], appdata_only),
        Ok(Some(
            PathBuf::from("C:/Users/x/AppData/Roaming")
                .join("Redes")
                .join("preferencias.json")
        ))
    );
    assert_eq!(file_at_launch(&[], &[], |_| None), Ok(None));
}

/// B1 of the review (r1-adv-6): `--preferencias` needs a file that is not another option; without
/// one, the launch says how to use it instead of taking the next option as a file.
#[test]
fn b1_preferencias_needs_a_file_that_is_not_another_option() {
    for extra in [
        &[PREFERENCES_OPTION][..],
        &[PREFERENCES_OPTION, "--sin-halo"][..],
        &[PREFERENCES_OPTION, ""][..],
        &["cadena.redes", PREFERENCES_OPTION, "--snap", "x.png"][..],
    ] {
        let said = file_at_launch(&[], &args(extra), both_set).expect_err("refused");
        assert!(
            said.contains("--preferencias <archivo.json>"),
            "{extra:?}: {said}"
        );
    }
}

/// B1 of the review (r1-adv-3): the file of `--preferencias` is never opened as the project, even
/// a `.redes`; the project is still the loose `.redes`, before or after the option.
#[test]
fn b1_the_file_of_preferencias_is_never_the_project() {
    let project = |extra: &[&str]| crate::requested_project(&args(extra));
    assert_eq!(
        project(&["cadena.redes", PREFERENCES_OPTION, "victima.redes"]),
        Some(PathBuf::from("cadena.redes"))
    );
    assert_eq!(
        project(&[PREFERENCES_OPTION, "victima.redes", "cadena.redes"]),
        Some(PathBuf::from("cadena.redes"))
    );
    assert_eq!(project(&[PREFERENCES_OPTION, "victima.redes"]), None);
    assert_eq!(
        project(&["-p", "a.redes", PREFERENCES_OPTION, "b.redes"]),
        Some(PathBuf::from("a.redes"))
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
    assert!(notice.contains("no se guarda"), "{notice}");
    assert_eq!(unreadable.file, None, "B1: the session keeps nothing in it");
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

/// Observation 1 of the review (r1-adv-5): the notice is in Spanish, gives the line and column of
/// a JSON that does not read, ends with the file (the end the status bar keeps whole) and copies
/// no value of it.
#[test]
fn obs1_the_notice_is_in_spanish_ends_with_the_file_and_copies_nothing() {
    let file = PathBuf::from("C:/Users/alguien/AppData/Roaming/Redes/preferencias.json");
    let broken = MemoryStorage::new().with(file.clone(), b"esto no es json".to_vec());
    let notice = Remembered::read(&broken, Some(file.clone()))
        .notice
        .unwrap();
    assert!(notice.contains("línea 1, columna 1"), "{notice}");
    assert!(!notice.contains("expected"), "{notice}");
    assert!(notice.ends_with(&file.display().to_string()), "{notice}");
    let shown = crate::status_notice(&notice);
    assert!(shown.starts_with("Preferencias ilegibles"), "{shown}");
    assert!(
        shown.ends_with("Redes/preferencias.json"),
        "the bar shows the file: {shown}"
    );

    let hostile = format!(
        "{{\"schema\": \"redes.preferencias/1\", \"halo\": \"ABC{}XYZ\"}}",
        "\u{202e}".repeat(1300)
    );
    let storage = MemoryStorage::new().with(file.clone(), hostile.into_bytes());
    let notice = Remembered::read(&storage, Some(file)).notice.unwrap();
    assert!(
        !notice.contains('\u{202e}') && !notice.contains("ABC"),
        "{notice:?}"
    );
}

/// The launch's preferences on a window: the remembered halo and its file; `--sin-halo` still
/// wins; the notice goes after the window's own.
#[test]
fn ca19_the_launch_applies_the_remembered_halo_after_the_window_s_notice() {
    let mut st = crate::State::open(redes_core::api::demos::cadena().unwrap(), None, None);
    st.aviso = Some("del proyecto".into());
    let file = PathBuf::from("Redes/preferencias.json");
    Remembered {
        file: Some(file.clone()),
        preferences: AppPreferences { halo: false },
        notice: Some("de las preferencias".into()),
    }
    .apply(&mut st);
    assert!(!st.halo);
    assert_eq!(st.preferences, Some(file));
    assert_eq!(
        st.aviso.as_deref(),
        Some("del proyecto · de las preferencias")
    );

    let mut off = crate::State::open(redes_core::api::demos::cadena().unwrap(), None, None);
    off.halo = false;
    Remembered::read(&MemoryStorage::new(), None).apply(&mut off);
    assert!(!off.halo, "--sin-halo still wins over the halo on");
}
