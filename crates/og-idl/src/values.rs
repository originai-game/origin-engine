//! Small readers over [`crate::model::Literal`] for the IDL loader, validator
//! and generators.

use crate::model::Literal;

/// How a literal is shown in diagnostics and generated text: strings quoted,
/// numbers as written, words bare.
pub(crate) fn show(v: &Literal) -> String {
    match v {
        Literal::String(s) => format!("{s:?}"),
        Literal::Number { text, .. } => text.clone(),
        Literal::Word(w) => w.clone(),
        Literal::Field { name, value } => format!("{name} = {}", show(value)),
    }
}

pub(crate) fn as_f64(v: &Literal) -> Option<f64> {
    v.as_f64()
}

pub(crate) fn is_number(v: &Literal) -> bool {
    v.is_number()
}
