//! Blocks.

use std::range::Range;

use crate::token::{Token, TokenKind::Newline};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
    toks: Range<usize>, // tokens of one line excluding its Newline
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
