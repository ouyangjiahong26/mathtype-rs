//! Hex for the equation stream the object server hands back.
//!
//! Automation passes strings, not byte arrays; the server writes the stream as lower-case hex
//! and the add-in decodes it before putting it on the clipboard.

use crate::i18n::{Text, t};

/// Decode a hex string into bytes.
pub fn decode(text: &str) -> Result<Vec<u8>, String> {
    let text = text.trim();
    if text.len() % 2 != 0 {
        return Err(t!(Text::HexOddLength).to_owned());
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    let mut digits = text.bytes();
    while let (Some(high), Some(low)) = (digits.next(), digits.next()) {
        bytes.push((nibble(high)? << 4) | nibble(low)?);
    }
    Ok(bytes)
}

fn nibble(digit: u8) -> Result<u8, String> {
    match digit {
        b'0'..=b'9' => Ok(digit - b'0'),
        b'a'..=b'f' => Ok(digit - b'a' + 10),
        b'A'..=b'F' => Ok(digit - b'A' + 10),
        _ => Err(t!(Text::HexNotDigit, character = char::from(digit))),
    }
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn hex_round_trips_to_the_original_bytes() {
        assert_eq!(decode("00ff10Ab").unwrap(), vec![0x00, 0xff, 0x10, 0xab]);
        assert_eq!(decode("  ").unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn odd_length_and_non_hex_are_refused() {
        assert!(decode("abc").is_err());
        assert!(decode("zz").is_err());
    }
}
