use crate::{
    Diagnostic,
    ast::{Attrs, Inline},
    delims::{style_for, style_lengths},
    inline::pending::{DelimRun, Pending, settle},
};

fn can_pair(src: &str, open: &DelimRun, close: &DelimRun) -> bool {
    let both = |r: &DelimRun| r.flank.opens && r.flank.closes;
    if (both(open) || both(close))
        && (open.orig_len + close.orig_len) % 3 == 0
        && !(open.orig_len % 3 == 0 && close.orig_len % 3 == 0)
    {
        return false;
    }
    open.ch == close.ch
        && open.flank.opens
        && close.flank.closes
        && (!open.flank.mid_word
            || !src[open.loc.end .. close.loc.start].chars().any(char::is_whitespace))
}

fn pair_size(open: &DelimRun, close: &DelimRun) -> usize {
    let m = open.len.min(close.len);
    let s = style_lengths(open.ch);
    if s.contains(&1) && s.contains(&2) && m % 2 == 1 && m >= 3 {
        1
    } else {
        s.iter().copied().filter(|&x| x <= m).max().unwrap_or(0)
    }
}

pub(crate) fn process_runs(
    src: &str,
    mut items: Vec<Pending>,
    diags: &mut Vec<Diagnostic>,
) -> Vec<Inline> {
    let mut i = 0;
    while i < items.len() {
        let close = match &items[i] {
            Pending::Delims(run) if run.flank.closes => *run,
            _ => {
                i += 1;
                continue;
            }
        };
        let pair = (0 .. i).rev().find_map(|j| match &items[j] {
            Pending::Delims(open) if can_pair(src, open, &close) => Some((j, *open)),
            _ => None,
        });
        let Some((j, open)) = pair else {
            i += 1;
            continue;
        };
        let n = pair_size(&open, &close);
        if n == 0 {
            i += 1;
            continue;
        }
        let Some(style) = style_for(open.ch, n) else {
            i += 1;
            continue;
        };
        let kids = settle(items.drain(j + 1 .. i).collect(), diags);
        items.insert(j + 1, Pending::Node(Inline::Styled { style, kids, attrs: Attrs::default() }));
        let close_index = j + 2;
        if let Pending::Delims(run) = &mut items[j] {
            run.len -= n;
        }
        if let Pending::Delims(run) = &mut items[close_index] {
            run.len -= n;
        }
        let open_empty = matches!(&items[j], Pending::Delims(run) if run.len == 0);
        let close_empty = matches!(&items[close_index], Pending::Delims(run) if run.len == 0);
        if close_empty {
            items.remove(close_index);
        }
        if open_empty {
            items.remove(j);
        }
        let node_index = if open_empty { j } else { j + 1 };
        i = node_index + 1;
    }
    settle(items, diags)
}
