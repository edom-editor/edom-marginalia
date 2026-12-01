# The marginalia package

The package `marginalia` (`packages/marginalia`) writes the annotations shown beside a
prompt's candidates, as Emacs's marginalia does (decisions 0058, 0087). It is a native
reimplementation of marginalia's documented behaviour, not a port.

## 1. Scope

In scope: the text of each candidate's annotation, by the prompt's category; the level of
detail per category and `marginalia-cycle`.

Not in scope: when annotations are asked for, how many, where they are drawn and how they
are cached; that is the core's prompt (it asks the `annotate` service only for candidates
shown, once each while the prompt is open). Category assignment to prompts is the core's
and the packages'.

## 2. Terms

- **Category**: the prompt's `Category` (files, buffers, qualified buffers, commands,
  variables, packages, bookmarks, themes, workspaces, projects, kill ring, faces,
  characters, and others the core has).
- **Detail**: one of `detailed` (the default), `brief`, `none`, kept per category name.
- **Age**: the time between a past instant and now (the editor's wall clock `Ed::now()`,
  seconds since 1970 UTC), in words (R5).

## 3. Interface

Manifest: `marginalia`, on by default, no programs, paths, settings or dependencies.

| Command | Effect | Keys |
|---|---|---|
| `marginalia-cycle` | `local` | `M-A` in `minibuffer` |

Service provided: `annotate` (`service::Annotate`), lent `&Ed`, answering
`Option<String>` for one `AnnotationRequest` (category, candidate text, base, note).

Rust: `Detail`, `detail_of(&Ed, &Category) -> Detail`, `file(&Metadata, now, brief)`,
`mode_string(FileKind, Option<u32>)`, `human_size(u64)`, `age(then, now)`, `PACKAGE`.

No settings, hooks, modes, faces, segments or keymaps of its own. Functions of the
registry (edom decision 0184), by marginalia's names, which any language calls:
`marginalia-annotate-file`, `-buffer`, `-command`, `-variable`, `-package`, `-bookmark`,
`-theme`, `-face`, `-char` (R31, R32).

### marginalia's options and hooks

The audit of step 11 of edom's package model (2026-11-30): each user option of Emacs's
marginalia, as its README and docstrings describe them, and what this package does about
it. marginalia defines no hooks of its own. **Provided** names edom's equivalent;
**hard-coded** says what the package does instead, on purpose; **out** says why there is
nothing. The package has no settings, so no upstream option is an alias (edom design §8.7).

| Option or hook | Status | What edom does, or why not |
|---|---|---|
| `marginalia-mode-hook` | out | there is no `marginalia-mode`: the package is enabled or disabled as a package (R20), and its annotations are on while it is |
| `marginalia-annotator-registry` | hard-coded | one annotator per category (R7 to R18), cycled by `marginalia-cycle` between detailed, brief and none (R1); the annotators themselves are functions of the registry (R31) for code that builds its own prompts |
| `marginalia-annotators` | out | obsolete in marginalia, replaced by the registry above |
| `marginalia-classifiers`, `marginalia-command-categories`, `marginalia-prompt-categories` | out | the core and the packages give every prompt its category (section 1); nothing is guessed from the command or the prompt's text |
| `marginalia-censor-variables` | hard-coded | a setting's value is shown as the control Lisp writes it (R10, R27); secrets are not settings but the Keychain's, so there is nothing to censor |
| `marginalia-align`, `marginalia-align-offset` | hard-coded | the core's prompt places annotations (section 1) |
| `marginalia-field-width`, `marginalia-separator` | hard-coded | the fields' widths and the two-space separator of R7 to R18; an annotation is one line of at most 200 characters (R25, R26) |
| `marginalia-max-relative-age` | hard-coded | R5: ages up to 60 days are relative, older ones a date |
| `marginalia-remote-file-regexps` | out | it keeps marginalia from touching TRAMP names; edom's file candidates are read through the broker's file access (R7), with no switch per name |

Totals: 0 provided, 5 hard-coded, 4 out (rows; the functions of R31 and R32 besides).

## 4. Behaviour

### Detail

- **R1.** `marginalia-cycle` in a prompt whose category is annotated MUST move that
  category's detail detailed → brief → none → detailed, refresh the shown annotations, and
  say `Annotations: LEVEL`. In a prompt with no category, or one not annotated, it MUST say
  `This prompt has no annotations` and change nothing.
- **R2.** A category's detail MUST hold for later prompts of that category until edom
  quits; it is not saved.
- **R3.** At detail `none` the service MUST answer nothing. An annotation that is empty or
  only white space MUST be answered as nothing.

