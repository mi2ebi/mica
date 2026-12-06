//! Lexing input into tokens.

use crate::{
    chars::is_punct,
    delims::{delim_class, flank, valid_run},
    loc::Loc,
    token::{
        DelimInfo, Token,
        TokenKind::{
            self, Backslash, Backticks, Bare, CloseBracket, CommentStart, Dashes, Delim, Escape,
            HardBreak, Hashes, ImageOpen, Newline, OpenBrace, OpenBracket, Text,
        },
    },
};

fn char_before(src: &str, i: usize) -> Option<char> { src[.. i].chars().next_back() }
fn char_after(src: &str, i: usize) -> Option<char> { src[i ..].chars().next() }

fn run_end(src: &str, start: usize, ch: char) -> usize {
    start + src[start ..].bytes().take_while(|&b| b == ch as u8).count()
}

pub(crate) fn lex(src: &str) -> Vec<Token> {
    fn flush(toks: &mut Vec<Token>, text_start: &mut Option<usize>, end: usize) {
        if let Some(start) = text_start.take() {
            toks.push(Token::new(Text, Loc::new(start, end)));
        }
    }
    let mut toks = vec![];
    let mut text_start = None;
    let mut iter = src.char_indices().peekable();
    let mut at_line_start = true;
    while let Some((i, c)) = iter.next() {
        if delim_class(c).is_some() {
            let end = run_end(src, i, c);
            if !valid_run(c, end - i) {
                text_start.get_or_insert(i);
                while iter.next_if(|&(j, _)| j < end).is_some() {}
                continue;
            }
        }
        let special: Option<(TokenKind, usize)> = match c {
            '\\' => match iter.peek() {
                Some(&(_, '`')) => Some((Backslash, i + 1)),
                Some(&(_, d)) if is_punct(d) => Some((Escape, i + 1 + d.len_utf8())),
                Some(&(_, '\n' | '\r')) => Some((HardBreak, i + 1)),
                _ => None,
            },
            '\n' => Some((Newline, i + 1)),
            '\r' => Some((Newline, if src[i + 1 ..].starts_with('\n') { i + 2 } else { i + 1 })),
            '`' => Some((Backticks, run_end(src, i, c))),
            '%' => {
                let end = run_end(src, i, c);
                (end - i >= 2).then_some((CommentStart, end))
            }
            '[' => Some((OpenBracket, i + 1)),
            ']' => Some((CloseBracket, i + 1)),
            '!' if src[i + 1 ..].starts_with('[') => Some((ImageOpen, i + 2)),
            '{' => Some((OpenBrace, i + 1)),
            '#' if at_line_start => {
                let end = run_end(src, i, c);
                Some((Hashes, end))
            }
            '-' if at_line_start => {
                let end = run_end(src, i, c);
                Some((Dashes, end))
            }
            '<' if at_line_start && src[i + 1 ..].starts_with('>') => Some((Bare, i + 2)),
            _ => delim_class(c).map(|class| {
                let end = run_end(src, i, c);
                let flank = flank(char_before(src, i), char_after(src, end), class);
                (Delim(DelimInfo { ch: c, class, flank }), end)
            }),
        };
        if let Some((kind, end)) = special {
            at_line_start = kind == Newline;
            flush(&mut toks, &mut text_start, i);
            toks.push(Token::new(kind, Loc::new(i, end)));
            while iter.next_if(|&(j, _)| j < end).is_some() {}
        } else {
            at_line_start = false;
            text_start.get_or_insert(i);
        }
    }
    flush(&mut toks, &mut text_start, src.len());
    toks
}
