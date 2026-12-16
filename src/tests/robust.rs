use std::panic::catch_unwind;

use crate::{render, tests::walk};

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
fn no_panics_on_any_prefix_or_suffix() {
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
