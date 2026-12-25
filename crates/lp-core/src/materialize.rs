//! Folds decrypted data ops into the vault state.
//!
//! Every field is a last-writer-wins register ordered by [`Stamp`]. All values
//! ever written are kept, sorted, so the result is the same in any apply order
//! and old values double as history (password history, conflict recovery).
//!
//! Format 1 (legacy) orders by the op's HLC, format 2 by its Lamport counter (see
//! [`crate::clock`]); author and seq break ties in both. A vault holds only one of the two.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::Result;
use crate::clock::OpTime;
use crate::hlc::{Hlc, MAX_FUTURE_DRIFT_MS};
use crate::ids::{DeviceId, FolderId, ItemId, OpRef};
use crate::model::{DataOp, FieldValue, RecoveryRecord, RejoinRecord, keys};
use crate::sealed::{KeysOpen, MemSealer, Revealed, StoredValue, should_seal};

/// Total order for LWW: the op time's order key (HLC in format 1, Lamport counter in format 2;
/// never format 2's wall time), then author and seq as tie-breakers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stamp {
    pub time: OpTime,
    pub author: DeviceId,
    pub seq: u64,
}

impl Stamp {
    pub fn op_ref(&self) -> OpRef {
        OpRef {
            author: self.author,
            seq: self.seq,
        }
    }

    /// The author's wall time (for display).
    pub fn wall_ms(&self) -> u64 {
        self.time.wall_ms()
    }
}

impl Ord for Stamp {
    fn cmp(&self, other: &Self) -> Ordering {
        // The trailing wall time only keeps `Ord` consistent with `Eq`: two stamps that agree on
        // everything before it name the same op (author and seq are unique per op).
        (
            self.time.order_key(),
            self.author,
            self.seq,
            self.time.wall_ms(),
        )
            .cmp(&(
                other.time.order_key(),
                other.author,
                other.seq,
                other.time.wall_ms(),
            ))
    }
}

impl PartialOrd for Stamp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug)]
pub struct FieldEntry {
    pub stamp: Stamp,
    value: StoredValue,
    pub base: Option<OpRef>,
}

/// Whether two entries hold the same value, compared by tag without opening.
pub fn same_value(a: &FieldEntry, b: &FieldEntry) -> bool {
    MemSealer::same(&a.value, &b.value)
}

#[derive(Clone, Debug)]
pub struct ItemState {
    pub id: ItemId,
    /// Every value written per field, ascending by stamp; the last one wins.
    pub fields: BTreeMap<String, Vec<FieldEntry>>,
    pub created: Stamp,
    pub updated: Stamp,
}

impl ItemState {
    fn new(id: ItemId, stamp: Stamp) -> Self {
        Self {
            id,
            fields: BTreeMap::new(),
            created: stamp,
            updated: stamp,
        }
    }

    pub fn winner(&self, key: &str) -> Option<&FieldEntry> {
        self.fields.get(key).and_then(|v| v.last())
    }

    /// The stored current value; `None` if never set or cleared.
    fn current(&self, key: &str) -> Option<&StoredValue> {
        self.winner(key)
            .map(|e| &e.value)
            .filter(|v| !matches!(v, StoredValue::Plain(FieldValue::Null)))
    }

    /// Current value of a field that is stored plain; `None` if never set or cleared. Sealed
    /// keys are read with [`VaultState::reveal`] instead.
    pub fn get(&self, key: &str) -> Option<&FieldValue> {
        debug_assert!(!should_seal(key), "{key} is sealed: use VaultState::reveal");
        match self.current(key)? {
            StoredValue::Plain(v) => Some(v),
            StoredValue::Sealed(_) => None,
        }
    }

    /// Whether a field has a current value this version understands; never opens it.
    pub fn has(&self, key: &str) -> bool {
        self.current(key)
            .is_some_and(|v| !matches!(v, StoredValue::Plain(FieldValue::Unknown)))
    }

