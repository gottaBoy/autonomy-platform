use std::{fs, path::Path};

fn sources(path: &Path) -> Vec<(String, String)> {
    let mut result = vec![];
    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            result.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            result.push((
                path.display().to_string(),
                fs::read_to_string(path).unwrap(),
            ));
        }
    }
    result
}

#[test]
fn dependencies_point_inwards() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (path, code) in sources(&root.join("domain")) {
        for forbidden in [
            "crate::application",
            "crate::infrastructure",
            "crate::interfaces",
            "sqlx::",
            "axum::",
            "tokio::",
            "std::env",
            "std::fs",
        ] {
            assert!(
                !code.contains(forbidden),
                "{path} depends on outer layer {forbidden}"
            );
        }
    }
    for (path, code) in sources(&root.join("application")) {
        if path.ends_with("tests.rs") {
            continue;
        }
        for forbidden in [
            "crate::infrastructure",
            "crate::interfaces",
            "sqlx::",
            "axum::",
        ] {
            assert!(
                !code.contains(forbidden),
                "{path} depends on outer layer {forbidden}"
            );
        }
    }
    let http = fs::read_to_string(root.join("interfaces/http.rs")).unwrap();
    for forbidden in [
        "crate::infrastructure",
        "infrastructure::",
        "sqlx::",
        "workflows::apply",
        "geometry::plan",
    ] {
        assert!(
            !http.contains(forbidden),
            "HTTP bypasses application layer: {forbidden}"
        );
    }
}
