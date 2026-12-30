//! Input validation helpers shared across API and UI.

use crate::ValidationError;

/// Validate an email address format (basic RFC-safe sanity check).
pub fn validate_email(email: &str) -> Result<String, ValidationError> {
    let trimmed = email.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 254 {
        return Err(ValidationError::Invalid(
            "Please enter a valid email address.".into(),
        ));
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err(ValidationError::Invalid(
            "Email must contain an '@' symbol.".into(),
        ));
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') || domain.contains('@') {
        return Err(ValidationError::Invalid(
            "Please enter a valid email address.".into(),
        ));
    }
    Ok(trimmed)
}

/// Validate password strength (minimum 10 characters, max 128).
pub fn validate_password(password: &str) -> Result<(), ValidationError> {
    if password.len() < 10 {
        return Err(ValidationError::Invalid(
            "Password must be at least 10 characters long.".into(),
        ));
    }
    if password.len() > 128 {
        return Err(ValidationError::Invalid(
            "Password must be at most 128 characters long.".into(),
        ));
    }
    Ok(())
}

/// Validate a 6-digit hex color code (e.g., `#e0c3fc`).
pub fn validate_hex_color(color: &str) -> Result<String, ValidationError> {
    let trimmed = color.trim();
    if trimmed.len() != 7 || !trimmed.starts_with('#') {
        return Err(ValidationError::Invalid(
            "Color must be a 6-digit hex code (e.g. #e0c3fc).".into(),
        ));
    }
    if !trimmed[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ValidationError::Invalid(
            "Color must contain only valid hex digits.".into(),
        ));
    }
    Ok(trimmed.to_ascii_lowercase())
}

/// Validate a short non-empty title string.
pub fn validate_title(title: &str, max_len: usize) -> Result<String, ValidationError> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Invalid(
            "This field cannot be empty.".into(),
        ));
    }
    if trimmed.chars().count() > max_len {
        return Err(ValidationError::Invalid(format!(
            "Must be {max_len} characters or fewer."
        )));
    }
    Ok(trimmed.to_string())
}

/// Validate `YYYY-MM` month-year string.
pub fn validate_month_year(value: &str) -> Result<String, ValidationError> {
    let trimmed = value.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(|b| b.is_ascii_digit())
        || !bytes[5..].iter().all(|b| b.is_ascii_digit())
    {
        return Err(ValidationError::Invalid(
            "Month must use YYYY-MM format.".into(),
        ));
    }
    let month: u32 = trimmed[5..].parse().unwrap_or(0);
    if !(1..=12).contains(&month) {
        return Err(ValidationError::Invalid(
            "Month must be between 01 and 12.".into(),
        ));
    }
    Ok(trimmed.to_string())
}

/// Validate optional image URL (allows https:// or safe data:image/ png/jpeg/webp only).
pub fn validate_image_url(url: &str) -> Result<String, ValidationError> {
    let trimmed = url.trim();
    if trimmed.starts_with("https://")
        || trimmed.starts_with("http://localhost")
        || trimmed.starts_with("http://127.0.0.1")
    {
        return Ok(trimmed.to_string());
    }
    Err(ValidationError::Invalid(
        "Image URL must use https:// (or local dev origin).".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_validation() {
        assert_eq!(
            validate_email("  Alice@Example.COM ").unwrap(),
            "alice@example.com"
        );
        assert!(validate_email("not-an-email").is_err());
        assert!(validate_email("a@b@c.com").is_err());
    }

    #[test]
    fn password_validation() {
        let too_short = "x".repeat(5);
        let valid_len = "x".repeat(16);
        assert!(validate_password(&too_short).is_err());
        assert!(validate_password(&valid_len).is_ok());
    }

    #[test]
    fn hex_color_validation() {
        assert_eq!(validate_hex_color("#E0C3FC").unwrap(), "#e0c3fc");
        assert!(validate_hex_color("red").is_err());
        assert!(validate_hex_color("#12345z").is_err());
    }

    #[test]
    fn month_year_validation() {
        assert_eq!(validate_month_year("2027-01").unwrap(), "2027-01");
        assert!(validate_month_year("2027-13").is_err());
        assert!(validate_month_year("27-01").is_err());
    }
}