### Formats

- **R4.** A size (`human_size`) is in bytes below 1024 (`512`); above, divided by 1024 per
  unit `k`, `M`, `G`, `T`, `P` until below 1024 or at `P`, written with one decimal below
  10 (`1.3k`) and none from 10 (`12k`, `35M`).
- **R5.** An age (`age`) for `s = now - then` seconds is: `in the future` (s < 0);
  `just now` (s < 60); `N min ago` (s < 3600, N = s/60); `N hour(s) ago` (s < 86 400);
  `yesterday` (s < 172 800); `N day(s) ago` (s < 1 209 600); `N week(s) ago`
  (s < 5 184 000, N = s/604 800); otherwise the date of `then` in the local time zone
  as `D Mon YYYY` (`1 Jan 1970`; UTC's where the zone cannot be read). Singular when
  N = 1.
- **R6.** A mode string (`mode_string`) is `d`, `-` or `?` for a directory, file or other,
  then `rwx` triples for owner, group, others from the low nine bits; with no mode,
  `?????????` after the kind letter.

### By category

Detailed / brief:

- **R7.** Files: the candidate is `base + text` expanded against the prompt's directory and
  its metadata read through the broker; `MODE  SIZE  AGE` (size right-aligned to 5, empty
  for a directory) / `SIZE  AGE`. A file whose metadata cannot be read has no annotation.
- **R8.** Buffers (and qualified buffer names): `M SIZE  MODE  SHOWS`, where `M` is `*` if
  the buffer visits a file and is modified, else a space; `SIZE` is its length in
  characters through R4; `MODE` the mode name padded to 12; `SHOWS` the visited file
  abbreviated (`~/notes.txt`), `terminal`, `terminal, waiting`, `web page`, or empty /
  `M SIZE`.
- **R9.** Commands: `[on   |off  ]KEYS  EFFECT  DOC` / `KEYS`. `on`/`off` only when the
  command is a mode (its state in the current buffer). `KEYS` are the distinct key
  sequences of `where_is`, at most three joined by `, `, then `, …` if there were more.
  `DOC` is the docstring's first line, cut after its first `. `.
- **R10.** Variables: a hook: `hook, N functions  DOC` / `N functions`; a setting:
  `VALUE  TYPE  DOC` / `VALUE`, the value written as Lisp (`#t`, `"s"`, `(a b)`) and cut to
  29 characters and `…` when over 30; otherwise the request's note (a Lisp variable's
  place, `init.rkt:3`) at both levels.
- **R11.** Packages: native: `VERSION  STATE  SUMMARY` / `STATE` with STATE `enabled` or
  `disabled`; fetched by `use-package`: `VERSION  STATE  SOURCE@COMMIT  TRUST  GRANTS` with
  COMMIT the first 12 characters or `not fetched` and GRANTS joined by `; ` /
  `STATE, TRUST`.
- **R12.** Bookmarks: a page: `url   URL` / `url`; a file: `file  PATH:LINE` / `file`.
- **R13.** Themes: the theme's summary / its text before the first two spaces.
- **R14.** Workspaces: `#N  K buffer(s)[  waiting]` / `#N`, N 1-based, `waiting` when a
  terminal waits there.
- **R15.** Projects: `PATH  AGE` / `AGE`, the path expanded against the current buffer's
  default directory, AGE its modification time's age (empty if unknown).
- **R16.** Kill ring: `AGE  HOW  SIZE` / `AGE`, HOW how it came (copied, deleted, from the
  clipboard), SIZE `N chars` for 0 or 1 lines, else `N lines`.
- **R17.** Faces: `COLOURS  DOC` / `COLOURS`.
- **R18.** Characters: `C  U+XXXX` (at least four hex digits) / `C`, for the character
  whose Unicode name is the candidate.
- **R19.** Any other category MUST have no annotation.

- **R21.** R11's COMMIT MUST be cut on character boundaries: a recorded commit of 12
  characters or fewer is shown whole, and no commit makes the service fail.
- **R22.** R8's `SIZE` counts characters, as Emacs's `buffer-size` (which marginalia
  shows) does, written in R4's units; it is not the buffer's size in bytes. A terminal
  waiting for input shows `terminal, waiting`, as the crate's doc says.

### Answers, precisely

- **R23.** At detail `none` the service MUST answer the empty annotation, which the core
  takes as "show nothing" and which hides the candidate's own note too
  (`spec/input/minibuffer.md`). At the other details an annotation that is empty or only
  white space MUST be no answer, so that the candidate's own note shows. (R3 read so.)
