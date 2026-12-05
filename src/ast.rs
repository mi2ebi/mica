#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    B,
    Strong,
    I,
    Em,
    Sup,
    Ins,
    U,
    Sub,
    Del,
    Dfn,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attrs {
    pub(crate) id: Option<String>,
    pub(crate) classes: Vec<String>,
    pub(crate) rest: Vec<(String, Option<String>)>,
}
impl Attrs {
    pub(crate) const fn is_empty(&self) -> bool {
        self.id.is_none() && self.classes.is_empty() && self.rest.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    SoftBreak,
    HardBreak,
    Code { text: String, attrs: Attrs },
    Styled { style: Style, kids: Vec<Self>, attrs: Attrs },
    Link { href: String, kids: Vec<Self>, attrs: Attrs },
    Image { src: String, alt: String, attrs: Attrs },
    Span { kids: Vec<Self>, attrs: Attrs },
}
impl Inline {
    pub(crate) fn attach(&mut self, attrs: Attrs) -> bool {
        match self {
            Self::Styled { attrs: a, .. }
            | Self::Code { attrs: a, .. }
            | Self::Link { attrs: a, .. }
            | Self::Image { attrs: a, .. }
            | Self::Span { attrs: a, .. } => {
                *a = attrs;
                true
            }
            _ => false,
        }
    }

    pub(crate) const fn takes_attrs(&self) -> bool {
        matches!(
            self,
            Self::Styled { .. }
                | Self::Code { .. }
                | Self::Link { .. }
                | Self::Image { .. }
                | Self::Span { .. }
        )
    }
}

pub(crate) fn plain_text(kids: &[Inline]) -> String {
    fn plain_text_into(kids: &[Inline], out: &mut String) {
        for k in kids {
            match k {
                Inline::Text(t) => out.push_str(t),
                Inline::Code { text, .. } => out.push_str(text),
                Inline::SoftBreak | Inline::HardBreak => out.push(' '),
                Inline::Styled { kids, .. }
                | Inline::Link { kids, .. }
                | Inline::Span { kids, .. } => plain_text_into(kids, out),
                Inline::Image { alt, .. } => out.push_str(alt),
            }
        }
    }
    let mut s = String::new();
    plain_text_into(kids, &mut s);
    s
}
