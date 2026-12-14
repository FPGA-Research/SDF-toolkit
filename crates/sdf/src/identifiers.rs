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

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(r"u_inv\[0\]/A", "u_inv[0]/A")]
    #[case("plain", "plain")]
    fn unescape_drops_each_backslash(#[case] name: &str, #[case] expected: &str) {
        assert_eq!(sdf_unescape(name).unwrap(), expected);
    }

    #[rstest]
    fn unescape_rejects_a_trailing_backslash() {
        assert_eq!(
            sdf_unescape("x\\").unwrap_err().0,
            "SDF name 'x\\' ends in a backslash that escapes nothing"
        );
    }

    #[rstest]
    #[case("g[0].u_inv", r"g\[0\]\.u_inv")]
    #[case("a_b9", "a_b9")]
    #[case("é", r"\é")]
    fn escape_marks_every_special_character(#[case] name: &str, #[case] expected: &str) {
        assert_eq!(sdf_escape(name), expected);
    }

    #[rstest]
    #[case(r"top/u\/x/A", Divider::Slash, vec!["top", r"u\/x", "A"])]
    #[case("a.b", Divider::Dot, vec!["a", "b"])]
    #[case("", Divider::Dot, vec![""])]
    fn split_path_keeps_escaped_dividers(#[case] path: &str, #[case] divider: Divider, #[case] expected: Vec<&str>) {
        assert_eq!(split_path(path, divider), expected);
    }
}
