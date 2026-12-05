//! Predicates on Unicode characters.

use icu_properties::{
    CodePointMapData,
    props::{GeneralCategory, GeneralCategoryGroup as G, LineBreak},
};

pub(crate) fn is_spaceless(c: char) -> bool {
    let lb = CodePointMapData::<LineBreak>::new().get(c);
    lb == LineBreak::Ideographic
        || lb == LineBreak::ConditionalJapaneseStarter
        || lb == LineBreak::ComplexContext
}

pub(crate) fn is_word(c: char) -> bool {
    let gc = CodePointMapData::<GeneralCategory>::new().get(c);
    !is_spaceless(c) && (G::Letter.contains(gc) || G::Number.contains(gc) || G::Mark.contains(gc))
}

pub(crate) fn is_boundary(c: Option<char>) -> bool { c.is_none_or(|c| !is_word(c)) }

pub(crate) fn is_punct(c: char) -> bool {
    let gc = CodePointMapData::<GeneralCategory>::new().get(c);
    G::Punctuation.contains(gc) || G::Symbol.contains(gc)
}
