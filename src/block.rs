//! Splits the token stream into lines and groups lines into blocks.

use crate::{
    ast::{Attrs, Block, trim_edges},
    chars::trim_sp,
    diag::Diagnostic,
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
    AttrLine { attrs: Attrs, loc: Loc },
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

/// Maps each original line to the line on which its last code span ends (or to
/// itself if it doesn't have any).
fn reach(tok_len: usize, lines: &[Line], spans: &[CodeSpan]) -> Vec<usize> {
    let mut tok_to_line = vec![0; tok_len];
    for (n, line) in lines.iter().enumerate() {
        tok_to_line[line.toks.start .. line.toks.end].fill(n);
    }
    let mut reach = (0 .. lines.len()).collect::<Vec<_>>();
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
    pending: Option<(Attrs, Loc)>,
    last_heading: Option<(u8, Loc)>,
    diags: &'a mut Vec<Diagnostic>,
}

impl Blocks<'_> {
    fn classify(&mut self, line: Line) -> Kind {
        let line_toks = line.slice(self.toks);
        let Some(first) = line_toks.iter().find(|t| t.kind != Indent) else {
            return Kind::Blank;
        };
        if is_blank(self.src, line_toks) {
            return Kind::Blank;
        }
        if first.kind == OpenBrace
            && let Some((attrs, end)) = attrs_at(self.src, self.toks, &self.spans, first.loc.start)
            && trim_sp(&self.src[end .. line_toks.last().unwrap().loc.end]).is_empty()
        {
            return Kind::AttrLine { attrs, loc: Loc::new(first.loc.start, end) };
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
            Hashes => {
                let Some((_, end)) = after(first.loc) else { return Kind::Other };
                if matches!(self.src.as_bytes().get(end), Some(b' ' | b'\t')) {
                    self.diags.push(Diagnostic::too_many_hashes(first.loc, len));
                }
                Kind::Other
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

    fn diagnose_dangling_attrs(&mut self) {
        let Some((_, loc)) = self.pending.take() else { return };
        self.diags.push(Diagnostic::unattached_attrs(loc, "no block directly follows these", None));
    }

    fn take_attrs(&mut self, own: Attrs) -> Attrs {
        let mut attrs = self.pending.take().map_or_else(Attrs::default, |(attrs, _)| attrs);
        attrs.merge(own);
        attrs
    }

    fn flush(&mut self) {
        let Some((a, b)) = self.para.take() else { return };
        let leaf = &self.toks[self.lines[a].toks.start .. self.lines[b].toks.end];
        let (leaf, bare) = match leaf.iter().find(|t| t.kind != Indent) {
            Some(t)
                if t.kind == Bare
                    && matches!(self.src.as_bytes().get(t.loc.end), Some(b' ' | b'\t')) =>
            {
                if let Some((_, loc)) = self.pending.take() {
                    self.diags.push(Diagnostic::unattached_attrs(
                        loc,
                        "bare paragraphs don't accept attributes",
                        Some((t.loc, "this paragraph is bare")),
                    ));
                }
                (Blocks::leaf_from(leaf, t.loc.end), true)
            }
            _ => (leaf.to_vec(), false),
        };
        let mut kids = resolve_leaf(self.src, &leaf, &mut self.diags);
        trim_edges(&mut kids);
        let attrs = if bare { Attrs::default() } else { self.take_attrs(Attrs::default()) };
        self.out.push(Block::Para { bare, kids, attrs });
    }

    fn parse_fence(&mut self, n: usize) -> usize {
        self.flush();
        let line_toks = self.lines[n].slice(self.toks);
        let marker = line_toks.iter().find(|t| t.kind == FenceOpen).unwrap();
        let info_end = line_toks.last().map_or(marker.loc.end, |t| t.loc.end);
        let (lang, info_attrs, diag) = parse_fence_info(self.src, marker.loc.end, info_end);
        if let Some(diag) = diag {
            self.diags.push(diag);
        }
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
        let attrs = self.take_attrs(info_attrs);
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
                    self.diagnose_dangling_attrs();
                }
                Kind::AttrLine { attrs, loc } => {
                    self.flush();
                    if let Some((pending, pending_loc)) = &mut self.pending {
                        pending.merge(attrs);
                        *pending_loc = (*pending_loc).to(loc);
                    } else {
                        self.pending = Some((attrs, loc));
                    }
                }
                Kind::Heading { level, attrs: own_attrs, content } => {
                    let this_loc = self.lines[n]
                        .slice(self.toks)
                        .iter()
                        .find(|t| t.kind != Indent)
                        .unwrap()
                        .loc;
                    if let Some((prev, prev_loc)) = self.last_heading
                        && level > prev + 1
                    {
                        self.diags.push(Diagnostic::skipped_heading_level(
                            this_loc, level, prev_loc, prev,
                        ));
                    }
                    self.last_heading = Some((level, this_loc));
                    self.flush();
                    let heading_toks =
                        &self.toks[self.lines[n].toks.start .. self.lines[end].toks.end];
                    let mut kids = resolve_leaf(
                        self.src,
                        &Blocks::leaf_from(heading_toks, content),
                        self.diags,
                    );
                    trim_edges(&mut kids);
                    let attrs = self.take_attrs(own_attrs);
                    self.out.push(Block::Heading { level, kids, attrs });
                }
                Kind::HRule { attrs } => {
                    self.flush();
                    let attrs = self.take_attrs(attrs);
                    self.out.push(Block::HRule { attrs });
                }
                Kind::Fence => {
                    n = self.parse_fence(n);
                    continue;
                }
            }
            n = end + 1;
        }
        self.flush();
        self.diagnose_dangling_attrs();
    }
}

pub(crate) fn parse_blocks(src: &str, toks: &[Token], diags: &mut Vec<Diagnostic>) -> Vec<Block> {
    let lines = split_lines(toks);
    let spans = pair_chunks(src, toks);
    let reach = reach(toks.len(), &lines, &spans);
    let mut parser = Blocks {
        src,
        toks,
        lines,
        spans,
        reach,
        out: vec![],
        para: None,
        pending: None,
        last_heading: None,
        diags,
    };
    let hi = parser.lines.len();
    parser.parse_lines(0, hi);
    parser.out
}
