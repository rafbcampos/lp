use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};

const OBJECT_NODE_BYTES: usize = 640;
const FEWEST_MEMBERS_PER_NODE: usize = 5;
const ELEMENT_BYTES: usize = 64;

struct Weigh<'a> {
    left: &'a mut usize,
}

impl Weigh<'_> {
    fn take<E: Error>(&mut self, bytes: usize) -> Result<(), E> {
        match self.left.checked_sub(bytes) {
            Some(left) => {
                *self.left = left;
                Ok(())
            }
            None => Err(E::custom("it would take too much memory")),
        }
    }
}

impl<'de> DeserializeSeed<'de> for Weigh<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, source: D) -> Result<(), D::Error> {
        source.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Weigh<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "any value")
    }

    fn visit_bool<E: Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E: Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E: Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E: Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E: Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E: Error>(mut self, text: &str) -> Result<(), E> {
        self.take(ELEMENT_BYTES + text.len())
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut items: A) -> Result<(), A::Error> {
        while items.next_element_seed(Weigh { left: &mut *self.left })?.is_some() {
            self.take(ELEMENT_BYTES)?;
        }
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut members: A) -> Result<(), A::Error> {
        let mut count = 0_usize;
        while members.next_key_seed(Weigh { left: &mut *self.left })?.is_some() {
            if count.is_multiple_of(FEWEST_MEMBERS_PER_NODE) {
                self.take(OBJECT_NODE_BYTES)?;
            }
            count += 1;
            members.next_value_seed(Weigh { left: &mut *self.left })?;
        }
        Ok(())
    }
}

pub(crate) fn is_within(json: &[u8], bytes: usize) -> bool {
    let mut left = bytes;
    let mut source = serde_json::Deserializer::from_slice(json);
    Weigh { left: &mut left }.deserialize(&mut source).is_ok() && source.end().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_values_packed_tightly_weigh_far_more_than_their_text() {
        for item in ["{\"a\":0}", "[]", "0", "\"\"", "{\"a\":{\"a\":0}}"] {
            let text = format!("[{}]", vec![item; 10_000].join(","));
            assert!(is_within(text.as_bytes(), 20_000_000), "{item}");
            assert!(!is_within(text.as_bytes(), text.len()), "{item}");
        }
    }

    #[test]
    fn a_song_weighs_little_beside_the_limit_for_an_import() {
        let song = include_bytes!("../tests/fixtures/house-loop.json");
        assert!(is_within(song, 32 * song.len()));
    }

    #[test]
    fn what_is_not_json_is_refused() {
        for text in ["", "{", "[1,]", "{} {}"] {
            assert!(!is_within(text.as_bytes(), 1_000_000), "{text}");
        }
    }
}
