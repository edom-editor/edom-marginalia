//! The marginalia package (decision 0058): each category's annotations, `M-A` cycling them,
//! nothing shown while the package is disabled, and the cost of a large prompt.

use edom_api::host::Host;
use std::sync::Arc;
use std::time::Instant;

use edom_bookmark::prelude::*;
use edom_bookmark::BookmarkPlace;
use edom_core::{Editor, MemFs, Value};
use edom_test_support::{keys, type_str};

fn editor() -> (Editor, Arc<MemFs>) {
    let fs = Arc::new(MemFs::new());
    fs.set_home_dir("/home/me");
    fs.set_current_dir("/home/me");
    fs.add_file("/home/me/notes.txt", "alpha\nbeta\n");
    fs.add_file("/home/me/big.bin", "x".repeat(12_800));
    fs.add_dir("/home/me/src");
    let mut ed = Editor::new();
    ed.set_file_system(fs.clone());
    ed.register_package(edom_api::host::native(edom_bookmark::package()));
    ed.register_package(edom_api::host::native(edom_marginalia::package()));
    (ed, fs)
}

/// The annotation shown beside the candidate `text` of the open prompt.
fn annotation(ed: &Editor, text: &str) -> Option<String> {
    let minibuffer = ed.minibuffer().expect("a prompt");
    let i = (0..minibuffer.matches().len())
        .find(|i| minibuffer.matched(*i).is_some_and(|c| c.text == text))
        .unwrap_or_else(|| panic!("{text} is not a candidate"));
    ed.candidate_annotation(i)
}

fn run(ed: &mut Editor, command: &str, args: Vec<Value>) {
    ed.run_command_with_args(command, None, args);
}

// spec: input/minibuffer#R50, input/minibuffer#R51, input/minibuffer#R52, packages/marginalia#R7
#[test]
fn files_show_permissions_size_and_age() {
    let (mut ed, _) = editor();
    run(&mut ed, "find-file", vec![]);
    let file = annotation(&ed, "big.bin").expect("annotated");
    // The memory file system keeps no times: no age here (the unit test has them).
    assert!(file.starts_with("-rw-r--r--    12k"), "{file}");
    let dir = annotation(&ed, "src/").expect("annotated");
    assert!(dir.starts_with('d'), "{dir}");
    // Recent files are files too: absolute paths, abbreviated.
    keys(&mut ed, "C-g");
    ed.open_file("/home/me/notes.txt").unwrap();
    ed.open_file("/home/me/big.bin").unwrap();
    run(&mut ed, "recent-files", vec![]);
    let recent = annotation(&ed, "~/notes.txt").expect("annotated");
    assert!(recent.contains("11"), "{recent}");
}

// spec: packages/marginalia#R8, packages/marginalia#R22
#[test]
fn buffers_show_modified_size_mode_and_file() {
    let (mut ed, _) = editor();
    let notes = ed.open_file("/home/me/notes.txt").unwrap();
    ed.switch_to_buffer(1).unwrap();
    let _ = notes;
    run(&mut ed, "switch-to-buffer", vec![]);
    let shown = annotation(&ed, "notes.txt").expect("annotated");
    assert!(shown.contains("~/notes.txt"), "{shown}");
    assert!(shown.contains("Text"), "{shown}");
    assert!(shown.contains("11"), "{shown}");
}

// spec: input/minibuffer#R50, input/minibuffer#R51, input/minibuffer#R52, packages/marginalia#R9
#[test]
fn commands_show_keys_effect_docstring_and_a_modes_state() {
    let (mut ed, _) = editor();
    keys(&mut ed, "M-x");
    let save = annotation(&ed, "save-buffer").expect("annotated");
    assert!(save.contains("C-x C-s"), "{save}");
    assert!(save.contains("external"), "{save}");
    let fill = annotation(&ed, "auto-fill-mode").expect("annotated");
    assert!(fill.starts_with("off"), "{fill}");
    assert!(fill.contains("Toggle auto-fill-mode"), "{fill}");
}

