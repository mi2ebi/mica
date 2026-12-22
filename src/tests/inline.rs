use crate::{
    ast::{
        Attrs,
        Inline::{self, *},
        Style::{self, *},
    },
    inline::{
        code::{code_content, pair_code_spans},
        resolve::resolve_leaf,
    },
    lexer::lex,
    syntax::parse_dest,
};

fn t(s: &str) -> Inline { Text(s.into()) }
fn styled(style: Style, kids: Vec<Inline>) -> Inline {
    Inline::Styled { style, kids, attrs: Attrs::default() }
}
fn code(s: &str) -> Inline { Inline::Code { text: s.into(), attrs: Attrs::default() } }
fn link(href: &str, kids: Vec<Inline>) -> Inline {
    Inline::Link { href: href.into(), kids, attrs: Attrs::default() }
}
fn cls(c: &str) -> Attrs { Attrs { classes: vec![c.into()], ..Attrs::default() } }
fn kv(key: &str, value: Option<&str>) -> Attrs {
    Attrs { rest: vec![(key.into(), value.map(Into::into))], ..Attrs::default() }
}
fn span(kids: Vec<Inline>) -> Inline { Inline::Span { kids, attrs: Attrs::default() } }
fn at(node: Inline, attrs: Attrs) -> Inline {
    let mut node = node;
    assert!(node.attach(attrs), "cannot attach attributes to this Inline variant");
    node
}

fn span_contents(src: &str) -> Vec<String> {
    let lexed = lex(src);
    pair_code_spans(&lexed).iter().map(|c| code_content(src, &lexed, *c)).collect()
}
fn resolve(src: &str) -> Vec<Inline> { resolve_leaf(src, &lex(src), &mut vec![]) }

#[test]
fn code_spans() {
    let cases: &[(&str, &[&str])] = &[
        ("`a`", &["a"]),
        ("``a`b``", &["a`b"]),
        ("`` `x` ``", &["`x`"]),
        ("`` ` ``", &["`"]),
        ("`a", &[]),
        ("`a``b`", &["a``b"]),
        ("` `", &[" "]),
        ("`\\`", &["\\"]),
        ("\\`a`", &[]),
        ("\\``a`", &["a"]),
        ("`a\nb`", &["a b"]),
        ("`a\r\nb`", &["a b"]),
        ("` \u{a0} `", &["\u{a0}"]),
    ];
    for (src, want) in cases {
        assert_eq!(span_contents(src), *want, "input {src:?}");
    }
}
#[test]
fn resolving() {
    let cases = [
        ("`a`", vec![code("a")]),
        ("a\\*b", vec![Text("a*b".into())]),
        ("a\\\nb", vec![Text("a".into()), HardBreak, Text("b".into())]),
        ("a\nb", vec![Text("a".into()), SoftBreak, Text("b".into())]),
    ];
    for (src, want) in cases {
        assert_eq!(resolve(src), want, "input {src:?}");
    }
}

#[test]
fn emphasis() {
    let cases = [
        ("*a*", vec![styled(B, vec![t("a")])]),
        ("**a**", vec![styled(Strong, vec![t("a")])]),
        ("_a_", vec![styled(I, vec![t("a")])]),
        ("__a__", vec![styled(Em, vec![t("a")])]),
        ("snake_case_name", vec![t("snake_case_name")]),
        ("a*b*c", vec![t("a"), styled(B, vec![t("b")]), t("c")]),
        ("2*3 + 4*5", vec![t("2*3 + 4*5")]),
        ("*a **b** c*", vec![styled(B, vec![t("a "), styled(Strong, vec![t("b")]), t(" c")])]),
        ("*a", vec![t("*a")]),
        ("_*a b*_", vec![styled(I, vec![styled(B, vec![t("a b")])])]),
        ("***x***", vec![styled(Strong, vec![styled(B, vec![t("x")])])]),
        ("**a*", vec![t("*"), styled(B, vec![t("a")])]),
        ("*a `*` b*", vec![styled(B, vec![t("a "), code("*"), t(" b")])]),
        ("\\*a*", vec![t("*a*")]),
        ("H~2~O", vec![t("H"), styled(Sub, vec![t("2")]), t("O")]),
        ("x^2^", vec![t("x"), styled(Sup, vec![t("2")])]),
        ("^^a^^", vec![styled(Ins, vec![t("a")])]),
        ("~~a~~", vec![styled(Del, vec![t("a")])]),
        ("col~~o~~r", vec![t("col"), styled(Del, vec![t("o")]), t("r")]),
        ("a~~b c~~d", vec![t("a~~b c~~d")]),
        ("+a+", vec![styled(U, vec![t("a")])]),
        ("1+1+1", vec![t("1+1+1")]),
        ("C++11 and C++14", vec![t("C++11 and C++14")]),
        ("++a++", vec![t("++a++")]),
        (";;a;;", vec![styled(Dfn, vec![t("a")])]),
        ("a;;b;;c", vec![t("a;;b;;c")]),
        ("x;y;z", vec![t("x;y;z")]),
        ("(^^) (^^)", vec![t("("), styled(Ins, vec![t(") (")]), t(")")]),
        ("^^a^b^^^", vec![styled(Ins, vec![t("a"), styled(Sup, vec![t("b")])])]),
        ("*foo**bar*", vec![styled(B, vec![t("foo**bar")])]),
    ];
    for (src, want) in cases {
        assert_eq!(resolve(src), want, "input {src:?}");
    }
}

