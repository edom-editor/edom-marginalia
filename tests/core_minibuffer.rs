//! The minibuffer driven through `Editor::handle_key`: prompts, completion, accepting and
//! aborting, and the commands that use it.
//!
//! The tests of edom's `core/tests/minibuffer.rs` that need this package's code, moved here when
//! the packages left the edom repository (decision 0182).

use edom_core::{
    CommandSpec, Editor, Effect, Handler, KeyChord, KeyOutcome, KeySeq, SourceLoc, GLOBAL_LAYER,
};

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

fn remote(ed: &mut Editor, name: &str) {
    ed.define_command_with(
        CommandSpec {
            name: name.into(),
            effect: Effect::Reversible,
            doc: "Upcase the word at point.".into(),
            source: SourceLoc {
                file: "lisp/examples/commands.rkt".into(),
                line: 12,
            },
        },
        Handler::Remote,
    );
}

/// The texts of the matching candidates, best first.
fn matches(ed: &Editor) -> Vec<String> {
    let minibuffer = ed.minibuffer().expect("a prompt is active");
    (0..minibuffer.matches().len())
        .map(|i| minibuffer.matched(i).unwrap().text.clone())
        .collect()
}

fn selected(ed: &Editor) -> Option<String> {
    ed.minibuffer()
        .expect("a prompt is active")
        .selected_candidate()
        .map(|c| c.text.clone())
}

// ----- the commands ----------------------------------------------------------------------------

// spec: input/minibuffer#R70
#[test]
fn m_x_lists_every_command_with_its_effect_and_keys_and_runs_the_chosen_one() {
    let mut ed = Editor::new();
    ed.register_package(edom_api::host::native(edom_marginalia::package()));
    remote(&mut ed, "upcase-word");
    ed.bind_key_str(GLOBAL_LAYER, "C-c u", "upcase-word")
        .unwrap();
    type_str(&mut ed, "ab");
    keys(&mut ed, "M-x");
    let minibuffer = ed.minibuffer().unwrap();
    let names: Vec<_> = minibuffer
        .candidates()
        .iter()
        .map(|c| c.text.as_str())
        .collect();
    let all: Vec<_> = ed.commands().iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, all);
    // What M-x shows beside a command is the marginalia package's (decision 0058): its
    // keys, effect class and docstring.
    let annotation = |name: &str| {
        let i = (0..minibuffer.matches().len())
            .find(|i| minibuffer.matched(*i).unwrap().text == name)
            .unwrap();
        ed.candidate_annotation(i).unwrap()
    };
    // edom's own upcase-word, which the Lisp one replaces, was on M-u.
    assert!(annotation("upcase-word").starts_with("M-u, C-c u"));
    assert!(annotation("upcase-word").contains("reversible"));
    assert!(annotation("forward-char").starts_with("<right>, C-f"));
    assert!(annotation("execute-extended-command").starts_with("M-x"));
    assert!(annotation("self-insert-command").contains("reversible"));
    assert!(
        annotation("digit-argument").contains(", …"),
        "long lists are cut"
    );

    type_str(&mut ed, "back char");
    assert_eq!(
        matches(&ed),
        [
            "backward-char",
            "pdf-backward-char",
            // Evil's commands are there with evil off too (decision 0143).
            "evil-backward-char",
            "delete-backward-char",
            "evil-find-char-backward",
            "evil-delete-backward-char",
            "evil-find-char-to-backward",
            "evil-ex-delete-backward-char",
            "search-backward",
            "pdf-search-backward"
        ],
        "substrings by score, then flex matches (`char` spread over `search-backward`)"
    );
    assert_eq!(keys(&mut ed, "RET"), ran("backward-char"));
    assert!(ed.minibuffer().is_none());
    assert_eq!((ed.text().as_str(), ed.point()), ("ab", 1));
}

#[test]
fn switch_to_buffer_completes_buffer_names_and_creates_new_ones() {
    let mut ed = Editor::new();
    ed.register_package(edom_api::host::native(edom_marginalia::package()));
    let notes = ed.create_buffer("notes");
    let todo = ed.create_buffer("todo");
    assert_eq!(keys(&mut ed, "C-x b"), ran("switch-to-buffer"));
    let minibuffer = ed.minibuffer().unwrap();
    assert_eq!(minibuffer.prompt(), "Switch to buffer: ");
    assert!(!minibuffer.require_match());
    // The other buffers first, the current one last; the minibuffer is not offered.
    assert_eq!(matches(&ed), ["notes", "todo", "*scratch*"]);
    // Each with its size and mode (the marginalia package's, decision 0058).
    let annotations: Vec<String> = (0..3)
        .map(|i| ed.candidate_annotation(i).unwrap())
        .collect();
    assert!(
        annotations.iter().all(|a| a.contains("Fundamental")),
        "{annotations:?}"
    );

    type_str(&mut ed, "to");
    assert_eq!(matches(&ed), ["todo"]);
    assert_eq!(keys(&mut ed, "RET"), ran("exit-minibuffer"));
    assert_eq!(ed.current_buffer(), todo);
    assert!(ed.minibuffer().is_none());

    // RET on an empty input takes the first candidate: the most recent other buffer.
    keys(&mut ed, "C-x b");
    assert_eq!(matches(&ed), ["*scratch*", "notes", "todo"]);
    keys(&mut ed, "C-n RET");
    assert_eq!(ed.current_buffer(), notes);

    // A name no buffer has creates one.
    let before = ed.buffers().len();
    keys(&mut ed, "C-x b");
    type_str(&mut ed, "draft λ");
    assert!(matches(&ed).is_empty());
    keys(&mut ed, "RET");
    let draft = ed.find_buffer("draft λ").expect("created");
    assert_eq!(ed.current_buffer(), draft);
    assert_eq!(ed.buffers().len(), before + 1);
    assert_eq!(ed.message(), Some("draft λ (new buffer)"));
    type_str(&mut ed, "x");
    assert_eq!(ed.buffer(draft).unwrap().text(), "x");

    // A new name that is part of an existing one: M-RET takes the input as typed.
    keys(&mut ed, "C-x b");
    type_str(&mut ed, "note");
    assert_eq!(selected(&ed).as_deref(), Some("notes"));
    keys(&mut ed, "M-RET");
    assert_eq!(ed.buffer_name(ed.current_buffer()), Some("note"));

    // An empty name is refused, and aborting changes nothing.
    keys(&mut ed, "C-x b M-RET");
    assert_eq!(ed.message(), Some("bad-input: Empty buffer name"));
    assert!(ed.minibuffer().is_none());
    let current = ed.current_buffer();
    keys(&mut ed, "C-x b");
    type_str(&mut ed, "todo");
    keys(&mut ed, "C-g");
    assert_eq!(ed.current_buffer(), current);
}
