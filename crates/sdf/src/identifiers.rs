use crate::enums::Divider;
use crate::error::NameError;

pub fn sdf_unescape(name: &str) -> Result<String, NameError> {
    let mut chars = name.chars();
    let mut bare = String::with_capacity(name.len());
    while let Some(c) = chars.next() {
        if c == '\\' {
            let escaped = chars
                .next()
                .ok_or_else(|| NameError(format!("SDF name '{name}' ends in a backslash that escapes nothing")))?;
            bare.push(escaped);
        } else {
            bare.push(c);
        }
    }
    Ok(bare)
}

pub fn sdf_escape(name: &str) -> String {
    let mut escaped = String::with_capacity(name.len());
    for c in name.chars() {
        if !(c.is_ascii_alphanumeric() || c == '_') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Escape the bare port *name*, keeping a trailing `[n]` as the bit-select of an SDF port.
pub fn sdf_escape_port(name: &str) -> String {
    let bit_select = name.strip_suffix(']').and_then(|name| name.rsplit_once('['));
    match bit_select {
        Some((port, bit)) if !port.is_empty() && !bit.is_empty() && bit.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{}[{bit}]", sdf_escape(port))
        }
        _ => sdf_escape(name),
    }
}

pub fn split_path(path: &str, divider: Divider) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut escaped = false;
    for c in path.chars() {
        let current = parts.last_mut().expect("parts starts non-empty");
        if escaped {
            current.push(c);
            escaped = false;
        } else if c == '\\' {
            current.push(c);
            escaped = true;
        } else if c == divider.as_char() {
            parts.push(String::new());
        } else {
            current.push(c);
        }
    }
    parts
}
