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
