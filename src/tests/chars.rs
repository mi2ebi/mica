use crate::chars::{is_boundary, is_punct, is_word};

#[test]
fn word() {
    assert!(is_word('a'));
    assert!(!is_word('_'));
    assert!(is_word('\u{0301}'));
    assert!(!is_word(' '));
    assert!(!is_word('('));
    assert!(!is_word('語'));
}
#[test]
fn boundary() {
    assert!(!is_boundary(Some('a')));
    assert!(is_boundary(Some('_')));
    assert!(!is_boundary(Some('\u{0301}')));
    assert!(is_boundary(Some(' ')));
    assert!(is_boundary(Some('(')));
    assert!(is_boundary(Some('語')));
    assert!(is_boundary(None));
}

#[test]
fn punct() {
    assert!(is_punct('`'));
}
