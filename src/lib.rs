//! The marginalia package (decision 0058): what is shown beside the candidates of a prompt,
//! as Emacs's marginalia shows it. A native reimplementation of marginalia's documented
//! behaviour, not a port of its code.
//!
//! The core keeps the mechanism: candidates, a prompt's [`Category`], and the
//! `annotate` service ([`service::Annotate`]), which it asks only for the candidates shown,
//! once each while the prompt is open. This package provides that service for every
//! category edom has:
//!
//! - **files** (find-file, recent files, a project's files): permissions, size, age;
//! - **buffers**: modified, size in characters, mode, and the file it visits (or
//!   `terminal`, `terminal, waiting` for one waiting for input, `web page`);
//! - **commands** (M-x): on or off for a minor mode, keys, effect class, the docstring's
//!   first line;
//! - **variables** (describe-variable): a setting's value, type and docstring's first line;
//!   a hook's functions; a Lisp variable's place;
//! - **packages**: version, enabled or disabled, summary; for one `use-package` fetches,
//!   its source and commit, whether it is trusted and the grants it asks for;
//! - **bookmarks**: type and location; **themes**: kind and description; **workspaces**:
//!   number, buffers and terminals waiting; **projects**: the directory and its age.
//!
//! `M-A` (`marginalia-cycle`) cycles the prompt's category between detailed, brief and no
//! annotations, and the choice holds for the category for the session. Disabled, the
//! package takes its service with it: prompts show no annotations.

mod functions;

use std::collections::HashMap;

use edom_api::fs::{FileKind, Metadata};
use edom_api::package::{service, Manifest, NativePackage};
use edom_api::Command;
use edom_api::{
    here, AnnotationRequest, BufferId, Category, Ed, Effect, WireError, MINIBUFFER_LAYER,
};

/// How much an annotation says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Detail {
    #[default]
    Detailed,
    Brief,
    None,
}

impl Detail {
    fn next(self) -> Detail {
        match self {
            Detail::Detailed => Detail::Brief,
            Detail::Brief => Detail::None,
            Detail::None => Detail::Detailed,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Detail::Detailed => "detailed",
            Detail::Brief => "brief",
            Detail::None => "none",
        }
    }
}

/// What the package keeps: how much each category's annotations say.
#[derive(Default)]
struct State {
    detail: HashMap<&'static str, Detail>,
}

/// The package's name.
pub const PACKAGE: &str = "edom-marginalia";

/// The registry's entry.
pub fn package() -> NativePackage {
    NativePackage {
        manifest,
        enable,
        disable: None,
        on_set: None,
    }
}

fn manifest() -> Manifest {
    // Named edom-marginalia since decision 0182; the old name works for one version.
    Manifest::new(
        PACKAGE,
        env!("CARGO_PKG_VERSION"),
        "Annotations beside the candidates of prompts (marginalia)",
    )
    // The files whose size and time it shows beside their names.
    .power(edom_api::package::Power::file(
        "/",
        edom_api::package::Access::Read,
    ))
    .power(edom_api::package::Power::service("annotate"))
    .formerly("marginalia")
    .provides(edom_api::package::Feature::new("marginalia"))
}

fn enable(ed: &mut Ed) -> Result<(), WireError> {
    ed.set_package_state(State::default());
    functions::define(ed)?;
    ed.provide::<service::Annotate>(annotate)?;
    ed.define_command(
        Command::new(
            "marginalia-cycle",
            Effect::Local,
            "Cycle the annotations of the open prompt's category between detailed, brief and \
             none, as marginalia's marginalia-cycle does. The choice holds for the category until \
             edom quits.",
            here!(),
        )
        .keys(&[(MINIBUFFER_LAYER, "M-A")])
        .run(|ed, _| {
            let Some(category) = ed.minibuffer().and_then(|m| m.category()).cloned() else {
                ed.set_message("This prompt has no annotations");
                return Ok(());
            };
            if !category.annotated() {
                ed.set_message("This prompt has no annotations");
                return Ok(());
            }
            let detail = detail_of(ed, &category).next();
            if let Some(state) = ed.package_state_mut::<State>() {
                state.detail.insert(category.name(), detail);
            }
            ed.refresh_annotations();
            ed.set_message(format!("Annotations: {}", detail.name()));
            Ok(())
        }),
    );
    Ok(())
}

/// How much `category`'s annotations say now.
pub fn detail_of(ed: &Ed, category: &Category) -> Detail {
    ed.package_state::<State>()
        .and_then(|s| s.detail.get(category.name()).copied())
        .unwrap_or_default()
}

