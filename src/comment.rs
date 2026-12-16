use std::range::Range;

use crate::{
    chars::trim_sp_end,
    inline::code::{CodeSpanIndex, pair_at},
    lines::chunk_ranges,
    token::{
        Token,
        TokenKind::{Backticks, CommentStart, Indent, Newline, Text},
    },
};

pub(crate) fn comment_ranges(toks: &[Token]) -> Vec<Range<usize>> {
    let mut ranges = vec![];
    let mut i = 0;
    let index = CodeSpanIndex::new(toks);
    while i < toks.len() {
        match toks[i].kind {
            Backticks => match pair_at(toks, &index, i) {
                Some(span) => i = span.close + 1,
                None => i += 1,
            },
            CommentStart => {
                let end =
                    (i + 1 .. toks.len()).find(|&j| toks[j].kind == Newline).unwrap_or(toks.len());
                ranges.push((i .. end).into());
                i = end;
            }
            _ => i += 1,
        }
    }
    ranges
}

pub(crate) fn strip_comments(src: &str, toks: &[Token]) -> Vec<Token> {
    let mut ranges: Vec<_> = chunk_ranges(src, toks)
        .into_iter()
        .flat_map(|(start, end)| {
            comment_ranges(&toks[start .. end])
                .into_iter()
                .map(move |range| range.start + start .. range.end + start)
        })
        .collect();
    ranges.sort_unstable_by_key(|range| range.start);
    let mut out = Vec::with_capacity(toks.len());
    let mut i = 0;
    for range in ranges {
        out.extend_from_slice(&toks[i .. range.start]);
        if let Some(last) = out.last_mut()
            && matches!(last.kind, Text | Indent)
        {
            let end = trim_sp_end(&src[last.loc.start .. toks[range.start].loc.start]).len()
                + last.loc.start;
            last.loc.end = end;
            if last.loc.start == end {
                out.pop();
            }
        }
        let alone = out.last().is_none_or(|t| t.kind == Newline);
        i = range.end;
        if alone && i < toks.len() && toks[i].kind == Newline {
            i += 1;
        }
    }
    out.extend_from_slice(&toks[i ..]);
    out
}
