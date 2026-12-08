//! The pseudo-locale `en-XA` (SPEC-0369 behaviour 14): English text with accented letters and
//! about a third longer; the catalogue puts the whole message in brackets. Placeables (names,
//! paths, numbers) stay as they are, because Fluent passes only the message's own text here.

use std::borrow::Cow;

/// The accented form of `c`, or `c`.
fn accent(c: char) -> char {
    const FROM: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const TO: &str = "àƀçđéƒĝĥîĵķļɱñöþǫŕšţûṽŵẋýžÀƁÇĐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽ";
    FROM.chars()
        .position(|f| f == c)
        .and_then(|i| TO.chars().nth(i))
        .unwrap_or(c)
}

/// Accents the letters of `text` and pads it by a third of its letters with `·`.
pub(crate) fn transform(text: &str) -> Cow<'_, str> {
    let letters = text.chars().filter(char::is_ascii_alphabetic).count();
    if letters == 0 {
        return Cow::Borrowed(text);
    }
    let mut out: String = text.chars().map(accent).collect();
    out.extend(std::iter::repeat_n('·', letters.div_ceil(3)));
    Cow::Owned(out)
}
