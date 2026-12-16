//! Splits the token stream into lines and groups lines into blocks.

use crate::{
    ast::{Attrs, Block, trim_edges},
    chars::trim_sp,
    inline::{
        code::{CodeSpan, pair_code_spans},
        resolve::{attrs_at, resolve_leaf},
    },
    lines::{Line, chunk_ranges, is_blank, split_lines},
    loc::Loc,
    syntax::parse_fence_info,
    token::{
        Token,
        TokenKind::{Bare, Dashes, FenceClose, FenceOpen, Hashes, Indent, Newline, OpenBrace},
    },
};

enum Kind {
    Blank,
    AttrLine(Attrs),
    Heading { level: u8, attrs: Attrs, content: usize },
    HRule { attrs: Attrs },
    Other,
    Fence,
}

fn pair_chunks(src: &str, toks: &[Token]) -> Vec<CodeSpan> {
    chunk_ranges(src, toks)
        .into_iter()
        .flat_map(|(start, end)| {
            pair_code_spans(&toks[start .. end])
                .into_iter()
                .map(move |span| CodeSpan { open: span.open + start, close: span.close + start })
        })
        .collect()
}

fn reach(tok_len: usize, lines: &[Line], spans: &[CodeSpan]) -> Vec<usize> {
    let mut tok_to_line = vec![0; tok_len];
    for (n, line) in lines.iter().enumerate() {
        tok_to_line[line.toks.start .. line.toks.end].fill(n);
    }
    let mut reach: Vec<usize> = (0 .. lines.len()).collect();
    for span in spans {
        let open_line = tok_to_line[span.open];
        let close_line = tok_to_line[span.close];
        reach[open_line] = reach[open_line].max(close_line);
    }
    reach
}

struct Blocks<'a> {
    src: &'a str,
    toks: &'a [Token],
    lines: Vec<Line>,
    spans: Vec<CodeSpan>,
    reach: Vec<usize>,
    out: Vec<Block>,
    para: Option<(usize, usize)>,
    pending: Option<Attrs>,
}

