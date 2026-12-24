use annotate_snippets::Renderer;

use crate::{
    Config, Severity,
    diag::{ALL, ConfigError, Diagnostic},
    parse_flags, render_with_diagnostics,
    report::render_report,
};

#[derive(Debug, PartialEq, Eq)]
struct D {
    code: &'static str,
    start: usize,
    end: usize,
}
macro_rules! d {
    ($m:expr, $s:expr, $e:expr) => {
        D { code: $m, start: $s, end: $e }
    };
}

fn diagnose(src: &str) -> Vec<Diagnostic> { render_with_diagnostics(src).1 }

#[test]
fn expected_diagnostics() {
    let cases: &[(&str, &[D])] = &[
        // unclosed-block
        ("```\na", &[d!("unclosed-block", 0, 3)]),
        ("a\n```\nb", &[d!("unclosed-block", 2, 5)]),
        ("%%%\nx", &[d!("unclosed-block", 0, 3)]),
        ("```\na\n```", &[]),
        ("%%%\nx\n%%%", &[]),
        // too-many-hashes
        ("####### h", &[d!("too-many-hashes", 0, 7)]),
        ("###### h", &[]),
        ("#######h", &[]),
        // unattached-attrs: no following block
        ("{#x}\n\na", &[d!("unattached-attrs", 0, 4)]),
        ("{#x}", &[d!("unattached-attrs", 0, 4)]),
        ("a\n{#x}", &[d!("unattached-attrs", 2, 6)]),
        ("{#x}\n{.y}\n\na", &[d!("unattached-attrs", 0, 9)]),
        // a comment-only line between attr-lines is transparent
        ("{#x}\n{.y}\n%% c\n\na", &[d!("unattached-attrs", 0, 9)]),
        ("{#x}\na", &[]),
        ("{#x}\n# h", &[]),
        ("{#x}\n---", &[]),
        ("{#x}\n```\na\n```", &[]),
        // unattached-attrs: bare paragraph
        ("{#x}\n<> a", &[d!("unattached-attrs", 0, 4)]),
        // skipped-heading-level
        ("# a\n### b", &[d!("skipped-heading-level", 4, 7)]),
        ("# a\n#### b", &[d!("skipped-heading-level", 4, 8)]),
        ("## a\n#### b", &[d!("skipped-heading-level", 5, 9)]),
        ("### a\n# b\n### c", &[d!("skipped-heading-level", 10, 13)]),
        ("## a\n### b", &[]),
        ("### a", &[]),
        ("#### a\n# b", &[]),
        ("# a\n## b\n### c", &[]),
        // bad-fence-info: unreadable
        ("```rust x\na\n```", &[d!("bad-fence-info", 8, 9)]),
        ("```{.a\na\n```", &[d!("bad-fence-info", 3, 6)]),
        ("``` {.a\na\n```", &[d!("bad-fence-info", 4, 7)]),
        // bad-fence-info: trailing text
        ("```rust{.a} junk\na\n```", &[d!("bad-fence-info", 12, 16)]),
        // attrs then a directive is just trailing text, not special-cased
        ("```rust{.a}{=math}\nx\n```", &[d!("bad-fence-info", 11, 18)]),
        // bad-fence-info: a language and a directive
        ("```rust {=math}\nx\n```", &[d!("bad-fence-info", 8, 15)]),
        ("```rust{=math}\nx\n```", &[d!("bad-fence-info", 7, 14)]),
        // fine
        ("```rust\n```", &[]),
        ("``` rust\n```", &[]),
        ("```rust {.a}\n```", &[]),
        ("```{=math}\n```", &[]),
        ("```rust,x\n```", &[]),
        ("```rust %% c\na\n```", &[]),
        // unattached-attrs: inline attributes without a valid preceding target
        ("a{.x}", &[d!("unattached-attrs", 1, 5)]),
        ("a {.x}", &[d!("unattached-attrs", 2, 6)]),
        ("a {k=v}", &[d!("unattached-attrs", 2, 7)]),
        ("{.x} a", &[d!("unattached-attrs", 0, 4)]),
        ("*a* {.x}", &[d!("unattached-attrs", 4, 8)]),
        // a node takes one group; the second is text
        ("*a*{.x}{.y}", &[d!("unattached-attrs", 7, 11)]),
        ("a\nb {.x}", &[d!("unattached-attrs", 4, 8)]),
        ("# a{.x}", &[d!("unattached-attrs", 3, 7)]),
        // the classic lost-attrs mistakes: marker without its space
        ("#{.c}h", &[d!("unattached-attrs", 1, 5)]),
        ("---{.c} x", &[d!("unattached-attrs", 3, 7)]),
        // inside a link's text
        ("[a {.x}](u)", &[d!("unattached-attrs", 3, 7)]),
        // fine
        ("*a*{.x}", &[]),
        ("`a`{.x}", &[]),
        ("[a]{.x}", &[]),
        ("[a](b){.x}", &[]),
        ("a {name}", &[]),
        ("a {flag}", &[]),
        ("a {}", &[]),
        ("`a {.x}`", &[]),
        ("#{.c} h", &[]),
        // nested-link (first primary is the outer opener)
        ("[a [b](c) d](e)", &[d!("nested-link", 0, 1)]),
        ("[[a](b)](c)", &[d!("nested-link", 0, 1)]),
        // only the first nested link is reported
        ("[a [b](c) [d](e) f](g)", &[d!("nested-link", 0, 1)]),
        // two levels of nesting: both outer openers are demoted
        ("[a [b [c](d) e](f) g](h)", &[d!("nested-link", 0, 1), d!("nested-link", 3, 4)]),
        // fine: the outer bracket was never going to be a link
        ("[a](b) [c](d)", &[]),
        ("[x [a](b) y]", &[]),
        ("[x [a](b) y] (z)", &[]),
        ("[a [b](c) d](e f)", &[]),
        ("[a [b](c) d](e", &[]),
        // fine: images are exempt in both directions, spans and code aren't
        // links
        ("![x [a](b)](c)", &[]),
        ("[![x [a](b)](c)](d)", &[]),
        ("[![a](b)](c)", &[]),
        ("[a [b]{.x} c](d)", &[]),
        ("[a `[b](c)` d](e)", &[]),
        // consecutive-quote-marker
        ("> a\n> b", &[d!("repeated-quote-marker", 4, 5)]),
        ("> a\nb\n> c", &[d!("repeated-quote-marker", 6, 7)]),
        ("> a\n\n> b", &[]),
        ("> a", &[]),
        // unclosed quotes (EOF closes them)
        (">:\na", &[d!("unclosed-block", 0, 2)]),
        ("a\n>:\nb", &[d!("unclosed-block", 2, 4)]),
        // a closer pairs with the innermost opener, so the outer one is
        // unclosed
        (">:\n>:\na\n:>", &[d!("unclosed-block", 0, 2)]),
        // stray closers
        (":>", &[d!("mismatched-closer", 0, 2)]),
        ("a\n:>", &[d!("mismatched-closer", 2, 4)]),
        (">:\na\n:>\n:>", &[d!("mismatched-closer", 8, 10)]),
        // fine
        (">:\na\n:>", &[]),
        (">:\n```\n:>\n```\n:>", &[]),
        (">:\n`a\n:>`\n:>", &[]),
        // attrs dangling inside a quote are diagnosed at the quote's end
        (">:\n{#x}\n:>", &[d!("unattached-attrs", 3, 7)]),
        // lists
        (">:\n####### x\n:>", &[d!("too-many-hashes", 3, 10)]),
        ("*:\na", &[d!("unclosed-block", 0, 2)]),
        ("#.:\na", &[d!("unclosed-block", 0, 3)]),
        (":*", &[d!("mismatched-closer", 0, 2)]),
        (":#.", &[d!("mismatched-closer", 0, 3)]),
        ("** a", &[d!("skipped-list-level", 0, 2)]),
        ("* a\n*** b", &[d!("skipped-list-level", 4, 7)]),
        ("* a\n\n** b", &[d!("skipped-list-level", 5, 7)]),
        ("* a\n** b", &[]),
        ("* a\n{.x}\n* b", &[]),
        ("*:\n{#x}\n:*", &[d!("unattached-attrs", 3, 7)]),
        ("* a\n*** b\n*** c", &[d!("skipped-list-level", 4, 7)]),
        // definition lists
        ("; a\n= b\n** c", &[]),
        (":;", &[d!("mismatched-closer", 0, 2)]),
        (":=", &[d!("mismatched-closer", 0, 2)]),
        ("=:\na", &[d!("unclosed-block", 0, 2)]),
        // tables
        ("|< |", &[d!("bad-table-span", 0, 2)]),
        ("|^ |", &[d!("bad-table-span", 0, 2)]),
        ("| a |< |\n|^ | b |", &[d!("bad-table-span", 0, 3)]),
        ("|<b |", &[d!("missing-table-cell-space", 0, 1)]),
        ("| b|", &[d!("missing-table-cell-space", 2, 3)]),
        ("|:\na\n:| x", &[d!("unclosed-table-row", 5, 7)]),
        ("| a | b |\n| c |", &[d!("uneven-table-row", 10, 11)]),
        (":|", &[d!("mismatched-closer", 0, 2)]),
        ("|:\na", &[d!("unclosed-block", 0, 2)]),
        ("| a |< |\n|^ |< |", &[]),
    ];
    for &(src, expected) in cases {
        let actual: Vec<_> = diagnose(src)
            .iter()
            .map(|d| d!(d.code, d.primary[0].loc.start(), d.primary[0].loc.end()))
            .collect();
        assert_eq!(actual.as_slice(), expected, "unexpected diagnostics for {src:?}");
    }
}

