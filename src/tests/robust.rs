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

fn check_diagnostic_spans(src: &str, renderer: &Renderer) {
    let (_, diags) = render_with_diagnostics(src);
    for diag in &diags {
        let start = diag.loc.start();
        let end = diag.loc.end();
        assert!(
            start <= end && end <= src.len(),
            "invalid diagnostic span {start}..{end} for source of length {}: {src:?}",
            src.len(),
        );
        assert!(
            src.is_char_boundary(start),
            "diagnostic start {start} is not a char boundary: {src:?}",
        );
        assert!(src.is_char_boundary(end), "diagnostic end {end} is not a char boundary: {src:?}");
        for sec in &diag.secondary {
            let (s, e) = (sec.loc.start(), sec.loc.end());
            assert!(s <= e && e <= src.len(), "invalid secondary span {s}..{e}: {src:?}");
            assert!(
                src.is_char_boundary(s) && src.is_char_boundary(e),
                "secondary span {s}..{e} is not on char boundaries: {src:?}",
            );
            assert!(
                e <= start || end <= s,
                "secondary {s}..{e} overlaps primary {start}..{end}: {src:?}"
            );
        }
    }
    assert!(
        diags.array_windows::<2>().all(|w| w[0].loc.start() <= w[1].loc.start()),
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