impl Blocks<'_> {
    fn classify(&self, line: Line) -> Kind {
        let line_toks = line.slice(self.toks);
        let Some(first) = line_toks.iter().find(|t| t.kind != Indent) else {
            return Kind::Blank;
        };
        if is_blank(self.src, line_toks) {
            return Kind::Blank;
        }
        if first.kind == OpenBrace
            && let Some((attrs, end)) = attrs_at(self.src, self.toks, &self.spans, first.loc.start)
        {
            let line_end = line_toks.last().unwrap().loc.end;
            if trim_sp(&self.src[end .. line_end]).is_empty() {
                return Kind::AttrLine(attrs);
            }
        }
        if first.kind == FenceOpen {
            return Kind::Fence;
        }
        let len = first.loc.end - first.loc.start;
        // optional attrs group directly after a marker
        let after = |marker: Loc| -> Option<(Attrs, usize)> {
            if self.src[marker.end ..].starts_with('{') {
                attrs_at(self.src, self.toks, &self.spans, marker.end)
            } else {
                Some((Attrs::default(), marker.end))
            }
        };
        match first.kind {
            Hashes if (1 ..= 6).contains(&len) => {
                let Some((attrs, end)) = after(first.loc) else { return Kind::Other };
                if matches!(self.src.as_bytes().get(end), Some(b' ' | b'\t')) {
                    #[allow(clippy::cast_possible_truncation, reason = "len is at most 6")]
                    Kind::Heading { level: len as u8, attrs, content: end + 1 }
                } else {
                    Kind::Other
                }
            }
            Dashes if len >= 3 => {
                let Some((attrs, end)) = after(first.loc) else { return Kind::Other };
                let line_end = line_toks[line_toks.len() - 1].loc.end;
                if trim_sp(&self.src[end .. line_end]).is_empty() {
                    Kind::HRule { attrs }
                } else {
                    Kind::Other
                }
            }
            _ => Kind::Other,
        }
    }

    fn leaf_from(toks: &[Token], from: usize) -> Vec<Token> {
        toks.iter()
            .filter(|t| t.loc.end > from)
            .map(|t| Token { loc: Loc::new(t.loc.start.max(from), t.loc.end), ..t.clone() })
            .collect()
    }

    fn flush(&mut self) {
        let Some((a, b)) = self.para.take() else { return };
        let leaf = &self.toks[self.lines[a].toks.start .. self.lines[b].toks.end];
        let (leaf, bare) = match leaf.iter().find(|t| t.kind != Indent) {
            Some(t)
                if t.kind == Bare
                    && matches!(self.src.as_bytes().get(t.loc.end), Some(b' ' | b'\t')) =>
            {
                (Blocks::leaf_from(leaf, t.loc.end), true)
            }
            _ => (leaf.to_vec(), false),
        };
        let mut kids = resolve_leaf(self.src, &leaf);
        trim_edges(&mut kids);
        let attrs = if bare {
            // todo emit a diagnostic when attributes target a bare paragraph
            let _ = self.pending.take();
            Attrs::default()
        } else {
            self.pending.take().unwrap_or_default()
        };
        self.out.push(Block::Para { bare, kids, attrs });
    }

    fn parse_fence(&mut self, n: usize) -> usize {
        self.flush();
        let line_toks = self.lines[n].slice(self.toks);
        let marker = line_toks.iter().find(|t| t.kind == FenceOpen).unwrap();
        let info_end = line_toks.last().map_or(marker.loc.end, |t| t.loc.end);
        let (lang, info_attrs) = parse_fence_info(&self.src[marker.loc.end .. info_end]);
        let close = (n + 1 .. self.lines.len())
            .find(|&k| self.lines[k].slice(self.toks).iter().any(|t| t.kind == FenceClose));
        let body_start = self
            .toks
            .get(self.lines[n].toks.end)
            .filter(|t| t.kind == Newline)
            .map_or(self.src.len(), |t| t.loc.end);
        let body_end = close.map_or(self.src.len(), |k| {
            self.lines[k].slice(self.toks).first().map_or(self.src.len(), |t| t.loc.start)
        });
        let text = self.src[body_start .. body_end].to_string();
        let mut attrs = self.pending.take().unwrap_or_default();
        attrs.merge(info_attrs);
        self.out.push(Block::Code { lang, text, attrs });
        close.map_or(self.lines.len(), |k| k + 1)
    }

    fn parse_lines(&mut self, lo: usize, hi: usize) {
        let mut n = lo;
        while n < hi {
            let mut end = self.reach[n].min(hi - 1);
            let mut k = n;
            while k <= end {
                end = end.max(self.reach[k].min(hi - 1));
                k += 1;
            }
            match self.classify(self.lines[n]) {
                Kind::Other => {
                    self.para = Some(self.para.map_or((n, end), |(a, _)| (a, end)));
                }
                Kind::Blank => {
                    self.flush();
                    self.pending = None;
                }
                Kind::AttrLine(attrs) => {
                    self.flush();
                    self.pending.get_or_insert_default().merge(attrs);
                }
                Kind::Heading { level, attrs: own_attrs, content } => {
                    self.flush();
                    let heading_toks =
                        &self.toks[self.lines[n].toks.start .. self.lines[end].toks.end];
                    let mut kids =
                        resolve_leaf(self.src, &Blocks::leaf_from(heading_toks, content));
                    trim_edges(&mut kids);
                    let mut attrs = self.pending.take().unwrap_or_default();
                    attrs.merge(own_attrs);
                    self.out.push(Block::Heading { level, kids, attrs });
                }
                Kind::HRule { attrs } => {
                    self.flush();
                    let mut merged = self.pending.take().unwrap_or_default();
                    merged.merge(attrs);
                    self.out.push(Block::HRule { attrs: merged });
                }
                Kind::Fence => {
                    n = self.parse_fence(n);
                    continue;
                }
            }
            n = end + 1;
        }
        self.flush();
        self.pending = None;
    }
}

pub(crate) fn parse_blocks(src: &str, toks: &[Token]) -> Vec<Block> {
    let lines = split_lines(toks);
    let spans = pair_chunks(src, toks);
    let reach = reach(toks.len(), &lines, &spans);
    let mut parser =
        Blocks { src, toks, lines, spans, reach, out: vec![], para: None, pending: None };
    let hi = parser.lines.len();
    parser.parse_lines(0, hi);
    parser.out
}
