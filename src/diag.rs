//! Diagnostics.

use std::collections::HashMap;

use crate::loc::Loc;

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub loc: Loc,
    pub message: String,
    pub label: Option<String>,
    pub secondary: Vec<Secondary>,
}
#[derive(Debug, Clone)]
pub struct Secondary {
    pub loc: Loc,
    pub label: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Allow,
    Warn,
    Deny,
}

pub(crate) struct Code {
    pub(crate) name: &'static str,
    category: Category,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    Recovery,
    Lint,
}
macro_rules! register_codes {
    ($($ident:ident = $name:literal, $category:ident;)+) => {
        $(const $ident: Code = Code { name: $name, category: Category::$category};)+
        pub(crate) const ALL: &[Code] = &[$($ident,)+];
    };
}
register_codes!(
    UNCLOSED_BLOCK = "unclosed-block", Recovery;
    TOO_MANY_HASHES = "too-many-hashes", Recovery;
    DANGLING_ATTRS = "dangling-attrs", Recovery;
    ATTRS_ON_BARE_PARAGRAPH = "attrs-on-bare-paragraph", Recovery;
    SKIPPED_HEADING_LEVEL = "skipped-heading-level", Lint;
    BAD_FENCE_INFO = "bad-fence-info", Recovery;
);

impl Diagnostic {
    fn new(code: &'static str, loc: Loc, message: impl Into<String>) -> Self {
        Self { code, loc, message: message.into(), label: None, secondary: vec![] }
    }

    pub(crate) fn label(self, label: impl Into<String>) -> Self {
        Self { label: Some(label.into()), ..self }
    }

    pub(crate) fn secondary(self, loc: Loc, label: impl Into<String>) -> Self {
        let mut d = self;
        d.secondary.push(Secondary { loc, label: label.into() });
        d
    }

    pub(crate) fn unclosed_block(loc: Loc, what: &str) -> Self {
        Self::new(UNCLOSED_BLOCK.name, loc, "unclosed ".to_string() + what)
            .label("opened here and never closed")
    }

    pub(crate) fn too_many_hashes(loc: Loc, len: usize) -> Self {
        Self::new(TOO_MANY_HASHES.name, loc, "headings can only go up to h6")
            .label(format!("this is {len} hashes"))
    }

    pub(crate) fn dangling_attrs(loc: Loc) -> Self {
        Self::new(DANGLING_ATTRS.name, loc, "attributes with nothing to attach to")
            .label("no block directly follows these")
    }

    pub(crate) fn attrs_on_bare_p(loc: Loc, bare: Loc) -> Self {
        Self::new(ATTRS_ON_BARE_PARAGRAPH.name, loc, "bare paragraphs can't take attrs")
            .label("these are ignored")
            .secondary(bare, "because of this")
    }

    pub(crate) fn skipped_heading_level(
        loc: Loc,
        level: u8,
        prev_loc: Loc,
        prev_level: u8,
    ) -> Self {
        Self::new(
            SKIPPED_HEADING_LEVEL.name,
            loc,
            format!("heading level jumps from h{prev_level} to h{level}"),
        )
        .label(if level == prev_level + 2 {
            format!("skips h{}", prev_level + 1)
        } else {
            format!("skips h{} to h{}", prev_level + 1, level - 1)
        })
        .secondary(prev_loc, format!("previous heading is h{prev_level}"))
    }

    pub(crate) fn trailing_fence_info(loc: Loc) -> Self {
        Self::new(BAD_FENCE_INFO.name, loc, "unexpected text after fence attributes")
            .label("ignored")
    }

    pub(crate) fn unreadable_fence_info(loc: Loc) -> Self {
        Self::new(BAD_FENCE_INFO.name, loc, "couldn't read this fence's info")
            .label("expected a language and/or attributes")
    }

    pub(crate) fn fence_lang_and_directive(loc: Loc, lang_loc: Loc, lang: &str) -> Self {
        Self::new(BAD_FENCE_INFO.name, loc, "fences can't have both a language and a directive")
            .label("can't combine this with a language")
            .secondary(lang_loc, format!("shorthand for {{=code {lang}}}"))
    }
}

pub struct Config {
    inner: HashMap<&'static str, Severity>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    UnknownCode { given: String, suggestion: Option<&'static str> },
    NotAllowable { code: &'static str },
}
impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownCode { given, suggestion } => write!(
                f,
                "unknown diagnostic `{given}`{}",
                suggestion.as_ref().map_or_else(String::new, |s| format!("; did you mean `{s}`?"))
            ),
            Self::NotAllowable { code } => {
                write!(f, "`{code}` is a recovery diagnostic, so you can't silence it")
            }
        }
    }
}
impl std::error::Error for ConfigError {}

impl Default for Config {
    fn default() -> Self {
        Self { inner: HashMap::from_iter(ALL.iter().map(|code| (code.name, Severity::Warn))) }
    }
}
impl Config {
    /// # Errors
    /// if `code` isn't a real diagnostic, or if you try to `Allow` a recovery
    /// diagnostic.
    pub fn set(&mut self, code: &str, sev: Severity) -> Result<(), ConfigError> {
        let Some(code) = ALL.iter().find(|c| c.name == code) else {
            return Err(ConfigError::UnknownCode { given: code.to_string(), suggestion: None });
        };
        if sev == Severity::Allow && code.category == Category::Recovery {
            return Err(ConfigError::NotAllowable { code: code.name });
        }
        self.inner.insert(code.name, sev);
        Ok(())
    }

    pub fn severity(&self, d: &Diagnostic) -> Severity {
        self.inner.get(d.code).copied().unwrap_or(Severity::Warn)
    }

    pub fn any_denied(&self, diags: &[Diagnostic]) -> bool {
        diags.iter().any(|d| self.severity(d) == Severity::Deny)
    }
}
