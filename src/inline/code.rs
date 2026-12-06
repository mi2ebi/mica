use crate::{
    loc::Loc,
    token::{
        Token,
        TokenKind::{Backslash, Backticks},
    },
};

// indices are into &[Token]
#[derive(Clone, Copy)]
pub(crate) struct CodeSpan {
    pub(crate) open: usize,
    pub(crate) close: usize,
}
impl CodeSpan {
    #[expect(dead_code, reason = "unused")]
    pub(crate) const fn loc(self, toks: &[Token]) -> Loc {
        Loc { start: toks[self.open].loc.end, end: toks[self.close].loc.start }
    }
}

pub(crate) fn pair_code_spans(toks: &[Token]) -> Vec<CodeSpan> {
    let mut spans = vec![];
    let mut i = 0;
    while i < toks.len() {
        if toks[i].kind != Backticks {
            i += 1;
            continue;
        }
        let open = toks[i].loc.end
            - toks[i].loc.start
            - usize::from(
                i > 0 && toks[i - 1].kind == Backslash && toks[i - 1].loc.end == toks[i].loc.start,
            );
        if open == 0 {
            i += 1;
            continue;
        }
        let close = (i + 1 .. toks.len())
            .find(|&j| toks[j].kind == Backticks && toks[j].loc.end - toks[j].loc.start == open);
        match close {
            Some(j) => {
                spans.push(CodeSpan { open: i, close: j });
                i = j + 1;
            }
            None => i += 1,
        }
    }

    spans
}

pub(crate) fn code_content(src: &str, toks: &[Token], span: CodeSpan) -> String {
    let mut content = src[toks[span.open].loc.end .. toks[span.close].loc.start]
        .replace("\r\n", " ")
        .replace(['\r', '\n'], " ");
    if content.starts_with(' ') && content.ends_with(' ') && !content.trim().is_empty() {
        content.remove(0);
        content.pop();
    }
    content
}