#[test]
fn secondary_spans() {
    #[allow(clippy::type_complexity, reason = "idc")]
    let cases: &[(&str, &str, &[(usize, usize)])] = &[
        ("# a\n### b", "skipped-heading-level", &[(0, 1)]),
        ("## a\n#### b", "skipped-heading-level", &[(0, 2)]),
        ("# a\n#### b", "skipped-heading-level", &[(0, 1)]),
        // compares against the previous heading, not the largest one
        ("### a\n# b\n### c", "skipped-heading-level", &[(6, 7)]),
        ("{#x}\n<> a", "unattached-attrs", &[(5, 7)]),
        ("```\na", "unclosed-block", &[]),
        ("```rust {=math}\nx\n```", "bad-fence-info", &[(3, 7)]),
        ("```rust{=math}\nx\n```", "bad-fence-info", &[(3, 7)]),
        ("```rust x\na\n```", "bad-fence-info", &[]),
        ("[a [b](c) d](e)", "nested-link", &[(3, 9)]),
        ("[[a](b)](c)", "nested-link", &[(1, 7)]),
        ("[a [b](c) [d](e) f](g)", "nested-link", &[(3, 9)]),
        ("[a [b [c](d) e](f) g](h)", "nested-link", &[(6, 12)]),
        ("> a\n> b", "repeated-quote-marker", &[(0, 1)]),
        (":>", "mismatched-closer", &[]),
        ("| td | td |\n|^ |< |", "bad-table-span", &[(15, 17)]),
    ];
    for &(src, code, expected) in cases {
        let diags = diagnose(src);
        let d = diags
            .iter()
            .find(|d| d.code == code)
            .unwrap_or_else(|| panic!("no {code} diagnostic for {src:?}"));
        let actual: Vec<_> = d.secondary.iter().map(|s| (s.loc.start(), s.loc.end())).collect();
        assert_eq!(actual, expected, "unexpected secondary spans for {src:?}");
    }
}

