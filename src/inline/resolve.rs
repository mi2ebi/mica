use crate::{
    Diagnostic, Loc,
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

#[derive(Clone, Copy)]
struct Bracket {
    out: usize,
    loc: Loc,
}

pub(crate) fn resolve_leaf(src: &str, toks: &[Token], diags: &mut Vec<Diagnostic>) -> Vec<Inline> {
    let pairs = pair_code_spans(toks);
    let mut out = vec![];
    let mut brackets: Vec<Bracket> = vec![];
    let mut links: Vec<Loc> = vec![];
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
            OpenBracket | ImageOpen => {
                let image = t.kind == ImageOpen;
                let out_index = out.len();
                out.push(Pending::Open { image });
                brackets.push(Bracket { out: out_index, loc: t.loc });
            }

            CloseBracket => {
                let Some(open) = brackets.pop() else {
                    push_text_item(&mut out, "]");
                    i += 1;
                    continue;
                };
                let Some(Pending::Open { image }) = out.get(open.out) else {
                    debug_assert!(false, "bracket stack points to a non-open item");
                    push_text_item(&mut out, "]");
                    i += 1;
                    continue;
                };
                let image = *image;
                let nested = links.get(links.partition_point(|link| link.start <= open.loc.start));
                let dest = if src[t.loc.end ..].starts_with('(') {
                    parse_dest(src, t.loc.end)
                } else {
                    None
                };
                let dest = match (image, nested, dest) {
                    (false, Some(&link), Some((_, end))) => {
                        diags.push(Diagnostic::nested_link(
                            open.loc,
                            link,
                            Loc::new(t.loc.start, end),
                        ));
                        None
                    }
                    (_, _, dest) => dest,
                };
                let inner = out.split_off(open.out + 1);
                out.pop();
                let inner = process_runs(src, inner, diags);
                if let Some((dest, end)) = dest {
                    let node = if image {
                        links.truncate(links.partition_point(|link| link.start < open.loc.start));
                        Inline::Image {
                            src: dest,
                            alt: plain_text(&inner),
                            attrs: Attrs::default(),
                        }
                    } else {
                        links.push(Loc::new(open.loc.start, end));
                        Inline::Link { href: dest, kids: inner, attrs: Attrs::default() }
                    };
                    out.push(Pending::Node(node));
                    skip_to(src, toks, &pairs, &mut i, &mut p, &mut out, end);
                    continue;
                }
                if !image && attrs_at(src, toks, &pairs[p ..], t.loc.end).is_some() {
                    out.push(Pending::Node(Inline::Span { kids: inner, attrs: Attrs::default() }));
                } else {
                    push_text_item(&mut out, if image { "![" } else { "[" });
                    out.extend(inner.into_iter().map(Pending::Node));
                    push_text_item(&mut out, "]");
                }
            }
            OpenBrace => {
                if let Some((attrs, end)) = attrs_at(src, toks, &pairs[p ..], t.loc.start) {
                    out.push(Pending::Attrs {
                        attrs,
                        raw: src[t.loc.start .. end].into(),
                        loc: Loc::new(t.loc.start, end),
                    });
                    skip_to(src, toks, &pairs, &mut i, &mut p, &mut out, end);
                    continue;
                }
                push_text_item(&mut out, "{");
            }
        }
        i += 1;
    }
    let mut out = process_runs(src, out, diags);
    while matches!(out.last(), Some(Inline::SoftBreak | Inline::HardBreak)) {
        out.pop();
    }
    out
}
