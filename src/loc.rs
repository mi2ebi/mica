//! Source location spans.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Loc {
    pub(crate) start: usize,
    pub(crate) end: usize,
}
#[expect(dead_code, reason = "slice/to")]
impl Loc {
    pub(crate) const fn new(start: usize, end: usize) -> Self { Self { start, end } }

    pub(crate) fn slice(self, src: &str) -> &str { &src[self.start .. self.end] }

    pub(crate) const fn to(self, other: Self) -> Self { Self { start: self.start, end: other.end } }
}