/// The service: an annotation for one candidate shown.
fn annotate(ed: &Ed, request: &AnnotationRequest<'_>) -> Option<String> {
    let detail = detail_of(ed, request.category);
    if detail == Detail::None {
        // Nothing, not even the prompt's own note: an empty answer says so.
        return Some(String::new());
    }
    annotation(ed, request, detail == Detail::Brief)
}

/// The annotation of one candidate, brief or detailed: the service's, and the registry's
/// `marginalia-annotate-...` functions' (R31).
pub(crate) fn annotation(ed: &Ed, request: &AnnotationRequest<'_>, brief: bool) -> Option<String> {
    let text = request.text;
    let annotation = match request.category {
        Category::Files { dir } => {
            let full = format!("{}{text}", request.base);
            let path = ed.expand_path(&full, dir);
            // A link's own metadata: where it leads is not looked up while the prompt
            // draws (R30).
            // spec: packages/marginalia#R30
            let files = ed.files();
            let meta = files.link_metadata(&path).ok()?;
            let mut shown = file(&meta, ed.now(), brief);
            if !brief && files.is_symlink(&path) {
                shown.replace_range(..1, "l");
            }
            shown
        }
        Category::Buffers => buffer(ed, ed.find_buffer(text)?, brief),
        Category::QualifiedBuffers => buffer(ed, ed.buffer_by_qualified_name(text)?, brief),
        Category::Commands => command(ed, text, brief)?,
        Category::Variables => variable(ed, text, request.note, brief)?,
        Category::Packages => {
            let p = ed.packages().into_iter().find(|p| p.name == text)?;
            let state = if p.enabled { "enabled" } else { "disabled" };
            match (&p.fetched, brief) {
                (None, true) => state.to_owned(),
                (None, false) => format!("{:<8}  {state:<8}  {}", p.version, p.summary),
                // A package use-package fetches: where from, at which commit, and whether
                // the owner trusts it (decision 0065).
                (Some(f), true) => format!("{state}, {}", f.trust),
                (Some(f), false) => {
                    let at = f.commit.as_deref().map_or("not fetched", short_commit);
                    format!(
                        "{:<8}  {state:<8}  {}@{at}  {}  {}",
                        p.version,
                        f.source,
                        f.trust,
                        f.grants.join("; ")
                    )
                }
            }
        }
        Category::Bookmarks => bookmark(ed, text, brief)?,
        Category::Themes => {
            let summary = ed.theme_summary(text)?;
            match brief {
                true => summary.split("  ").next().unwrap_or("").to_owned(),
                false => summary,
            }
        }
        Category::Workspaces => workspace(ed, text, brief)?,
        Category::Projects => {
            // Projects are this machine's directories: nothing is said in a remote buffer.
            let dir = ed.local_default_directory(ed.current_buffer())?;
            let path = ed.expand_path(text, &dir);
            let age = ed
                .files()
                .metadata(&path)
                .ok()
                .and_then(|m| m.modified)
                .map(|t| age(t, ed.now() as i64))
                .unwrap_or_default();
            match brief {
                true => age,
                false => format!("{}  {age}", path.display()),
            }
        }
        Category::KillRing => kill(ed, text, brief)?,
        Category::Faces => {
            let face = ed.face(text)?;
            match brief {
                true => face.colors(),
                false => format!("{:<22}  {}", face.colors(), first_line(&face.doc)),
            }
        }
        Category::Characters => {
            let c = edom_api::unicode::char_named(text)?;
            match brief {
                true => c.to_string(),
                false => format!("{c}  U+{:04X}", c as u32),
            }
        }
        _ => return None,
    };
    (!annotation.trim().is_empty()).then(|| one_line(&annotation))
}

/// The most characters an annotation has (spec/packages/marginalia.md#R26).
pub const MAX_ANNOTATION: usize = 200;

/// `text` as one line of at most [`MAX_ANNOTATION`] characters: a line break (`\r\n`, `\n`
/// or `\r`) is `⏎`, any other control character (C0, DEL, C1) U+FFFD, and a longer text is
/// cut to one less and `…` (R25, R26).
pub fn one_line(text: &str) -> String {
    let mut out: Vec<char> = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                '⏎'
            }
            '\n' => '⏎',
            c if c.is_control() => '\u{FFFD}',
            c => c,
        });
    }
    if out.len() > MAX_ANNOTATION {
        out.truncate(MAX_ANNOTATION - 1);
        out.push('…');
    }
    out.into_iter().collect()
}

