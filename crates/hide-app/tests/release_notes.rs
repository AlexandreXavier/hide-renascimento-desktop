//! docs/release.md, the notes for whoever publishes HIDE for Mac: the steps after the upload, and
//! the checklist before every release, with what the virtual machine takes (ticket #4).

use std::fs;
use std::path::PathBuf;

fn repository_file(path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The text under «## heading», up to the next heading of its level.
fn section(notes: &str, heading: &str) -> String {
    let mut lines = notes.lines();
    assert!(
        lines.by_ref().any(|line| line == format!("## {heading}")),
        "no section «{heading}»"
    );
    lines
        .take_while(|line| !line.starts_with("## "))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_steps_after_the_upload_are_those_of_the_iphone() {
    let steps = section(&repository_file("docs/release.md"), "Steps");
    for (step, words) in [
        ("Upload", vec!["scripts/release.sh", "origin/main"]),
        ("Processing", vec!["VALID", "processingState", "MAC_OS"]),
        (
            "Encryption",
            vec!["Standard encryption algorithms", "France"],
        ),
        ("TestFlight", vec!["Equipa HIDE"]),
        (
            "Attach the build",
            vec!["/relationships/build", "PREPARE_FOR_SUBMISSION", "MAC_OS"],
        ),
        (
            "Submit",
            vec!["reviewSubmissions", "reviewSubmissionItems", "submitted"],
        ),
    ] {
        assert!(steps.contains(&format!("**{step}")), "no step «{step}»");
        for word in words {
            assert!(steps.contains(word), "«{step}» does not mention {word}");
        }
    }
}

#[test]
fn the_checklist_has_the_three_things_to_check_before_every_release() {
    let notes = repository_file("docs/release.md");
    let checklist = section(&notes, "Before every release");
    // Images in both directions, open and addressed, with the iPhone and iPad and with the HIDE web.
    for word in [
        "HIDE for iPhone and iPad",
        "HIDE web",
        "open",
        "addressed",
        "both directions",
    ] {
        assert!(
            checklist.contains(word),
            "the exchange of images lacks «{word}»"
        );
    }
    // The macOS 12 virtual machine: identity and contacts kept, the group container, and the fallback.
    for word in [
        "macOS 12",
        "virtual machine",
        "identity",
        "contacts",
        "group.uk.hideapp.hide",
        "Group Containers",
        "container of the app itself",
    ] {
        assert!(
            checklist.contains(word),
            "the virtual machine lacks «{word}»"
        );
    }
}

/// The steps of ticket #4's comment: what the virtual machine is, and the commands that put a
/// version in it and open it.
#[test]
fn the_checklist_carries_the_steps_of_the_virtual_machine() {
    let checklist = section(&repository_file("docs/release.md"), "Before every release");
    for word in [
        "VMware Fusion",
        "/Volumes/Vouga/HIDE-macOS12/macOS12.vmwarevm",
        "macOS 12 limpo",
        "HIDE.iso",
        "HIDE_SIGN=yes scripts/test.sh build",
        "ditto -c -k --keepParent --norsrc --noextattr",
        "hdiutil makehybrid",
        "vmrun",
        "revertToSnapshot",
        "HIDEENSAIO",
        "ensaio",
    ] {
        assert!(
            checklist.contains(word),
            "the virtual machine's steps lack «{word}»"
        );
    }
}

/// What the script reads from `~/.appstoreconnect/env` by name is what the notes document.
#[test]
fn the_notes_document_every_setting_the_script_reads_and_every_variable_it_can_be_pointed_with() {
    let script = repository_file("scripts/release.sh");
    let notes = repository_file("docs/release.md");
    let mut names = Vec::new();
    for line in script
        .lines()
        .filter(|l| l.trim_start().starts_with(": \"${"))
    {
        let name: String = line
            .trim_start()
            .trim_start_matches(": \"${")
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || *c == '_')
            .collect();
        names.push(name);
    }
    for name in [
        "ASC_HOME",
        "ASC_TOOL",
        "XCODEBUILD",
        "SECURITY",
        "RELEASE_DIR",
    ] {
        names.push(name.to_string());
    }
    assert!(names.len() >= 9, "{names:?}");
    for name in names {
        assert!(
            notes.contains(&format!("`{name}`")),
            "docs/release.md does not document `{name}`"
        );
    }
}
