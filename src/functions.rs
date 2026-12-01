//! marginalia's annotators, exported to the registry by their marginalia names (edom
//! decision 0184, docs/spec/packages/marginalia.md R31 and R32): each takes a candidate
//! and gives the annotation the prompts show beside it, detailed, or nil. Code that builds
//! its own completion (an init file's prompt, another package) reuses them as marginalia's
//! users do in `marginalia-annotator-registry`.

use edom_api::{
    here, AnnotationRequest, Category, Ed, Effect, Function, Value, WireError, BAD_INPUT,
};

use crate::annotation;

/// The annotators: marginalia's name, and the category its candidate is of (`None`: a
/// file, relative to the current buffer's directory).
const ANNOTATORS: [(&str, Option<Category>); 9] = [
    ("marginalia-annotate-file", None),
    ("marginalia-annotate-buffer", Some(Category::Buffers)),
    ("marginalia-annotate-command", Some(Category::Commands)),
    ("marginalia-annotate-variable", Some(Category::Variables)),
    ("marginalia-annotate-package", Some(Category::Packages)),
    ("marginalia-annotate-bookmark", Some(Category::Bookmarks)),
    ("marginalia-annotate-theme", Some(Category::Themes)),
    ("marginalia-annotate-face", Some(Category::Faces)),
    ("marginalia-annotate-char", Some(Category::Characters)),
];

pub(crate) fn define(ed: &mut Ed) -> Result<(), WireError> {
    for (name, category) in ANNOTATORS {
        ed.define_function(
            Function::new(
                name,
                "The annotation the prompts show beside the candidate CAND, a string, in \
                 full whatever marginalia-cycle chose; nil when there is none.",
                here!(),
            )
            .effect(Effect::Pure)
            .run(move |ed, args| {
                let [Value::Str(candidate)] = args else {
                    return Err(WireError::new(
                        BAD_INPUT,
                        format!("{name} takes one argument, a candidate (a string)"),
                    ));
                };
                // Files are this machine's: none is annotated in a remote buffer.
                let category = match category.clone() {
                    Some(category) => category,
                    None => match ed.local_default_directory(ed.current_buffer()) {
                        Some(dir) => Category::Files { dir },
                        None => return Ok(Value::nil()),
                    },
                };
                let request = AnnotationRequest {
                    category: &category,
                    base: "",
                    text: candidate,
                    note: None,
                };
                Ok(annotation(ed, &request, false).map_or_else(Value::nil, Value::Str))
            }),
        )?;
    }
    Ok(())
}