#[test]
fn primary_spans() {
    #![allow(clippy::type_complexity, reason = "")]
    let cases: &[(&str, &str, &[(usize, usize)])] = &[
        ("[a [b](c) d](e)", "nested-link", &[(0, 1), (11, 15)]),
        ("[[a](b)](c)", "nested-link", &[(0, 1), (7, 11)]),
        ("[a [b](c) [d](e) f](g)", "nested-link", &[(0, 1), (18, 22)]),
        ("[a [b [c](d) e](f) g](h)", "nested-link", &[(0, 1), (20, 24)]),
        ("| td | td |\n|^ |< |", "bad-table-span", &[(0, 4)]),
    ];
    for &(src, code, expected) in cases {
        let diags = diagnose(src);
        let d = diags
            .iter()
            .find(|d| d.code == code)
            .unwrap_or_else(|| panic!("no {code} diagnostic for {src:?}"));
        let actual: Vec<_> = d.primary.iter().map(|p| (p.loc.start(), p.loc.end())).collect();
        assert_eq!(actual, expected, "unexpected primary spans for {src:?}");
    }
}

#[test]
fn wording() {
    // (source, message, primary labels, secondary label)
    #[allow(clippy::type_complexity, reason = "test table")]
    let cases: &[(&str, &str, &[&str], Option<&str>)] = &[
        (
            "## a\n#### b",
            "heading level jumps from h2 to h4",
            &["skips h3"],
            Some("previous heading is h2"),
        ),
        (
            "# a\n#### b",
            "heading level jumps from h1 to h4",
            &["skips h2 to h3"],
            Some("previous heading is h1"),
        ),
        ("```\na", "unclosed code fence", &["opened here and never closed"], None),
        ("%%%\nx", "unclosed block comment", &["opened here and never closed"], None),
        ("####### h", "heading has 7 hashes", &["headings can have at most 6 hashes"], None),
        ("{#x}", "attributes not attached to anything", &["no block directly follows these"], None),
        (
            "{#x}\n<> a",
            "attributes not attached to anything",
            &["bare paragraphs don't accept attributes"],
            Some("this paragraph is bare"),
        ),
        (
            "```rust x\na\n```",
            "couldn't parse this fence's info",
            &["expected a language, attributes, or both"],
            None,
        ),
        (
            "```rust{.a} junk\na\n```",
            "fence has unexpected text after its attributes",
            &["this text is ignored"],
            None,
        ),
        (
            "```rust {=math}\nx\n```",
            "fence has both a language and a directive",
            &["these can't be combined"],
            Some("shorthand for {=code rust}"),
        ),
        (
            "a{.x}",
            "attributes not attached to anything",
            &["not directly after styled text, code, a link, an image, or a span"],
            None,
        ),
        (
            "[a [b](c) d](e)",
            "link contains another link",
            &["this link is left as plain text"],
            Some("this link is kept instead"),
        ),
        (
            "> a\n> b",
            "repeated quote marker",
            &["unnecessary: quote lines continue on their own"],
            Some("quote starts here"),
        ),
        (":>", "closer without an opener", &["no matching >: is open"], None),
        (">:\na", "unclosed quote", &["opened here and never closed"], None),
        (":*", "closer without an opener", &["no matching *: is open"], None),
        ("*:\na", "unclosed list item", &["opened here and never closed"], None),
        ("** a", "list starts at depth 2", &[], None),
        (":=", "closer without an opener", &["no matching =: is open"], None),
    ];
    for &(src, message, labels, secondary) in cases {
        let diags = diagnose(src);
        assert_eq!(diags.len(), 1, "{src:?}");
        assert_eq!(diags[0].message, message, "{src:?}");
        let actual_labels: Vec<_> =
            diags[0].primary.iter().filter_map(|p| p.label.as_deref()).collect();
        assert_eq!(actual_labels, labels, "{src:?}");
        assert_eq!(diags[0].secondary.first().map(|s| s.label.as_str()), secondary, "{src:?}");
    }
}

