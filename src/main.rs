use std::{
    io::{self, Read as _, Write as _},
    time::Instant,
};

use annotate_snippets::{Renderer, renderer::DecorStyle};
use anstream::eprintln;
use mica::{parse_flags, render_with_diagnostics, report::render_report};

fn main() -> io::Result<()> {
    let config = match parse_flags(std::env::args().skip(1)) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(2);
        }
    };
    let mut src = String::new();
    io::stdin().read_to_string(&mut src)?;
    let start = Instant::now();
    let (html, diags) = render_with_diagnostics(&src);
    let mut stdout = io::stdout().lock();
    stdout.write_all(html.as_bytes())?;
    stdout.flush()?;
    drop(stdout);
    let report = render_report(
        &src,
        "<stdin>",
        &diags,
        &config,
        &Renderer::styled().decor_style(DecorStyle::Unicode),
    );
    if !report.is_empty() {
        eprintln!("{report}");
    }
    let elapsed = start.elapsed();
    eprintln!(
        "finished {} bytes in {:?} = {} byte/s",
        src.len(),
        elapsed,
        src.len() as f64 / elapsed.as_secs_f64()
    );
    if config.any_denied(&diags) {
        std::process::exit(1);
    }
    Ok(())
}
