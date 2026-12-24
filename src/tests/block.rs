use crate::render;

#[test]
fn blocks() {
    let cases = [
        ("", ""),
        ("a", "<p>a</p>\n"),
        ("  a  ", "<p>a</p>\n"),
        ("a\n\nb", "<p>a</p>\n<p>b</p>\n"),
        ("a\nb", "<p>a\nb</p>\n"),
        ("a\r\nb", "<p>a\nb</p>\n"),
        ("# h", "<h1>h</h1>\n"),
        ("###### h", "<h6>h</h6>\n"),
        ("####### h", "<p>####### h</p>\n"),
        ("#h", "<p>#h</p>\n"),
        ("# *a*", "<h1><b>a</b></h1>\n"),
        ("#{.c} h", "<h1 class=\"c\">h</h1>\n"),
        ("#{#i .c} h", "<h1 id=\"i\" class=\"c\">h</h1>\n"),
        ("#{.c}h", "<p>#{.c}h</p>\n"),
        ("a\n# h", "<p>a</p>\n<h1>h</h1>\n"),
        ("# h\na", "<h1>h</h1>\n<p>a</p>\n"),
        ("---", "<hr />\n"),
        ("---{.c}", "<hr class=\"c\" />\n"),
        ("--", "<p>--</p>\n"),
        ("--- x", "<p>--- x</p>\n"),
        ("<> a", "a\n"),
        ("<>a", "<p>&lt;&gt;a</p>\n"),
        ("\\<> a", "<p>&lt;&gt; a</p>\n"),
        ("`a\n# b`", "<p><code>a # b</code></p>\n"),
        ("`a\n---`", "<p><code>a ---</code></p>\n"),
        ("`a\n\n# b`", "<p>`a</p>\n<h1>b`</h1>\n"),
        ("# a `b\nc` d", "<h1>a <code>b c</code> d</h1>\n"),
        ("{#x}\n# h", "<h1 id=\"x\">h</h1>\n"),
        ("{.a}\n#{.b} h", "<h1 class=\"a b\">h</h1>\n"),
        ("{#x}\na", "<p id=\"x\">a</p>\n"),
        ("a\n{#x}\nb", "<p>a</p>\n<p id=\"x\">b</p>\n"),
        ("{.a}\n{.b}\n---", "<hr class=\"a b\" />\n"),
        ("{#x}\n`a\n# b`", "<p id=\"x\"><code>a # b</code></p>\n"),
        ("a %% c", "<p>a</p>\n"),
        ("a%%c", "<p>a</p>\n"),
        ("%% c", ""),
        ("a\n%%c\nb", "<p>a\nb</p>\n"),
        ("a\n\n%%c\n\nb", "<p>a</p>\n<p>b</p>\n"),
        ("`a %% b`", "<p><code>a %% b</code></p>\n"),
        ("`a\n%% c`", "<p><code>a %% c</code></p>\n"),
        ("%% `a\nb`", "<p>b`</p>\n"),
        ("\\%% a", "<p>%% a</p>\n"),
        ("# h %% c", "<h1>h</h1>\n"),
        ("{#x} %% c\n# h", "<h1 id=\"x\">h</h1>\n"),
        ("a\\\n%% x\nb", "<p>a<br />\nb</p>\n"),
        ("a\\ %% x\nb", "<p>a<br />\nb</p>\n"),
        ("{title='50%%'}\na", "<p>{title='50\na</p>\n"),
        ("    # h", "<h1>h</h1>\n"),
        ("\t# h", "<h1>h</h1>\n"),
        (" {#x}\n      # h", "<h1 id=\"x\">h</h1>\n"),
        (" ---", "<hr />\n"),
        (" <> a", "a\n"),
        ("a\n  # h", "<p>a</p>\n<h1>h</h1>\n"),
        ("a\n  \nb", "<p>a</p>\n<p>b</p>\n"),
        ("`a\n  # b`", "<p><code>a   # b</code></p>\n"),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}

#[test]
fn fences() {
    let cases = [
        ("```\na\n```", "<pre><code>a\n</code></pre>\n"),
        (
            "```rust\nfn main() {}\n```",
            "<pre><code class=\"language-rust\">fn main() {}\n</code></pre>\n",
        ),
        ("```rust{#x}\na\n```", "<pre id=\"x\"><code class=\"language-rust\">a\n</code></pre>\n"),
        ("``` {.c}\nx\n```", "<pre class=\"c\"><code>x\n</code></pre>\n"),
        ("````\n```\n````", "<pre><code>```\n</code></pre>\n"),
        ("```\n````\na\n```", "<pre><code>````\na\n</code></pre>\n"),
        ("```\na\n\nb\n```", "<pre><code>a\n\nb\n</code></pre>\n"),
        ("```\n# h\n%% c\n`x`\n```", "<pre><code># h\n%% c\n`x`\n</code></pre>\n"),
        ("```\na", "<pre><code>a</code></pre>\n"),
        ("a\n```\nb\n```\nc", "<p>a</p>\n<pre><code>b\n</code></pre>\n<p>c</p>\n"),
        ("{#x}\n```\na\n```", "<pre id=\"x\"><code>a\n</code></pre>\n"),
        ("  ```\n  a\n  ```", "<pre><code>  a\n</code></pre>\n"),
        ("```a```", "<p><code>a</code></p>\n"),
        ("```rust\n```", "<pre><code class=\"language-rust\"></code></pre>\n"),
        ("a`\n```\nx\n```\nb`", "<p>a`</p>\n<pre><code>x\n</code></pre>\n<p>b`</p>\n"),
        ("```a\"b\nx\n```", "<pre><code class=\"language-a&quot;b\">x\n</code></pre>\n"),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}

#[test]
fn block_comments() {
    let cases = [
        ("%%%\n# h\n%%%\na", "<p>a</p>\n"),
        ("a\n%%%\nx\n%%%\nb", "<p>a\nb</p>\n"),
        ("%%%%\n%%%\n%%%%", ""),
        ("%%%\nx", ""),
        ("%%% x", ""),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}

#[test]
fn whitespace() {
    let cases = [
        // NBSP is not SP: a line of only NBSP is not blank
        ("a\n\u{a0}\nb", "<p>a\n\u{a0}\nb</p>\n"),
        // ideographic space survives edge trimming
        ("\u{3000}a", "<p>\u{3000}a</p>\n"),
        ("a\u{3000}", "<p>a\u{3000}</p>\n"),
        // markers need real SP
        ("#\u{a0}h", "<p>#\u{a0}h</p>\n"),
        ("---\u{a0}", "<p>---\u{a0}</p>\n"),
        // a closer with trailing NBSP doesn't close
        ("```\nx\n```\u{a0}", "<pre><code>x\n```\u{a0}</code></pre>\n"),
        // comment stripping only eats SP before %%
        ("a\u{a0}%% c", "<p>a\u{a0}</p>\n"),
        // attr groups reject Unicode whitespace on purpose
        ("{.a\u{a0}.b}\nx", "<p>{.a\u{a0}.b}\nx</p>\n"),
        // code padding strip only counts ASCII spaces
        ("` \u{a0} `", "<p><code>\u{a0}</code></p>\n"),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}

#[test]
fn quotes() {
    let q = |inner: &str| format!("<blockquote>\n{inner}</blockquote>\n");
    let cases: Vec<(&str, String)> = vec![
        // inline form
        ("> a", q("<p>a</p>\n")),
        ("  > a", q("<p>a</p>\n")),
        ("> a\nb", q("<p>a\nb</p>\n")),
        ("> a\n\nb", q("<p>a</p>\n") + "<p>b</p>\n"),
        ("> *a*", q("<p><b>a</b></p>\n")),
        ("> a %% c", q("<p>a</p>\n")),
        ("> ", q("")),
        (">{.c} a", "<blockquote class=\"c\">\n<p>a</p>\n</blockquote>\n".into()),
        ("{#x}\n> a", "<blockquote id=\"x\">\n<p>a</p>\n</blockquote>\n".into()),
        ("a\n> b", "<p>a</p>\n".to_string() + &q("<p>b</p>\n")),
        ("> a\n# h", q("<p>a</p>\n") + "<h1>h</h1>\n"),
        // a repeated marker continues the quote (and is diagnosed)
        ("> a\n> b", q("<p>a\nb</p>\n")),
        (">a", "<p>&gt;a</p>\n".into()),
        ("\\> a", "<p>&gt; a</p>\n".into()),
        (">: x", "<p>&gt;: x</p>\n".into()),
        (":> x", "<p>:&gt; x</p>\n".into()),
        // block form
        (">:\na\n:>", q("<p>a</p>\n")),
        (">:\na\n\nb\n:>", q("<p>a</p>\n<p>b</p>\n")),
        (">:\n# h\n:>", q("<h1>h</h1>\n")),
        (">:{.c}\na\n:>", "<blockquote class=\"c\">\n<p>a</p>\n</blockquote>\n".into()),
        ("{#x}\n>:\na\n:>", "<blockquote id=\"x\">\n<p>a</p>\n</blockquote>\n".into()),
        (">:\n>:\na\n:>\n:>", q(&q("<p>a</p>\n"))),
        (
            ">:\na\n>:\nb\n:>\nc\n:>",
            q(&("<p>a</p>\n".to_string() + &q("<p>b</p>\n") + "<p>c</p>\n")),
        ),
        // verbatim wins over closers
        (">:\n```\n:>\n```\n:>", q("<pre><code>:&gt;\n</code></pre>\n")),
        (">:\n`a\n:>`\n:>", q("<p><code>a :&gt;</code></p>\n")),
        // attrs don't leak across the container boundary
        (">:\n{#x}\n:>\na", q("") + "<p>a</p>\n"),
        // recovery
        (">:\na", q("<p>a</p>\n")),
        (":>", String::new()),
        ("a\n:>\nb", "<p>a</p>\n<p>b</p>\n".into()),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}

#[test]
fn lists() {
    let li = |inner: &str| format!("<li>\n{inner}</li>\n");
    let ul = |items: &[&str]| format!("<ul>\n{}</ul>\n", items.concat());
    let ol = |items: &[&str]| format!("<ol>\n{}</ol>\n", items.concat());
    let (a, b, c) = (li("a\n"), li("b\n"), li("c\n"));
    let cases: Vec<(&str, String)> = vec![
        ("* a", ul(&[&a])),
        ("*:\n<> a\n:*", ul(&[&a])),
        ("* a\n* b", ul(&[&a, &b])),
        ("* a\n\n* b", ul(&[&a]) + &ul(&[&b])),
        ("* a\nb", ul(&[&li("a\nb\n")])),
        ("#. a\n#. b", ol(&[&a, &b])),
        ("* a\n#. b", ul(&[&a]) + &ol(&[&b])),
        ("* a\n** b\n* c", ul(&[&li(&format!("a\n{}", ul(&[&b]))), &c])),
        ("* a\n##. b", ul(&[&li(&format!("a\n{}", ol(&[&b])))])),
        ("* a\n** b\n##. c", ul(&[&li(&format!("a\n{}{}", ul(&[&b]), ol(&[&c])))])),
        ("* a\n##.b", ul(&[&li("a\n##.b\n")])),
        ("* a\n## b", ul(&[&a]) + "<h2>b</h2>\n"),
        ("**a**", "<p><strong>a</strong></p>\n".into()),
        ("> a\n* b", "<blockquote>\n<p>a</p>\n</blockquote>\n".to_string() + &ul(&[&b])),
        ("{.x}\n*{.y} a", "<ul class=\"x\">\n<li class=\"y\">\na\n</li>\n</ul>\n".into()),
        ("* a\n{.x}\n* b", ul(&[&a]) + "<ul class=\"x\">\n<li>\nb\n</li>\n</ul>\n"),
        ("*:{.c}\na\n:*", "<ul>\n<li class=\"c\">\n<p>a</p>\n</li>\n</ul>\n".into()),
        ("*:\na\n\nb\n:*", ul(&[&li("<p>a</p>\n<p>b</p>\n")])),
        ("*:\n*:\na\n:*\n:*", ul(&[&li(&ul(&[&li("<p>a</p>\n")]))])),
        ("*:\n```\n:*\n```\n:*", ul(&[&li("<pre><code>:*\n</code></pre>\n")])),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}
#[test]
fn definition_lists() {
    let dt = |inner: &str| format!("<dt>\n{inner}</dt>\n");
    let dd = |inner: &str| format!("<dd>\n{inner}</dd>\n");
    let dl = |items: &[&str]| format!("<dl>\n{}</dl>\n", items.concat());
    let (a, b) = (dt("a\n"), dd("b\n"));
    let cases: Vec<(&str, String)> = vec![
        ("; a\n= b", dl(&[&a, &b])),
        ("; a\n; b\n= c\n= d", dl(&[&a, &dt("b\n"), &dd("c\n"), &dd("d\n")])),
        ("; a\nb", dl(&[&dt("a\nb\n")])),
        ("; a\n\n= b", dl(&[&a]) + &dl(&[&b])),
        (";:\na\n:;\n=:\nb\n\nc\n:=", dl(&[&dt("<p>a</p>\n"), &dd("<p>b</p>\n<p>c</p>\n")])),
        ("; a\n= b\n** c", dl(&[&a, &dd("b\n<ul>\n<li>\nc\n</li>\n</ul>\n")])),
        ("=:\n; a\n= b\n:=", dl(&[&dd(&dl(&[&a, &b]))])),
        ("* a\n; b", "<ul>\n<li>\na\n</li>\n</ul>\n".to_string() + &dl(&[&dt("b\n")])),
        (
            "{.x}\n;{.y} a\n={.z} b",
            "<dl class=\"x\">\n<dt class=\"y\">\na\n</dt>\n<dd class=\"z\">\nb\n</dd>\n</dl>\n"
                .into(),
        ),
        ("x\n= y", "<p>x</p>\n".to_string() + &dl(&[&dd("y\n")])),
        (";; a", "<p>;; a</p>\n".into()),
        ("== a", "<p>== a</p>\n".into()),
        (";a", "<p>;a</p>\n".into()),
        ("\\= a", "<p>= a</p>\n".into()),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}

#[test]
fn tables() {
    let cell = |tag: &str, a: &str, s: &str| format!("<{tag}{a}>\n{s}</{tag}>\n");
    let td = |s: &str| cell("td", "", s);
    let th = |s: &str| cell("th", "", s);
    let tr = |cells: &[String]| format!("<tr>\n{}</tr>\n", cells.concat());
    let body = |rows: &[String]| format!("<table>\n<tbody>\n{}</tbody>\n</table>\n", rows.concat());
    let one = |s: &str| body(&[tr(&[td(s)])]);
    let (a, b, c) = (td("a\n"), td("b\n"), td("c\n"));
    let cases: Vec<(&str, String)> = vec![
        ("| a | b |", body(&[tr(&[a.clone(), b.clone()])])),
        (
            "|* a |\n| b |",
            format!(
                "<table>\n<thead>\n{}</thead>\n<tbody>\n{}</tbody>\n</table>\n",
                tr(&[th("a\n")]),
                tr(std::slice::from_ref(&b))
            ),
        ),
        (
            "+ *c*\n| a |",
            format!(
                "<table>\n<caption><b>c</b></caption>\n<tbody>\n{}</tbody>\n</table>\n",
                tr(std::slice::from_ref(&a))
            ),
        ),
        ("+ y", "<p>+ y</p>\n".into()),
        ("x\n+ y", "<p>x\n+ y</p>\n".into()),
        ("| a |< |", body(&[tr(&[cell("td", " colspan=\"2\"", "a\n")])])),
        (
            "| a | b |\n|^ | c |",
            body(&[
                tr(&[cell("td", " rowspan=\"2\"", "a\n"), b.clone()]),
                tr(std::slice::from_ref(&c)),
            ]),
        ),
        (
            "| a |< |\n|^ |< |",
            body(&[tr(&[cell("td", " rowspan=\"2\" colspan=\"2\"", "a\n")]), tr(&[])]),
        ),
        ("| a |< |\n|^ | b |", body(&[tr(&[a, td("")]), tr(&[td(""), b])])),
        ("| |", one("")),
        ("| < |", one("&lt;\n")),
        ("|<b |", one("&lt;b\n")),
        ("|b |", one("b\n")),
        ("| b|", one("b\n")),
        ("| `a |b` |", one("<code>a |b</code>\n")),
        ("| a \\| b |", one("a | b\n")),
        ("| x", "<p>| x</p>\n".into()),
        (
            "{.t}\n|{.c} a |{.r}",
            "<table class=\"t\">\n<tbody>\n<tr class=\"r\">\n<td \
             class=\"c\">\na\n</td>\n</tr>\n</tbody>\n</table>\n"
                .into(),
        ),
        ("| a |\n{.x}\n| b |", one("a\n") + &one("b\n").replace("<table>", "<table class=\"x\">")),
        ("|:\n# h\n:|", one("<h1>h</h1>\n")),
        ("|:\na\n\nb\n:| c |", body(&[tr(&[td("<p>a</p>\n<p>b</p>\n"), c])])),
        ("|:\na\n:|:\nb\n:|", body(&[tr(&[td("<p>a</p>\n"), td("<p>b</p>\n")])])),
        ("|:\n| a |\n:|", one(&one("a\n"))),
        ("|:\n```\n:|\n```\n:|", one("<pre><code>:|\n</code></pre>\n")),
        ("|:\na\n:| x", body(&[tr(&[td("<p>a</p>\n"), td("x\n")])])),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}

#[test]
fn attr_keys() {
    let cases = [
        ("{class='a b' .c}\nx", "<p class=\"a b c\">x</p>\n"),
        ("{CLASS=a}\n{.b}\nx", "<p class=\"a b\">x</p>\n"),
        ("{id=a #b}\nx", "<p id=\"b\">x</p>\n"),
        ("{class id}\nx", "<p>x</p>\n"),
        ("{k=1 K=2}\nx", "<p k=\"2\">x</p>\n"),
        ("{k=1}\n{k=2}\nx", "<p k=\"2\">x</p>\n"),
    ];
    for (src, want) in cases {
        assert_eq!(render(src), want, "input {src:?}");
    }
}
