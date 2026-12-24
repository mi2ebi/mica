use std::panic::catch_unwind;

use annotate_snippets::{Renderer, renderer::DecorStyle};

use crate::{Config, render, render_with_diagnostics, report::render_report, tests::walk};

const SOURCES: &[&str] = &[
    "# h",
    "#{.c} h",
    "{#x}\n# h",
    "---{.c}",
    "<> a",
    "`a\n# b`",
    "``a`b``",
    "*a **b** c*",
    "^^a^b^^^",
    ";;a;;",
    "[a](<b c>){.x}",
    "![alt](src)",
    "[a [b](c) d](e)",
    "a\\ %% x\nb",
    "%% `a\nb`",
    "{title='50%%'}\na",
    "%%%\nx\n%%%",
    "```rust{#x}\na\n```",
    "````\n```\n````",
    "  ```\n  a\n  ```",
    "a`\n```\nx\n```\nb`",
    "  # h\n\t---\n  <> a",
    "a\u{a0}b\u{3000}\n\u{a0}",
    "語 *a* 語\n\n# 語",
    "a\r\nb\r\n\r\n```\r\nx\r\n```",
    "\\\r\n",
    "\r",
    "```rust x",
    "```rust x\na\n```",
    "```{.a",
    "```rust{.a} z",
    "```rust{.a}{=math}",
    "```rust {=math}\nx\n```",
    "```rust{=math}",
    "```\u{a0}x\n```",
    "``` \u{a0}\n```",
    "a{.x}",
    "a {k=v}\nb {.y}",
    "*a*{.x}{.y}",
    "[a {.x}](u)",
    "#{.c}h",
    "{.x} a",
    "[a [b](c) d](e)",
    "[[a](b)](c)",
    "[a [b [c](d) e](f) g](h)",
    "![x [a](b)](c)",
    "[a [b](c) d](e",
    "[\u{a0}[a](b)](c)",
    ">:",
    ":>",
    "> a\n> b",
    ">:\n>:\na\n:>",
    ">:{.x}\na\n:>",
    ">:\n```\n:>",
    "{#x}\n>:\n{.y}\n:>",
    ">{.x",
    "> *a\n> b*",
    ">\u{a0}a",
    "  >:\n  a\n  :>",
    "[![x [a](b)](c)](d)",
    "* a\n** b\n##. c",
    "*{.x} a\n{.y}\n* b",
    "#.:{.x}\na\n:#.",
    "*:\n>:\n:*\n:>",
    "*:\n```\n:*",
    ":**",
    ":#",
    "; a\n= b\n** c",
    ";{.x} a\n=:{.y}\nb\n:=",
    "=:\n;:\n:=\n:;",
    ":=",
    "+ c\n|* a |<b |{.x}",
    "| a |< |\n|^ |< |",
    "|:{.x}\n| a |\n:| b |:\n:|",
    "|*:\n```\n:|",
    "| `a\n|` |",
    "|語 | é|",
];

fn survives(s: &str) -> bool { catch_unwind(|| drop(render(s))).is_ok() }

fn check(src: &str, failures: &mut Vec<String>) {
    let bounds: Vec<usize> = src.char_indices().map(|(i, _)| i).chain([src.len()]).collect();
    for i in bounds {
        for piece in [&src[.. i], &src[i ..]] {
            if !survives(piece) {
                failures.push(format!("{piece:?}"));
            }
        }
    }
}

#[test]
fn no_panics_on_prefix_or_suffix() {
    let mut failures = vec![];
    for src in SOURCES {
        check(src, &mut failures);
    }
    for case in walk() {
        check(&case.input, &mut failures);
    }
    failures.sort();
    failures.dedup();
    assert!(failures.is_empty(), "render panicked on:\n{}", failures.join("\n"));
}

fn check_span(src: &str, start: usize, end: usize, kind: &str) {
    assert!(
        start <= end && end <= src.len(),
        "invalid {kind} span {start}..{end} for source of length {}: {src:?}",
        src.len(),
    );
    assert!(src.is_char_boundary(start), "{kind} start {start} is not a char boundary: {src:?}");
    assert!(src.is_char_boundary(end), "{kind} end {end} is not a char boundary: {src:?}");
}

fn overlaps(a: (usize, usize), b: (usize, usize)) -> bool { a.0 < b.1 && b.0 < a.1 }

fn check_diagnostic_spans(src: &str, renderer: &Renderer) {
    let (_, diags) = render_with_diagnostics(src);
    for diag in &diags {
        let primary: Vec<_> = diag.primary.iter().map(|p| (p.loc.start(), p.loc.end())).collect();
        assert!(!primary.is_empty(), "diagnostic has no primary spans: {diag:?}");

        for &(start, end) in &primary {
            check_span(src, start, end, "primary");
        }
        for sec in &diag.secondary {
            let span = (sec.loc.start(), sec.loc.end());
            check_span(src, span.0, span.1, "secondary");
            assert!(
                primary.iter().all(|&p| !overlaps(span, p)),
                "secondary {}..{} overlaps a primary span: {src:?}",
                span.0,
                span.1,
            );
        }
    }
    assert!(
        diags.array_windows::<2>().all(|w| {
            w[0].primary.iter().map(|p| p.loc.start()).min().unwrap_or(usize::MAX)
                <= w[1].primary.iter().map(|p| p.loc.start()).min().unwrap_or(usize::MAX)
        }),
        "diagnostics are not sorted by source position: {src:?}",
    );
    render_report(src, "<test>", &diags, &Config::default(), renderer);
}

#[test]
fn diagnostic_spans_ok() {
    let renderer = Renderer::styled().decor_style(DecorStyle::Unicode);
    for src in SOURCES {
        check_diagnostic_spans(src, &renderer);
    }
    for case in walk() {
        check_diagnostic_spans(&case.input, &renderer);
    }
}
