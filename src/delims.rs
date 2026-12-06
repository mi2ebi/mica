//! Information about delimiters.

use crate::{
    ast::Style,
    chars::{is_boundary, is_word},
    token::{Class, Flank},
};

pub(crate) const fn delim_class(c: char) -> Option<Class> {
    match c {
        '*' | '^' | '~' => Some(Class::Permissive),
        '_' | '+' | ';' => Some(Class::Strict),
        _ => None,
    }
}

pub(crate) const fn valid_run(ch: char, len: usize) -> bool {
    match (ch, len) {
        ('+', n) => n == 1,
        (';', n) => n >= 2,
        _ => true,
    }
}

pub(crate) const fn style_for(c: char, n: usize) -> Option<Style> {
    match (c, n) {
        ('*', 1) => Some(Style::B),
        ('*', 2) => Some(Style::Strong),
        ('_', 1) => Some(Style::I),
        ('_', 2) => Some(Style::Em),
        ('^', 1) => Some(Style::Sup),
        ('^', 2) => Some(Style::Ins),
        ('+', 1) => Some(Style::U),
        ('~', 1) => Some(Style::Sub),
        ('~', 2) => Some(Style::Del),
        (';', 2) => Some(Style::Dfn),
        _ => None,
    }
}

pub(crate) const fn style_lengths(c: char) -> &'static [usize] {
    match c {
        '*' | '_' | '^' | '~' => &[1, 2],
        ';' => &[2],
        '+' => &[1],
        _ => &[],
    }
}

pub(crate) fn flank(before: Option<char>, after: Option<char>, class: Class) -> Flank {
    Flank {
        opens: after.is_some_and(|c| !c.is_whitespace())
            && (class != Class::Strict || is_boundary(before)),
        closes: before.is_some_and(|c| !c.is_whitespace())
            && (class != Class::Strict || is_boundary(after)),
        mid_word: before.is_some_and(is_word),
    }
}
