//! Core services shared by every diagram type.
//!
//! The core is deliberately diagram-agnostic. It knows about fonts, pixel
//! geometry, SVG, PNG/PDF and the HTML bundle, but nothing about swimlanes,
//! lifelines or any other diagram vocabulary. That knowledge lives in the
//! diagram-type plugins (see [`crate::plugin`]), which turn a source file
//! into [`html::Section`]s — a key, a label and an SVG document.
//!
//! Because every plugin produces SVG, every plugin gets PNG, PDF and the
//! interactive HTML bundle for free.

pub mod attr;
pub mod formats;
pub mod geom;
pub mod html;
pub mod overlay;
pub mod svg;
pub mod view;

pub use html::Section;

/// The value of an on/off attribute such as `bold`: on when bare (`None`),
/// off for `false`, `no`, `off` or `0` (any case), on for anything else.
pub fn flag(value: Option<&str>) -> bool {
    match value {
        None => true,
        Some(value) => !matches!(
            value.to_ascii_lowercase().as_str(),
            "false" | "no" | "off" | "0"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::flag;

    #[test]
    fn a_flag_is_on_when_bare_and_off_when_denied() {
        assert!(flag(None));
        assert!(flag(Some("yes")) && flag(Some("true")));
        for off in ["false", "No", "OFF", "0"] {
            assert!(!flag(Some(off)), "{off}");
        }
    }
}
