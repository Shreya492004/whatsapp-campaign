//! Phone and email helpers: `normalizePhone` / `isValidPhone`
//! (services/whatsappService.ts), `maskPhone` (services/serviceUtils.ts),
//! `isValidEmail` / `normalizeEmail` (utils/format.ts).

pub use crate::auth::service::{is_valid_email, is_valid_phone, normalize_email};
pub use crate::whatsapp::normalize_phone;

/// `maskPhone`: "+91 98200 12345" → "+91 ••••••345".
pub fn mask_phone(phone: &str) -> String {
    let trimmed = phone.trim();
    let compact: String = phone
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '(' && *c != ')' && *c != '-')
        .collect();
    let first_part = trimmed.split_whitespace().next().unwrap_or("");
    let country =
        if trimmed.starts_with('+') && first_part.chars().count() <= 4 && trimmed.contains(' ') {
            first_part
        } else {
            ""
        };
    let digits: String = compact.chars().filter(char::is_ascii_digit).collect();
    let country_digits = country.chars().filter(char::is_ascii_digit).count() as i64;
    let hidden = (digits.len() as i64 - country_digits - 3).max(4) as usize;
    let last3: String = digits
        .chars()
        .skip(digits.len().saturating_sub(3))
        .collect();
    format!("{country} {}{last3}", "•".repeat(hidden))
        .trim()
        .to_owned()
}
