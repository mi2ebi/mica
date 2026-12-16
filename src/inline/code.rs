use std::collections::HashMap;

use crate::{
    chars::trim_sp,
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

pub(crate) struct CodeSpanIndex {
    runs: HashMap<usize, Vec<usize>>,
}

impl CodeSpanIndex {
    pub(crate) fn new(toks: &[Token]) -> Self {
        let mut runs: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, t) in toks.iter().enumerate() {
            if t.kind == Backticks {
                runs.entry(t.loc.end - t.loc.start).or_default().push(i);
            }
        }
        Self { runs }
    }
}
pub(crate) fn pair_at(toks: &[Token], index: &CodeSpanIndex, i: usize) -> Option<CodeSpan> {
    if toks[i].kind != Backticks {
        return None;
    }
    let open = toks[i].loc.end
        - toks[i].loc.start
        - usize::from(
            i > 0 && toks[i - 1].kind == Backslash && toks[i - 1].loc.end == toks[i].loc.start,
        );
    let runs = index.runs.get(&open)?;
    let pos = runs.partition_point(|&j| j <= i);
    let close = *runs.get(pos)?;
    Some(CodeSpan { open: i, close })
}

pub(crate) fn pair_code_spans(toks: &[Token]) -> Vec<CodeSpan> {
    let index = CodeSpanIndex::new(toks);
    let mut spans = vec![];
    let mut i = 0;
    while i < toks.len() {
        match pair_at(toks, &index, i) {
            Some(span) => {
                spans.push(span);
                i = span.close + 1;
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
    if content.starts_with(' ') && content.ends_with(' ') && !trim_sp(&content).is_empty() {
        content.remove(0);
        content.pop();
    }
    content
}
