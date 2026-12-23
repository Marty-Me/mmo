//! The secret that lets invited players in, as a code people can pass on.

use core::fmt;
use core::str::FromStr;

use lightyear::netcode::{Key, generate_key};

/// Everyone who has it can join, so only share it with people you trust.
/// It does not tell players apart; that needs accounts.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct JoinKey(Key);

#[derive(Debug, PartialEq, Eq)]
pub struct InvalidJoinCode;

impl JoinKey {
    /// Publicly known, so it keeps nobody out. Only for a server on your own computer.
    pub const LOCAL_ONLY: Self = Self([0; 32]);

    pub fn random() -> Self {
        Self(generate_key())
    }

    pub fn bytes(self) -> Key {
        self.0
    }
}

/// The join code: 64 hexadecimal digits.
impl fmt::Display for JoinKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// Hidden, so that it does not end up in logs by accident.
impl fmt::Debug for JoinKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JoinKey(hidden)")
    }
}

impl FromStr for JoinKey {
    type Err = InvalidJoinCode;

    fn from_str(code: &str) -> Result<Self, Self::Err> {
        let code = code.trim().as_bytes();
        let mut key = Key::default();
        if code.len() != 2 * key.len() {
            return Err(InvalidJoinCode);
        }
        for (byte, &[high, low]) in key.iter_mut().zip(code.as_chunks().0) {
            let digit = |digit: u8| char::from(digit).to_digit(16).ok_or(InvalidJoinCode);
            *byte = (digit(high)? * 16 + digit(low)?) as u8;
        }
        Ok(Self(key))
    }
}

impl fmt::Display for InvalidJoinCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a join code is 64 characters long, using only 0-9 and a-f")
    }
}

impl core::error::Error for InvalidJoinCode {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_survives_being_copied() {
        let key = JoinKey::random();
        assert_ne!(key, JoinKey::random());
        assert_eq!(format!(" {key}\r\n").parse(), Ok(key));
        assert_eq!(key.to_string().to_uppercase().parse(), Ok(key));
    }

    #[test]
    fn damaged_codes_are_refused() {
        let code = JoinKey::random().to_string();
        let not_hex = format!("+{}", &code[1..]);
        let not_ascii = format!("é{}", &code[2..]);
        for damaged in ["", &code[1..], &not_hex, &not_ascii] {
            assert_eq!(damaged.parse::<JoinKey>(), Err(InvalidJoinCode));
        }
    }
}
