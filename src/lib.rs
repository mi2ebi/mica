mod ast;
mod block;
mod chars;
mod comment;
mod delims;
mod diag;
mod html;
mod inline;
mod lexer;
mod lines;
mod loc;
pub mod report;
mod syntax;
mod table;
#[cfg(test)] mod tests;
mod token;
mod verbatim;

pub use diag::{Config, ConfigError, Diagnostic, Primary, Secondary, Severity};
pub use loc::Loc;

pub fn render(src: &str) -> String { render_with_diagnostics(src).0 }

pub fn render_with_diagnostics(src: &str) -> (String, Vec<Diagnostic>) {
    let mut diags: Vec<Diagnostic> = vec![];
    let tokens = lexer::lex(src);
    let tokens = verbatim::mask_verbatim(src, &tokens, &mut diags);
    let tokens = comment::strip_comments(src, &tokens);
    let blocks = block::parse_blocks(src, &tokens, &mut diags);
    diags.sort_by_key(|diag| {
        diag.primary.iter().map(|primary| primary.loc.start()).min().unwrap_or(usize::MAX)
    });
    (html::render_blocks(&blocks), diags)
}

/// # Errors
/// if `-{A,W,D}` aren't followed by a diagnostic name, or if any other argument
/// is used.
pub fn parse_flags<A: IntoIterator<Item = String>>(args: A) -> Result<Config, String> {
    let mut config = Config::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let severity = match arg.as_str() {
            "-A" => Severity::Allow,
            "-W" => Severity::Warn,
            "-D" => Severity::Deny,
            _ => return Err(format!("unknown argument `{arg}`")),
        };
        let Some(code) = args.next().filter(|s| !s.starts_with('-')) else {
            return Err(format!("expected a diagnostic code after `{arg}`"));
        };
        config.set(&code, severity).map_err(|e| e.to_string())?;
    }
    Ok(config)
}
