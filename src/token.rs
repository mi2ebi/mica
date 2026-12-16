//! Tokens.

use crate::loc::Loc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Text,
    Escape,
    Backslash,
    HardBreak,
    Newline,
    Backticks,
    CommentStart,
    Delim(DelimInfo),
    OpenBracket,
    ImageOpen,
    CloseBracket,
    OpenBrace,
    Hashes,
    Dashes,
    Bare,
    Indent,
    FenceOpen,
    FenceClose,
    Raw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    Permissive,
    Strict,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Flank {
    pub(crate) opens: bool,
    pub(crate) closes: bool,
    pub(crate) mid_word: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DelimInfo {
    pub(crate) ch: char,
    pub(crate) class: Class,
    pub(crate) flank: Flank,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) loc: Loc,
}
impl Token {
    pub(crate) const fn new(kind: TokenKind, loc: Loc) -> Self { Self { kind, loc } }
}
