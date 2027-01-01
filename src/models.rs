//! Request types and the validation of everything that comes from the browser or the model.

use crate::db::{Batch, Changes};
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<ChatMessage>,
    /// The user's local date, YYYY-MM-DD.
    pub today: String,
    /// The page is shown in Bengali.
    #[serde(default)]
    pub bengali: bool,
}

#[derive(Debug, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    #[serde(default)]
    pub text: String,
    /// A `data:image/...;base64,` URL.
    pub image: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StockEntry {
    pub article_number: String,
    pub quantity: i32,
    pub unit_price: Option<Value>,
    pub total_price: Option<Value>,
    pub imported_on: Option<String>,
    #[serde(default)]
    pub save_photo: bool,
}

impl StockEntry {
    /// `today` is used when no import date was given.
    pub fn checked(self, today: &str) -> Result<Batch> {
        let unit_price = self.unit_price.filter(|v| !v.is_null());
        let total_price = self.total_price.filter(|v| !v.is_null());
        ensure!(self.quantity > 0, "quantity must be above zero");
        ensure!(
            unit_price.is_some() != total_price.is_some(),
            "give exactly one of unit_price and total_price"
        );
        Ok(Batch {
            article_number: article_number(&self.article_number)?,
            quantity: self.quantity,
            unit_price: unit_price.as_ref().map(money).transpose()?,
            total_price: total_price.as_ref().map(money).transpose()?,
            imported_on: date(self.imported_on.as_deref().unwrap_or(today))?.to_string(),
        })
    }
}

/// An edit of one import, from the table or from the assistant.
#[derive(Debug, Default, Deserialize)]
pub struct ImportEdit {
    pub quantity: Option<i32>,
    pub unit_price: Option<Value>,
    pub total_price: Option<Value>,
    pub imported_on: Option<String>,
}

impl ImportEdit {
    pub fn checked(self) -> Result<Changes> {
        let unit_price = self.unit_price.filter(|v| !v.is_null());
        let total_price = self.total_price.filter(|v| !v.is_null());
        ensure!(
            unit_price.is_none() || total_price.is_none(),
            "give only one of unit_price and total_price"
        );
        ensure!(
            self.quantity.is_none_or(|q| q > 0),
            "quantity must be above zero"
        );
        if let Some(text) = &self.imported_on {
            date(text)?;
        }
        ensure!(
            self.quantity.is_some()
                || unit_price.is_some()
                || total_price.is_some()
                || self.imported_on.is_some(),
            "nothing to change"
        );
        Ok(Changes {
            quantity: self.quantity,
            unit_price: unit_price.as_ref().map(money).transpose()?,
            total_price: total_price.as_ref().map(money).transpose()?,
            imported_on: self.imported_on,
        })
    }
}

/// Bengali digits become 0-9, so the same number typed on either keyboard is one product.
pub fn article_number(raw: &str) -> Result<String> {
    let value: String = raw
        .trim()
        .to_uppercase()
        .chars()
        .map(|c| match c {
            '০'..='৯' => char::from(b'0' + (c as u32 - '০' as u32) as u8),
            _ => c,
        })
        .collect();
    ensure!(!value.is_empty(), "article number is empty");
    ensure!(value.len() <= 100, "article number is too long");
    Ok(value)
}

/// A non-negative amount with at most 2 decimals, kept as text so Postgres does the math.
pub fn money(value: &Value) -> Result<String> {
    let text = match value {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_string(),
        _ => bail!("price must be a number"),
    };
    let (whole, frac) = text.split_once('.').unwrap_or((&text, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    ensure!(
        digits(whole) && digits(frac) && frac.len() <= 2,
        "invalid price {text:?}: use digits with at most 2 decimals"
    );
    Ok(text)
}

/// Checks the shape only; Postgres rejects dates that do not exist.
pub fn date(text: &str) -> Result<&str> {
    let shape = text.len() == 10
        && text.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    ensure!(shape, "date must be YYYY-MM-DD");
    Ok(text)
}

/// Decodes a data URL. The type comes from the file's first bytes, not from the URL's claim.
pub fn image(data_url: &str) -> Result<(Vec<u8>, &'static str)> {
    let (_, data) = data_url
        .strip_prefix("data:image/")
        .and_then(|rest| rest.split_once(";base64,"))
        .context("image must be a base64 data URL")?;
    let bytes = STANDARD.decode(data).context("image is not valid base64")?;
    let mime = match bytes.as_slice() {
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => bail!("only JPEG, PNG and WebP images are supported"),
    };
    Ok((bytes, mime))
}

pub fn base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

pub fn data_url(bytes: &[u8], mime: &str) -> String {
    format!("data:{mime};base64,{}", base64(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn money_accepts_plain_amounts_only() {
        assert_eq!(money(&json!(250)).unwrap(), "250");
        assert_eq!(money(&json!("19.99")).unwrap(), "19.99");
        for bad in [
            json!(-1),
            json!("NaN"),
            json!("1,000"),
            json!("1.234"),
            json!("."),
            json!(null),
        ] {
            assert!(money(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_edit_needs_one_clear_change() {
        let edit = |raw| serde_json::from_value::<ImportEdit>(raw).unwrap().checked();
        assert!(edit(json!({ "quantity": 2 })).is_ok());
        for bad in [
            json!({}),
            json!({ "quantity": 0 }),
            json!({ "unit_price": 1, "total_price": 2 }),
            json!({ "imported_on": "today" }),
        ] {
            assert!(edit(bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn date_and_article_number() {
        assert!(date("2026-12-31").is_ok());
        for bad in ["today", "infinity", "31-12-2026", "2026/12/31"] {
            assert!(date(bad).is_err(), "{bad}");
        }
        assert_eq!(article_number("  ab-1 ").unwrap(), "AB-1");
        assert_eq!(article_number("ab-০১৯").unwrap(), "AB-019");
        assert!(article_number("   ").is_err());
    }

    #[test]
    fn image_checks_the_content() {
        let jpeg = data_url(&[0xFF, 0xD8, 0xFF, 0xE0], "image/jpeg");
        assert_eq!(image(&jpeg).unwrap().1, "image/jpeg");
        assert!(image(&data_url(b"<svg/>", "image/png")).is_err());
        assert!(image("https://example.com/a.jpg").is_err());
    }
}