- **R24.** R4's number MUST be rounded before its unit and decimals are chosen: a value that
  rounds to 1024 or more is written in the next unit (`1048575` → `1.0M`), and one that
  rounds to 10.0 or more is written without a decimal (`10230` → `10k`).
- **R25.** An annotation MUST be one line: a line break in any part of it (a file or buffer
  name, a path, a summary, a docstring's line, a URL, a note) MUST be written `⏎`, and any
  other control character (C0, DEL, C1) U+FFFD.
- **R26.** An annotation MUST be at most 200 characters; a longer one is cut to 199 and
  `…`.
- **R27.** R10's VALUE MUST be written as the control Lisp writes it (`write`): a string's
  `"` and `\` escaped with `\`, a line break as `\n`, other control characters as the Lisp
  reader reads them back.
- **R28.** The service MUST NOT fail or panic for any candidate: a name of no buffer,
  command, setting, package, bookmark, theme, workspace, face, kill-ring entry or
  character, or a file whose metadata cannot be read, gets no answer; a file's metadata is
  the one read per annotation, through the broker, and nothing else of the file is read.

### Third pass (2026-11-21)

- **R29.** Besides R25's, the format characters of SEC-0087 (bidirectional embeddings,
  overrides and isolates, zero-width characters, the other characters that change how the
  text around them is shown without being seen) MUST be written U+FFFD, so that text from
  outside (a guarded package's docstring, a face's doc, a visited file's path) cannot
  reorder or hide the rest of the row, the candidate's own text included.
- **R30.** A file candidate that is a link MUST be annotated from the link's own metadata
  (as Emacs's `file-attributes`, which marginalia calls, does not follow it), its mode
  string starting `l`; what it points to MUST NOT be looked up. A repository's link into an
  automounted path (`/net/HOST/...`) then neither blocks the editor's thread while the
  prompt draws nor tells HOST that the owner looked at the directory.

### Package lifecycle

- **R20.** Disabled, the package MUST take its service and command with it: prompts show
  no annotations and still work.

### Functions (audit, 2026-11-30)

marginalia's annotators, which its users name in `marginalia-annotator-registry` and call
from their own completion (edom decision 0184; design §8.7).

- **R31.** Each `marginalia-annotate-KIND` (file, buffer, command, variable, package,
  bookmark, theme, face, char) MUST give for one string, a candidate of its category, the
  detailed annotation R7 to R18 give it, whatever the category's detail is (R1), and nil
  when it has none (R3's empty case included). A file is relative to the current buffer's
  directory; in a remote buffer it has none. They change nothing (`pure`).
- **R32.** An argument that is not one string MUST fail with `bad-input`
  `NAME takes one argument, a candidate (a string)`. Disabled, the package MUST take the
  functions with it (R20).

## 5. State and persistence

In memory: a map from category name to detail. Nothing is written to disk.

## 6. Errors

A candidate that cannot be annotated (no such buffer, command, file) has no annotation.
Messages: `This prompt has no annotations` (R1). The functions of R31 fail with `bad-input`
`NAME takes one argument, a candidate (a string)` (R32).

## 7. Security

Runs as `marginalia`. It reads file metadata through the broker (`ed.broker().files()`),
only for candidates shown; it reads no file contents and runs no programs.

Untrusted text reaches it as candidates and what they name: file names in a directory a
repository made, a fetched package's summary and source, a bookmark's URL, a theme's or a
face's docstring. It is shown, never run or opened; R25 and R26 keep it from breaking the
prompt's layout (a name with line breaks drawing fake rows) or its width, and R29 keeps
format characters from reordering the row. A file's link is not looked through (R30).

## 8. Performance

- **P1.** Opening a file prompt on a directory of 50 000 files MUST read no file's metadata
  for the prompt to open; annotating the 20 rows shown MUST take under 200 ms the first
  time (`a_large_prompt_annotates_only_what_it_shows`, in-memory file system).

## 9. Conformance

| Rule | Test (in `tests/marginalia.rs` unless said) |
|---|---|
| R1 | `m_a_cycles_detailed_brief_and_none`, `m_a_without_an_annotated_prompt_says_so_and_changes_nothing` (no prompt; a prompt not annotated unchecked) |
| R2 | `m_a_cycles_detailed_brief_and_none` |
| R3 | `m_a_cycles_detailed_brief_and_none` (none); empty-as-nothing unchecked |
| R4 | `src/lib.rs::tests::file_annotations_read_as_marginalia_writes_them` |
| R5 | `src/lib.rs::tests::{file_annotations_read_as_marginalia_writes_them, an_old_date_is_the_local_date}`; `kill_ring_entries_show_their_age_how_and_size` |
| R6 | `src/lib.rs::tests::file_annotations_read_as_marginalia_writes_them` |
| R7 | `files_show_permissions_size_and_age` |
| R8 | `buffers_show_modified_size_mode_and_file` |
| R9 | `commands_show_keys_effect_docstring_and_a_modes_state` |
| R10 | `variables_packages_themes_and_workspaces` |
| R11 | `variables_packages_themes_and_workspaces`, `a_fetched_package_says_where_it_is_from_and_whether_it_is_trusted`, `src/lib.rs::tests::a_short_or_wide_commit_is_cut_by_characters` |
| R12 | `bookmarks_show_their_type_and_place` |
| R13 | `variables_packages_themes_and_workspaces` |
| R14 | `variables_packages_themes_and_workspaces` |
| R15 | unchecked |
| R16 | `kill_ring_entries_show_their_age_how_and_size` |
| R17 | `faces_show_their_colours_and_doc` |
| R18 | `characters_show_themselves_and_their_code` |
| R19 | unchecked |
| R20 | `disabled_no_prompt_shows_annotations_and_nothing_breaks` |
| R21 | `src/lib.rs::tests::a_short_or_wide_commit_is_cut_by_characters` |
| R22 | `buffers_show_modified_size_mode_and_file` (size in characters); `terminal, waiting` unchecked |
| P1 | `a_large_prompt_annotates_only_what_it_shows` |
| R23 | `m_a_cycles_detailed_brief_and_none` (none hides); the empty-as-no-answer case unchecked |
| R24 | `src/lib.rs::tests::sizes_are_rounded_before_the_unit_is_chosen` |
| R25 | `src/lib.rs::tests::an_annotation_is_one_bounded_line` (the renderer's drawing of `⏎` unchecked) |
| R26 | `src/lib.rs::tests::an_annotation_is_one_bounded_line` |
| R27 | `src/lib.rs::tests::a_string_value_is_written_as_the_control_lisp_writes_it` |
| R28 | unchecked |
| R29 | unchecked |
| R30 | unchecked |
| R31 | `the_annotators_are_functions_of_the_registry` |
| R32 | `the_annotators_are_functions_of_the_registry` |

Unchecked: R1's prompt that is not annotated, R3's empty case, R15, R19; brief forms of R8,
R12 to R14 and R17; R28 to R30 (5 rules wholly unchecked: R15, R19, R28, R29, R30).

### Tests to tag

None: every test cited above carries its `// spec:` comment.

## 10. Divergences

Found on 2026-11-21 against `main` (`3d65a33a`):

- **R3** (spec unclear, settled by R23): R3 said `none` answers "nothing", but the code
  answers the empty annotation (`src/lib.rs:133-136`), which the core
  distinguishes from no answer (`core/src/minibuffer.rs:1400-1410`); the code is right.
- **R24** (resolved): `human_size` picked the unit and the decimals before rounding
  (`10230` was `10.0k`, `1048575` `1024k`); it now decides on the number as written
  (`sizes_are_rounded_before_the_unit_is_chosen`).
- **R25** (resolved): no part of an annotation had its line breaks or control characters
  replaced; every answer now goes through `one_line` (`an_annotation_is_one_bounded_line`).
- **R26** (resolved): annotations were not bounded in length; they are cut at 200
  characters (`MAX_ANNOTATION`, `an_annotation_is_one_bounded_line`).
- **R27** (resolved): a string value was written with Rust's `{:?}` (ESC as `"\u{1b}"`); it
  is now written as the control Lisp writes it, a control character as `\U` and eight hex
  digits (`a_string_value_is_written_as_the_control_lisp_writes_it`).

Found in the third pass (2026-11-21); the rules stand, the code is to follow.

- **D1 (R29).** `one_line` (`src/lib.rs:222-243`) replaces line breaks
  and `char::is_control` only; U+202E and the other format characters pass through.
- **D2: resolved on 2026-11-22 (branch `data-and-packages`).** A file's annotation reads
  `FileAccess::link_metadata` (`lstat`, spec/security/broker.md#R57) and a link's mode
  string starts `l`; untested (`MemFs` has no links). The text as found:
- **D2 (R30).** A file's annotation reads `metadata(&path)` (`lib.rs:143`), which follows
  links (`core/src/fs.rs:796`, `std::fs::metadata`), and `mode_string` has no `l`. The
  broker's `FileAccess` has no call for a link's own metadata (also spec/packages/dired.md
  D6).

