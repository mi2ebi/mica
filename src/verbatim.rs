//! Block-level verbatim constructs.

use crate::{
    chars::trim_sp,
    diag::Diagnostic,
    lines::split_lines,
    loc::Loc,
    token::{
        Token,
        TokenKind::{Backticks, CommentStart, FenceClose, FenceOpen, Indent, Raw},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Fence,
    BlockComment,
}

fn first_non_indent(line_toks: &[Token]) -> Option<usize> {
    line_toks.iter().position(|t| t.kind != Indent)
}

fn whitespace_after(src: &str, line_toks: &[Token], from: usize) -> bool {
    let Some(last) = line_toks.last() else {
        return false;
    };
    trim_sp(&src[from .. last.loc.end]).is_empty()
}

pub(crate) fn opener(src: &str, toks: &[Token]) -> Option<(Kind, usize, Loc)> {
    let first = first_non_indent(toks)?;
    let token = &toks[first];
    let run_len = token.loc.end - token.loc.start;
    let loc = Loc::new(token.loc.start, token.loc.end);
    let kind = match token.kind {
        Backticks if run_len >= 3 => {
            if toks[first + 1 ..].iter().any(|t| t.kind == Backticks) {
                return None;
            }
            Kind::Fence
        }
        CommentStart if run_len >= 3 => {
            let line_end = toks.last()?.loc.end;
            if !trim_sp(&src[loc.end .. line_end]).is_empty() {
                return None;
            }
            Kind::BlockComment
        }
        _ => return None,
    };
    Some((kind, run_len, loc))
}

pub(crate) fn is_closer(src: &str, line_toks: &[Token], kind: Kind, n: usize) -> bool {
    let Some(first_idx) = first_non_indent(line_toks) else {
        return false;
    };
    let first = &line_toks[first_idx];
    let matches_kind = match kind {
        Kind::Fence => first.kind == Backticks,
        Kind::BlockComment => first.kind == CommentStart,
    };
    let len = first.loc.end - first.loc.start;
    matches_kind && len == n && whitespace_after(src, line_toks, first.loc.end)
}

/// Replaces block verbatim regions and comments with tokens that can be treated
/// as opaque later.
pub(crate) fn mask_verbatim(src: &str, toks: &[Token], diags: &mut Vec<Diagnostic>) -> Vec<Token> {
    let lines = split_lines(toks);
    let mut out = Vec::with_capacity(toks.len());
    let mut n = 0;
    while n < lines.len() {
        let line = &lines[n];
        let line_toks = &toks[line.toks.start .. line.toks.end];
        let line_end = lines.get(n + 1).map_or(toks.len(), |next| next.toks.start);
        let Some((kind, run_len, loc)) = opener(src, line_toks) else {
            out.extend_from_slice(&toks[line.toks.start .. line_end]);
            n += 1;
            continue;
        };
        let close = (n + 1 .. lines.len()).find(|&k| {
            let candidate = &lines[k];
            is_closer(src, &toks[candidate.toks.start .. candidate.toks.end], kind, run_len)
        });
        match kind {
            Kind::Fence => {
                let marker = first_non_indent(line_toks).unwrap();
                out.extend_from_slice(&line_toks[.. marker]);
                out.push(Token::new(FenceOpen, line_toks[marker].loc));
                out.extend_from_slice(&line_toks[marker + 1 ..]);
                out.extend_from_slice(&toks[line.toks.end .. line_end]);
                let content_end = close.unwrap_or(lines.len());
                for k in n + 1 .. content_end {
                    let content = &lines[k];
                    let content_toks = &toks[content.toks.start .. content.toks.end];
                    if let (Some(first), Some(last)) = (content_toks.first(), content_toks.last()) {
                        let loc = Loc::new(first.loc.start, last.loc.end);
                        if !trim_sp(&src[loc.start .. loc.end]).is_empty() {
                            out.push(Token::new(Raw, loc));
                        }
                    }
                    let end = lines.get(k + 1).map_or(toks.len(), |next| next.toks.start);
                    out.extend_from_slice(&toks[content.toks.end .. end]);
                }
                if let Some(close_idx) = close {
                    let close_line = &lines[close_idx];
                    let close_toks = &toks[close_line.toks.start .. close_line.toks.end];
                    let marker = first_non_indent(close_toks).unwrap();
                    out.extend_from_slice(&close_toks[.. marker]);
                    out.push(Token::new(FenceClose, close_toks[marker].loc));
                    out.extend_from_slice(&close_toks[marker + 1 ..]);
                    let end = lines.get(close_idx + 1).map_or(toks.len(), |next| next.toks.start);
                    out.extend_from_slice(&toks[close_line.toks.end .. end]);
                    n = close_idx + 1;
                } else {
                    diags.push(Diagnostic::unclosed_block(loc, "code fence"));
                    n = lines.len();
                }
            }
            Kind::BlockComment => {
                if let Some(close_idx) = close {
                    n = close_idx + 1;
                } else {
                    diags.push(Diagnostic::unclosed_block(loc, "block comment"));
                    n = lines.len();
                }
            }
        }
    }
    out
}