#[test]
fn dests() {
    let cases: &[(&str, Option<(&str, usize)>)] = &[
        ("(a)", Some(("a", 3))),
        ("(a b)", None),
        ("(a(b)c)", Some(("a(b)c", 7))),
        ("(<a b>)", Some(("a b", 7))),
        ("()", Some(("", 2))),
        ("(a\\)b)", Some(("a)b", 6))),
        ("(a", None),
        ("(<a)", None),
    ];
    for (src, want) in cases {
        let want = want.map(|(u, e)| (u.to_string(), e));
        assert_eq!(parse_dest(src, 0), want, "input {src:?}");
    }
}

#[test]
fn brackets() {
    let cases = [
        ("[a](b)", vec![link("b", vec![t("a")])]),
        ("[a](b) rest", vec![link("b", vec![t("a")]), t(" rest")]),
        ("[a *b*](c)", vec![link("c", vec![t("a "), styled(B, vec![t("b")])])]),
        ("*[a*](u)", vec![t("*"), link("u", vec![t("a*")])]),
        ("[a `]` b](c)", vec![link("c", vec![t("a "), code("]"), t(" b")])]),
        ("[a](<b c>)", vec![link("b c", vec![t("a")])]),
        ("[a](b(c)d)", vec![link("b(c)d", vec![t("a")])]),
        ("[a](b\\)c)", vec![link("b)c", vec![t("a")])]),
        ("![alt](src)", vec![Image {
            src: "src".into(),
            alt: "alt".into(),
            attrs: Attrs::default(),
        }]),
        ("[1]", vec![t("[1]")]),
        ("[a](b", vec![t("[a](b")]),
        ("[a](b c)", vec![t("[a](b c)")]),
        ("a ] b", vec![t("a ] b")]),
        ("[a [b](c) d](e)", vec![t("[a "), link("c", vec![t("b")]), t(" d](e)")]),
        ("[![x [a](b)](c)](d)", vec![link("d", vec![Image {
            src: "c".into(),
            alt: "x a".into(),
            attrs: Attrs::default(),
        }])]),
    ];
    for (src, want) in cases {
        assert_eq!(resolve(src), want, "input {src:?}");
    }
}

#[test]
fn attrs() {
    let cases = [
        ("*a*{.x}", vec![at(styled(B, vec![t("a")]), cls("x"))]),
        ("**a**{.x}", vec![at(styled(Strong, vec![t("a")]), cls("x"))]),
        ("***a***{.x}", vec![at(styled(Strong, vec![styled(B, vec![t("a")])]), cls("x"))]),
        ("`a`{.x}", vec![at(code("a"), cls("x"))]),
        ("[a](b){.x}", vec![at(link("b", vec![t("a")]), cls("x"))]),
        ("[a]{.x}", vec![at(span(vec![t("a")]), cls("x"))]),
        ("[a]{k='b c'}", vec![at(span(vec![t("a")]), kv("k", Some("b c")))]),
        ("[a]{flag}", vec![at(span(vec![t("a")]), kv("flag", None))]),
        ("a{.x}", vec![t("a{.x}")]),
        ("*a* {.x}", vec![styled(B, vec![t("a")]), t(" {.x}")]),
        ("*a*\\{.x}", vec![styled(B, vec![t("a")]), t("{.x}")]),
        ("*a*{.x}{.y}", vec![at(styled(B, vec![t("a")]), cls("x")), t("{.y}")]),
        ("*a*{.x", vec![styled(B, vec![t("a")]), t("{.x")]),
        ("[a]{}", vec![t("[a]{}")]),
        ("{.x}", vec![t("{.x}")]),
        ("*a{.x}*", vec![styled(B, vec![t("a{.x}")])]),
        ("[a]{title=\"`code`\"}", vec![at(span(vec![t("a")]), kv("title", Some("`code`")))]),
        ("*a*{k='`'} b`", vec![styled(B, vec![t("a")]), t("{k='"), code("'} b")]),
    ];
    for (src, want) in cases {
        assert_eq!(resolve(src), want, "input {src:?}");
    }
}
