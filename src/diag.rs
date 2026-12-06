//! Diagnostics.

use crate::loc::Loc;

#[expect(dead_code, reason = "no diagnostics yet")]
pub(crate) struct Diagnostic {
    code: &'static str,
    loc: Loc,
    message: String,
}
impl Diagnostic {
    #[expect(dead_code, reason = "no diagnostics yet")]
    const fn new(code: &'static str, loc: Loc, message: String) -> Self {
        Self { code, loc, message }
    }
}
