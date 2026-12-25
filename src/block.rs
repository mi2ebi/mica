//! Splits the token stream into lines and groups lines into blocks.

use crate::{
    ast::{Attrs, Block, Inline, Item, ItemKind, trim_edges},
    chars::trim_sp,
    diag::Diagnostic,
    inline::{
        code::{CodeSpan, pair_code_spans},
        resolve::{attrs_at, resolve_leaf},
    },
    lines::{Line, chunk_ranges, is_blank, split_lines},
    loc::Loc,
    syntax::parse_fence_info,
    table::{self, Content, RowParts, Slot},
    token::{
        Token,
        TokenKind::{Bare, Dashes, FenceClose, FenceOpen, Hashes, Indent, Newline, OpenBrace, Raw},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Container {
    Quote,
    Item { kind: ItemKind, depth: usize },
}

fn list_marker(s: &str) -> Option<(ItemKind, usize, usize)> {
    let bytes = s.as_bytes();
    match bytes.first()? {
        b'*' => {
            let depth = bytes.iter().take_while(|&&b| b == b'*').count();
            Some((ItemKind::Unordered, depth, depth))
        }
        b'#' => {
            let depth = bytes.iter().take_while(|&&b| b == b'#').count();
            (bytes.get(depth) == Some(&b'.')).then_some((ItemKind::Ordered, depth, depth + 1))
        }
        b';' => Some((ItemKind::Term, 1, 1)),
        b'=' => Some((ItemKind::Definition, 1, 1)),
        _ => None,
    }
}

enum Kind {
    Blank,
    AttrLine { attrs: Attrs, loc: Loc },
    Heading { level: u8, attrs: Attrs, content: usize },
    HRule { attrs: Attrs },
    TableRow(RowParts),
    Caption { content: usize },
    Other,
    Fence,
    Line { container: Container, attrs: Attrs, marker: Loc, content: usize },
    Open { container: Container, attrs: Attrs, marker: Loc },
    Close { container: Container, loc: Loc },
    TooManyHashes { loc: Loc, len: usize },
    TableClose { loc: Loc },
}

struct Para {
    first: usize,
    last: usize,
    container: Option<(Container, Attrs, Loc)>,
    trims: Vec<(usize, usize)>,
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

#[derive(Default)]
struct TableFrame {
    caption: Vec<Inline>,
    rows: Vec<RowParts>,
    attrs: Attrs,
}

#[derive(Default)]
struct Frame {
    out: Vec<Block>,
    para: Option<Para>,
    table: Option<TableFrame>,
    pending: Option<(Attrs, Loc)>,
    last_heading: Option<(u8, Loc)>,
    list_stack: Vec<(usize, Loc)>,
}

struct Blocks<'a> {
    src: &'a str,
    toks: &'a [Token],
    lines: Vec<Line>,
    spans: Vec<CodeSpan>,
    reach: Vec<usize>,
    frame: Frame,
    diags: &'a mut Vec<Diagnostic>,
}

impl Blocks<'_> {
    fn marker(&self, line_toks: &[Token]) -> Option<Kind> {
        if line_toks.iter().any(|t| t.kind == Raw) {
            return None;
        }
        let first = line_toks.iter().find(|t| t.kind != Indent)?;
        let start = first.loc.start;
        let end = line_toks.last()?.loc.end;
        let rest = &self.src[start .. end];
        // closers
        if let Some(marker) = rest.strip_prefix(':') {
            let container = marker.strip_prefix('>').map_or_else(
                || {
                    list_marker(marker).and_then(|(kind, depth, len)| {
                        trim_sp(&marker[len ..])
                            .is_empty()
                            .then_some(Container::Item { kind, depth })
                    })
                },
                |after_quote| trim_sp(after_quote).is_empty().then_some(Container::Quote),
            );
            if let Some(container) = container {
                return Some(Kind::Close { container, loc: Loc::new(start, end) });
            }
        }
        // opening and inline markers
        let (container, marker_len) = if rest.starts_with('>') {
            (Container::Quote, 1)
        } else if let Some((kind, depth, len)) = list_marker(rest) {
            (Container::Item { kind, depth }, len)
        } else {
            return None;
        };
        let marker = Loc::new(start, start + marker_len);
        let colon = self.src.as_bytes().get(marker.end) == Some(&b':');
        let after_colon = marker.end + usize::from(colon);
        let (attrs, after) = if self.src[after_colon ..].starts_with('{') {
            attrs_at(self.src, self.toks, &self.spans, after_colon)?
        } else {
            (Attrs::default(), after_colon)
        };
        if colon {
            if trim_sp(&self.src[after .. end]).is_empty() {
                return Some(Kind::Open { container, attrs, marker: Loc::new(start, after) });
            }
        } else if matches!(self.src.as_bytes().get(after), Some(b' ' | b'\t')) {
            return Some(Kind::Line { container, attrs, marker, content: after + 1 });
        }
        None
    }

    fn classify(&self, n: usize) -> Kind {
        let line = self.lines[n];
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
        if !line_toks.iter().any(|t| t.kind == Raw) {
            if let Some(row) = table::split_row(self.src, self.toks, line, &self.spans) {
                return Kind::TableRow(row);
            }
            if n + 1 < self.lines.len()
                && self.reach[n] == n
                && self.src.as_bytes().get(first.loc.start) == Some(&b'+')
                && matches!(self.src.as_bytes().get(first.loc.start + 1), Some(b' ' | b'\t'))
                && table::split_row(self.src, self.toks, self.lines[n + 1], &self.spans).is_some()
            {
                return Kind::Caption { content: first.loc.start + 2 };
            }
        }
        if !line_toks.iter().any(|t| t.kind == Raw)
            && self.src[first.loc.start ..].starts_with(":|")
        {
            return Kind::TableClose { loc: Loc::new(first.loc.start, first.loc.start + 2) };
        }
        if let Some(kind) = self.marker(line_toks) {
            return kind;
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
                let Some((attrs, end)) = after(first.loc) else {
                    return Kind::Other;
                };
                if matches!(self.src.as_bytes().get(end), Some(b' ' | b'\t')) {
                    #[allow(clippy::cast_possible_truncation, reason = "len is at most 6")]
                    Kind::Heading { level: len as u8, attrs, content: end + 1 }
                } else {
                    Kind::Other
                }
            }
            Hashes => {
                let Some((_, end)) = after(first.loc) else {
                    return Kind::Other;
                };
                if matches!(self.src.as_bytes().get(end), Some(b' ' | b'\t')) {
                    return Kind::TooManyHashes { loc: first.loc, len };
                }
                Kind::Other
            }
            Dashes if len >= 3 => {
                let Some((attrs, end)) = after(first.loc) else {
                    return Kind::Other;
                };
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
        let Some((_, loc)) = self.frame.pending.take() else {
            return;
        };
        self.diags.push(Diagnostic::unattached_attrs(loc, "no block directly follows these", None));
    }

    fn take_attrs(&mut self, own: Attrs) -> Attrs {
        let mut attrs = self.frame.pending.take().map_or_else(Attrs::default, |(attrs, _)| attrs);
        attrs.merge(own);
        attrs
    }

    fn find_table_closer(&self, start: usize, hi: usize) -> Option<(usize, usize)> {
        let mut depth = 1;
        let mut n = start + 1;
        while n < hi {
            let end = self.extent(n, hi);
            let line = self.lines[n];
            let line_toks = line.slice(self.toks);
            let first = line_toks.iter().find(|t| t.kind != Indent);
            if !line_toks.iter().any(|t| t.kind == Raw)
                && let Some(first) = first
                && self.src[first.loc.start ..].starts_with(":|")
            {
                depth -= 1;
                let pipe = first.loc.start + 1;
                if depth == 0 {
                    return Some((n, pipe));
                }
                if let Some(parts) =
                    table::split_row_from(self.src, self.toks, line, &self.spans, pipe)
                    && parts.cells.last().is_some_and(|cell| {
                        matches!(&cell.slot, Slot::Cell { content: Content::Opening, .. })
                    })
                {
                    depth += 1;
                }
            } else if let Kind::TableRow(parts) = self.classify(n)
                && matches!(&parts.cells.last()?.slot, Slot::Cell { content: Content::Opening, .. })
            {
                depth += 1;
            }
            n = end + 1;
        }
        None
    }

    fn parse_table_row(
        &mut self,
        mut parts: RowParts,
        start: usize,
        hi: usize,
    ) -> (RowParts, usize) {
        let mut opener_line = start;
        loop {
            let Some(index) = parts.cells.iter().rposition(|cell| {
                matches!(&cell.slot, Slot::Cell { content: Content::Opening, .. })
            }) else {
                return (parts, opener_line);
            };
            let marker = parts.cells[index].marker;
            let Some((close_line, close_pipe)) = self.find_table_closer(opener_line, hi) else {
                self.diags.push(Diagnostic::unclosed_block(marker, "table cell"));
                let kids = self.parse_child(opener_line + 1, hi);
                if let Slot::Cell { content, .. } = &mut parts.cells[index].slot {
                    *content = Content::Blocks(kids);
                }
                return (parts, hi.saturating_sub(1));
            };
            let kids = self.parse_child(opener_line + 1, close_line);
            if let Slot::Cell { content, .. } = &mut parts.cells[index].slot {
                *content = Content::Blocks(kids);
            }
            let continuation = table::split_row_from(
                self.src,
                self.toks,
                self.lines[close_line],
                &self.spans,
                close_pipe,
            )
            .unwrap_or_else(|| {
                let line_toks = self.lines[close_line].slice(self.toks);
                let end = line_toks.last().map_or(close_pipe + 1, |t| t.loc.end);
                self.diags
                    .push(Diagnostic::unclosed_table_row(Loc::new(close_pipe - 1, close_pipe + 1)));
                RowParts {
                    cells: vec![table::CellPart {
                        slot: Slot::Cell {
                            header: false,
                            attrs: Attrs::default(),
                            content: Content::Inline(Loc::new(close_pipe + 1, end)),
                        },
                        marker: Loc::new(close_pipe, close_pipe + 1),
                        extent: Loc::new(close_pipe, end),
                        unspaced: [None, None],
                    }],
                    attrs: Attrs::default(),
                }
            });
            parts.cells.extend(continuation.cells);
            parts.attrs.merge(continuation.attrs);
            opener_line = close_line;
        }
    }

    fn push_table_row(&mut self, mut parts: RowParts, caption: Vec<Inline>) {
        if self.frame.table.is_none() {
            let attrs = self.take_attrs(Attrs::default());
            self.frame.table = Some(TableFrame { caption, rows: vec![], attrs });
        }
        for part in &mut parts.cells {
            for loc in part.unspaced.into_iter().flatten() {
                self.diags.push(Diagnostic::missing_cell_space(loc));
            }
            let Slot::Cell { content: cell_content, .. } = &mut part.slot else {
                continue;
            };
            let Content::Inline(content) = cell_content else {
                continue;
            };
            let content = *content;
            let leaf = self
                .toks
                .iter()
                .filter(|t| t.loc.end > content.start && t.loc.start < content.end)
                .map(|t| Token {
                    loc: Loc::new(t.loc.start.max(content.start), t.loc.end.min(content.end)),
                    ..t.clone()
                })
                .collect::<Vec<_>>();
            let mut kids = resolve_leaf(self.src, &leaf, self.diags);
            trim_edges(&mut kids);
            *cell_content = Content::Blocks(if kids.is_empty() {
                vec![]
            } else {
                vec![Block::Para { bare: true, kids, attrs: Attrs::default() }]
            });
        }
        self.frame.table.as_mut().unwrap().rows.push(parts);
    }

    fn flush_table(&mut self) {
        let Some(table) = self.frame.table.take() else {
            return;
        };
        let (head, body) = table::resolve(table.rows, self.diags);
        self.frame.out.push(Block::Table {
            caption: table.caption,
            head,
            body,
            attrs: table.attrs,
        });
    }

    fn push_item(&mut self, depth: usize, item: Item, marker: Loc) {
        fn descend(blocks: &mut Vec<Block>, depth: usize) -> &mut Vec<Block> {
            if depth == 0
                || !matches!(blocks.last(), Some(Block::List { items, .. }) if !items.is_empty())
            {
                return blocks;
            }
            let Block::List { items, .. } = blocks.last_mut().unwrap() else { unreachable!() };
            descend(&mut items.last_mut().unwrap().kids, depth - 1)
        }
        let kind = item.kind.list_kind();
        let Frame { out, pending, list_stack, .. } = &mut self.frame;
        if !matches!(out.last(), Some(Block::List { .. })) {
            list_stack.clear();
        }
        let prev = list_stack.last().copied();
        let prev_depth = prev.map_or(0, |(depth, _)| depth);
        if depth > prev_depth.saturating_add(1) {
            self.diags.push(Diagnostic::skipped_list_level(marker, depth, prev));
        }
        let was_open = !list_stack.is_empty();
        while list_stack.last().is_some_and(|(d, _)| *d > depth) {
            list_stack.pop();
        }
        if matches!(list_stack.last(), Some((d, _)) if *d == depth) {
            list_stack.last_mut().unwrap().1 = marker;
        } else {
            list_stack.push((depth, marker));
        }
        let blocks = descend(out, list_stack.len() - 1);
        if was_open
            && pending.is_none()
            && matches!(blocks.last(), Some(Block::List { kind: found, .. }) if *found == kind)
        {
            let Block::List { items, .. } = blocks.last_mut().unwrap() else { unreachable!() };
            items.push(item);
        } else {
            let attrs = pending.take().map_or_else(Attrs::default, |(attrs, _)| attrs);
            blocks.push(Block::List { kind, items: vec![item], attrs });
        }
    }

    fn flush(&mut self) {
        let Some(para) = self.frame.para.take() else {
            return;
        };
        let Para { first, last, container, trims } = para;
        let mut leaf = if trims.is_empty() {
            self.toks[self.lines[first].toks.start .. self.lines[last].toks.end].to_vec()
        } else {
            let mut leaf = Vec::new();
            let mut trims = trims.into_iter().peekable();
            for n in first ..= last {
                let line = self.lines[n];
                let from = match trims.peek() {
                    Some((trim_line, _)) if *trim_line == n => Some(trims.next().unwrap().1),
                    _ => None,
                };
                if let Some(from) = from {
                    leaf.extend(Blocks::leaf_from(line.slice(self.toks), from));
                } else {
                    leaf.extend_from_slice(line.slice(self.toks));
                }
                if n < last {
                    leaf.push(self.toks[line.toks.end].clone());
                }
            }
            leaf
        };
        let bare_loc = if container.is_none() {
            leaf.iter()
                .find(|t| t.kind != Indent)
                .filter(|t| {
                    t.kind == Bare
                        && matches!(self.src.as_bytes().get(t.loc.end), Some(b' ' | b'\t'))
                })
                .map(|t| t.loc)
        } else {
            None
        };
        let bare = if let Some(loc) = bare_loc {
            if let Some((_, pending_loc)) = self.frame.pending.take() {
                self.diags.push(Diagnostic::unattached_attrs(
                    pending_loc,
                    "bare paragraphs don't accept attributes",
                    Some((loc, "this paragraph is bare")),
                ));
            }
            leaf = Blocks::leaf_from(&leaf, loc.end);
            true
        } else {
            false
        };
        let mut inline_kids = resolve_leaf(self.src, &leaf, self.diags);
        trim_edges(&mut inline_kids);
        if let Some((container, own_attrs, marker)) = container {
            match container {
                Container::Quote => {
                    let kids = if inline_kids.is_empty() {
                        vec![]
                    } else {
                        vec![Block::Para {
                            bare: false,
                            kids: inline_kids,
                            attrs: Attrs::default(),
                        }]
                    };
                    let attrs = self.take_attrs(own_attrs);
                    self.frame.out.push(Block::Quote { kids, attrs });
                }
                Container::Item { kind, depth } => {
                    let kids = vec![Block::Para {
                        bare: true,
                        kids: inline_kids,
                        attrs: Attrs::default(),
                    }];
                    self.push_item(depth, Item { kids, attrs: own_attrs, kind }, marker);
                }
            }
        } else {
            let attrs = if bare { Attrs::default() } else { self.take_attrs(Attrs::default()) };
            self.frame.out.push(Block::Para { bare, kids: inline_kids, attrs });
        }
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
        self.frame.out.push(Block::Code { lang, text, attrs });
        close.map_or(self.lines.len(), |k| k + 1)
    }

    fn extent(&self, n: usize, hi: usize) -> usize {
        let mut end = self.reach[n].min(hi - 1);
        let mut k = n;
        while k <= end {
            end = end.max(self.reach[k].min(hi - 1));
            k += 1;
        }
        end
    }

    fn find_closer(&self, n: usize, hi: usize, container: Container) -> Option<usize> {
        let mut depth = 1;
        let mut k = n + 1;
        while k < hi {
            match self.classify(k) {
                Kind::Open { container: found, .. } if found == container => depth += 1,
                Kind::Close { container: found, .. } if found == container => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                _ => {}
            }
            k = self.extent(k, hi) + 1;
        }
        None
    }

    fn parse_child(&mut self, lo: usize, hi: usize) -> Vec<Block> {
        let parent = std::mem::take(&mut self.frame);
        self.parse_lines(lo, hi);
        let child = std::mem::replace(&mut self.frame, parent);
        child.out
    }

    fn extend_para(&mut self, first: usize, last: usize) {
        if let Some(para) = &mut self.frame.para {
            para.last = last;
        } else {
            self.frame.para = Some(Para { first, last, container: None, trims: vec![] });
        }
    }

    fn parse_lines(&mut self, lo: usize, hi: usize) {
        let mut n = lo;
        let mut caption: Vec<Inline> = vec![];
        while n < hi {
            let end = self.extent(n, hi);
            let mut next = end + 1;
            let kind = self.classify(n);
            if !matches!(&kind, Kind::TableRow(_)) {
                self.flush_table();
            }
            match kind {
                Kind::Other => self.extend_para(n, end),
                Kind::TableRow(parts) => {
                    self.flush();
                    let (parts, last) = self.parse_table_row(parts, n, hi);
                    self.push_table_row(parts, std::mem::take(&mut caption));
                    next = last + 1;
                }
                Kind::Caption { content } => {
                    self.flush();
                    let toks = self.lines[n].slice(self.toks);
                    caption = resolve_leaf(self.src, &Blocks::leaf_from(toks, content), self.diags);
                    trim_edges(&mut caption);
                }
                Kind::Blank => {
                    self.flush();
                    self.frame.list_stack.clear();
                    self.diagnose_dangling_attrs();
                }
                Kind::AttrLine { attrs, loc } => {
                    self.flush();
                    if let Some((pending, pending_loc)) = &mut self.frame.pending {
                        pending.merge(attrs);
                        *pending_loc = (*pending_loc).to(loc);
                    } else {
                        self.frame.pending = Some((attrs, loc));
                    }
                }
                Kind::Heading { level, attrs: own_attrs, content } => {
                    let this_loc = self.lines[n]
                        .slice(self.toks)
                        .iter()
                        .find(|t| t.kind != Indent)
                        .unwrap()
                        .loc;
                    if let Some((prev, prev_loc)) = self.frame.last_heading
                        && level > prev + 1
                    {
                        self.diags.push(Diagnostic::skipped_heading_level(
                            this_loc, level, prev_loc, prev,
                        ));
                    }
                    self.frame.last_heading = Some((level, this_loc));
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
                    self.frame.out.push(Block::Heading { level, kids, attrs });
                }
                Kind::HRule { attrs } => {
                    self.flush();
                    let attrs = self.take_attrs(attrs);
                    self.frame.out.push(Block::HRule { attrs });
                }
                Kind::Fence => {
                    n = self.parse_fence(n);
                    continue;
                }
                Kind::Line { container, attrs: own_attrs, marker, content } => {
                    let previous_quote = self
                        .frame
                        .para
                        .as_ref()
                        .and_then(|para| para.container.as_ref())
                        .filter(|(kind, ..)| *kind == Container::Quote)
                        .map(|(_, _, loc)| *loc);
                    if container == Container::Quote
                        && let Some(first) = previous_quote
                    {
                        self.diags.push(Diagnostic::consecutive_quote_markers(marker, first));
                        let para = self.frame.para.as_mut().unwrap();
                        para.trims.push((n, content));
                        para.last = end;
                    } else {
                        self.flush();
                        self.frame.para = Some(Para {
                            first: n,
                            last: end,
                            container: Some((container, own_attrs, marker)),
                            trims: vec![(n, content)],
                        });
                    }
                }
                Kind::Open { container, attrs: own_attrs, marker } => {
                    self.flush();
                    let close = self.find_closer(n, hi, container);
                    let body_hi = close.unwrap_or(hi);
                    if close.is_none() {
                        let what = match container {
                            Container::Quote => "quote",
                            Container::Item { .. } => "list item",
                        };
                        self.diags.push(Diagnostic::unclosed_block(marker, what));
                    }
                    let kids = self.parse_child(n + 1, body_hi);
                    match container {
                        Container::Quote => {
                            let attrs = self.take_attrs(own_attrs);
                            self.frame.out.push(Block::Quote { kids, attrs });
                        }
                        Container::Item { kind, depth } => {
                            self.push_item(depth, Item { kids, attrs: own_attrs, kind }, marker);
                        }
                    }
                    n = close.map_or(hi, |k| k + 1);
                    continue;
                }
                Kind::Close { container, loc } => {
                    self.flush();
                    let opener = match container {
                        Container::Quote => ">:".to_owned(),
                        Container::Item { kind, depth } => format!("{}:", kind.marker(depth)),
                    };
                    self.diags.push(Diagnostic::stray_closer(loc, &opener));
                }
                Kind::TooManyHashes { loc, len } => {
                    self.diags.push(Diagnostic::too_many_hashes(loc, len));
                    self.extend_para(n, end);
                }
                Kind::TableClose { loc } => {
                    self.flush();
                    self.diags.push(Diagnostic::stray_closer(loc, "|:"));
                }
            }
            n = next;
        }
        self.flush();
        self.flush_table();
        self.diagnose_dangling_attrs();
    }
}

pub(crate) fn parse_blocks(src: &str, toks: &[Token], diags: &mut Vec<Diagnostic>) -> Vec<Block> {
    let lines = split_lines(toks);
    let spans = pair_chunks(src, toks);
    let reach = reach(toks.len(), &lines, &spans);
    let mut parser = Blocks { src, toks, lines, spans, reach, frame: Frame::default(), diags };
    let hi = parser.lines.len();
    parser.parse_lines(0, hi);
    parser.frame.out
}
