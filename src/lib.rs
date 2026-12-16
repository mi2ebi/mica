use crate::{comment::strip_comments, verbatim::mask_verbatim};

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
mod syntax;
#[cfg(test)] mod tests;
mod token;
mod verbatim;

pub fn render(src: &str) -> String {
    html::render_blocks(&block::parse_blocks(
        src,
        &strip_comments(src, &mask_verbatim(src, &lexer::lex(src))),
    ))
}