#[test]
fn config_set() {
    let mut config = Config::default();
    assert_eq!(
        config.set("too-many-hashes", Severity::Allow),
        Err(ConfigError::NotAllowable { code: "too-many-hashes" })
    );
    assert!(matches!(
        config.set("nope", Severity::Warn),
        Err(ConfigError::UnknownCode { ref given, .. }) if given == "nope"
    ));
    assert_eq!(config.set("skipped-heading-level", Severity::Allow), Ok(()));
    assert_eq!(config.set("too-many-hashes", Severity::Deny), Ok(()));
    assert_eq!(
        config.set("unattached-attrs", Severity::Allow),
        Err(ConfigError::NotAllowable { code: "unattached-attrs" })
    );
}

#[test]
fn config_severity() {
    let heading_diags = diagnose("# a\n### b");
    let hashes_diags = diagnose("####### h");
    let attrs_diags = diagnose("{#x}");
    let (heading, hashes, attrs) = (&heading_diags[0], &hashes_diags[0], &attrs_diags[0]);
    let mut config = Config::default();
    assert_eq!(config.severity(heading), Severity::Warn);
    assert!(!config.any_denied(&heading_diags));
    config.set("skipped-heading-level", Severity::Allow).unwrap();
    assert_eq!(config.severity(heading), Severity::Allow);
    assert_eq!(config.severity(hashes), Severity::Warn);
    assert!(config.set("too-many-hashes", Severity::Allow).is_err());
    assert_eq!(config.severity(hashes), Severity::Warn);
    config.set("too-many-hashes", Severity::Deny).unwrap();
    assert!(config.any_denied(&hashes_diags));
    assert!(!config.any_denied(&heading_diags));
    assert_eq!(config.severity(attrs), Severity::Warn);
    assert!(config.set("unattached-attrs", Severity::Allow).is_err());
    assert_eq!(config.severity(attrs), Severity::Warn);
}

