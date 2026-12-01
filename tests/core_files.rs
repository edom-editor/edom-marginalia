//! Files and buffer removal, driven through `Editor::handle_key` against the in-memory file
//! system, and a few checks against the real one in a temporary directory.
//!
//! The tests of edom's `core/tests/files.rs` that need this package's code, moved here when
//! the packages left the edom repository (decision 0182).

use edom_example_config as example_config;

use std::sync::Arc;

use edom_core::{Editor, KeyChord, KeyOutcome, KeySeq, MemFs};

fn type_str(ed: &mut Editor, text: &str) {
    for c in text.chars() {
        ed.handle_key(KeyChord::char(c));
    }
}

fn keys(ed: &mut Editor, seq: &str) -> KeyOutcome {
    let seq: KeySeq = seq.parse().unwrap();
    let mut last = KeyOutcome::Pending;
    for chord in seq.chords() {
        last = ed.handle_key(*chord);
    }
    last
}

fn ran(command: &str) -> KeyOutcome {
    KeyOutcome::Ran {
        command: command.to_owned(),
    }
}

/// An editor over an in-memory file system. Home is `/home/me`, the working directory is
/// `/home/me/proj`.
fn editor() -> (Editor, Arc<MemFs>) {
    let fs = Arc::new(MemFs::new());
    fs.set_home_dir("/home/me");
    fs.set_current_dir("/home/me/proj");
    fs.add_file("/home/me/proj/notes.txt", "alpha\nbeta\n");
    fs.add_file("/home/me/proj/Makefile", "all:\n");
    fs.add_file("/home/me/proj/.hidden", "h");
    fs.add_file("/home/me/proj/src/main.rs", "fn main() {}\n");
    fs.add_file("/home/me/proj/src/lib.rs", "");
    fs.add_file("/home/me/proj/docs/readme.md", "# Read me\n");
    fs.add_file("/etc/hosts", "localhost\n");
    let mut ed = example_config::editor_with(crate::packages());
    ed.set_file_system(fs.clone());
    (ed, fs)
}

/// `C-x C-f`, type `name` after the directory the prompt starts with, `RET`.
fn find(ed: &mut Editor, name: &str) -> KeyOutcome {
    assert_eq!(keys(ed, "C-x C-f"), ran("find-file"));
    type_str(ed, name);
    keys(ed, "RET")
}

// ----- buffer order ----------------------------------------------------------------------------

#[test]
fn modified_file_buffers_are_marked_among_the_candidates() {
    let (mut ed, _fs) = editor();
    find(&mut ed, "notes.txt");
    type_str(&mut ed, "x");
    keys(&mut ed, "C-x b");
    // The marginalia package's annotations (decision 0058): `*` for a modified file.
    let annotations: Vec<String> = (0..2)
        .map(|i| ed.candidate_annotation(i).unwrap())
        .collect();
    assert!(annotations[0].starts_with("  "), "{annotations:?}");
    assert!(annotations[1].starts_with("* "), "{annotations:?}");
}
