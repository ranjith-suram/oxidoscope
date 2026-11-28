// `?` early exits, `let … else`, and an `if let` with an early return.
//
// parse_header: entry → let-else branch (else → return) → two `?` statements, both with a
// dashed edge to the shared "early return (?)" → `if let` (Some(v) → return) → tail → return.

pub fn parse_header(line: &str) -> Result<Header, Error> {
    let Some((name, value)) = line.split_once(':') else {
        return Err(Error::MissingColon);
    };
    let name = name.trim().parse::<Name>()?;
    let value = decode(value.trim())?;
    if let Some(v) = known_override(&name) {
        return Ok(Header { name, value: v });
    }
    Ok(Header { name, value })
}

// Linear with several `?`: under C1 these merge into one block with one error edge.
fn read_all(paths: &[&str]) -> io::Result<String> {
    let a = fs::read_to_string(paths[0])?;
    let b = fs::read_to_string(paths[1])?;
    let c = fs::read_to_string(paths[2])?;
    let joined = format!("{a}{b}{c}");
    Ok(joined)
}
