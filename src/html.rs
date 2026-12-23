//! Renders AST nodes into HTML.

use std::fmt::Write as _;

use crate::ast::{
    Attrs, Block,
    Inline::{self, Code, HardBreak, SoftBreak, Styled, Text},
    ItemKind, ListKind, Style,
};

impl Style {
    pub(crate) const fn tag(self) -> &'static str {
        match self {
            Self::B => "b",
            Self::Strong => "strong",
            Self::I => "i",
            Self::Em => "em",
            Self::Sup => "sup",
            Self::Ins => "ins",
            Self::U => "u",
            Self::Sub => "sub",
            Self::Del => "del",
            Self::Dfn => "dfn",
        }
    }
}

pub(crate) fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub(crate) fn render_inline(nodes: &[Inline]) -> String {
    nodes
        .iter()
        .map(|n| match n {
            Text(t) => escape_html(t),
            Code { text, attrs } => {
                format!("<code{}>{}</code>", render_attrs(attrs), escape_html(text))
            }
            SoftBreak => "\n".into(),
            HardBreak => "<br />\n".into(),
            Styled { style, kids, attrs } => {
                format!(
                    "<{t}{}>{}</{t}>",
                    render_attrs(attrs),
                    render_inline(kids),
                    t = style.tag(),
                )
            }
            Inline::Link { href, kids, attrs } => {
                format!(
                    r#"<a href="{}"{}>{}</a>"#,
                    escape_html(href),
                    render_attrs(attrs),
                    render_inline(kids)
                )
            }
            Inline::Image { src, alt, attrs } => {
                format!(
                    r#"<img src="{}" alt="{}"{} />"#,
                    escape_html(src),
                    escape_html(alt),
                    render_attrs(attrs)
                )
            }
            Inline::Span { kids, attrs } => {
                format!("<span{}>{}</span>", render_attrs(attrs), render_inline(kids))
            }
        })
        .collect::<String>()
}

pub(crate) fn render_attrs(attrs: &Attrs) -> String {
    let mut s = String::new();
    if let Some(ref id) = attrs.id {
        s.push_str(&(r#" id=""#.to_string() + &escape_html(id) + r#"""#));
    }
    if !attrs.classes.is_empty() {
        s.push_str(&(r#" class=""#.to_string() + &escape_html(&attrs.classes.join(" ")) + r#"""#));
    }
    for (k, v) in &attrs.rest {
        if let Some(v) = v {
            let _ = write!(s, r#" {k}="{}""#, escape_html(v));
        } else {
            s.push_str(&(" ".to_string() + k));
        }
    }
    s
}

pub(crate) fn render_blocks(blocks: &[Block]) -> String {
    blocks
        .iter()
        .map(|b| match b {
            Block::Para { bare: true, kids, .. } => format!("{}\n", render_inline(kids)),
            Block::Para { kids, attrs, .. } => {
                format!("<p{}>{}</p>\n", render_attrs(attrs), render_inline(kids))
            }
            Block::Heading { level, kids, attrs } => {
                format!("<h{level}{}>{}</h{level}>\n", render_attrs(attrs), render_inline(kids))
            }
            Block::HRule { attrs } => format!("<hr{} />\n", render_attrs(attrs)),
            Block::Code { lang, text, attrs } => format!(
                "<pre{}><code{}>{}</code></pre>\n",
                render_attrs(attrs),
                lang.as_ref().map_or_else(String::new, |lang| format!(
                    " class=\"language-{}\"",
                    escape_html(lang)
                )),
                escape_html(text)
            ),
            Block::Quote { kids, attrs } => format!(
                "<blockquote{}>\n{}</blockquote>\n",
                render_attrs(attrs),
                render_blocks(kids)
            ),
            Block::List { kind, items, attrs } => {
                let tag = match kind {
                    ListKind::Unordered => "ul",
                    ListKind::Ordered => "ol",
                    ListKind::Definition => "dl",
                };
                let items = items.iter().fold(String::new(), |mut out, item| {
                    let _ = out.write_fmt(core::format_args!(
                        "<{tag}{}>\n{}</{tag}>\n",
                        render_attrs(&item.attrs),
                        render_blocks(&item.kids),
                        tag = match item.kind {
                            ItemKind::Unordered | ItemKind::Ordered => "li",
                            ItemKind::Term => "dt",
                            ItemKind::Definition => "dd",
                        }
                    ));
                    out
                });
                format!("<{tag}{}>\n{items}</{tag}>\n", render_attrs(attrs))
            }
        })
        .collect()
}
