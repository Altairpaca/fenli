use crate::error::{CoreError, CoreResult};

/// Number of fractional digits for a currency's minor unit.
pub fn minor_digits(currency: &str) -> u32 {
    match currency.to_ascii_uppercase().as_str() {
        "JPY" | "KRW" | "VND" | "CLP" | "ISK" | "UGX" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

pub fn is_valid_currency(currency: &str) -> bool {
    currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase())
}

pub fn validate_currency(currency: &str) -> CoreResult<()> {
    if is_valid_currency(currency) {
        Ok(())
    } else {
        Err(CoreError::InvalidCurrency(currency.to_string()))
    }
}

/// Parse a human decimal amount such as "12.34" or "-8" into minor units.
/// Never uses floating point. Rejects more fractional digits than the currency allows.
pub fn parse_decimal_to_minor(input: &str, currency: &str) -> CoreResult<i64> {
    validate_currency(currency)?;
    let digits = minor_digits(currency) as usize;
    let s = input.trim().replace([',', '_'], "");
    if s.is_empty() {
        return Err(CoreError::InvalidAmount("empty amount".into()));
    }
    let (negative, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(&s)),
    };
    if body.is_empty() || body.matches('.').count() > 1 {
        return Err(CoreError::InvalidAmount(format!("invalid amount: {input}")));
    }
    let (whole, frac) = match body.split_once('.') {
        Some((w, f)) => (w, f),
        None => (body, ""),
    };
    if whole.is_empty() && frac.is_empty() {
        return Err(CoreError::InvalidAmount(format!("invalid amount: {input}")));
    }
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return Err(CoreError::InvalidAmount(format!("invalid amount: {input}")));
    }
    if frac.len() > digits {
        return Err(CoreError::InvalidAmount(format!(
            "too many fractional digits for {currency}: {input}"
        )));
    }
    let whole_val: i128 = if whole.is_empty() {
        0
    } else {
        whole
            .parse()
            .map_err(|_| CoreError::InvalidAmount(format!("amount overflow: {input}")))?
    };
    let mut frac_padded = frac.to_string();
    while frac_padded.len() < digits {
        frac_padded.push('0');
    }
    let frac_val: i128 = if digits == 0 || frac_padded.is_empty() {
        0
    } else {
        frac_padded
            .parse()
            .map_err(|_| CoreError::InvalidAmount(format!("invalid amount: {input}")))?
    };
    let factor = 10i128.pow(digits as u32);
    let mut minor = whole_val
        .checked_mul(factor)
        .and_then(|v| v.checked_add(frac_val))
        .ok_or_else(|| CoreError::InvalidAmount(format!("amount overflow: {input}")))?;
    if negative {
        minor = -minor;
    }
    i64::try_from(minor)
        .map_err(|_| CoreError::InvalidAmount(format!("amount out of range: {input}")))
}

/// Format minor units as a plain decimal string (no thousands separator, no currency symbol).
pub fn format_minor(amount_minor: i64, currency: &str) -> String {
    let digits = minor_digits(currency) as usize;
    let negative = amount_minor < 0;
    let abs = (amount_minor as i128).unsigned_abs();
    if digits == 0 {
        return format!("{}{}", if negative { "-" } else { "" }, abs);
    }
    let factor = 10u128.pow(digits as u32);
    let whole = abs / factor;
    let frac = abs % factor;
    format!(
        "{}{}.{:0width$}",
        if negative { "-" } else { "" },
        whole,
        frac,
        width = digits
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cny_amounts_without_floats() {
        assert_eq!(parse_decimal_to_minor("12.34", "CNY").unwrap(), 1234);
        assert_eq!(parse_decimal_to_minor("12.3", "CNY").unwrap(), 1230);
        assert_eq!(parse_decimal_to_minor("12", "CNY").unwrap(), 1200);
        assert_eq!(parse_decimal_to_minor("-0.01", "CNY").unwrap(), -1);
        assert_eq!(parse_decimal_to_minor("1,234.56", "CNY").unwrap(), 123456);
        assert_eq!(parse_decimal_to_minor("100", "JPY").unwrap(), 100);
        assert!(parse_decimal_to_minor("1.234", "CNY").is_err());
        assert!(parse_decimal_to_minor("abc", "CNY").is_err());
        assert!(parse_decimal_to_minor("1.2", "cny").is_err());
    }

    #[test]
    fn formats_minor_units() {
        assert_eq!(format_minor(1234, "CNY"), "12.34");
        assert_eq!(format_minor(-1, "CNY"), "-0.01");
        assert_eq!(format_minor(100, "JPY"), "100");
        assert_eq!(format_minor(1234567, "KWD"), "1234.567");
    }
}
