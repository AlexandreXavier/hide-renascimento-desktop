//! The webview shows only the app's own files (ADR-0009): a link or a redirection to anywhere else
//! is not followed inside the window.
use hide_tauri::is_own_page;
use tauri::Url;

fn own(url: &str) -> bool {
    is_own_page(&Url::parse(url).unwrap())
}

#[test]
fn the_apps_files_are_its_own_pages() {
    // Where Tauri serves them: on Linux (and the Mac) and on Windows.
    assert!(own("tauri://localhost/"));
    assert!(own("tauri://localhost/index.html#extrair"));
    assert!(own("http://tauri.localhost/index.html"));
    assert!(own("https://tauri.localhost/"));
}

#[test]
fn the_web_is_not() {
    assert!(!own("https://app.hideapp.uk/#contacto=abc"));
    assert!(!own("http://example.com/"));
    assert!(!own("https://tauri.localhost.example.com/"));
    assert!(!own("https://example.com/tauri.localhost/"));
}

#[test]
fn nor_a_server_on_this_pc() {
    assert!(!own("http://localhost:5173/"));
    assert!(!own("http://127.0.0.1/"));
    assert!(!own("http://tauri.localhost:8080/"));
    assert!(!own("tauri://localhost:1420/"));
}

#[test]
fn nor_the_pcs_files_or_other_schemes() {
    assert!(!own("file:///C:/Users/a/imagem.png"));
    assert!(!own("file:///home/a/imagem.png"));
    assert!(!own("data:text/html,<p>HIDE</p>"));
    assert!(!own("asset://localhost/home/a/imagem.png"));
    assert!(!own("ftp://tauri.localhost/"));
}

#[test]
fn nor_a_page_that_carries_a_name_and_password() {
    assert!(!own("http://someone@tauri.localhost/"));
    assert!(!own("tauri://user:secret@localhost/"));
}
