use std::io::{self, Read as _, Write as _};

use mica::render;

fn main() -> io::Result<()> {
    let mut src = String::new();
    io::stdin().read_to_string(&mut src)?;
    let html = render(&src);
    io::stdout().write_all(html.as_bytes())?;
    Ok(())
}
