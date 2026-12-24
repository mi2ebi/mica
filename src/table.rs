use std::collections::BTreeMap;

use crate::{
    Diagnostic,
    ast::{Attrs, Block, Cell, Row},
    chars::{is_sp, trim_sp, trim_sp_end},
    inline::{code::CodeSpan, resolve::attrs_at},
    lines::Line,
    loc::Loc,
    token::{
        Token,
        TokenKind::{Escape, FenceClose, Indent, Raw},
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Left,
    Up,
    Cell { header: bool, attrs: Attrs, content: Content },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Content {
    Inline(Loc),
    Opening,
    Blocks(Vec<Block>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CellPart {
    pub(crate) slot: Slot,
    pub(crate) marker: Loc,
    pub(crate) extent: Loc,
    pub(crate) unspaced: [Option<Loc>; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RowParts {
    pub(crate) cells: Vec<CellPart>,
    pub(crate) attrs: Attrs,
}

struct Opener {
    unspaced: bool,
    slot: Slot,
    content_start: usize,
}

fn parse_opener(
    src: &str,
    toks: &[Token],
    spans: &[CodeSpan],
    start: usize,
    end: usize,
) -> Option<Opener> {
    fn prefix(
        src: &str,
        toks: &[Token],
        spans: &[CodeSpan],
        start: usize,
        end: usize,
    ) -> Option<(bool, Attrs, usize, bool)> {
        let bytes = src.as_bytes();
        let mut pos = start + 1;
        let header = bytes.get(pos) == Some(&b'*');
        pos += usize::from(header);
        let block = bytes.get(pos) == Some(&b':');
        pos += usize::from(block);
        let attrs = if bytes.get(pos) == Some(&b'{') {
            let (attrs, after) = attrs_at(src, toks, spans, pos)?;
            if after > end {
                return None;
            }
            pos = after;
            attrs
        } else {
            Attrs::default()
        };
        Some((header, attrs, pos, block && pos == end))
    }

    let bytes = src.as_bytes();
    if bytes.get(start) != Some(&b'|') {
        return None;
    }
    let content = start + 1;
    if matches!(bytes.get(content + 1), None | Some(b' ' | b'\t' | b'|')) {
        let slot = match bytes.get(content) {
            Some(b'<') => Some(Slot::Left),
            Some(b'^') => Some(Slot::Up),
            _ => None,
        };
        if let Some(slot) = slot {
            return Some(Opener { slot, content_start: content + 1, unspaced: false });
        }
    }
    let parsed = prefix(src, toks, spans, start, end)
        .filter(|&(_, _, pos, block)| block || matches!(bytes.get(pos), Some(b' ' | b'\t')));
    let unspaced = parsed.is_none();
    let (header, attrs, pos, block) =
        parsed.unwrap_or_else(|| (false, Attrs::default(), content, false));
    let kind = if block { Content::Opening } else { Content::Inline(Loc::new(pos, pos)) };
    Some(Opener { slot: Slot::Cell { header, attrs, content: kind }, content_start: pos, unspaced })
}

fn row_pipes(
    src: &str,
    toks: &[Token],
    line: Line,
    spans: &[CodeSpan],
    start: usize,
    end: usize,
) -> Vec<usize> {
    let bytes = src.as_bytes();
    let mut pipes = vec![];
    let mut i = start;
    let mut t = line.toks.start;
    let mut s = spans.partition_point(|span| toks[span.close].loc.end <= start);
    while i < end {
        while t < line.toks.end && toks[t].loc.end <= i {
            t += 1;
        }
        if let Some(span) = spans.get(s) {
            let span_start = toks[span.open].loc.start;
            let span_end = toks[span.close].loc.end;
            if span_start <= i && i < span_end {
                i = span_end.min(end);
                s += 1;
                continue;
            }
        }
        if t < line.toks.end
            && toks[t].kind == Escape
            && toks[t].loc.start <= i
            && i < toks[t].loc.end
        {
            i = toks[t].loc.end.min(end);
            t += 1;
            continue;
        }
        if bytes[i] == b'|' {
            pipes.push(i);
        }
        i += src[i ..].chars().next().unwrap().len_utf8();
    }
    pipes
}

fn final_pipe(
    src: &str,
    toks: &[Token],
    spans: &[CodeSpan],
    pipes: &[usize],
    start: usize,
    end: usize,
) -> Option<(usize, Attrs, bool)> {
    let bytes = src.as_bytes();
    pipes.iter().rev().find_map(|&pipe| {
        let after = pipe + 1;
        if bytes.get(after) == Some(&b'{')
            && let Some((attrs, attr_end)) = attrs_at(src, toks, spans, after)
            && trim_sp(&src[attr_end .. end]).is_empty()
        {
            return Some((pipe, attrs, false));
        }
        if trim_sp(&src[after .. end]).is_empty() {
            return Some((pipe, Attrs::default(), false));
        }
        if let Some(opener) = parse_opener(src, toks, spans, pipe, end)
            && matches!(opener.slot, Slot::Cell { content: Content::Opening, .. })
            && (pipe == start || is_sp(src[.. pipe].chars().next_back().unwrap()))
        {
            return Some((pipe, Attrs::default(), true));
        }
        None
    })
}

pub(crate) fn split_row(
    src: &str,
    toks: &[Token],
    line: Line,
    spans: &[CodeSpan],
) -> Option<RowParts> {
    let first = line.slice(toks).iter().find(|t| t.kind != Indent)?;
    let parts = split_row_from(src, toks, line, spans, first.loc.start)?;
    (!parts.cells.is_empty()).then_some(parts)
}

pub(crate) fn split_row_from(
    src: &str,
    toks: &[Token],
    line: Line,
    spans: &[CodeSpan],
    start: usize,
) -> Option<RowParts> {
    let line_toks = line.slice(toks);
    if line_toks.iter().any(|t| matches!(t.kind, Raw | FenceClose)) {
        return None;
    }
    let end = line_toks.last()?.loc.end;
    let pipes = row_pipes(src, toks, line, spans, start, end);
    if pipes.first() != Some(&start) {
        return None;
    }
    let (final_pipe, attrs, block_final) = final_pipe(src, toks, spans, &pipes, start, end)?;
    if final_pipe == start && !block_final {
        return Some(RowParts { cells: vec![], attrs });
    }
    let mut cells = vec![];
    let mut pipe_index = 0;
    loop {
        let pipe = pipes[pipe_index];
        if pipe == final_pipe && !block_final {
            break;
        }
        let mut opener = parse_opener(src, toks, spans, pipe, end)?;
        let next = pipes[pipe_index + 1 ..]
            .iter()
            .position(|&candidate| {
                (candidate < final_pipe || (block_final && candidate == final_pipe))
                    && candidate >= opener.content_start
                    && is_sp(src[.. candidate].chars().next_back().unwrap())
            })
            .map(|offset| pipe_index + 1 + offset);
        let content_end = next.map_or(final_pipe, |index| pipes[index]);
        let extent_end =
            (pipe + trim_sp_end(&src[pipe .. content_end]).len()).max(opener.content_start);
        let mut unspaced = [opener.unspaced.then(|| Loc::new(pipe, pipe + 1)), None];
        if let Slot::Cell { content: Content::Inline(loc), .. } = &mut opener.slot {
            *loc = Loc::new(opener.content_start.min(content_end), content_end);
            if next.is_none()
                && !src[.. content_end].ends_with(is_sp)
                && content_end > opener.content_start
            {
                let last = src[.. content_end].chars().next_back().unwrap();
                unspaced[1] = Some(Loc::new(content_end - last.len_utf8(), content_end));
            }
        }
        cells.push(CellPart {
            slot: opener.slot,
            marker: Loc::new(pipe, opener.content_start),
            extent: Loc::new(pipe, extent_end),
            unspaced,
        });
        if pipe == final_pipe {
            break;
        }
        let Some(next) = next else {
            break;
        };
        pipe_index = next;
    }
    Some(RowParts { cells, attrs })
}

#[derive(Clone, Debug)]
struct CellData {
    header: bool,
    attrs: Attrs,
    kids: Vec<Block>,
    colspan: usize,
    rowspan: usize,
    marker: Loc,
}

impl CellData {
    fn new(header: bool, attrs: Attrs, content: Content, marker: Loc) -> Self {
        let kids = match content {
            Content::Blocks(kids) => kids,
            Content::Inline(_) | Content::Opening => vec![],
        };

        Self { header, attrs, kids, colspan: 1, rowspan: 1, marker }
    }

    fn empty(marker: Loc) -> Self {
        Self::new(false, Attrs::default(), Content::Blocks(vec![]), marker)
    }

    fn into_cell(self) -> Cell {
        Cell {
            header: self.header,
            kids: self.kids,
            attrs: self.attrs,
            colspan: self.colspan,
            rowspan: self.rowspan,
        }
    }
}

type Coord = (usize, usize);

fn owners(
    rows: Vec<RowParts>,
    diags: &mut Vec<Diagnostic>,
) -> (Vec<Vec<Option<CellData>>>, Vec<Vec<Coord>>, Vec<Attrs>) /* aeful */ {
    let mut grid = Vec::with_capacity(rows.len());
    let mut owners: Vec<Vec<(usize, usize)>> = Vec::with_capacity(rows.len());
    let mut attrs = Vec::with_capacity(rows.len());
    for (r, row) in rows.into_iter().enumerate() {
        let mut cells = Vec::with_capacity(row.cells.len());
        let mut row_owners = Vec::with_capacity(row.cells.len());
        for (c, part) in row.cells.into_iter().enumerate() {
            match part.slot {
                Slot::Cell { header, attrs, content } => {
                    cells.push(Some(CellData::new(header, attrs, content, part.marker)));
                    row_owners.push((r, c));
                }
                Slot::Left if c > 0 => {
                    cells.push(None);
                    row_owners.push(row_owners[c - 1]);
                }
                Slot::Up if r > 0 && c < owners[r - 1].len() => {
                    cells.push(None);
                    row_owners.push(owners[r - 1][c]);
                }
                Slot::Left => {
                    diags.push(Diagnostic::span_in_first(part.marker, "<"));
                    cells.push(Some(CellData::empty(part.marker)));
                    row_owners.push((r, c));
                }
                Slot::Up => {
                    diags.push(Diagnostic::span_in_first(part.marker, "^"));
                    cells.push(Some(CellData::empty(part.marker)));
                    row_owners.push((r, c));
                }
            }
        }
        grid.push(cells);
        owners.push(row_owners);
        attrs.push(row.attrs);
    }
    (grid, owners, attrs)
}

fn apply_spans(
    extents: &[Vec<Loc>],
    grid: &mut [Vec<Option<CellData>>],
    owners: &mut [Vec<Coord>],
    diags: &mut Vec<Diagnostic>,
) {
    let mut groups: BTreeMap<Coord, Vec<Coord>> = BTreeMap::new();
    for (r, row) in owners.iter().enumerate() {
        for (c, &owner) in row.iter().enumerate() {
            groups.entry(owner).or_default().push((r, c));
        }
    }
    for (&origin, positions) in &groups {
        let width =
            owners[origin.0][origin.1 ..].iter().take_while(|&&owner| owner == origin).count();
        let height =
            owners[origin.0 ..].iter().take_while(|row| row.get(origin.1) == Some(&origin)).count();
        let row_end = origin.0 + height;
        let col_end = origin.1 + width;
        let rectangular = positions.iter().all(|&(r, c)| {
            (origin.0 .. row_end).contains(&r) && (origin.1 .. col_end).contains(&c)
        }) && (origin.0 .. row_end)
            .all(|r| (origin.1 .. col_end).all(|c| owners[r].get(c) == Some(&origin)));
        if rectangular {
            let cell = grid[origin.0][origin.1].as_mut().unwrap();
            cell.colspan = width;
            cell.rowspan = height;
        } else {
            let origin_loc = extents[origin.0][origin.1];
            let stray = positions
                .iter()
                .copied()
                .find(|&(r, c)| {
                    !(origin.0 .. row_end).contains(&r) || !(origin.1 .. col_end).contains(&c)
                })
                .or_else(|| {
                    (origin.0 .. row_end).find_map(|r| {
                        (origin.1 .. col_end).find_map(|c| {
                            owners[r].get(c).filter(|&&owner| owner != origin).map(|_| (r, c))
                        })
                    })
                });
            let stray_loc = stray.map_or(origin_loc, |(r, c)| extents[r][c]);
            diags.push(Diagnostic::nonrectangular_cell_spen(origin_loc, stray_loc));
            for &(r, c) in positions {
                if (r, c) != origin {
                    grid[r][c] = Some(CellData::empty(stray_loc));
                    owners[r][c] = (r, c);
                }
            }
        }
    }
}

fn head_len(grid: &[Vec<Option<CellData>>], owners: &[Vec<Coord>]) -> usize {
    let mut head_len = 0;
    let mut reached = 0;
    for (r, row) in owners.iter().enumerate() {
        let headers = !row.is_empty()
            && row.iter().all(|&(owner_r, owner_c)| {
                grid[owner_r][owner_c].as_ref().is_some_and(|cell| cell.header)
            });
        if !headers && r >= reached {
            break;
        }
        head_len = r + 1;
        reached = reached.max(
            grid[r]
                .iter()
                .filter_map(|cell| cell.as_ref().map(|cell| r + cell.rowspan))
                .max()
                .unwrap_or(head_len)
                .min(grid.len()),
        );
    }
    head_len
}

pub(crate) fn resolve(rows: Vec<RowParts>, diags: &mut Vec<Diagnostic>) -> (Vec<Row>, Vec<Row>) {
    let width = rows.first().map_or(0, |row| row.cells.len());
    for row in rows.iter().skip(1) {
        if row.cells.len() != width
            && let Some(cell) = row.cells.first()
        {
            diags.push(Diagnostic::uneven_table_row(cell.marker, width, row.cells.len()));
        }
    }
    let extents: Vec<Vec<Loc>> =
        rows.iter().map(|row| row.cells.iter().map(|cell| cell.extent).collect()).collect();
    let (mut grid, mut owners, attrs) = owners(rows, diags);
    apply_spans(&extents, &mut grid, &mut owners, diags);
    let head_len = head_len(&grid, &owners);
    let mut resolved = grid
        .into_iter()
        .zip(attrs)
        .map(|(cells, attrs)| Row {
            cells: cells.into_iter().flatten().map(CellData::into_cell).collect(),
            attrs,
        })
        .collect::<Vec<_>>();
    let body = resolved.split_off(head_len);
    (resolved, body)
}
