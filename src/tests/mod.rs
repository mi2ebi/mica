use std::{
    fs,
    path::{Path, PathBuf},
};

mod block;
mod chars;
mod corpus;
mod diag;
mod inline;
mod lexer;
mod robust;

pub(crate) struct Case {
    pub(crate) path: PathBuf,
    pub(crate) input: String,
}
impl Case {
    pub(crate) fn sibling(&self, ext: &str) -> PathBuf { self.path.with_extension(ext) }

    pub(crate) fn name(&self) -> String { rel(&self.path).to_string() }
}

pub(crate) fn rel(p: &Path) -> std::path::Display<'_> {
    p.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap_or(p).display()
}

pub(crate) fn walk() -> Vec<Case> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/corpus");
    let mut paths = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("can't read {}: {e}", rel(&dir)))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "mic"))
        .collect::<Vec<_>>();
    paths.sort();
    assert!(!paths.is_empty(), "no .mic files in {}", rel(&dir));
    paths
        .into_iter()
        .map(|path| {
            let input = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", rel(&path)));
            Case { path, input }
        })
        .collect()
}
