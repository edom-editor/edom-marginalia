//! Workspaces, driven through `Editor::handle_key`: the row, per-workspace buffers, undo,
//! and the workspace commands. See docs/design/decisions/workspaces.md.
//!
//! The tests of edom's `core/tests/workspaces.rs` that need this package's code, moved here when
//! the packages left the edom repository (decision 0182).

use edom_example_config as example_config;

use edom_core::{Editor, KeyChord, KeyOutcome, KeySeq, Value, WORKSPACE_ERROR};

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

fn failed_kind(outcome: &KeyOutcome) -> &str {
    match outcome {
        KeyOutcome::Failed { error, .. } => &error.kind,
        other => panic!("expected a failure, got {other:?}"),
    }
}

/// The texts of the candidates that match in the open prompt.
fn matches(ed: &Editor) -> Vec<String> {
    let minibuffer = ed.minibuffer().expect("a prompt is active");
    (0..minibuffer.matches().len())
        .map(|i| minibuffer.matched(i).unwrap().text.clone())
        .collect()
}

/// An editor with evil on, in normal state.
fn evil() -> Editor {
    let mut ed = example_config::editor_with(crate::packages());
    ed.set_evil(true);
    ed
}

// ----- the other workspace commands ------------------------------------------------------------

// spec: core/windows#R4, core/windows#R11, core/windows#R14a
#[test]
fn workspaces_are_renamed_and_switched_to_by_name() {
    let mut ed = evil();
    let home = ed.current_workspace();
    keys(&mut ed, "s-L i x ESC");
    let right = ed.current_workspace();

    assert_eq!(keys(&mut ed, "SPC TAB r"), ran("workspace-rename"));
    assert_eq!(ed.minibuffer().unwrap().prompt(), "Rename workspace: ");
    type_str(&mut ed, "notes");
    assert_eq!(keys(&mut ed, "RET"), ran("workspace-rename"));
    assert_eq!(ed.workspace_name(right), Some("notes"));
    assert!(ed.workspace_is_named(right));
    assert_eq!(ed.tree().node(right).unwrap().name(), "notes");
    assert_eq!(ed.message(), Some("Workspace notes"));
    assert_eq!(ed.find_workspace("notes"), Some(right));
    assert_eq!(ed.find_workspace("2"), None);
    assert_eq!(ed.workspace_index(right), Some(1), "the place stays");

    // The prompt for a named workspace starts with its name.
    keys(&mut ed, "SPC TAB r");
    let input = ed.buffer(ed.minibuffer().unwrap().buffer()).unwrap().text();
    assert_eq!(input, "notes");
    keys(&mut ed, "C-g");

    // Switch by name: the others first, the current one last.
    assert_eq!(keys(&mut ed, "SPC TAB TAB"), ran("workspace-switch"));
    assert_eq!(ed.minibuffer().unwrap().prompt(), "Switch to workspace: ");
    assert_eq!(matches(&ed), ["1", "notes"]);
    assert_eq!(
        ed.candidate_annotation(1),
        Some("#2  1 buffer".to_owned()),
        "the marginalia package's (decision 0058)"
    );
    assert_eq!(keys(&mut ed, "RET"), ran("workspace-switch"));
    assert_eq!(ed.current_workspace(), home);
    keys(&mut ed, "SPC TAB TAB");
    type_str(&mut ed, "not");
    keys(&mut ed, "RET");
    assert_eq!(ed.current_workspace(), right);
    assert_eq!(ed.text(), "x");
    // Only an existing workspace can be chosen.
    keys(&mut ed, "SPC TAB TAB");
    type_str(&mut ed, "nowhere");
    keys(&mut ed, "RET");
    assert_eq!(ed.message(), Some("No match"));
    keys(&mut ed, "C-g");

    // Names are unique and a name cannot be a number.
    let error = ed.rename_workspace(home, "notes").unwrap_err();
    assert_eq!(error.kind, WORKSPACE_ERROR);
    let outcome = ed.run_command_with_args("workspace-rename", None, vec![Value::Str("34".into())]);
    assert_eq!(failed_kind(&outcome), WORKSPACE_ERROR);
    assert_eq!(ed.workspace_name(right), Some("notes"));
    ed.rename_workspace(right, "notes").unwrap();
    assert_eq!(
        ed.rename_workspace(99, "x").unwrap_err().kind,
        WORKSPACE_ERROR
    );

    // An empty name takes the name away.
    ed.rename_workspace(right, "  ").unwrap();
    assert_eq!(ed.workspace_name(right), Some("2"));
    assert!(!ed.workspace_is_named(right));
}
