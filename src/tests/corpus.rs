use std::{env, fs};

use crate::{render, tests::walk};

#[test]
fn go() {
    let bless = env::var("BLESS").as_deref() == Ok("1");
    #[allow(clippy::type_complexity, reason = "pair of extension and handler")]
    let views: &[(&str, fn(&str) -> String)] = &[("html", render)];
    let mut failures = vec![];
    for case in walk() {
        for (view, f) in views {
            let actual = f(&case.input);
            let path = case.sibling(view);
            if bless {
                fs::write(&path, &actual)
                    .unwrap_or_else(|e| panic!("failed to write .{view}: {e}"));
            } else {
                match fs::read_to_string(&path) {
                    Ok(expected) if actual != expected => {
                        failures.push(format!(
                            "\x1b[1;91m=== {} ({view}) \
                             ===\nexpected:\n\x1b[m{expected}\n\x1b[1;91mactual:\n\x1b[m{actual}",
                            case.name()
                        ));
                    }
                    Err(e) => {
                        failures.push(format!(
                            "\x1b[1;91m=== {} ({view}) ===\nmissing or unreadable .{view} (run \
                             with BLESS=1 to generate):\x1b[m {e}",
                            case.name(),
                        ));
                    }
                    Ok(_) => {}
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} corpus tests failed:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