// spec: packages/marginalia#R10, packages/marginalia#R11, packages/marginalia#R13
// spec: packages/marginalia#R14
#[test]
fn variables_packages_themes_and_workspaces() {
    let (mut ed, _) = editor();
    // describe-variable's Lisp half asks with these, in the category variable (decision
    // 0075); the core opens the prompt for it.
    ed.lisp_read(
        1,
        edom_core::LispRead {
            prompt: "Describe variable: ".into(),
            candidates: vec![
                ("fill-column".into(), None),
                ("after-save-hook".into(), None),
                ("my-var".into(), Some("init.rkt:3".into())),
            ],
            require_match: true,
            category: Some("variable".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let fill = annotation(&ed, "fill-column").unwrap();
    assert!(fill.starts_with("70"), "{fill}");
    assert!(fill.contains("int"), "{fill}");
    assert!(fill.contains("The column lines are filled at"), "{fill}");
    let hook = annotation(&ed, "after-save-hook").unwrap();
    assert!(hook.starts_with("hook, "), "{hook}");
    assert_eq!(annotation(&ed, "my-var").as_deref(), Some("init.rkt:3"));
    keys(&mut ed, "C-g");

    ed.package_disable("edom-bookmark").unwrap();
    run(&mut ed, "package-enable", vec![]);
    let bookmarks = annotation(&ed, "edom-bookmark").unwrap();
    assert!(bookmarks.contains("disabled"), "{bookmarks}");
    keys(&mut ed, "C-g");
    ed.package_enable("edom-bookmark").unwrap();

    run(&mut ed, "load-theme", vec![]);
    let auto = annotation(&ed, "auto").unwrap();
    assert!(auto.starts_with("follow the system"), "{auto}");
    keys(&mut ed, "C-g");

    ed.run_command("workspace-new", None);
    run(&mut ed, "workspace-switch", vec![]);
    let minibuffer = ed.minibuffer().unwrap();
    let name = minibuffer.matched(0).unwrap().text.clone();
    let shown = annotation(&ed, &name).unwrap();
    assert!(shown.starts_with('#'), "{shown}");
    assert!(shown.contains("buffer"), "{shown}");
}

// spec: packages/marginalia#R12
#[test]
fn bookmarks_show_their_type_and_place() {
    let (mut ed, _) = editor();
    ed.api()
        .set_bookmark_file(Some("/home/me/bookmarks.eld".into()))
        .unwrap();
    ed.api()
        .bookmark_store(
            "docs",
            BookmarkPlace::Page {
                url: "https://example.com/docs".into(),
                title: None,
                private: false,
            },
        )
        .unwrap();
    run(&mut ed, "bookmark-jump", vec![]);
    let docs = annotation(&ed, "docs").expect("annotated");
    assert_eq!(docs, "url   https://example.com/docs");
}

// spec: input/minibuffer#R50, input/minibuffer#R51, input/minibuffer#R52, packages/marginalia#R1
// spec: packages/marginalia#R2, packages/marginalia#R3, packages/marginalia#R23
#[test]
fn m_a_cycles_detailed_brief_and_none() {
    let (mut ed, _) = editor();
    keys(&mut ed, "M-x");
    let detailed = annotation(&ed, "save-buffer").unwrap();
    keys(&mut ed, "M-A");
    assert_eq!(ed.message(), Some("Annotations: brief"));
    let brief = annotation(&ed, "save-buffer").unwrap();
    assert!(brief.len() < detailed.len(), "{brief} / {detailed}");
    assert!(brief.contains("C-x C-s"), "{brief}");
    keys(&mut ed, "M-A");
    assert_eq!(annotation(&ed, "save-buffer"), None);
    // The category keeps its choice for the next prompt.
    keys(&mut ed, "C-g");
    keys(&mut ed, "M-x");
    assert_eq!(annotation(&ed, "save-buffer"), None);
    keys(&mut ed, "M-A");
    assert_eq!(annotation(&ed, "save-buffer").as_deref(), Some(&*detailed));
}

// spec: input/minibuffer#R50, input/minibuffer#R51, input/minibuffer#R52, packages/marginalia#R20
#[test]
fn disabled_no_prompt_shows_annotations_and_nothing_breaks() {
    let (mut ed, _) = editor();
    ed.package_disable("edom-marginalia").unwrap();
    keys(&mut ed, "M-x");
    assert_eq!(annotation(&ed, "save-buffer"), None);
    keys(&mut ed, "C-g");
    run(&mut ed, "find-file", vec![]);
    assert_eq!(annotation(&ed, "big.bin"), None);
    type_str(&mut ed, "notes");
    keys(&mut ed, "RET");
    assert_eq!(ed.buffer_name(ed.current_buffer()), Some("notes.txt"));
    assert!(ed.command("marginalia-cycle").is_none());
}

/// A candidate's own annotation (a Lisp `completing-read`'s `(TEXT ANNOTATION)`) is shown
/// when no annotator answers for it: one marginalia does not know, or any with the package
/// disabled. Marginalia's `none` shows nothing, not even that.
// spec: input/minibuffer#R50
// spec: input/minibuffer#R51, input/minibuffer#R52
#[test]
fn a_candidates_own_annotation_shows_when_no_annotator_answers() {
    let (mut ed, _) = editor();
    let read = || edom_core::LispRead {
        prompt: "Pick: ".into(),
        candidates: vec![
            ("save-buffer".into(), Some("own".into())),
            ("no-such-command-here".into(), Some("mine".into())),
        ],
        category: Some("command".into()),
        ..Default::default()
    };
    ed.lisp_read(1, read()).unwrap();
    let marginalia = annotation(&ed, "save-buffer").unwrap();
    assert!(marginalia.contains("C-x C-s"), "{marginalia}");
    assert_eq!(
        annotation(&ed, "no-such-command-here").as_deref(),
        Some("mine")
    );
    keys(&mut ed, "M-A");
    keys(&mut ed, "M-A");
    assert_eq!(ed.message(), Some("Annotations: none"));
    assert_eq!(annotation(&ed, "no-such-command-here"), None);
    keys(&mut ed, "M-A");
    keys(&mut ed, "C-g");

    ed.package_disable("edom-marginalia").unwrap();
    ed.lisp_read(2, read()).unwrap();
    assert_eq!(annotation(&ed, "save-buffer").as_deref(), Some("own"));
    assert_eq!(
        annotation(&ed, "no-such-command-here").as_deref(),
        Some("mine")
    );
}

/// A directory of 50,000 files: opening the prompt reads no file's metadata, and the rows
/// shown are annotated in a few milliseconds (docs/design/measurements.md).
// spec: input/minibuffer#R50, input/minibuffer#R51, input/minibuffer#R52, packages/marginalia#P1
#[test]
fn a_large_prompt_annotates_only_what_it_shows() {
    let (mut ed, fs) = editor();
    for i in 0..50_000 {
        fs.add_file(format!("/home/me/many/f{i:05}.txt"), "x");
    }
    let start = Instant::now();
    run(&mut ed, "find-file", vec![]);
    type_str(&mut ed, "many/");
    let open = start.elapsed();
    let start = Instant::now();
    let shown: Vec<Option<String>> = (0..20).map(|i| ed.candidate_annotation(i)).collect();
    let first = start.elapsed();
    let start = Instant::now();
    for _ in 0..100 {
        for i in 0..20 {
            ed.candidate_annotation(i);
        }
    }
    let again = start.elapsed() / 100;
    assert!(shown.iter().all(Option::is_some));
    eprintln!(
        "50,000 files: prompt and typing {open:?}; 20 rows annotated {first:?} the first time, \
         {again:?} again"
    );
    assert!(first.as_millis() < 200, "{first:?}");
}

// spec: packages/marginalia#R11
#[test]
fn a_fetched_package_says_where_it_is_from_and_whether_it_is_trusted() {
    let (mut ed, _) = editor();
    ed.use_package(edom_core::Declaration {
        name: "foo".into(),
        source: Some("github:someone/foo".into()),
        pin: Some("v1.2".into()),
        grants: vec![edom_core::DeclaredGrant::Exact(
            edom_core::GrantKind::Process,
            "git".into(),
        )],
        ..edom_core::Declaration::default()
    })
    .unwrap();
    run(&mut ed, "package-disable", vec![]);
    let foo = annotation(&ed, "foo").unwrap();
    assert!(foo.starts_with("v1.2"), "{foo}");
    assert!(foo.contains("github:someone/foo@not fetched"), "{foo}");
    assert!(foo.contains("run git"), "{foo}");
    keys(&mut ed, "C-g");
}

static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_700_000_000);

fn clock() -> u64 {
    CLOCK.load(std::sync::atomic::Ordering::Relaxed)
}

// spec: packages/marginalia#R5, packages/marginalia#R16
#[test]
fn kill_ring_entries_show_their_age_how_and_size() {
    let (mut ed, _) = editor();
    ed.set_clock(clock);
    ed.kill_new("an old line".to_owned());
    CLOCK.fetch_add(7200, std::sync::atomic::Ordering::Relaxed);
    ed.kill_new("two\nlines\n".to_owned());
    // A copy pushed straight onto the ring is stamped when the ring is next looked at.
    run(&mut ed, "yank-from-kill-ring", vec![]);
    let prompt = ed.minibuffer().expect("the kill ring prompt");
    assert_eq!(prompt.category().map(|c| c.name()), Some("kill-ring"));
    let old = annotation(&ed, "an old line").expect("annotated");
    assert!(old.starts_with("2 hours ago"), "{old}");
    assert!(old.contains("11 chars"), "{old}");
    let new = annotation(&ed, "two⏎lines⏎").expect("annotated");
    assert!(new.starts_with("just now"), "{new}");
    assert!(new.contains("2 lines"), "{new}");
    // The prompt still yanks what it shows.
    keys(&mut ed, "C-g");
    CLOCK.fetch_sub(7200, std::sync::atomic::Ordering::Relaxed);
}

// spec: engine/faces-themes#R13, packages/marginalia#R17
#[test]
fn faces_show_their_colours_and_doc() {
    let (mut ed, _) = editor();
    run(&mut ed, "describe-face", vec![]);
    assert_eq!(
        ed.minibuffer().and_then(|m| m.category()).map(|c| c.name()),
        Some("face")
    );
    let keyword = ed.face("keyword").expect("a face");
    let shown = annotation(&ed, "keyword").expect("annotated");
    assert!(shown.starts_with(&keyword.colors()), "{shown}");
    assert!(shown.contains("font-lock-keyword-face"), "{shown}");
    assert!(annotation(&ed, "diff-added").is_some());
}

// spec: packages/marginalia#R18
#[test]
fn characters_show_themselves_and_their_code() {
    let (mut ed, _) = editor();
    run(&mut ed, "insert-char", vec![]);
    type_str(&mut ed, "greek small letter lamda");
    assert_eq!(
        annotation(&ed, "GREEK SMALL LETTER LAMDA").as_deref(),
        Some("λ  U+03BB")
    );
}

// spec: packages/marginalia#R1
#[test]
fn m_a_without_an_annotated_prompt_says_so_and_changes_nothing() {
    let (mut ed, _) = editor();
    ed.run_command("marginalia-cycle", None);
    assert_eq!(ed.message(), Some("This prompt has no annotations"));
    keys(&mut ed, "M-x");
    assert!(annotation(&ed, "save-buffer").is_some());
}

/// Call the registry's function `name` with `args` through `Ed::call`, as another package
/// would, and return what it answered.
fn call(ed: &mut Editor, name: &str, args: Vec<Value>) -> Result<Value, String> {
    let answer = Arc::new(std::sync::Mutex::new(None));
    let keep = answer.clone();
    ed.api().call(name, args, move |_, value| {
        *keep.lock().unwrap() = Some(value.map_err(|e| e.message));
    });
    let value = answer.lock().unwrap().take();
    value.expect("a native function answers at once")
}

fn text(value: Result<Value, String>) -> String {
    match value {
        Ok(Value::Str(text)) => text,
        other => panic!("not a string: {other:?}"),
    }
}

// spec: packages/marginalia#R31, packages/marginalia#R32
#[test]
fn the_annotators_are_functions_of_the_registry() {
    let (mut ed, _) = editor();
    ed.open_file("/home/me/notes.txt").unwrap();
    let lamda = || vec![Value::Str("GREEK SMALL LETTER LAMDA".into())];
    assert_eq!(
        call(&mut ed, "marginalia-annotate-char", lamda()),
        Ok(Value::Str("λ  U+03BB".into()))
    );
    // In full, whatever marginalia-cycle chose for the prompts.
    run(&mut ed, "insert-char", vec![]);
    keys(&mut ed, "M-A");
    assert_eq!(ed.message(), Some("Annotations: brief"));
    keys(&mut ed, "C-g");
    assert_eq!(
        call(&mut ed, "marginalia-annotate-char", lamda()),
        Ok(Value::Str("λ  U+03BB".into()))
    );
    // A file, relative to the current buffer's directory.
    let file = text(call(
        &mut ed,
        "marginalia-annotate-file",
        vec![Value::Str("big.bin".into())],
    ));
    assert!(file.starts_with("-rw-r--r--    12k"), "{file}");
    let save = text(call(
        &mut ed,
        "marginalia-annotate-command",
        vec![Value::Str("save-buffer".into())],
    ));
    assert!(save.contains("C-x C-s"), "{save}");
    // A candidate that names nothing has no annotation.
    assert_eq!(
        call(
            &mut ed,
            "marginalia-annotate-buffer",
            vec![Value::Str("no such buffer".into())]
        ),
        Ok(Value::nil())
    );
    assert!(call(&mut ed, "marginalia-annotate-face", vec![]).is_err());
    assert!(call(&mut ed, "marginalia-annotate-face", vec![Value::Int(1)]).is_err());
    // Disabled, they go with the package.
    ed.package_disable("edom-marginalia").unwrap();
    assert!(ed.function_info("marginalia-annotate-file").is_none());
}
