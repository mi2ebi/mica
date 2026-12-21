use annotate_snippets::{AnnotationKind, Group, Level, Renderer, Snippet};

use crate::diag::{Config, Diagnostic, Severity};

pub fn render_report(
    src: &str,
    path: &str,
    diags: &[Diagnostic],
    config: &Config,
    renderer: &Renderer,
) -> String {
    let groups: Vec<Group<'_>> = diags
        .iter()
        .filter_map(|d| {
            let level = match config.severity(d) {
                Severity::Allow => return None,
                Severity::Warn => Level::WARNING,
                Severity::Deny => Level::ERROR,
            };
            let mut snippet = Snippet::source(src).path(path);
            for primary in &d.primary {
                snippet = snippet.annotation(
                    AnnotationKind::Primary
                        .span(primary.loc.start .. primary.loc.end)
                        .label(primary.label.as_deref()),
                );
            }
            for sec in &d.secondary {
                snippet = snippet.annotation(
                    AnnotationKind::Context.span(sec.loc.start .. sec.loc.end).label(&sec.label),
                );
            }
            Some(level.primary_title(&d.message).id(d.code).element(snippet))
        })
        .collect();
    renderer.render(&groups)
}
