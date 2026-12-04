use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use lutris_core::paths::LutrisPaths;
use lutris_core::schema::{
    load_with_extractor, parse_schema_json, schema_candidates, SchemaResponse,
};

const FIXTURE: &str = r#"{
  "ok": true,
  "lutrisVersion": "0.5.22",
  "system": [
    {
      "section": "system",
      "option": "gamemode",
      "kind": "bool",
      "label": "Habilitar o Feral GameMode",
      "help": "",
      "group": "Sistema",
      "default": true,
      "choices": null,
      "advanced": false,
      "dynamicDefault": false,
      "dynamicChoices": false
    }
  ],
  "systemDefaults": {"gamemode": true},
  "systemDefaultsByRunner": {"wine": {"gamemode": false}},
  "runners": [
    {
      "slug": "wine",
      "label": "Wine",
      "game": [],
      "runner": [
        {
          "section": "wine",
          "option": "dxvk",
          "kind": "bool",
          "label": "Habilitar DXVK",
          "help": "",
          "group": "Gráficos",
          "default": true,
          "choices": null,
          "advanced": false,
          "dynamicDefault": false,
          "dynamicChoices": false
        }
      ],
      "error": null
    },
    {
      "slug": "linux",
      "label": "Linux",
      "game": [],
      "runner": [],
      "error": null
    }
  ]
}"#;

fn paths_at(root: &std::path::Path) -> LutrisPaths {
    LutrisPaths {
        data_dir: root.to_path_buf(),
        config_dir: Some(root.join("config")),
        db_path: root.join("pga.db"),
        games_dir: Some(root.join("games")),
        runners_dir: Some(root.join("runners")),
        coverart_dir: None,
        banners_dir: None,
        system_yml: Some(root.join("config/system.yml")),
        flatpak: false,
    }
}

fn fixture_response() -> SchemaResponse {
    parse_schema_json(FIXTURE).unwrap()
}

#[test]
fn parses_translated_schema_and_defaults_by_runner() {
    let parsed = fixture_response();
    assert_eq!(parsed.system[0].label, "Habilitar o Feral GameMode");
    assert_eq!(parsed.system[0].section, "system");
    assert_eq!(parsed.system[0].group, "Sistema");
    assert_eq!(parsed.system_defaults["gamemode"], serde_json::json!(true));
    assert_eq!(
        parsed.system_defaults_by_runner["wine"]["gamemode"],
        serde_json::json!(false)
    );
    assert_eq!(parsed.runners[0].runner[0].section, "wine");
    assert_eq!(parsed.runners[0].runner[0].label, "Habilitar DXVK");
    assert!(!parsed.degraded);
}

#[test]
fn candidates_are_union_sorted_and_always_include_wine_and_linux() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    std::fs::create_dir_all(root.join("runners/pcsx2")).unwrap();
    std::fs::create_dir_all(root.join("config/runners")).unwrap();
    std::fs::write(root.join("config/runners/rpcs3.yml"), "rpcs3: {}\n").unwrap();
    let paths = paths_at(root);

    let candidates = schema_candidates(&paths, &["wine".into(), "linux".into()]);
    assert_eq!(candidates, vec!["linux", "pcsx2", "rpcs3", "wine"]);
}

#[test]
fn cache_round_trips_and_extractor_failure_is_degraded() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    let paths = paths_at(root);
    let cache = root.join("cache/schema.json");
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));

    let first = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(!first.degraded);
    assert!(cache.exists());
    assert_eq!(
        std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let second = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(!second.degraded);

    let failed = load_with_extractor(&paths, &["wine".into()], true, &cache, |_| {
        Err(lutris_core::LutrisError::Config("python falhou".into()))
    });
    assert!(failed.degraded);
    assert!(failed
        .runners
        .iter()
        .any(|runner| runner.slug == "wine" && runner.error.is_some()));
}

#[test]
fn corrupt_cache_is_ignored_and_reextracted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let paths = paths_at(root);
    let cache = root.join("cache/schema.json");
    std::fs::write(&cache, "isto não é JSON").unwrap();

    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let response = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };

    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert!(!response.degraded);
}

#[test]
fn stale_schema_version_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("runners/wine")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let paths = paths_at(root);
    let cache = root.join("cache/schema.json");
    let mut stale = fixture_response();
    stale.schema_version = 0;
    std::fs::write(&cache, serde_json::to_string(&stale).unwrap()).unwrap();

    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let response = {
        let calls = calls.clone();
        load_with_extractor(&paths, &["wine".into()], false, &cache, move |_| {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(fixture_response())
        })
    };

    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(response.schema_version, lutris_core::schema::SCHEMA_VERSION);
}

#[test]
fn runner_error_does_not_drop_other_runners() {
    let json = FIXTURE.replace(
        r#""runners": ["#,
        r#""runners": [{"slug":"broken","label":"Broken","game":[],"runner":[],"error":"falhou"},"#,
    );
    let parsed = parse_schema_json(&json).unwrap();
    assert_eq!(parsed.runners.len(), 3);
    assert_eq!(parsed.runners[0].error.as_deref(), Some("falhou"));
    assert_eq!(parsed.runners[1].slug, "wine");
    assert_eq!(parsed.runners[2].slug, "linux");
}

#[test]
#[ignore = "smoke real: exige Lutris instalado"]
fn real_schema_has_system_and_wine_options() {
    let paths = LutrisPaths::discover();
    let response = lutris_core::schema::extract_schema(&paths, &["wine".into(), "linux".into()])
        .expect("extração real");
    assert!(response.system.len() >= 30, "sistema: {}", response.system.len());
    let wine = response.runners.iter().find(|r| r.slug == "wine").unwrap();
    assert!(wine.runner.len() >= 20, "wine: {}", wine.runner.len());
}