/// A commit's first 12 characters, or all of it if it is shorter (marginalia's abbreviated
/// commit). Cut on a character boundary, whatever the recorded commit is.
fn short_commit(commit: &str) -> &str {
    match commit.char_indices().nth(12) {
        Some((end, _)) => &commit[..end],
        None => commit,
    }
}

/// An entry of the kill ring: how long ago it came there, how (copied, deleted, or from
/// the clipboard), and its size in lines or characters. Brief: the age.
fn kill(ed: &Ed, line: &str, brief: bool) -> Option<String> {
    let entry = ed.kill_ring_entry(line)?;
    let when = entry
        .killed
        .map(|t| age(t as i64, ed.now() as i64))
        .unwrap_or_default();
    if brief {
        return Some(when);
    }
    let lines = entry.text.lines().count();
    let size = match lines {
        0 | 1 => format!("{} chars", entry.text.chars().count()),
        n => format!("{n} lines"),
    };
    Some(format!("{when:<12}  {:<9}  {size}", entry.how))
}

/// A file, as marginalia shows one: its permissions, its size and how long ago it was
/// last modified (`-rw-r--r--    12k  3 hours ago`). Brief: size and age.
pub fn file(meta: &Metadata, now: u64, brief: bool) -> String {
    let size = match meta.kind {
        FileKind::Dir => String::new(),
        _ => human_size(meta.len),
    };
    let when = meta.modified.map_or(String::new(), |t| age(t, now as i64));
    match brief {
        true => format!("{size:>5}  {when}"),
        false => format!("{}  {size:>5}  {when}", mode_string(meta.kind, meta.mode)),
    }
}

/// A buffer: modified (`*`), its size, its mode and what it shows (the file it visits, or a
/// terminal or web page). Brief: modified and size.
fn buffer(ed: &Ed, id: BufferId, brief: bool) -> String {
    let Some(buf) = ed.buffer(id) else {
        return String::new();
    };
    let visits = ed.buffer_file(id);
    let modified = if visits.is_some() && buf.is_modified() {
        "*"
    } else {
        " "
    };
    let size = human_size(buf.len_chars() as u64);
    if brief {
        return format!("{modified} {size:>5}");
    }
    let shows = match visits {
        Some(path) => ed.abbreviate_path(path),
        None if ed.is_terminal(id) => match ed.terminal_waiting(id) {
            Some(_) => "terminal, waiting".to_owned(),
            None => "terminal".to_owned(),
        },
        None if ed.is_web_page(id) => "web page".to_owned(),
        None => String::new(),
    };
    format!(
        "{modified} {size:>5}  {:<12}  {shows}",
        ed.buffer_mode_name(id)
    )
}

/// The first line of a docstring, without its final period's sentence after it.
fn first_line(doc: &str) -> &str {
    let line = doc.lines().next().unwrap_or("").trim();
    match line.find(". ") {
        Some(end) => &line[..=end],
        None => line,
    }
}

