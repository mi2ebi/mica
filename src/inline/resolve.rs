use crate::{
    ast::{Attrs, Inline, plain_text},
    inline::{
        code::{CodeSpan, code_content, pair_code_spans},
        emphasis::process_runs,
        pending::{DelimRun, Pending, push_text_item},
    },
    syntax::{crosses_comment, parse_attrs, parse_dest},
    token::{
        Token,
        TokenKind::{
            Backslash, Backticks, Bare, CloseBracket, CommentStart, Dashes, Delim, Escape,
            FenceClose, FenceOpen, HardBreak, Hashes, ImageOpen, Indent, Newline, OpenBrace,
            OpenBracket, Raw, Text,
        },
    },
};

fn skip_to(
    src: &str,
    toks: &[Token],
    pairs: &[CodeSpan],
    i: &mut usize,
    p: &mut usize,
    out: &mut Vec<Pending>,
    end: usize,
) {
    while *i < toks.len() && toks[*i].loc.end <= end {
        *i += 1;
    }
    if *i < toks.len() && toks[*i].loc.start < end {
        push_text_item(out, &src[end .. toks[*i].loc.end]);
        *i += 1;
    }
    while *p < pairs.len() && pairs[*p].open < *i {
        *p += 1;
    }
}

pub(crate) fn attrs_at(
    src: &str,
    toks: &[Token],
    pairs: &[CodeSpan],
    at: usize,
) -> Option<(Attrs, usize)> {
    let (attrs, end) = parse_attrs(src, at)?;
    let lo = pairs.partition_point(|p| toks[p.open].loc.start < at);
    let hi = pairs.partition_point(|p| toks[p.open].loc.start < end);
    let crossed =
        pairs.get(lo .. hi).and_then(|ps| ps.last()).is_some_and(|p| toks[p.close].loc.end > end);
    (!crossed && !crosses_comment(src, at, end)).then_some((attrs, end))
}

pub(crate) fn resolve_leaf(src: &str, toks: &[Token]) -> Vec<Inline> {
    let pairs = pair_code_spans(toks);
    let mut out = vec![];
    let mut i @ mut p = 0;
    while i < toks.len() {
        if p < pairs.len() && pairs[p].open == i {
            if i > 0 && toks[i - 1].kind == Backslash {
                push_text_item(&mut out, "`");
            }
            out.push(Pending::Node(Inline::Code {
                text: code_content(src, toks, pairs[p]),
                attrs: Attrs::default(),
            }));
            i = pairs[p].close + 1;
            p += 1;
            continue;
        }

        let t = &toks[i];
        match t.kind {
            Backticks | Text | CommentStart | Hashes | Dashes | Bare | FenceOpen | FenceClose
            | Raw => {
                push_text_item(&mut out, &src[t.loc.start .. t.loc.end]);
            }
            Backslash | Indent => {}
            Escape => push_text_item(&mut out, &src[t.loc.start + 1 .. t.loc.end]),
            HardBreak => {
                out.push(Pending::Node(Inline::HardBreak));
                i += 1;
                if i < toks.len() && toks[i].kind == Newline {
                    i += 1;
                }
                continue;
            }
            Newline => out.push(Pending::Node(Inline::SoftBreak)),
            Delim(d) => {
                out.push(Pending::Delims(DelimRun {
                    ch: d.ch,
                    flank: d.flank,
                    orig_len: t.loc.end - t.loc.start,
                    len: t.loc.end - t.loc.start,
                    loc: t.loc,
                }));
            }
            OpenBracket => out.push(Pending::Open { image: false, active: true, loc: t.loc }),
            ImageOpen => out.push(Pending::Open { image: true, active: true, loc: t.loc }),
            CloseBracket => {
                let open = (0 .. out.len()).rev().find_map(|j| match &out[j] {
                    Pending::Open { image, active, loc } => Some((j, *image, *active, *loc)),
                    _ => None,
                });
                let Some((j, image, active, _loc)) = open else {
                    push_text_item(&mut out, "]");
                    i += 1;
                    continue;
                };
                let dest = if active && src[t.loc.end ..].starts_with('(') {
                    parse_dest(src, t.loc.end)
                } else {
                    None
                };
                let inner = out.split_off(j + 1);
                out.pop();
                let inner = process_runs(src, inner);
                if let Some((dest, end)) = dest {
                    let node = if image {
                        Inline::Image {
                            src: dest,
                            alt: plain_text(&inner),
                            attrs: Attrs::default(),
                        }
                    } else {
                        Inline::Link { href: dest, kids: inner, attrs: Attrs::default() }
                    };
                    if !image {
                        for item in &mut out {
                            if let Pending::Open { image: false, active, .. } = item {
                                *active = false;
                            }
                        }
                    }
                    out.push(Pending::Node(node));
                    skip_to(src, toks, &pairs, &mut i, &mut p, &mut out, end);
                    continue;
                }
                if dest.is_none()
                    && !image
                    && attrs_at(src, toks, &pairs[p ..], t.loc.end).is_some()
                {
                    out.push(Pending::Node(Inline::Span { kids: inner, attrs: Attrs::default() }));
                } else {
                    push_text_item(&mut out, if image { "![" } else { "[" });
                    out.extend(inner.into_iter().map(Pending::Node));
                    push_text_item(&mut out, "]");
                }
            }
            OpenBrace => {
                if let Some((attrs, end)) = attrs_at(src, toks, &pairs[p ..], t.loc.start) {
                    out.push(Pending::Attrs { attrs, raw: src[t.loc.start .. end].into() });
                    skip_to(src, toks, &pairs, &mut i, &mut p, &mut out, end);
                    continue;
                }
                push_text_item(&mut out, "{");
            }
        }
        i += 1;
    }
    let mut out = process_runs(src, out);
    while matches!(out.last(), Some(Inline::SoftBreak | Inline::HardBreak)) {
        out.pop();
    }
    out
}
