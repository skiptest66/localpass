//! Secret field values kept sealed in RAM while the vault is unlocked, under a
//! fresh per-unlock key, and opened one field at a time.

use std::fmt;
use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use crate::crypto::{self, KEY_LEN, Key32, ProtectedKey32};
use crate::ids::ItemId;
use crate::model::{FieldValue, keys};
use crate::{Result, cbor};

/// A clone shares the keys, so it opens what the original sealed.
#[derive(Clone)]
pub struct MemSealer(Arc<Mutex<SealerKeys>>);

struct SealerKeys {
    enc: ProtectedKey32,
    mac: ProtectedKey32,
    /// The unprotected keys while someone uses them, so a batch unprotects them once.
    open: Weak<OpenKeys>,
}

/// The unprotected keys; wiped when the last user drops them.
struct OpenKeys {
    enc: Key32,
    mac: Key32,
}

impl OpenKeys {
    /// Allocated before the keys are written, so they never move.
    fn fill(write: impl FnOnce(&mut Self) -> Result<()>) -> Result<Arc<Self>> {
        let mut keys = Arc::new(Self {
            enc: Key32::from_bytes([0; KEY_LEN]),
            mac: Key32::from_bytes([0; KEY_LEN]),
        });
        write(Arc::get_mut(&mut keys).expect("not shared yet"))?;
        Ok(keys)
    }

    fn tag(&self, key: &str, cbor: &[u8]) -> [u8; 16] {
        let full = crypto::hmac_sha256(self.mac.as_bytes(), &[key.as_bytes(), &[0], cbor]);
        let mut tag = [0u8; 16];
        tag.copy_from_slice(&full[..16]);
        tag
    }
}

/// Keeps a state's sealing keys unprotected while it lives, for work on many values.
#[must_use = "the keys are closed again as soon as this is dropped"]
pub struct KeysOpen {
    _keys: Arc<OpenKeys>,
}

impl fmt::Debug for MemSealer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MemSealer(<redacted>)")
    }
}

#[derive(Clone)]
pub struct Sealed {
    ct: Box<[u8]>,
    tag: [u8; 16],
    hint: Option<Box<str>>,
}

impl Sealed {
    pub(crate) fn tag_matches(&self, tag: &[u8; 16]) -> bool {
        crypto::ct_eq(&self.tag, tag)
    }

    /// Last 4 characters of a card number, shown without opening it.
    pub fn hint(&self) -> Option<&str> {
        self.hint.as_deref()
    }
}

impl fmt::Debug for Sealed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sealed")
            .field("ct_len", &self.ct.len())
            .field("has_hint", &self.hint.is_some())
            .finish()
    }
}

#[derive(Clone, Debug)]
pub enum StoredValue {
    Plain(FieldValue),
    Sealed(Sealed),
}

/// An opened value; wiped when dropped.
pub struct Revealed(pub(crate) FieldValue);

impl Deref for Revealed {
    type Target = FieldValue;
    fn deref(&self) -> &FieldValue {
        &self.0
    }
}

impl Drop for Revealed {
    fn drop(&mut self) {
        self.0.wipe();
    }
}

impl fmt::Debug for Revealed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Revealed(<redacted>)")
    }
}

pub fn should_seal(key: &str) -> bool {
    keys::is_secret(key) || key == keys::NOTES || key.starts_with(keys::CUSTOM_PREFIX)
}

fn aad(item: &ItemId, key: &str) -> Vec<u8> {
    // Fixed-size id first, so id ‖ key is unambiguous.
    let mut out = item.0.as_bytes().to_vec();
    out.extend_from_slice(key.as_bytes());
    out
}

impl MemSealer {
    pub fn new() -> Result<Self> {
        let keys = OpenKeys::fill(|k| {
            crypto::fill_random(&mut k.enc.0)?;
            crypto::fill_random(&mut k.mac.0)
        })?;
        Ok(Self(Arc::new(Mutex::new(SealerKeys {
            enc: ProtectedKey32::new(&keys.enc)?,
            mac: ProtectedKey32::new(&keys.mac)?,
            open: Weak::new(),
        }))))
    }

