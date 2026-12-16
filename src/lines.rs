use std::range::Range;

use crate::{
    chars::trim_sp,
    token::{
        Token,
        TokenKind::{FenceClose, Indent, Newline, Raw, Text},
    },
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    pub(crate) toks: Range<usize>, // tokens of one line excluding its Newline
}
impl Line {
    pub(crate) fn slice<'a>(&self, toks: &'a [Token]) -> &'a [Token] {
        &toks[self.toks.start .. self.toks.end]
    }
}

pub(crate) fn split_lines(toks: &[Token]) -> Vec<Line> {
    let mut start = 0;
    toks.split(|t| t.kind == Newline)
        .map(|line| {
            let end = start + line.len();
            let toks: Range<usize> = (start .. end).into();
            start = end + 1;
            Line { toks }
        })
        .collect()
}

pub(crate) fn is_blank(src: &str, line: &[Token]) -> bool {
    line.iter().all(|t| {
        matches!(t.kind, Text | Indent) && trim_sp(&src[t.loc.start .. t.loc.end]).is_empty()
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChunkKind {
    Blank,
    Verbatim,
    Text,
}

fn chunk_kind(src: &str, line: &[Token]) -> ChunkKind {
    if is_blank(src, line) {
        ChunkKind::Blank
    } else if line.iter().any(|t| matches!(t.kind, FenceClose | Raw)) {
        ChunkKind::Verbatim
    } else {
        ChunkKind::Text
    }
}

fn chunks(src: &str, toks: &[Token], lines: &[Line]) -> Vec<(usize, usize)> {
    lines
        .iter()
        .enumerate()
        .collect::<Vec<_>>()
        .chunk_by(|(_, a), (_, b)| chunk_kind(src, &toks[a.toks]) == chunk_kind(src, &toks[b.toks]))
        .filter(|group| chunk_kind(src, &toks[group[0].1.toks]) == ChunkKind::Text)
        .map(|group| {
            let start = group[0].0;
            let end = group.last().unwrap().0 + 1;
            (start, end)
        })
        .collect()
}

pub(crate) fn chunk_ranges(src: &str, toks: &[Token]) -> Vec<(usize, usize)> {
    let lines = split_lines(toks);
    chunks(src, toks, &lines)
        .into_iter()
        .map(|(a, b)| (lines[a].toks.start, lines[b - 1].toks.end))
        .collect()
}
