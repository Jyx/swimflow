//! Attribute lists shared by the diagram types: `[key = value, flag]`.

/// An attribute: `key = value` or a bare `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub key: String,
    pub value: Option<String>,
}

/// Anything that reads like an attribute. A diagram type whose
/// attributes carry more than a key and a value (venn keeps the line for
/// its diagnostics) implements this to share [`attr_value`].
pub trait Attribute {
    fn key(&self) -> &str;
    fn value(&self) -> Option<&str>;
}

impl Attribute for Attr {
    fn key(&self) -> &str {
        &self.key
    }

    fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
}

/// The value of the attribute `key` in `attrs`, if it has one. The last
/// occurrence wins.
pub fn attr_value<'a, A: Attribute>(attrs: &'a [A], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .rev()
        .find(|attr| attr.key() == key)
        .and_then(Attribute::value)
}

/// A color attribute, with `none`/`transparent` meaning no paint and a
/// missing or empty value meaning `default`.
pub fn paint<'a>(value: Option<&'a str>, default: &'a str) -> &'a str {
    match value {
        Some(v) if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") => {
            "none"
        }
        Some(v) if !v.is_empty() => v,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attr(key: &str, value: Option<&str>) -> Attr {
        Attr {
            key: key.to_string(),
            value: value.map(str::to_string),
        }
    }

    #[test]
    fn the_last_attribute_wins() {
        let attrs = [attr("color", Some("red")), attr("color", Some("blue"))];
        assert_eq!(attr_value(&attrs, "color"), Some("blue"));
        assert_eq!(attr_value(&attrs, "fill"), None);
    }

    #[test]
    fn a_bare_flag_has_no_value() {
        assert_eq!(attr_value(&[attr("bold", None)], "bold"), None);
    }

    #[test]
    fn paint_falls_back_and_understands_none() {
        assert_eq!(paint(Some("red"), "black"), "red");
        assert_eq!(paint(Some(""), "black"), "black");
        assert_eq!(paint(None, "black"), "black");
        assert_eq!(paint(Some("Transparent"), "black"), "none");
        assert_eq!(paint(Some("NONE"), "black"), "none");
    }
}
