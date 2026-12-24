//! Diagnostics.

use std::collections::HashMap;

use crate::loc::Loc;

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub primary: Vec<Primary>,
    pub message: String,
    pub secondary: Vec<Secondary>,
}
#[derive(Debug, Clone)]
pub struct Primary {
    pub loc: Loc,
    pub label: Option<String>,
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
    UNATTACHED_ATTRS = "unattached-attrs", Recovery;
    SKIPPED_HEADING_LEVEL = "skipped-heading-level", Lint;
    BAD_FENCE_INFO = "bad-fence-info", Recovery;
    NESTED_LINK = "nested-link", Lint;
    REPEATED_QUOTE_MARKER = "repeated-quote-marker", Recovery;
    MISMATCHED_CLOSER = "mismatched-closer", Recovery;
    SKIPPED_LIST_LEVEL = "skipped-list-level", Lint;
    BAD_TABLE_SPAN = "bad-table-span", Recovery;
    UNEVEN_TABLE_ROW = "uneven-table-row", Lint;
    MISSING_TABLE_CELL_SPACE = "missing-table-cell-space", Recovery;
    UNCLOSED_TABLE_ROW = "unclosed-table-row", Recovery;
);

impl Diagnostic {
    fn new(code: &'static str, loc: Loc, message: impl Into<String>) -> Self {
        Self {
            code,
            primary: vec![Primary { loc, label: None }],
            message: message.into(),
            secondary: vec![],
        }
    }

    pub(crate) fn label(mut self, label: impl Into<String>) -> Self {
        self.primary[0].label = Some(label.into());
        self
    }

    pub(crate) fn primary(mut self, loc: Loc, label: impl Into<String>) -> Self {
        self.primary.push(Primary { loc, label: Some(label.into()) });
        self
    }

    pub(crate) fn secondary(mut self, loc: Loc, label: impl Into<String>) -> Self {
        self.secondary.push(Secondary { loc, label: label.into() });
        self
    }

    pub(crate) fn unclosed_block(loc: Loc, what: &str) -> Self {
        Self::new(UNCLOSED_BLOCK.name, loc, format!("unclosed {what}"))
            .label("opened here and never closed")
    }

    pub(crate) fn too_many_hashes(loc: Loc, len: usize) -> Self {
        Self::new(TOO_MANY_HASHES.name, loc, format!("heading has {len} hashes"))
            .label("headings can have at most 6 hashes")
    }

    pub(crate) fn unattached_attrs(loc: Loc, reason: &str, context: Option<(Loc, &str)>) -> Self {
        let mut diag = Self::new(UNATTACHED_ATTRS.name, loc, "attributes not attached to anything")
            .label(reason);
        if let Some((loc, label)) = context {
            diag = diag.secondary(loc, label);
        }
        diag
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
        Self::new(BAD_FENCE_INFO.name, loc, "fence has unexpected text after its attributes")
            .label("this text is ignored")
    }

    pub(crate) fn unreadable_fence_info(loc: Loc) -> Self {
        Self::new(BAD_FENCE_INFO.name, loc, "couldn't parse this fence's info")
            .label("expected a language, attributes, or both")
    }

    pub(crate) fn fence_lang_and_directive(loc: Loc, lang_loc: Loc, lang: &str) -> Self {
        Self::new(BAD_FENCE_INFO.name, loc, "fence has both a language and a directive")
            .label("these can't be combined")
            .secondary(lang_loc, format!("shorthand for {{=code {lang}}}"))
    }

    pub(crate) fn nested_link(open: Loc, inner: Loc, dest: Loc) -> Self {
        Self::new(NESTED_LINK.name, open, "link contains another link")
            .primary(dest, "this link is left as plain text")
            .secondary(inner, "this link is kept instead")
    }

    pub(crate) fn consecutive_quote_markers(loc: Loc, first: Loc) -> Self {
        Self::new(REPEATED_QUOTE_MARKER.name, loc, "repeated quote marker")
            .label("unnecessary: quote lines continue on their own")
            .secondary(first, "quote starts here")
    }

    pub(crate) fn stray_closer(loc: Loc, opener: &str) -> Self {
        Self::new(MISMATCHED_CLOSER.name, loc, "closer without an opener")
            .label(format!("no matching {opener} is open"))
    }

    pub(crate) fn skipped_list_level(loc: Loc, depth: usize, prev: Option<(usize, Loc)>) -> Self {
        if let Some((prev_depth, prev_loc)) = prev {
            Self::new(
                SKIPPED_LIST_LEVEL.name,
                loc,
                format!("list depth jumps from {prev_depth} to {depth}"),
            )
            .label(if depth == prev_depth + 2 {
                format!("skips depth {}", prev_depth + 1)
            } else {
                format!("skips depths {} to {}", prev_depth + 1, depth - 1)
            })
            .secondary(prev_loc, format!("previous item is at depth {prev_depth}"))
        } else {
            Self::new(SKIPPED_LIST_LEVEL.name, loc, format!("list starts at depth {depth}"))
        }
    }

    pub(crate) fn nonrectangular_cell_spen(origin: Loc, stray: Loc) -> Self {
        Self::new(BAD_TABLE_SPAN.name, origin, "non-rectangular table cell span")
            .label("this cell's span is invalid")
            .secondary(stray, "this cell makes the span non-rectangular")
    }

    pub(crate) fn span_in_first(loc: Loc, marker: &str) -> Self {
        Self::new(BAD_TABLE_SPAN.name, loc, format!("|{marker} has no cell to refer to"))
            .label("this marker is ignored")
    }

    pub(crate) fn missing_cell_space(loc: Loc) -> Self {
        Self::new(MISSING_TABLE_CELL_SPACE.name, loc, "table cell is missing a space")
            .label("expected a space after this")
    }

    pub(crate) fn uneven_table_row(loc: Loc, expected: usize, found: usize) -> Self {
        Self::new(
            UNEVEN_TABLE_ROW.name,
            loc,
            format!("table row has {found} cells instead of {expected}"),
        )
        // .label("row has a different number of cells")
    }

    pub(crate) fn unclosed_table_row(loc: Loc) -> Self {
        Self::new(UNCLOSED_TABLE_ROW.name, loc, "unclosed table row")
            .label("the remaining text is recovered as a plain cell")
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
