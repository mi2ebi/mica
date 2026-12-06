mod ast;
mod block;
mod chars;
mod delims;
mod diag;
mod html;
mod inline;
mod lexer;
mod loc;
mod syntax;
#[cfg(test)] mod tests;
mod token;

pub fn render(src: &str) -> String {
    html::render_inline(&inline::resolve::resolve_leaf(src, &lexer::lex(src)))
}
