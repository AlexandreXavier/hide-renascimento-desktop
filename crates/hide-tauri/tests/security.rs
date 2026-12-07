//! What the app is allowed to load and to do, as tauri.conf.json, the capabilities and Cargo.lock
//! say (ADR-0005, ADR-0009): only its own files, a CSP without remote origins, and no permission
//! for HTTP, shell, the updater, the camera or notifications.
use serde_json::Value;
use std::path::{Path, PathBuf};

fn crate_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
}

fn json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn config() -> Value {
    json(&crate_file("tauri.conf.json"))
}

/// Every capability: the files of capabilities/ and any written inside tauri.conf.json.
fn capabilities() -> Vec<Value> {
    let mut all: Vec<Value> = std::fs::read_dir(crate_file("capabilities"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| json(&path))
        .collect();
    if let Some(Value::Array(listed)) = config().pointer("/app/security/capabilities") {
        all.extend(listed.iter().filter(|c| c.is_object()).cloned());
    }
    all
}

#[test]
fn the_webview_loads_the_files_built_into_the_app() {
    let config = config();
    assert_eq!(config["identifier"], "uk.hideapp.hide");
    assert_eq!(config["productName"], "HIDE");
    assert_eq!(config["version"], "6.0.0");
    // No server: not one in development (devUrl), nor a remote one for the files.
    assert!(config.pointer("/build/devUrl").is_none(), "devUrl");
    let dist = config
        .pointer("/build/frontendDist")
        .and_then(Value::as_str);
    assert_eq!(dist, Some("ui/dist"));
    let windows = config
        .pointer("/app/windows")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(windows.len(), 1, "one window");
    for window in windows {
        assert!(
            window.get("url").is_none(),
            "a window opens the app's index.html"
        );
        assert_eq!(window["title"], "HIDE");
    }
    // The asset protocol would serve the PC's files to the webview.
    assert_ne!(
        config.pointer("/app/security/assetProtocol/enable"),
        Some(&Value::Bool(true))
    );
    assert!(
        config
            .pointer("/app/security/dangerousDisableAssetCspModification")
            .is_none()
    );
    assert!(config.pointer("/app/security/devCsp").is_none(), "one CSP");
}

/// The sources a directive of the CSP may list: the app itself, nothing, the IPC with the Rust
/// side (ipc: on Linux, http://ipc.localhost on Windows), and images made in the page.
const LOCAL_SOURCES: &[&str] = &[
    "'self'",
    "'none'",
    "ipc:",
    "http://ipc.localhost",
    "blob:",
    "data:",
];

#[test]
fn the_csp_allows_no_remote_origin() {
    let config = config();
    let csp = config
        .pointer("/app/security/csp")
        .and_then(Value::as_object)
        .expect("a CSP, as an object of directives");
    for directive in [
        "default-src",
        "script-src",
        "style-src",
        "connect-src",
        "img-src",
    ] {
        assert!(csp.contains_key(directive), "{directive}");
    }
    for name in ["object-src", "base-uri", "form-action", "frame-src"] {
        assert_eq!(csp.get(name), Some(&Value::from("'none'")), "{name}");
    }
    for (name, value) in csp {
        let sources: Vec<&str> = match value {
            Value::String(s) => s.split_whitespace().collect(),
            Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
            other => panic!("{name}: {other}"),
        };
        for source in sources {
            assert!(
                LOCAL_SOURCES.contains(&source),
                "{name} allows {source}, which is not the app's own"
            );
        }
    }
    let scripts = csp["script-src"].as_str().unwrap();
    assert!(!scripts.contains("blob:") && !scripts.contains("data:"));
}

/// The permissions of plugins that would reach the network, run programs, update the app, or use
/// the camera or notifications.
const FORBIDDEN_PLUGINS: &[&str] = &[
    "http",
    "shell",
    "updater",
    "process",
    "notification",
    "barcode-scanner",
    "websocket",
    "upload",
    "deep-link",
];

#[test]
fn the_capabilities_grant_no_network_shell_updater_or_camera() {
    let capabilities = capabilities();
    assert!(!capabilities.is_empty());
    for capability in &capabilities {
        let name = &capability["identifier"];
        // A capability with remote URLs gives pages on the web access to the app.
        assert!(capability.get("remote").is_none(), "{name}: remote");
        assert_eq!(capability["windows"], Value::from(vec!["main"]), "{name}");
        let permissions = capability["permissions"].as_array().unwrap();
        for permission in permissions {
            let id = permission
                .as_str()
                .or_else(|| permission["identifier"].as_str())
                .unwrap();
            let plugin = id.split(':').next().unwrap();
            assert!(
                !FORBIDDEN_PLUGINS.contains(&plugin) && !id.contains("camera"),
                "{name} grants {id}"
            );
        }
    }
}

#[test]
fn the_app_has_no_plugin_for_the_network_shell_updater_or_camera() {
    let lock = std::fs::read_to_string(crate_file("../../Cargo.lock")).unwrap();
    for plugin in FORBIDDEN_PLUGINS {
        let line = format!("name = \"tauri-plugin-{plugin}\"");
        assert!(
            !lock.contains(&line),
            "Cargo.lock has tauri-plugin-{plugin}"
        );
    }
    assert!(
        !lock.contains("camera"),
        "Cargo.lock has a crate for the camera"
    );
}