    fn lock(&self) -> MutexGuard<'_, SealerKeys> {
        // No panic can leave the keys half changed, so a poisoned lock is still good.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keys(&self) -> Result<Arc<OpenKeys>> {
        let mut stored = self.lock();
        if let Some(open) = stored.open.upgrade() {
            return Ok(open);
        }
        let open = OpenKeys::fill(|k| {
            stored.enc.open_into(&mut k.enc)?;
            stored.mac.open_into(&mut k.mac)
        })?;
        stored.open = Arc::downgrade(&open);
        Ok(open)
    }

    pub fn open_keys(&self) -> Result<KeysOpen> {
        Ok(KeysOpen {
            _keys: self.keys()?,
        })
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub(crate) fn keys_are_open(&self) -> bool {
        self.lock().open.strong_count() > 0
    }

    pub fn store(&self, item: &ItemId, key: &str, value: &FieldValue) -> Result<StoredValue> {
        let sealable = matches!(
            value,
            FieldValue::Text(_) | FieldValue::List(_) | FieldValue::Custom(_)
        );
        if !should_seal(key) || !sealable {
            return Ok(StoredValue::Plain(value.clone()));
        }
        let cbor = cbor::to_secret_vec(value)?;
        let keys = self.keys()?;
        let ct = crypto::seal(&keys.enc, &aad(item, key), &cbor)?.into_boxed_slice();
        let hint = match value {
            FieldValue::Text(s) if key == keys::CARD_NUMBER => {
                let start = s.char_indices().rev().nth(3).map_or(0, |(i, _)| i);
                Some(s[start..].into())
            }
            _ => None,
        };
        Ok(StoredValue::Sealed(Sealed {
            ct,
            tag: keys.tag(key, &cbor),
            hint,
        }))
    }

    pub fn open(&self, item: &ItemId, key: &str, stored: &StoredValue) -> Result<Revealed> {
        match stored {
            StoredValue::Plain(v) => Ok(Revealed(v.clone())),
            StoredValue::Sealed(s) => {
                let cbor = crypto::open(&self.keys()?.enc, &aad(item, key), &s.ct)?;
                cbor::from_slice(&cbor).map(Revealed)
            }
        }
    }

    /// The tag of a stored value, computed from the plaintext only for a value kept plain.
    pub(crate) fn stored_tag(&self, key: &str, stored: &StoredValue) -> Result<[u8; 16]> {
        match stored {
            StoredValue::Sealed(s) => Ok(s.tag),
            StoredValue::Plain(v) => self.tag_of(key, v),
        }
    }

    /// The tag a value would get under `key`, to compare a candidate with a stored value.
    pub fn tag_of(&self, key: &str, value: &FieldValue) -> Result<[u8; 16]> {
        Ok(self.keys()?.tag(key, &cbor::to_secret_vec(value)?))
    }

    pub fn same(a: &StoredValue, b: &StoredValue) -> bool {
        match (a, b) {
            (StoredValue::Sealed(a), StoredValue::Sealed(b)) => crypto::ct_eq(&a.tag, &b.tag),
            (StoredValue::Plain(a), StoredValue::Plain(b)) => a == b,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CustomField;

    fn text(s: &str) -> FieldValue {
        FieldValue::Text(s.into())
    }

    fn custom(hidden: bool) -> FieldValue {
        FieldValue::Custom(CustomField {
            label: "pin".into(),
            value: "4242".into(),
            hidden,
        })
    }

    #[test]
    fn round_trips_sealed_values() {
        let s = MemSealer::new().unwrap();
        let id = ItemId::random().unwrap();
        let cases = [
            (keys::PASSWORD, text("hunter2")),
            (keys::NOTES, FieldValue::List(vec!["a".into(), "b".into()])),
            ("custom.x", custom(true)),
            ("custom.y", custom(false)),
            (keys::NOTES, text(&"ä€🔑".repeat(2000))),
        ];
        for (key, value) in cases {
            let stored = s.store(&id, key, &value).unwrap();
            assert!(matches!(stored, StoredValue::Sealed(_)), "{key}");
            assert_eq!(*s.open(&id, key, &stored).unwrap(), value);
        }
    }

    #[test]
    fn values_open_with_and_without_open_keys_and_in_a_clone() {
        let s = MemSealer::new().unwrap();
        let id = ItemId::random().unwrap();
        let value = text("pw");
        let alone = s.store(&id, keys::PASSWORD, &value).unwrap();
        assert!(!s.keys_are_open());
        let batched = {
            let _keys = s.open_keys().unwrap();
            assert_eq!(*s.open(&id, keys::PASSWORD, &alone).unwrap(), value);
            s.store(&id, keys::PASSWORD, &value).unwrap()
        };
        assert!(!s.keys_are_open());
        assert_eq!(*s.open(&id, keys::PASSWORD, &batched).unwrap(), value);
        assert!(MemSealer::same(&alone, &batched));
        assert_eq!(*s.clone().open(&id, keys::PASSWORD, &alone).unwrap(), value);
    }

    #[test]
    fn a_batch_opens_the_keys_once_and_always_closes_them() {
        let s = MemSealer::new().unwrap();
        let outer = s.open_keys().unwrap();
        let inner = s.clone().open_keys().unwrap();
        assert!(Arc::ptr_eq(&s.keys().unwrap(), &s.keys().unwrap()));
        assert!(Arc::ptr_eq(&outer._keys, &inner._keys));
        drop(outer);
        assert!(s.keys_are_open());
        drop(inner);
        assert!(s.lock().open.upgrade().is_none());

        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _keys = s.open_keys().unwrap();
            let _stored = s.lock();
            panic!("inside a batch, with the lock held");
        }));
        assert!(panicked.is_err());
        assert!(s.0.is_poisoned());
        assert!(!s.keys_are_open());
        let id = ItemId::random().unwrap();
        let stored = s.store(&id, keys::PASSWORD, &text("pw")).unwrap();
        assert_eq!(*s.open(&id, keys::PASSWORD, &stored).unwrap(), text("pw"));
    }

    #[test]
    fn keeps_plain_values_plain() {
        let s = MemSealer::new().unwrap();
        let id = ItemId::random().unwrap();
        for (key, value) in [
            (keys::PASSWORD, FieldValue::Null),
            (keys::PASSWORD, FieldValue::Bool(true)),
            (keys::TITLE, text("Bank")),
        ] {
            let stored = s.store(&id, key, &value).unwrap();
            assert!(matches!(&stored, StoredValue::Plain(v) if *v == value));
            assert_eq!(*s.open(&id, key, &stored).unwrap(), value);
        }
    }

    #[test]
    fn binds_item_and_key() {
        let s = MemSealer::new().unwrap();
        let id = ItemId::random().unwrap();
        let stored = s.store(&id, keys::PASSWORD, &text("pw")).unwrap();
        let other = ItemId::random().unwrap();
        assert!(s.open(&other, keys::PASSWORD, &stored).is_err());
        assert!(s.open(&id, keys::CARD_CVV, &stored).is_err());
    }

    #[test]
    fn tags_compare_values() {
        let s = MemSealer::new().unwrap();
        let id = ItemId::random().unwrap();
        let a = s.store(&id, keys::PASSWORD, &text("pw")).unwrap();
        let b = s.store(&id, keys::PASSWORD, &text("pw")).unwrap();
        let c = s.store(&id, keys::PASSWORD, &text("other")).unwrap();
        assert!(MemSealer::same(&a, &b));
        assert!(!MemSealer::same(&a, &c));
        let StoredValue::Sealed(sa) = &a else {
            panic!("sealed")
        };
        assert_eq!(s.tag_of(keys::PASSWORD, &text("pw")).unwrap(), sa.tag);
        assert_ne!(s.tag_of(keys::PASSWORD, &text("other")).unwrap(), sa.tag);
        let s2 = MemSealer::new().unwrap();
        assert_ne!(s2.tag_of(keys::PASSWORD, &text("pw")).unwrap(), sa.tag);
        assert!(!MemSealer::same(&a, &StoredValue::Plain(text("pw"))));
    }

    #[test]
    fn card_hint_only_for_card_number() {
        let s = MemSealer::new().unwrap();
        let id = ItemId::random().unwrap();
        let hint = |key: &str, v: &str| match s.store(&id, key, &text(v)).unwrap() {
            StoredValue::Sealed(x) => x.hint().map(str::to_owned),
            StoredValue::Plain(_) => panic!("sealed"),
        };
        assert_eq!(
            hint(keys::CARD_NUMBER, "4111111111111234").as_deref(),
            Some("1234")
        );
        assert_eq!(hint(keys::CARD_NUMBER, "12").as_deref(), Some("12"));
        assert_eq!(hint(keys::CARD_CVV, "1234"), None);
    }

    #[test]
    fn debug_hides_plaintext() {
        let s = MemSealer::new().unwrap();
        let id = ItemId::random().unwrap();
        let stored = s.store(&id, keys::PASSWORD, &text("s3cr3t-value")).unwrap();
        let revealed = s.open(&id, keys::PASSWORD, &stored).unwrap();
        assert!(!format!("{revealed:?}").contains("s3cr3t"));
        assert!(!format!("{stored:?}").contains("s3cr3t"));
        let card = s
            .store(&id, keys::CARD_NUMBER, &text("4111111111119876"))
            .unwrap();
        let shown = format!("{card:?}");
        assert!(
            shown.contains("has_hint: true") && !shown.contains("9876"),
            "{shown}"
        );
    }
}
