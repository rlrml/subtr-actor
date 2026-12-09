//! Ordering values by their `Debug` text without allocating.
//!
//! Several stats paths sort players (and a few enums) by
//! `format!("{:?}", value)` to get a stable, deterministic order. Building a
//! `String` per key on every frame showed up in profiles, so [`DebugKey`]
//! formats into a stack buffer instead and only spills to the heap for long
//! text. It orders exactly like the `String` it replaces.

use std::cmp::Ordering;
use std::fmt::{self, Debug, Write};

/// Stack capacity, in bytes. Every `boxcars::RemoteId` variant's Debug text
/// fits in practice, except PlayStation ids with long names, which spill.
const INLINE_CAPACITY: usize = 160;

/// A value's `Debug` text, usable as a sort key. Compares like
/// `format!("{:?}", value)`.
pub(crate) struct DebugKey {
    len: usize,
    inline: [u8; INLINE_CAPACITY],
    spilled: Option<String>,
}

impl DebugKey {
    pub(crate) fn of<T: Debug + ?Sized>(value: &T) -> Self {
        let mut key = Self {
            len: 0,
            inline: [0; INLINE_CAPACITY],
            spilled: None,
        };
        write!(key, "{value:?}").expect("writing Debug text to a DebugKey cannot fail");
        key
    }

    fn as_bytes(&self) -> &[u8] {
        match &self.spilled {
            Some(text) => text.as_bytes(),
            None => &self.inline[..self.len],
        }
    }
}

impl Write for DebugKey {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if let Some(spilled) = &mut self.spilled {
            spilled.push_str(text);
            return Ok(());
        }
        let end = self.len + text.len();
        if end <= INLINE_CAPACITY {
            self.inline[self.len..end].copy_from_slice(text.as_bytes());
            self.len = end;
        } else {
            let mut spilled = String::with_capacity(end);
            spilled.push_str(
                std::str::from_utf8(&self.inline[..self.len])
                    .expect("inline bytes are whole str writes"),
            );
            spilled.push_str(text);
            self.spilled = Some(spilled);
        }
        Ok(())
    }
}

impl PartialEq for DebugKey {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl Eq for DebugKey {}

impl PartialOrd for DebugKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DebugKey {
    fn cmp(&self, other: &Self) -> Ordering {
        // `str` orders by bytes, so this matches comparing the Debug `String`s.
        self.as_bytes().cmp(other.as_bytes())
    }
}

/// Compares two values by their `Debug` text, like
/// `format!("{:?}", a).cmp(&format!("{:?}", b))`.
pub(crate) fn cmp_debug<T: Debug + ?Sized>(a: &T, b: &T) -> Ordering {
    DebugKey::of(a).cmp(&DebugKey::of(b))
}

/// Compares two player ids by their `Debug` text, like [`cmp_debug`], without
/// formatting them in the common cases: numeric ids (Steam, Xbox, QQ,
/// split-screen), Epic ids made of characters `Debug` leaves as they are, and
/// console ids that differ in `online_id` or in a plain `name`.
pub(crate) fn cmp_player_ids(a: &boxcars::RemoteId, b: &boxcars::RemoteId) -> Ordering {
    use boxcars::RemoteId;

    match (a, b) {
        (RemoteId::Steam(a), RemoteId::Steam(b))
        | (RemoteId::Xbox(a), RemoteId::Xbox(b))
        | (RemoteId::QQ(a), RemoteId::QQ(b)) => cmp_decimal(*a, *b),
        (RemoteId::SplitScreen(a), RemoteId::SplitScreen(b)) => {
            cmp_decimal(u64::from(*a), u64::from(*b))
        }
        (RemoteId::Epic(a), RemoteId::Epic(b))
            if is_plain_debug_text(a) && is_plain_debug_text(b) =>
        {
            // Both render as `Epic("…")`. With no escapes, the texts differ
            // only inside the quotes, and the closing `"` sorts below every
            // plain character, so a prefix sorts first, as with `str`.
            a.as_bytes().cmp(b.as_bytes())
        }
        // Console ids render `online_id` first, followed by `,`, which also
        // sorts below every digit.
        (RemoteId::PlayStation(a), RemoteId::PlayStation(b)) if a.online_id != b.online_id => {
            cmp_decimal(a.online_id, b.online_id)
        }
        (RemoteId::Switch(a), RemoteId::Switch(b)) if a.online_id != b.online_id => {
            cmp_decimal(a.online_id, b.online_id)
        }
        (RemoteId::PsyNet(a), RemoteId::PsyNet(b)) if a.online_id != b.online_id => {
            cmp_decimal(a.online_id, b.online_id)
        }
        // With equal `online_id`s, the quoted `name` decides next, as for Epic.
        (RemoteId::PlayStation(a), RemoteId::PlayStation(b))
            if a.name != b.name && is_plain_debug_text(&a.name) && is_plain_debug_text(&b.name) =>
        {
            a.name.as_bytes().cmp(b.name.as_bytes())
        }
        _ if a == b => Ordering::Equal,
        _ => match (variant_name(a), variant_name(b)) {
            // No variant name is a prefix of another, so different variants
            // order by name alone.
            (Some(a_name), Some(b_name)) if a_name != b_name => a_name.cmp(b_name),
            _ => cmp_debug(a, b),
        },
    }
}

/// Orders two numbers by their decimal text. The text is followed by `)` or
/// `,`, which sort below every digit, so a prefix sorts first, as with `str`.
fn cmp_decimal(a: u64, b: u64) -> Ordering {
    let mut a_digits = [0u8; 20];
    let mut b_digits = [0u8; 20];
    let a_text = decimal_digits(a, &mut a_digits);
    let b_text = decimal_digits(b, &mut b_digits);
    a_text.cmp(b_text)
}

fn decimal_digits(mut value: u64, buffer: &mut [u8; 20]) -> &[u8] {
    let mut start = buffer.len();
    loop {
        start -= 1;
        buffer[start] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    &buffer[start..]
}

/// Whether `Debug` renders every character of `text` as itself, and each sorts
/// above the closing quote.
fn is_plain_debug_text(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_graphic() && byte > b'"' && byte != b'\\')
}

fn variant_name(id: &boxcars::RemoteId) -> Option<&'static str> {
    use boxcars::RemoteId;

    Some(match id {
        RemoteId::PlayStation(_) => "PlayStation",
        RemoteId::PsyNet(_) => "PsyNet",
        RemoteId::SplitScreen(_) => "SplitScreen",
        RemoteId::Steam(_) => "Steam",
        RemoteId::Switch(_) => "Switch",
        RemoteId::Xbox(_) => "Xbox",
        RemoteId::QQ(_) => "QQ",
        RemoteId::Epic(_) => "Epic",
        _ => return None,
    })
}

#[cfg(test)]
#[path = "debug_key_tests.rs"]
mod tests;
