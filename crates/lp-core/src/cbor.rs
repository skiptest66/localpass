//! CBOR helpers. Every structure that is encrypted, signed or sent over the
//! wire goes through these so limits and error mapping stay in one place.

use serde::Serialize;
use serde::de::DeserializeOwned;
use zeroize::Zeroizing;

use crate::{CoreError, Result};

pub fn to_vec<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    ciborium::ser::into_writer(value, &mut out).map_err(|e| CoreError::Encode(e.to_string()))?;
    Ok(out)
}

/// The length of `value`'s encoding, without producing it.
pub(crate) fn encoded_len<T: Serialize + ?Sized>(value: &T) -> Result<usize> {
    struct Counter(usize);
    impl std::io::Write for Counter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut counter = Counter(0);
    ciborium::ser::into_writer(value, &mut counter)
        .map_err(|e| CoreError::Encode(e.to_string()))?;
    Ok(counter.0)
}

/// [`to_vec`] for plaintext: the buffer is wiped on drop and never reallocates, which would leave
/// unwiped copies in freed memory.
pub(crate) fn to_secret_vec<T: Serialize + ?Sized>(value: &T) -> Result<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::with_capacity(encoded_len(value)?));
    ciborium::ser::into_writer(value, &mut *out).map_err(|e| CoreError::Encode(e.to_string()))?;
    Ok(out)
}

pub fn from_slice<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    // ciborium copies strings through this buffer. As long as the input, it delivers each string
    // in one chunk, so the result never grows and leaves unwiped pieces behind.
    let mut scratch = Zeroizing::new(vec![0u8; bytes.len()]);
    ciborium::de::from_reader_with_buffer(bytes, &mut scratch[..])
        .map_err(|e| CoreError::Malformed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FieldValue;

    #[test]
    fn secret_encoding_is_identical_and_never_reallocates() {
        for value in [
            FieldValue::Null,
            FieldValue::Text("pä€🔑".repeat(3000)),
            FieldValue::List(vec!["a".repeat(23), "b".repeat(24), "c".repeat(70_000)]),
        ] {
            let secret = to_secret_vec(&value).unwrap();
            assert_eq!(*secret, to_vec(&value).unwrap());
            // Growing would at least double the capacity.
            assert_eq!(
                secret.capacity(),
                Vec::<u8>::with_capacity(secret.len()).capacity()
            );
        }
    }

    #[test]
    fn long_multibyte_text_round_trips() {
        for pad in 0..4 {
            let text = format!("{}{}", "x".repeat(pad), "ä€🔑".repeat(2000));
            let bytes = to_vec(&text).unwrap();
            assert_eq!(from_slice::<String>(&bytes).unwrap(), text);
        }
    }
}
