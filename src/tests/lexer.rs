use crate::{
    delims::flank,
    lexer::lex,
    loc::Loc,
    tests::walk,
    token::{
        Class::{Permissive, Strict},
        Flank, Token,
        TokenKind::Text,
    },
};

fn assert_lossless(name: &str, src: &str) {
    let mut pos = 0;
    for t in lex(src) {
        assert_eq!(t.loc.start, pos, "{name}: gap or overlap before {:?}", t.kind);
        assert!(t.loc.end > t.loc.start, "{name}: empty {:?} token", t.kind);
        pos = t.loc.end;
    }
    assert_eq!(pos, src.len(), "{name}: tokens stop short of the end");
}

#[test]
fn lex_is_lossless() {
    for case in walk() {
        assert_lossless(&case.name(), &case.input);
    }
    for s in ["", "\\", "\\語", "a\r\nb", "\\\r\n", "\r", "\\\\\n"] {
        assert_lossless(&format!("{s:?}"), s);
    }
}

#[test]
fn flanking() {
    assert_eq!(flank(Some('a'), Some('b'), Permissive), Flank {
        opens: true,
        closes: true,
        mid_word: true
    });
    assert_eq!(flank(Some(' '), Some('x'), Permissive), Flank {
        opens: true,
        closes: false,
        mid_word: false
    });
    assert_eq!(flank(Some(' '), Some(' '), Permissive), Flank {
        opens: false,
        closes: false,
        mid_word: false
    });
    assert_eq!(flank(Some('a'), Some('b'), Strict), Flank {
        opens: false,
        closes: false,
        mid_word: true
    });
    assert_eq!(flank(Some('('), Some(')'), Permissive), Flank {
        opens: true,
        closes: true,
        mid_word: false
    });
}

#[test]
fn doubleplusgood() {
    assert_eq!(lex("++a++"), vec![Token { kind: Text, loc: Loc { start: 0, end: 5 } }]);
    assert_eq!(lex("x;y"), vec![Token { kind: Text, loc: Loc { start: 0, end: 3 } }]);
}
