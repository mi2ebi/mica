//! Parsers that are reused in many places.

use crate::{
    Diagnostic, Loc,
    ast::Attrs,
    chars::{is_punct, is_sp},
};

pub(crate) fn crosses_comment(src: &str, start: usize, end: usize) -> bool {
    // todo: slightly too strict: %% inside a code span in a quoted value should
    // survive
    src[start .. end].contains("%%")
}

// ascii space check is intentional
pub(crate) fn parse_dest(src: &str, at: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    if bytes.get(at) != Some(&b'(') {
        return None;
    }
    let angle = bytes.get(at + 1) == Some(&b'<');
    let mut i = at + 1 + usize::from(angle);
    let mut depth = 0;
    let mut dest = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                if let Some(ch) = src[i + 1 ..].chars().next()
                    && is_punct(ch)
                {
                    dest.push(ch);
                    i += 1 + ch.len_utf8();
                    continue;
                }
                dest.push('\\');
                i += 1;
            }
            b'>' if angle => {
                i += 1;
                return (bytes.get(i) == Some(&b')'))
                    .then_some(i + 1)
                    .filter(|&end| !crosses_comment(src, at, end))
                    .map(|end| (dest, end));
            }
            b'(' if !angle => {
                depth += 1;
                dest.push('(');
                i += 1;
            }
            b')' if !angle => {
                if depth == 0 {
                    let end = i + 1;
                    return (!crosses_comment(src, at, end)).then_some((dest, end));
                }
                depth -= 1;
                dest.push(')');
                i += 1;
            }
            b'\n' | b'\r' if angle => return None,
            b' ' | b'\t' | b'\n' | b'\r' if !angle => return None,
            _ => {
                let ch = src[i ..].chars().next()?;
                dest.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    None
}

// unicode space check is intentional
const fn is_attr_atom(c: char) -> bool {
    !c.is_whitespace() && !matches!(c, '}' | '"' | '\'' | '=' | '<' | '>' | '`')
}

fn parse_value(s: &str) -> Option<(String, &str)> {
    if let q @ ('\'' | '"') = s.chars().next()? {
        let body = &s[1 ..];
        let end = body.find([q, '\n', '\r'])?;
        body[end ..].starts_with(q).then(|| (body[.. end].to_string(), &body[end + 1 ..]))
    } else {
        let len = s.find(|c: char| !is_attr_atom(c)).unwrap_or(s.len());
        (len > 0).then(|| (s[.. len].to_string(), &s[len ..]))
    }
}

pub(crate) fn parse_attrs(src: &str, at: usize) -> Option<(Attrs, usize)> {
    let mut rest = src[at ..].strip_prefix('{')?;
    if rest.starts_with('=') {
        return None; // reserved for directives
    }
    let mut attrs = Attrs::default();
    let mut any = false;
    loop {
        rest = rest.trim_start_matches([' ', '\t']);
        if let Some(after) = rest.strip_prefix('}') {
            return any.then(|| (attrs, src.len() - after.len()));
        }
        let first = rest.chars().next()?;
        if first == '#' || first == '.' {
            let body = &rest[1 ..];
            let len = body.find(|c: char| !is_attr_atom(c)).unwrap_or(body.len());
            if len == 0 {
                return None;
            }
            let name = body[.. len].to_string();
            if first == '#' {
                attrs.id = Some(name);
            } else {
                attrs.classes.push(name);
            }
            rest = &body[len ..];
        } else {
            if !(first.is_alphabetic() || first == '_' || first == ':') {
                return None;
            }
            let klen = rest
                .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '-')))
                .unwrap_or(rest.len());
            let key = rest[.. klen].to_string();
            rest = &rest[klen ..];
            let value = match rest.strip_prefix('=') {
                Some(r) => {
                    let (v, tail) = parse_value(r)?;
                    rest = tail;
                    Some(v)
                }
                None => None,
            };
            match key.to_ascii_lowercase().as_str() {
                "class" => {
                    if let Some(value) = value {
                        attrs.classes.extend(value.split_whitespace().map(str::to_string));
                    }
                }
                "id" => {
                    if let Some(value) = value {
                        attrs.id = Some(value);
                    }
                }
                _ => {
                    if let Some((_, existing)) =
                        attrs.rest.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(&key))
                    {
                        *existing = value;
                    } else {
                        attrs.rest.push((key, value));
                    }
                }
            }
        }
        any = true;
        if !rest.starts_with([' ', '\t', '}']) {
            return None;
        }
    }
}

pub(crate) fn parse_fence_info(
    src: &str,
    start: usize,
    end: usize,
) -> (Option<String>, Attrs, Option<Diagnostic>) {
    let mut pos = start;
    let mut end = end;
    while pos < end && is_sp(src.as_bytes()[pos] as char) {
        pos += 1;
    }
    while pos < end && is_sp(src.as_bytes()[end - 1] as char) {
        end -= 1;
    }
    if pos == end {
        return (None, Attrs::default(), None);
    }
    let (lang, lang_loc) = if src[pos .. end].starts_with('{') {
        (None, None)
    } else {
        let lang_start = pos;
        let lang_end =
            src[pos .. end].find(|c: char| is_sp(c) || c == '{').map_or(end, |i| pos + i);
        let lang = src[pos .. lang_end].to_string();
        pos = lang_end;
        (Some(lang), Some(Loc::new(lang_start, lang_end)))
    };
    while pos < end && is_sp(src.as_bytes()[pos] as char) {
        pos += 1;
    }
    if pos == end {
        return (lang, Attrs::default(), None);
    }
    if src[pos .. end].starts_with("{=") {
        let diag = if let (Some(lang), Some(lang_loc)) = (lang.clone(), lang_loc) {
            Some(Diagnostic::fence_lang_and_directive(
                Loc { start: pos, end: src[pos .. end].find('}').map_or(end, |i| pos + i + 1) },
                lang_loc,
                &lang,
            ))
        } else {
            None
        };
        return (lang, Attrs::default(), diag);
    }
    let Some((attrs, aend)) =
        parse_attrs(src, pos).filter(|(_, aend)| *aend <= end && !crosses_comment(src, pos, *aend))
    else {
        return (
            lang,
            Attrs::default(),
            Some(Diagnostic::unreadable_fence_info(Loc::new(pos, end))),
        );
    };
    let trailing = src[aend .. end].find(|c: char| !is_sp(c)).map(|i| aend + i);
    if let Some(trailing) = trailing {
        return (lang, attrs, Some(Diagnostic::trailing_fence_info(Loc::new(trailing, end))));
    }
    (lang, attrs, None)
}