    /// Last 4 characters of the card number, shown without opening it.
    pub fn card_last4(&self) -> Option<&str> {
        match self.current(keys::CARD_NUMBER)? {
            StoredValue::Sealed(s) => s.hint().filter(|h| !h.is_empty()),
            StoredValue::Plain(_) => None,
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(FieldValue::as_text)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.get(key).and_then(FieldValue::as_bool).unwrap_or(false)
    }

    pub fn is_trashed(&self) -> bool {
        self.flag(keys::TRASHED)
    }

    /// Older values of a field, newest first (excluding the current one).
    pub fn history(&self, key: &str) -> impl Iterator<Item = &FieldEntry> {
        self.fields
            .get(key)
            .map(|v| &v[..v.len().saturating_sub(1)])
            .unwrap_or(&[])
            .iter()
            .rev()
    }

    /// Values written concurrently with the current one (same base, different
    /// value). Non-empty means two devices changed this field at the same time.
    pub fn conflicts(&self, key: &str) -> Vec<&FieldEntry> {
        let Some(entries) = self.fields.get(key) else {
            return Vec::new();
        };
        let Some(winner) = entries.last() else {
            return Vec::new();
        };
        entries[..entries.len() - 1]
            .iter()
            .filter(|e| e.base == winner.base && !same_value(e, winner))
            .collect()
    }

    pub fn conflicted_fields(&self) -> Vec<&str> {
        self.fields
            .keys()
            .filter(|k| !self.conflicts(k).is_empty())
            .map(String::as_str)
            .collect()
    }

    fn wipe(&mut self) {
        for entries in self.fields.values_mut() {
            for e in entries.iter_mut() {
                if let StoredValue::Plain(v) = &mut e.value {
                    v.wipe();
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct FolderEntry {
    pub stamp: Stamp,
    /// `None` = deleted (tombstone kept so older renames can't resurrect it).
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DeviceMetaEntry {
    pub stamp: Stamp,
    pub name: String,
    pub platform: String,
}

/// A [`DataOp::VaultRecovered`] record and the op that carried it.
#[derive(Clone, Debug)]
pub struct RecoveryEntry {
    pub stamp: Stamp,
    pub record: RecoveryRecord,
}

/// A [`DataOp::DeviceRejoined`] record and the op that carried it.
#[derive(Clone, Debug)]
pub struct RejoinEntry {
    pub stamp: Stamp,
    pub record: RejoinRecord,
}

#[derive(Clone, Debug)]
pub struct VaultState {
    pub items: BTreeMap<ItemId, ItemState>,
    pub folders: BTreeMap<FolderId, FolderEntry>,
    pub devices: BTreeMap<DeviceId, DeviceMetaEntry>,
    pub purged: BTreeMap<ItemId, Stamp>,
    /// Format 2 ops whose Lamport value is 0 or above [`crate::clock::MAX_LAMPORT`]: never
    /// applied, on every device alike, and listed here for review.
    pub out_of_range: BTreeSet<OpRef>,
    /// Recovery records ([`DataOp::VaultRecovered`], format 2 only), by the op that carried
    /// them. Kept apart from `devices` and from the roster: a record changes no membership.
    /// Snapshots do not carry them (a snapshot is content and provenance, see
    /// `crate::snapshot`).
    pub recoveries: BTreeMap<OpRef, RecoveryEntry>,
    /// Rejoin records ([`DataOp::DeviceRejoined`], format 2 only), by the op that carried them.
    /// Unverified here (the reader checks the signature); display only, never membership.
    pub rejoins: BTreeMap<OpRef, RejoinEntry>,
    sealer: MemSealer,
    /// Makes sealing the next secret field fail once.
    #[cfg(any(test, feature = "test-utils"))]
    pub fail_next_seal: bool,
}

#[cfg(any(test, feature = "test-utils"))]
impl Default for VaultState {
    fn default() -> Self {
        // Fails only if the OS cannot give random bytes or protect the keys; nothing safe can
        // run without either.
        Self::new().expect("sealing keys")
    }
}

impl VaultState {
    pub fn new() -> Result<Self> {
        Ok(Self {
            items: BTreeMap::new(),
            folders: BTreeMap::new(),
            devices: BTreeMap::new(),
            purged: BTreeMap::new(),
            out_of_range: BTreeSet::new(),
            recoveries: BTreeMap::new(),
            rejoins: BTreeMap::new(),
            sealer: MemSealer::new()?,
            #[cfg(any(test, feature = "test-utils"))]
            fail_next_seal: false,
        })
    }

    /// Opens the sealing keys once for a batch of reads or [`Self::apply`] calls. Everything
    /// works without it too, at the cost of opening the keys for each secret value.
    pub fn open_keys(&self) -> Result<KeysOpen> {
        self.sealer.open_keys()
    }

    #[cfg(any(test, feature = "test-utils"))]
    pub fn keys_are_open(&self) -> bool {
        self.sealer.keys_are_open()
    }

    /// The current value of `key`, opened; `None` if never set or cleared.
    pub fn reveal(&self, item: &ItemState, key: &str) -> Result<Option<Revealed>> {
        item.current(key)
            .map(|v| self.sealer.open(&item.id, key, v))
            .transpose()
    }

    /// One entry of `key` (current, history or conflict), opened.
    pub fn open_entry(&self, item: &ItemState, key: &str, entry: &FieldEntry) -> Result<Revealed> {
        self.sealer.open(&item.id, key, &entry.value)
    }

    /// Whether the current value of `key` equals `candidate`.
    pub fn value_is(&self, item: &ItemState, key: &str, candidate: &FieldValue) -> Result<bool> {
        Ok(match item.current(key) {
            None => false,
            Some(StoredValue::Plain(v)) => v == candidate,
            Some(StoredValue::Sealed(s)) => s.tag_matches(&self.sealer.tag_of(key, candidate)?),
        })
    }

    /// A per-unlock tag of the current value of `key`: equal tags mean equal values, without
    /// opening them. `None` if never set or cleared.
    pub fn tag(&self, item: &ItemState, key: &str) -> Result<Option<[u8; 16]>> {
        item.current(key)
            .map(|v| self.sealer.stored_tag(key, v))
            .transpose()
    }

    /// The tag `value` would get under `key` in this state, to compare a candidate with
    /// [`Self::tag`] without opening the stored value.
    pub fn tag_of(&self, key: &str, value: &FieldValue) -> Result<[u8; 16]> {
        self.sealer.tag_of(key, value)
    }

    /// Applies one op. Idempotent and order-independent.
    ///
    /// Fails only if sealing a secret fails (the OS random number generator, or opening the
    /// protected sealing keys); the op is then half applied, and applying it again finishes it.
    pub fn apply<T: Copy + Into<OpTime>>(
        &mut self,
        author: DeviceId,
        seq: u64,
        op: &DataOp<T>,
    ) -> Result<()> {
        let Some(time) = op.time().map(Into::into) else {
            return Ok(());
        };
        if let OpTime::Logical(l) = time
            && !l.in_range()
        {
            self.out_of_range.insert(OpRef { author, seq });
            return Ok(());
        }
        let stamp = Stamp { time, author, seq };
        match op {
            DataOp::ItemSet { item, fields, .. } => {
                if self.purged.contains_key(item) {
                    return Ok(());
                }
                let state = self
                    .items
                    .entry(*item)
                    .or_insert_with(|| ItemState::new(*item, stamp));
                state.created = state.created.min(stamp);
                state.updated = state.updated.max(stamp);
                for f in fields {
                    let entries = state.fields.entry(f.key.clone()).or_default();
                    if let Err(pos) = entries.binary_search_by(|e| e.stamp.cmp(&stamp)) {
                        #[cfg(any(test, feature = "test-utils"))]
                        if should_seal(&f.key) && std::mem::take(&mut self.fail_next_seal) {
                            return Err(crate::CoreError::Rng);
                        }
                        let value = self.sealer.store(item, &f.key, &f.value)?;
                        entries.insert(
                            pos,
                            FieldEntry {
                                stamp,
                                value,
                                base: f.base,
                            },
                        );
                    }
                }
            }
            DataOp::ItemPurge { item, .. } => {
                let entry = self.purged.entry(*item).or_insert(stamp);
                *entry = (*entry).min(stamp);
                if let Some(mut removed) = self.items.remove(item) {
                    removed.wipe();
                }
            }
            DataOp::FolderSet { folder, name, .. } => {
                let newer = self.folders.get(folder).is_none_or(|cur| stamp > cur.stamp);
                if newer {
                    self.folders.insert(
                        *folder,
                        FolderEntry {
                            stamp,
                            name: name.clone(),
                        },
                    );
                }
            }
            DataOp::DeviceMetaSet {
                device,
                name,
                platform,
                ..
            } => {
                let newer = self.devices.get(device).is_none_or(|cur| stamp > cur.stamp);
                if newer {
                    self.devices.insert(
                        *device,
                        DeviceMetaEntry {
                            stamp,
                            name: name.clone(),
                            platform: platform.clone(),
                        },
                    );
                }
            }
            DataOp::VaultRecovered { recovery, .. } => {
                // Format 2 only; a legacy op never carries one (the writer refuses it).
                if matches!(stamp.time, OpTime::Logical(_)) {
                    self.recoveries.insert(
                        stamp.op_ref(),
                        RecoveryEntry {
                            stamp,
                            record: recovery.clone(),
                        },
                    );
                }
            }
            DataOp::DeviceRejoined { rejoin, .. } => {
                if matches!(stamp.time, OpTime::Logical(_)) {
                    self.rejoins.insert(
                        stamp.op_ref(),
                        RejoinEntry {
                            stamp,
                            record: rejoin.clone(),
                        },
                    );
                }
            }
            DataOp::Unknown => {}
        }
        Ok(())
    }

    fn stamps(&self) -> impl Iterator<Item = &Stamp> {
        let items = self.items.values().map(|i| &i.updated);
        let folders = self.folders.values().map(|f| &f.stamp);
        let devices = self.devices.values().map(|d| &d.stamp);
        let recoveries = self.recoveries.values().map(|r| &r.stamp);
        let rejoins = self.rejoins.values().map(|r| &r.stamp);
        items
            .chain(folders)
            .chain(devices)
            .chain(recoveries)
            .chain(rejoins)
            .chain(self.purged.values())
    }

    /// Highest legacy HLC seen, to seed the local clock after loading (format 1).
    pub fn max_hlc(&self) -> Hlc {
        self.stamps()
            .filter_map(|s| match s.time {
                OpTime::Legacy(h) => Some(h),
                OpTime::Logical(_) => None,
            })
            .max()
            .unwrap_or_default()
    }

    /// Highest Lamport value applied, to seed the local clock after loading (format 2).
    pub fn max_lamport(&self) -> u64 {
        self.stamps()
            .filter_map(|s| match s.time {
                OpTime::Logical(l) => Some(l.lamport),
                OpTime::Legacy(_) => None,
            })
            .max()
            .unwrap_or(0)
    }

    pub fn folder_name(&self, id: &FolderId) -> Option<&str> {
        self.folders.get(id).and_then(|f| f.name.as_deref())
    }

    /// Best-effort wipe of decrypted secrets (call before dropping on lock).
    pub fn wipe(&mut self) {
        for item in self.items.values_mut() {
            item.wipe();
        }
        self.items.clear();
        self.folders.clear();
        self.devices.clear();
        self.out_of_range.clear();
        self.recoveries.clear();
        self.rejoins.clear();
    }
}

/// A legacy field value whose HLC wall time is far ahead of the reader's clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FutureDated {
    pub item: ItemId,
    pub field: String,
    pub op: OpRef,
    pub wall_ms: u64,
    /// Whether this value is the field's current (winning) one under legacy ordering.
    pub current: bool,
}

/// For the legacy (format 1) migration reader: every item field value whose HLC wall time is
/// more than [`MAX_FUTURE_DRIFT_MS`] (24 h) ahead of `now_ms`. Legacy ordering let such a value
/// win over every later edit (audit B-1); the recovery preview lists them for the user to
/// review instead of guessing which value was meant. Nothing is changed or dropped. Format 2
/// stamps are never listed (their wall time does not order anything). Sorted by item, field,
/// then op.
pub fn future_dated_entries(state: &VaultState, now_ms: u64) -> Vec<FutureDated> {
    let limit = now_ms.saturating_add(MAX_FUTURE_DRIFT_MS);
    let mut out = Vec::new();
    for (id, item) in &state.items {
        for (key, entries) in &item.fields {
            let last = entries.len().saturating_sub(1);
            for (i, e) in entries.iter().enumerate() {
                if let OpTime::Legacy(h) = e.stamp.time
                    && h.wall_ms > limit
                {
                    out.push(FutureDated {
                        item: *id,
                        field: key.clone(),
                        op: e.stamp.op_ref(),
                        wall_ms: h.wall_ms,
                        current: i == last,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| (a.item, &a.field, a.op).cmp(&(b.item, &b.field, b.op)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FieldSet;
    use proptest::prelude::*;

    fn dev(n: u8) -> DeviceId {
        DeviceId([n; 32])
    }

    fn set(item: ItemId, wall: u64, key: &str, v: &str, base: Option<OpRef>) -> DataOp {
        DataOp::ItemSet {
            item,
            hlc: Hlc {
                wall_ms: wall,
                counter: 0,
            },
            fields: vec![FieldSet {
                key: key.into(),
                value: FieldValue::Text(v.into()),
                base,
            }],
        }
    }

    /// Every sealed class, each with a history entry and a concurrent conflict: none of the
    /// values may show in the state's `Debug` output. That shows only that the state's own fields
    /// hold no plaintext; it says nothing about copies elsewhere in memory.
    #[test]
    fn sealed_values_never_appear_in_the_state() {
        use crate::model::CustomField;
        let item = ItemId::random().unwrap();
        let mut s = VaultState::default();
        let custom = |tag: &str, hidden| {
            FieldValue::Custom(CustomField {
                label: format!("CANARY-label-{tag}"),
                value: format!("CANARY-value-{tag}"),
                hidden,
            })
        };
        let keys_and_values = |n: u32| -> Vec<(&'static str, FieldValue)> {
            let t = |k: &str| FieldValue::Text(format!("CANARY-{k}-{n}"));
            vec![
                (keys::PASSWORD, t("password")),
                (keys::TOTP, t("totp")),
                (keys::CARD_NUMBER, t("card-number")),
                (keys::CARD_CVV, t("card-cvv")),
                (keys::PASSKEY_PRIVATE_KEY, t("passkey")),
                ("file.key", t("file-key")),
                (keys::NOTES, t("notes")),
                ("custom.hidden", custom(&format!("h{n}"), true)),
                ("custom.visible", custom(&format!("v{n}"), false)),
            ]
        };
        let put = |s: &mut VaultState, author: u8, seq: u64, wall: u64, n: u32, base| {
            let fields = keys_and_values(n)
                .into_iter()
                .map(|(key, value)| FieldSet {
                    key: key.into(),
                    value,
                    base,
                })
                .chain([FieldSet {
                    key: keys::TITLE.into(),
                    value: FieldValue::Text("TITLE-VISIBLE".into()),
                    base: None,
                }])
                .collect();
            let hlc = Hlc {
                wall_ms: wall,
                counter: 0,
            };
            s.apply(dev(author), seq, &DataOp::ItemSet { item, hlc, fields })
                .unwrap();
        };
        put(&mut s, 1, 1, 10, 1, None);
        let base = Some(OpRef {
            author: dev(1),
            seq: 1,
        });
        put(&mut s, 2, 1, 20, 2, base);
        put(&mut s, 3, 1, 21, 3, base);
        let state = &s.items[&item];
        assert_eq!(state.history(keys::PASSWORD).count(), 2);
        assert_eq!(state.conflicts(keys::PASSWORD).len(), 1);
        assert_eq!(state.conflicts("custom.hidden").len(), 1);
        let dump = format!("{s:?}");
        assert!(dump.contains("TITLE-VISIBLE"), "Debug must print the state");
        assert!(!dump.contains("CANARY"), "{dump}");
        // Opening still gives the values back.
        let pw = s.reveal(state, keys::PASSWORD).unwrap().unwrap();
        assert_eq!(pw.as_text(), Some("CANARY-password-3"));
    }

    #[test]
    fn has_is_false_for_a_value_from_a_newer_version() {
        let item = ItemId::random().unwrap();
        let mut s = VaultState::default();
        let mut op = set(item, 10, keys::PASSWORD, "pw", None);
        if let DataOp::ItemSet { fields, .. } = &mut op {
            fields[0].value = FieldValue::Unknown;
        }
        s.apply(dev(1), 1, &op).unwrap();
        assert!(!s.items[&item].has(keys::PASSWORD));
        s.apply(dev(1), 2, &set(item, 20, keys::PASSWORD, "pw", None))
            .unwrap();
        assert!(s.items[&item].has(keys::PASSWORD));
    }

    #[test]
    fn last_writer_wins_and_history_is_kept() {
        let item = ItemId::random().unwrap();
        let mut s = VaultState::default();
        s.apply(dev(1), 1, &set(item, 10, keys::PASSWORD, "one", None))
            .unwrap();
        let base = Some(OpRef {
            author: dev(1),
            seq: 1,
        });
        s.apply(dev(2), 1, &set(item, 20, keys::PASSWORD, "two", base))
            .unwrap();
        let it = &s.items[&item];
        assert_eq!(
            *s.reveal(it, keys::PASSWORD).unwrap().unwrap(),
            FieldValue::Text("two".into())
        );
        let hist: Vec<_> = it
            .history(keys::PASSWORD)
            .map(|e| (*s.open_entry(it, keys::PASSWORD, e).unwrap()).clone())
            .collect();
        assert_eq!(hist, vec![FieldValue::Text("one".into())]);
        assert!(it.conflicts(keys::PASSWORD).is_empty());
    }

    #[test]
    fn concurrent_edits_are_flagged_as_conflicts() {
        let item = ItemId::random().unwrap();
        let mut s = VaultState::default();
        s.apply(dev(1), 1, &set(item, 10, keys::PASSWORD, "orig", None))
            .unwrap();
        let base = Some(OpRef {
            author: dev(1),
            seq: 1,
        });
        s.apply(dev(2), 1, &set(item, 20, keys::PASSWORD, "home", base))
            .unwrap();
        s.apply(dev(3), 1, &set(item, 21, keys::PASSWORD, "work", base))
            .unwrap();
        let it = &s.items[&item];
        assert_eq!(
            *s.reveal(it, keys::PASSWORD).unwrap().unwrap(),
            FieldValue::Text("work".into())
        );
        let c = it.conflicts(keys::PASSWORD);
        assert_eq!(c.len(), 1);
        assert_eq!(
            *s.open_entry(it, keys::PASSWORD, c[0]).unwrap(),
            FieldValue::Text("home".into())
        );
        assert_eq!(it.conflicted_fields(), vec![keys::PASSWORD]);
    }

    #[test]
    fn accessors_read_values_without_exposing_them() {
        let item = ItemId::random().unwrap();
        let mut s = VaultState::new().unwrap();
        s.apply(dev(1), 1, &set(item, 10, keys::PASSWORD, "one", None))
            .unwrap();
        s.apply(dev(1), 2, &set(item, 20, keys::PASSWORD, "two", None))
            .unwrap();
        s.apply(
            dev(1),
            3,
            &set(item, 30, keys::CARD_NUMBER, "4111111111111234", None),
        )
        .unwrap();
        s.apply(dev(1), 4, &set(item, 40, keys::NOTES, "gone", None))
            .unwrap();
        let mut clear = set(item, 50, keys::NOTES, "", None);
        if let DataOp::ItemSet { fields, .. } = &mut clear {
            fields[0].value = FieldValue::Null;
        }
        s.apply(dev(1), 5, &clear).unwrap();
        let it = &s.items[&item];
        let pw = |v: &str| FieldValue::Text(v.into());

        assert!(it.has(keys::PASSWORD) && !it.has(keys::NOTES) && !it.has(keys::TOTP));
        assert_eq!(*s.reveal(it, keys::PASSWORD).unwrap().unwrap(), pw("two"));
        assert!(s.reveal(it, keys::NOTES).unwrap().is_none());
        assert!(s.reveal(it, keys::TOTP).unwrap().is_none());
        assert!(s.value_is(it, keys::PASSWORD, &pw("two")).unwrap());
        assert!(!s.value_is(it, keys::PASSWORD, &pw("one")).unwrap());
        assert!(!s.value_is(it, keys::TOTP, &pw("two")).unwrap());
        assert_eq!(it.card_last4(), Some("1234"));
        let old = it.history(keys::PASSWORD).next().unwrap();
        assert_eq!(*s.open_entry(it, keys::PASSWORD, old).unwrap(), pw("one"));
        assert!(!same_value(old, it.winner(keys::PASSWORD).unwrap()));
    }

    #[test]
    fn purge_wins_over_edits_in_any_order() {
        let item = ItemId::random().unwrap();
        let edit = set(item, 50, keys::TITLE, "late edit", None);
        let purge = DataOp::ItemPurge {
            item,
            hlc: Hlc {
                wall_ms: 10,
                counter: 0,
            },
        };
        let mut a = VaultState::default();
        a.apply(dev(1), 1, &edit).unwrap();
        a.apply(dev(2), 1, &purge).unwrap();
        let mut b = VaultState::default();
        b.apply(dev(2), 1, &purge).unwrap();
        b.apply(dev(1), 1, &edit).unwrap();
        assert!(a.items.is_empty() && b.items.is_empty());
    }

    #[test]
    fn folder_tombstone_beats_older_rename() {
        let f = FolderId::random().unwrap();
        let mut s = VaultState::default();
        let del = DataOp::FolderSet {
            folder: f,
            hlc: Hlc {
                wall_ms: 20,
                counter: 0,
            },
            name: None,
        };
        let ren = DataOp::FolderSet {
            folder: f,
            hlc: Hlc {
                wall_ms: 10,
                counter: 0,
            },
            name: Some("Work".into()),
        };
        s.apply(dev(1), 2, &del).unwrap();
        s.apply(dev(1), 1, &ren).unwrap();
        assert_eq!(s.folder_name(&f), None);
    }

    fn arb_op(items: Vec<ItemId>) -> impl Strategy<Value = (u8, DataOp)> {
        (
            0u8..3,
            0usize..items.len(),
            0u64..20,
            0usize..3,
            "[a-c]{1,2}",
            any::<bool>(),
        )
            .prop_map(move |(author, idx, wall, key_idx, value, purge)| {
                let item = items[idx];
                let key = [keys::TITLE, keys::PASSWORD, keys::USERNAME][key_idx];
                let op = if purge && wall % 7 == 0 {
                    DataOp::ItemPurge {
                        item,
                        hlc: Hlc {
                            wall_ms: wall,
                            counter: 0,
                        },
                    }
                } else {
                    set(item, wall, key, &value, None)
                };
                (author, op)
            })
    }

    type FieldHistory = Vec<(Stamp, FieldValue)>;
    type Snapshot = Vec<(ItemId, Vec<(String, FieldHistory)>)>;

    fn snapshot(s: &VaultState) -> Snapshot {
        s.items
            .iter()
            .map(|(id, it)| {
                let fields = it
                    .fields
                    .iter()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            v.iter()
                                .map(|e| (e.stamp, (*s.open_entry(it, k, e).unwrap()).clone()))
                                .collect(),
                        )
                    })
                    .collect();
                (*id, fields)
            })
            .collect()
    }

    proptest! {
        #[test]
        fn apply_order_does_not_matter(
            ops in proptest::collection::vec(
                arb_op((0..3).map(|i| ItemId(uuid::Uuid::from_u128(i))).collect()), 1..40),
            seed in any::<u64>(),
        ) {
            // Assign seqs per author in generation order.
            let mut next = [0u64; 3];
            let numbered: Vec<_> = ops.into_iter().map(|(a, op)| {
                next[a as usize] += 1;
                (dev(a), next[a as usize], op)
            }).collect();

            let mut forward = VaultState::default();
            for (a, s, op) in &numbered { forward.apply(*a, *s, op).unwrap(); }

            let mut shuffled = numbered.clone();
            let mut x = seed | 1;
            for i in (1..shuffled.len()).rev() {
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                shuffled.swap(i, (x % (i as u64 + 1)) as usize);
            }
            let mut other = VaultState::default();
            for (a, s, op) in &shuffled { other.apply(*a, *s, op).unwrap(); }
            // Applying everything twice changes nothing.
            for (a, s, op) in &shuffled { other.apply(*a, *s, op).unwrap(); }

            prop_assert_eq!(snapshot(&forward), snapshot(&other));
        }
    }
}
