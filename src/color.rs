use anyhow::{bail, Result};

pub fn name_for(r: u8, g: u8, b: u8) -> String {
    match (r, g, b) {
        (255, 0,   0)   => "red".into(),
        (0,   255, 0)   => "green".into(),
        (0,   0,   255) => "blue".into(),
        (255, 255, 255) => "white".into(),
        (255, 255, 0)   => "yellow".into(),
        (0,   255, 255) => "cyan".into(),
        (255, 0,   255) => "magenta".into(),
        (255, 165, 0)   => "orange".into(),
        (128, 0,   128) => "purple".into(),
        (255, 192, 203) => "pink".into(),
        _               => format!("#{r:02X}{g:02X}{b:02X}"),
    }
}

pub fn parse(s: &str) -> Result<(u8, u8, u8)> {
    let s = s.trim().to_ascii_lowercase();

    match s.as_str() {
        "red" => return Ok((255, 0, 0)),
        "green" => return Ok((0, 255, 0)),
        "blue" => return Ok((0, 0, 255)),
        "white" => return Ok((255, 255, 255)),
        "black" | "off" => return Ok((0, 0, 0)),
        "yellow" => return Ok((255, 255, 0)),
        "cyan" | "aqua" => return Ok((0, 255, 255)),
        "magenta" | "fuchsia" => return Ok((255, 0, 255)),
        "orange" => return Ok((255, 165, 0)),
        "purple" => return Ok((128, 0, 128)),
        "pink" => return Ok((255, 192, 203)),
        _ => {}
    }

    // #RRGGBB or RRGGBB
    let hex = s.strip_prefix('#').unwrap_or(&s);
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&hex[0..2], 16)?;
        let g = u8::from_str_radix(&hex[2..4], 16)?;
        let b = u8::from_str_radix(&hex[4..6], 16)?;
        return Ok((r, g, b));
    }

    // rgb(R,G,B)
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() == 3 {
            let r: u8 = parts[0].trim().parse()?;
            let g: u8 = parts[1].trim().parse()?;
            let b: u8 = parts[2].trim().parse()?;
            return Ok((r, g, b));
        }
    }

    bail!(
        "unknown color '{s}' — use a name (red, green, blue, white, yellow, cyan, magenta, \
         orange, purple, pink) or hex (#RRGGBB) or rgb(R,G,B)"
    )
}
