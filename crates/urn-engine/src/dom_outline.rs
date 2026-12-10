// SPDX-License-Identifier: MPL-2.0
//! Developer-only page-provided DOM outline; never used for security decisions.
#[cfg(all(windows, feature = "servo-backend"))]
pub const OUTLINE_SCRIPT: &str = r#"
(() => {
  const root = document.documentElement;
  if (!root) return '';
  const stack = [[root, 0]], lines = [];
  while (stack.length && lines.length < 128) {
    const [element, depth] = stack.pop();
    const name = String(element.localName).slice(0, 64);
    if (/^[A-Za-z][A-Za-z0-9:_-]*$/.test(name))
      lines.push(' '.repeat(depth * 2) + name);
    if (depth < 8) {
      const children = element.children;
      const count = Math.min(children.length, 128 - lines.length - stack.length);
      for (let i = count - 1; i >= 0; --i) stack.push([children[i], depth + 1]);
    }
  }
  return lines.join('\n');
})()
"#;

/// Validate the page result again on the host. No attributes, values, text,
/// arbitrary markup, terminal escapes, or page-controlled error messages.
pub fn validate_outline(input: &str) -> Option<String> {
    if input.len() > 128 * 82 {
        return None;
    }
    if input.is_empty() {
        return Some(String::new());
    }
    let mut count = 0;
    let mut previous = 0;
    for line in input.split('\n') {
        count += 1;
        if count > 128 {
            return None;
        }
        let name = line.trim_start_matches(' ');
        let indent = line.len() - name.len();
        if indent > 16
            || indent % 2 != 0
            || (count == 1 && indent != 0)
            || (count > 1 && indent > previous + 2)
            || name.is_empty()
            || name.len() > 64
            || !name.as_bytes()[0].is_ascii_alphabetic()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-'))
        {
            return None;
        }
        previous = indent;
    }
    Some(input.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_and_grammar() {
        assert_eq!(
            validate_outline("html\n  body\n    main\n      input").as_deref(),
            Some("html\n  body\n    main\n      input")
        );
        for bad in [
            "html\n    body",
            "html\n  input value=secret",
            "<html>",
            "html\n  a\u{202e}",
            "html\n  x\r",
            " html",
        ] {
            assert!(validate_outline(bad).is_none(), "{bad:?}");
        }
        assert!(validate_outline(&vec!["html"; 129].join("\n")).is_none());
        assert!(validate_outline(&"a".repeat(65)).is_none());
    }
}
