//! Origin Engine CSS values: the value lexer ([`tokens`]) and `calc()`,
//! the math functions and units ([`calc`]), shared by og-ui's documents
//! and style packs.

pub mod calc;
pub mod color;
mod srgba;
mod tokens;

pub use srgba::{Srgba, parse_color};
pub use tokens::{Tok, camel, describe, quoted, tok_text, tokens};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_reduce_and_color_parse_without_calc_size() {
        assert_eq!(
            calc::reduce("calc(100% - 2 * 6px)").unwrap(),
            "calc(100% - 12px)"
        );
        assert_eq!(calc::reduce("calc(0.5 * 100%)").unwrap(), "50%");
        let c = parse_color("#336699").expect("hex color");
        assert_eq!(c.rgb, [0x33, 0x66, 0x99]);
        assert!((c.alpha - 1.0).abs() < 1e-6);
    }
}