fn report(src: &str, config: &Config) -> String {
    render_report(src, "<test>", &diagnose(src), config, &Renderer::plain())
}

#[test]
fn report_output() {
    let src = "## a\n#### b";
    let out = report(src, &Config::default());
    for want in [
        "warning[skipped-heading-level]",
        "heading level jumps from h2 to h4",
        "skips h3",
        "previous heading is h2",
    ] {
        assert!(out.contains(want), "missing {want:?} in:\n{out}");
    }
    let mut deny = Config::default();
    deny.set("skipped-heading-level", Severity::Deny).unwrap();
    assert!(report(src, &deny).contains("error[skipped-heading-level]"));
    let mut allow = Config::default();
    allow.set("skipped-heading-level", Severity::Allow).unwrap();
    assert_eq!(report(src, &allow).trim(), "");
    let fence = report("```\na", &Config::default());
    assert!(fence.contains("warning[unclosed-block]"), "{fence}");
    assert!(fence.contains("unclosed code fence"), "{fence}");
}

#[test]
fn report_has_one_header_per_diagnostic() {
    let out = report("####### a\n\n####### b", &Config::default());
    assert_eq!(out.matches("warning[too-many-hashes]").count(), 2, "{out}");
}

#[test]
fn diagnostic_registry() {
    let mut names = std::collections::HashSet::new();
    for code in ALL {
        assert!(names.insert(code.name), "duplicate diagnostic code: {}", code.name);
        assert!(
            code.name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'),
            "diagnostic code is not kebab-case: {}",
            code.name
        );
    }
}

#[test]
fn fence_info_recovery() {
    // only the problem part is dropped; everything readable still applies
    let cases = [
        ("```rust x\na\n```", "<pre><code class=\"language-rust\">a\n</code></pre>\n"),
        (
            "```rust{.a} junk\na\n```",
            "<pre class=\"a\"><code class=\"language-rust\">a\n</code></pre>\n",
        ),
        ("```rust {=math}\na\n```", "<pre><code class=\"language-rust\">a\n</code></pre>\n"),
        ("```{.a\na\n```", "<pre><code>a\n</code></pre>\n"),
    ];
    for (src, want) in cases {
        assert_eq!(render_with_diagnostics(src).0, want, "input {src:?}");
    }
}

#[test]
fn report_fence_lang_and_directive() {
    let out = report("```rust {=math}\nx\n```", &Config::default());
    for want in [
        "warning[bad-fence-info]",
        "fence has both a language and a directive",
        "shorthand for {=code rust}",
    ] {
        assert!(out.contains(want), "missing {want:?} in:\n{out}");
    }
}
#[test]
fn report_nested_link() {
    let out = report("[a [b](c) d](e)", &Config::default());
    for want in [
        "warning[nested-link]",
        "link contains another link",
        "this link is left as plain text",
        "this link is kept instead",
    ] {
        assert!(out.contains(want), "missing {want:?} in:\n{out}");
    }
}

fn flags(args: &[&str]) -> Result<Config, String> {
    parse_flags(args.iter().map(ToString::to_string))
}

#[test]
fn flag_parsing() {
    assert!(flags(&[]).is_ok());
    assert!(flags(&["-A", "skipped-heading-level"]).is_ok());
    // later flags win
    let config = flags(&["-D", "too-many-hashes", "-W", "too-many-hashes"]).ok().unwrap();
    let diags = diagnose("####### h");
    assert_eq!(config.severity(&diags[0]), Severity::Warn);
    let config = flags(&["-W", "too-many-hashes", "-D", "too-many-hashes"]).ok().unwrap();
    assert_eq!(config.severity(&diags[0]), Severity::Deny);
    // (args, text the error must mention)
    let errors: &[(&[&str], &str)] = &[
        (&["-A", "too-many-hashes"], "too-many-hashes"),
        (&["-A", "unattached-attrs"], "unattached-attrs"),
        (&["-A", "nope"], "nope"),
        (&["-X", "a"], "-X"),
        (&["-A"], "-A"),
        (&["-A", "-D"], "-A"),
    ];
    for &(args, needle) in errors {
        let err = flags(args).err().unwrap_or_else(|| panic!("expected an error for {args:?}"));
        assert!(err.contains(needle), "error {err:?} should mention {needle:?}");
    }
}
