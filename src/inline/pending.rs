use crate::{
    ast::{Attrs, Inline},
    loc::Loc,
    token::Flank,
};

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Pending {
    Node(Inline),
    Delims(DelimRun),
    Open {
        image: bool,
        active: bool,
        loc: Loc,
    },
    Attrs {
        attrs: Attrs,
        raw: String, // exact source text for literal fallback
    },
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct DelimRun {
    pub(crate) ch: char,
    pub(crate) flank: Flank,
    pub(crate) orig_len: usize,
    pub(crate) len: usize, // # delimiter chars left
    pub(crate) loc: Loc,
}

pub(crate) fn push_text(out: &mut Vec<Inline>, s: &str) {
    match out.last_mut() {
        Some(Inline::Text(t)) => t.push_str(s),
        _ => out.push(Inline::Text(s.into())),
    }
}
pub(crate) fn push_text_item(out: &mut Vec<Pending>, s: &str) {
    match out.last_mut() {
        Some(Pending::Node(Inline::Text(t))) => t.push_str(s),
        _ => out.push(Pending::Node(Inline::Text(s.into()))),
    }
}

pub(crate) fn settle(items: Vec<Pending>) -> Vec<Inline> {
    let mut out = vec![];
    let mut attachable = false;
    for item in items {
        match item {
            Pending::Node(node) => match node {
                Inline::Text(text) => {
                    push_text(&mut out, &text);
                    attachable = false;
                }
                other => {
                    attachable = other.takes_attrs();
                    out.push(other);
                }
            },
            Pending::Delims(run) => {
                push_text(&mut out, &run.ch.to_string().repeat(run.len));
                attachable = false;
            }
            Pending::Open { image, .. } => {
                push_text(&mut out, if image { "![" } else { "[" });
                attachable = false;
            }
            Pending::Attrs { attrs, raw } => {
                if attachable && let Some(last) = out.last_mut() {
                    last.attach(attrs);
                } else {
                    push_text(&mut out, &raw);
                }
                attachable = false;
            }
        }
    }
    out
}
