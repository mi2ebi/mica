use crate::loc::Loc;

pub(crate) struct Diagnostic {
    code: &'static str,
    loc: Loc,
    message: String,
}
impl Diagnostic {
    const fn new(code: &'static str, loc: Loc, message: String) -> Self {
        Self { code, loc, message }
    }
}