/// A command: on or off for a minor mode, its keys (three at most), its effect class and
/// its docstring's first line. Brief: the keys.
fn command(ed: &Ed, name: &str, brief: bool) -> Option<String> {
    /// Keys shown per command.
    const MAX_KEYS: usize = 3;
    let spec = ed.command(name)?;
    let mut keys: Vec<String> = Vec::new();
    for (_, key) in ed.where_is(name) {
        let key = key.to_string();
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let more = keys.len() > MAX_KEYS;
    keys.truncate(MAX_KEYS);
    let mut keys = keys.join(", ");
    if more {
        keys.push_str(", …");
    }
    // A guarded package's command says whose it is, so a look-alike name never passes as
    // edom's or the owner's (spec/input/commands.md#R98).
    let label = ed
        .command_guarded_label(name)
        .map(|label| format!("{label} "))
        .unwrap_or_default();
    if brief {
        return Some(format!("{label}{keys}"));
    }
    let mode = match ed.mode_on(name, ed.current_buffer()) {
        Some(true) => "on   ",
        Some(false) => "off  ",
        None => "",
    };
    Some(format!(
        "{label}{mode}{keys:<14}  {:<10}  {}",
        spec.effect.to_string(),
        first_line(&spec.doc)
    ))
}

/// A variable: a setting's value, type and docstring's first line; a hook's functions; a
/// Lisp variable's place, as describe-variable's Lisp half gave it. Brief: the value.
fn variable(ed: &Ed, name: &str, note: Option<&str>, brief: bool) -> Option<String> {
    if let Some(info) = ed.event(name) {
        let functions = ed.hook_functions(name).len();
        return Some(match brief {
            true => format!("{functions} functions"),
            false => format!("hook, {functions} functions  {}", first_line(info.doc)),
        });
    }
    match ed.setting_spec(name) {
        Some(spec) => {
            let value = ed.setting_value(name).unwrap_or_else(edom_api::Value::nil);
            let shown = shown(&value);
            Some(match brief {
                true => shown,
                false => format!(
                    "{shown:<16}  {:<10}  {}",
                    spec.kind.type_name(),
                    first_line(spec.doc)
                ),
            })
        }
        None => note.map(str::to_owned),
    }
}

/// A value as the control Lisp writes it (R27), cut to a width that leaves room for the
/// rest.
fn shown(value: &edom_api::Value) -> String {
    let text = edom_api::text::lisp_value(value);
    match text.chars().count() > 30 {
        true => text.chars().take(29).chain(['…']).collect(),
        false => text,
    }
}

/// A bookmark: a page's URL, or a file's place. Brief: its type.
fn bookmark(ed: &Ed, name: &str, brief: bool) -> Option<String> {
    if let Some((_, url, _)) = ed.url_candidates().into_iter().find(|(n, _, _)| n == name) {
        return Some(match brief {
            true => "url".to_owned(),
            false => format!("url   {url}"),
        });
    }
    let (path, line) = ed.preview_place(Category::Bookmarks, name)?;
    Some(match brief {
        true => "file".to_owned(),
        false => format!("file  {}:{line}", ed.abbreviate_path(&path)),
    })
}

/// A workspace: its number, how many buffers it has, and whether a terminal waits there.
/// Brief: the number.
fn workspace(ed: &Ed, name: &str, brief: bool) -> Option<String> {
    let id = ed.find_workspace(name)?;
    let number = ed.workspace_index(id)? + 1;
    if brief {
        return Some(format!("#{number}"));
    }
    let buffers = ed.workspace_buffers(id).len();
    let mut out = match buffers {
        1 => format!("#{number}  1 buffer"),
        n => format!("#{number}  {n} buffers"),
    };
    if ed.workspace_has_waiting_terminal(id) {
        out.push_str("  waiting");
    }
    Some(out)
}

pub fn mode_string(kind: FileKind, mode: Option<u32>) -> String {
    let first = match kind {
        FileKind::Dir => 'd',
        FileKind::File => '-',
        FileKind::Other => '?',
    };
    let Some(mode) = mode else {
        return format!("{first}?????????");
    };
    let mut out = String::from(first);
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 7;
        out.push(if bits & 4 != 0 { 'r' } else { '-' });
        out.push(if bits & 2 != 0 { 'w' } else { '-' });
        out.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    out
}

/// A size as `ls -h` writes it: `512`, `1.2k`, `34M`. The number is rounded before its
/// unit and decimals are chosen: `1048575` is `1.0M`, `10230` is `10k` (R24).
pub fn human_size(len: u64) -> String {
    const UNITS: [&str; 5] = ["k", "M", "G", "T", "P"];
    if len < 1024 {
        return len.to_string();
    }
    let mut value = len as f64 / 1024.0;
    let mut unit = 0;
    // Decided on the number as written, so the rounding is the formatting's.
    loop {
        let tenths = format!("{value:.1}");
        if tenths.parse::<f64>().unwrap_or(value) < 10.0 {
            return format!("{tenths}{}", UNITS[unit]);
        }
        let whole = format!("{value:.0}");
        if whole.parse::<f64>().unwrap_or(value) >= 1024.0 && unit + 1 < UNITS.len() {
            value /= 1024.0;
            unit += 1;
            continue;
        }
        return format!("{whole}{}", UNITS[unit]);
    }
}

/// How long before `now` the time `then` was (seconds since 1970), in words: `just now`,
/// `12 min ago`, `3 hours ago`, `yesterday`, `5 days ago`, `7 weeks ago`, then the date.
pub fn age(then: i64, now: i64) -> String {
    let secs = now - then;
    if secs < 0 {
        return "in the future".to_owned();
    }
    let plural = |n: i64, one: &str| {
        if n == 1 {
            format!("1 {one} ago")
        } else {
            format!("{n} {one}s ago")
        }
    };
    match secs {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86_400 => plural(secs / 3600, "hour"),
        86_400..172_800 => "yesterday".to_owned(),
        172_800..1_209_600 => plural(secs / 86_400, "day"),
        1_209_600..5_184_000 => plural(secs / 604_800, "week"),
        _ => {
            let (y, m, d) = edom_api::time::local_date(then);
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            format!("{d} {} {y}", MONTHS[(m - 1) as usize])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: packages/marginalia#R4, packages/marginalia#R5, packages/marginalia#R6
    #[test]
    fn file_annotations_read_as_marginalia_writes_them() {
        let now: i64 = 1_795_000_000;
        let meta = |kind, len, mode, ago: i64| Metadata {
            kind,
            len,
            mode: Some(mode),
            links: None,
            uid: None,
            gid: None,
            modified: Some(now - ago),
            modified_ns: None,
            created: None,
        };
        assert_eq!(
            file(
                &meta(FileKind::File, 12_800, 0o644, 3 * 3600),
                now as u64,
                false
            ),
            "-rw-r--r--    12k  3 hours ago"
        );
        assert_eq!(
            file(&meta(FileKind::Dir, 0, 0o755, 30), now as u64, false),
            "drwxr-xr-x         just now"
        );
        assert_eq!(age(now - 90_000, now), "yesterday");
        assert_eq!(age(now - 5 * 86_400, now), "5 days ago");
        let (y, m, d) = edom_api::time::local_date(0);
        let month = ["Jan", "Dec"][usize::from(m == 12)];
        assert_eq!((y, m), if d == 1 { (1970, 1) } else { (1969, 12) });
        assert_eq!(age(0, now), format!("{d} {month} {y}"));
        assert_eq!(human_size(512), "512");
        assert_eq!(human_size(1_300), "1.3k");
        assert_eq!(human_size(35 * 1024 * 1024), "35M");
    }

    // spec: packages/marginalia#R5
    #[test]
    fn an_old_date_is_the_local_date() {
        // Half an hour after a UTC midnight and half an hour before the next: where the
        // local zone is not UTC's, one of the two is on another day locally.
        let midnight: i64 = 1_700_006_400; // 2023-11-15T00:00:00Z
        let Some((then, local)) = [midnight + 1_800, midnight + 84_600]
            .into_iter()
            .filter_map(|t| Some((t, edom_api::local_time(t)?)))
            .find(|(t, local)| local.day != edom_api::time::utc_time(*t).day)
        else {
            eprintln!("SKIPPED: the local time zone is UTC's");
            return;
        };
        let shown = age(then, then + 100 * 86_400);
        assert!(
            shown.starts_with(&format!("{} ", local.day)),
            "{shown} for {local:?}"
        );
    }

    // spec: packages/marginalia#R11, packages/marginalia#R21
    #[test]
    fn a_short_or_wide_commit_is_cut_by_characters() {
        assert_eq!(
            short_commit("0123456789abcdef0123456789abcdef01234567"),
            "0123456789ab"
        );
        assert_eq!(short_commit("abc"), "abc");
        assert_eq!(short_commit(""), "");
        assert_eq!(short_commit("0123456789ab"), "0123456789ab");
        // Characters, not bytes: twelve of them, none cut in half.
        assert_eq!(short_commit("ééééééééééééé"), "éééééééééééé");
    }

    // spec: packages/marginalia#R24
    #[test]
    fn sizes_are_rounded_before_the_unit_is_chosen() {
        assert_eq!(human_size(10_230), "10k");
        assert_eq!(human_size(1_048_575), "1.0M");
        assert_eq!(human_size(1_023), "1023");
        assert_eq!(human_size(1_024), "1.0k");
        assert_eq!(human_size(10_188), "9.9k");
        assert_eq!(human_size(1_047_552), "1023k");
    }

    // spec: packages/marginalia#R25, packages/marginalia#R26
    #[test]
    fn an_annotation_is_one_bounded_line() {
        assert_eq!(one_line("a\nb\r\nc\rd"), "a⏎b⏎c⏎d");
        assert_eq!(
            one_line("esc\u{1b}del\u{7f}c1\u{85}"),
            "esc\u{FFFD}del\u{FFFD}c1\u{FFFD}"
        );
        assert_eq!(one_line(&"x".repeat(200)), "x".repeat(200));
        let cut = one_line(&"é".repeat(300));
        assert_eq!(cut.chars().count(), 200);
        assert!(cut.ends_with("é…"), "{cut}");
    }

    // spec: packages/marginalia#R27
    #[test]
    fn a_string_value_is_written_as_the_control_lisp_writes_it() {
        use edom_api::Value;
        assert_eq!(shown(&Value::Str("a\"b\\c".into())), r#""a\"b\\c""#);
        assert_eq!(shown(&Value::Str("x\ny".into())), r#""x\ny""#);
        assert_eq!(shown(&Value::Str("\u{1b}".into())), r#""\U0000001B""#);
    }
}
