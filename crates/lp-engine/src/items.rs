//! Item DTOs exchanged with UIs, and conversion to/from field registers.

use std::collections::BTreeMap;

use lp_core::ids::{DeviceId, FolderId, ItemId, OpRef};
use lp_core::materialize::{FieldEntry, ItemState, VaultState};
use lp_core::model::{CustomField, FieldSet, FieldValue, keys, kinds};
use lp_core::totp::TotpSpec;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::{EngineError, Result};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemQuery {
    pub search: Option<String>,
    pub folder: Option<String>,
    pub trash: bool,
    pub favorites: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub url: Option<String>,
    pub favorite: bool,
    pub folder: Option<String>,
    pub has_password: bool,
    pub has_totp: bool,
    pub trashed: bool,
    pub updated_ms: u64,
    pub conflicted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CardFields {
    pub holder: String,
    pub brand: String,
    pub number: String,
    pub exp_month: String,
    pub exp_year: String,
    pub cvv: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomFieldData {
    /// Stable id; `None` when creating a new field.
    pub id: Option<String>,
    pub label: String,
    pub value: String,
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemInput {
    /// `None` creates a new item.
    pub id: Option<String>,
    pub kind: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub urls: Vec<String>,
    pub notes: String,
    /// `otpauth://` URI or base32 secret; empty for none.
    pub totp: String,
    pub folder: Option<String>,
    pub favorite: bool,
    pub card: Option<CardFields>,
    pub custom: Vec<CustomFieldData>,
}

/// An omitted field leaves the current register alone, including concurrent changes.
#[derive(Default, Deserialize)]
#[serde(
    tag = "action",
    content = "value",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum FieldPatch<T> {
    #[default]
    Unchanged,
    Set(T),
    Clear,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ItemPatch {
    pub title: FieldPatch<String>,
    pub username: FieldPatch<String>,
    pub password: FieldPatch<String>,
    pub urls: FieldPatch<Vec<String>>,
    pub notes: FieldPatch<String>,
    pub totp: FieldPatch<String>,
    pub folder: FieldPatch<String>,
    pub favorite: FieldPatch<bool>,
    pub card: CardPatch,
    pub custom: Vec<CustomFieldPatch>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct CardPatch {
    pub holder: FieldPatch<String>,
    pub brand: FieldPatch<String>,
    pub number: FieldPatch<String>,
    pub exp_month: FieldPatch<String>,
    pub exp_year: FieldPatch<String>,
    pub cvv: FieldPatch<String>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum CustomFieldPatch {
    Upsert {
        id: Option<String>,
        #[serde(default)]
        label: FieldPatch<String>,
        #[serde(default)]
        value: FieldPatch<String>,
        #[serde(default)]
        hidden: FieldPatch<bool>,
    },
    Remove {
        id: String,
    },
}

/// The webview's ordinary item response. Secret values have a separate command.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDetail {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub username: String,
    pub urls: Vec<String>,
    pub folder: Option<String>,
    pub favorite: bool,
    pub trashed: bool,
    pub has_password: bool,
    pub has_notes: bool,
    pub has_totp: bool,
    pub card: Option<CardDetail>,
    pub passkey: Option<PasskeyView>,
    pub custom: Vec<CustomFieldDetail>,
    pub created_ms: u64,
    pub updated_ms: u64,
    pub updated_by: String,
    pub password_history: Vec<ValueVersion>,
    pub conflicts: Vec<ConflictDetail>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDetail {
    pub holder: String,
    pub brand: String,
    pub exp_month: String,
    pub exp_year: String,
    pub has_number: bool,
    pub has_cvv: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFieldDetail {
    pub id: String,
    pub label: String,
    pub hidden: bool,
    pub has_value: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDetail {
    pub field: String,
    pub current: ValueVersion,
    pub alternatives: Vec<ValueVersion>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueVersion {
    pub op: String,
    pub set_ms: u64,
    pub device: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ItemSecret {
    Password,
    Notes,
    Totp,
    CardNumber,
    CardCvv,
    Custom { id: String },
    PasswordHistory { op: String },
    Conflict { field: String, op: String },
}

/// The visible side of a passkey (never the private key).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasskeyView {
    pub rp_id: String,
    pub rp_name: String,
    pub user_name: String,
    pub user_display_name: String,
    pub created_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub urls: Vec<String>,
    pub notes: String,
    pub totp: String,
    pub folder: Option<String>,
    pub favorite: bool,
    pub trashed: bool,
    pub card: Option<CardFields>,
    pub passkey: Option<PasskeyView>,
    pub custom: Vec<CustomFieldData>,
    pub created_ms: u64,
    pub updated_ms: u64,
    pub updated_by: String,
    pub password_history: Vec<HistoryEntry>,
    pub conflicts: Vec<ConflictView>,
}

impl ItemView {
    fn wipe(&mut self) {
        self.password.zeroize();
        self.notes.zeroize();
        self.totp.zeroize();
        if let Some(card) = &mut self.card {
            card.number.zeroize();
            card.cvv.zeroize();
        }
        for c in &mut self.custom {
            c.label.zeroize();
            c.value.zeroize();
        }
        for h in &mut self.password_history {
            h.value.zeroize();
        }
        for c in &mut self.conflicts {
            c.current.value.zeroize();
            c.alternatives.iter_mut().for_each(|a| a.value.zeroize());
        }
    }
}

impl Drop for ItemView {
    fn drop(&mut self) {
        self.wipe();
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub value: String,
    pub set_ms: u64,
    pub device: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictView {
    pub field: String,
    pub current: ConflictValue,
    pub alternatives: Vec<ConflictValue>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictValue {
    /// Opaque id to pass to `resolve_conflict`.
    pub op: String,
    pub value: String,
    pub set_ms: u64,
    pub device: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderView {
    pub id: String,
    pub name: String,
    pub items: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotpCode {
    pub code: String,
    pub period: u64,
    pub remaining: u64,
}

pub fn encode_op_ref(r: &OpRef) -> String {
    format!("{}:{}", r.author.to_hex(), r.seq)
}

pub fn decode_op_ref(s: &str) -> Result<OpRef> {
    let (a, seq) = s
        .split_once(':')
        .ok_or_else(|| EngineError::Invalid("bad op reference".into()))?;
    Ok(OpRef {
        author: DeviceId::from_hex(a)?,
        seq: seq
            .parse()
            .map_err(|_| EngineError::Invalid("bad op reference".into()))?,
    })
}

pub(crate) fn device_label(state: &VaultState, id: &DeviceId) -> String {
    state
        .devices
        .get(id)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| format!("Device {}", &id.fingerprint()[..4]))
}

fn text(s: &str) -> FieldValue {
    let t = s.trim();
    if t.is_empty() {
        FieldValue::Null
    } else {
        FieldValue::Text(s.to_string())
    }
}

fn title_field(title: &str) -> Result<FieldValue> {
    match text(title.trim()) {
        FieldValue::Null => Err(EngineError::Invalid("title is required".into())),
        title => Ok(title),
    }
}

fn urls_field(urls: &[String]) -> FieldValue {
    let urls: Vec<_> = urls
        .iter()
        .map(|url| url.trim())
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
        .collect();
    if urls.is_empty() {
        FieldValue::Null
    } else {
        FieldValue::List(urls)
    }
}

fn totp_field(totp: &str) -> Result<FieldValue> {
    let totp = totp.trim();
    if totp.is_empty() {
        return Ok(FieldValue::Null);
    }
    let spec =
        TotpSpec::parse(totp).map_err(|e| EngineError::Invalid(format!("2FA secret: {e}")))?;
    Ok(FieldValue::Text(spec.to_uri()))
}

fn folder_field(folder: &str) -> Result<FieldValue> {
    let folder = folder.trim();
    if folder.is_empty() {
        return Ok(FieldValue::Null);
    }
    Ok(FieldValue::Text(FolderId::parse(folder)?.to_string()))
}

fn card_number_field(number: &str) -> FieldValue {
    text(&number.replace([' ', '-'], ""))
}

/// Field values described by `input`. Empty strings clear fields.
pub(crate) fn input_fields(input: &ItemInput) -> Result<BTreeMap<String, FieldValue>> {
    let title = title_field(&input.title)?;
    let kind = if input.kind.trim().is_empty() {
        kinds::LOGIN
    } else {
        input.kind.trim()
    };
    if kind == "file" {
        return Err(EngineError::Invalid(
            "this item type is no longer supported".into(),
        ));
    }
    let mut m = BTreeMap::new();
    m.insert(keys::KIND.to_string(), FieldValue::Text(kind.to_string()));
    m.insert(keys::TITLE.to_string(), title);
    m.insert(keys::USERNAME.to_string(), text(&input.username));
    m.insert(keys::PASSWORD.to_string(), text(&input.password));
    m.insert(keys::NOTES.to_string(), text(&input.notes));
    m.insert(keys::URLS.to_string(), urls_field(&input.urls));
    m.insert(keys::TOTP.to_string(), totp_field(&input.totp)?);
    m.insert(
        keys::FOLDER.to_string(),
        folder_field(input.folder.as_deref().unwrap_or(""))?,
    );
    m.insert(keys::FAVORITE.to_string(), FieldValue::Bool(input.favorite));
    if let Some(card) = &input.card {
        m.insert(keys::CARD_HOLDER.to_string(), text(&card.holder));
        m.insert(keys::CARD_BRAND.to_string(), text(&card.brand));
        m.insert(
            keys::CARD_NUMBER.to_string(),
            card_number_field(&card.number),
        );
        m.insert(keys::CARD_EXP_MONTH.to_string(), text(&card.exp_month));
        m.insert(keys::CARD_EXP_YEAR.to_string(), text(&card.exp_year));
        m.insert(keys::CARD_CVV.to_string(), text(&card.cvv));
    }
    for c in &input.custom {
        if c.label.trim().is_empty() && c.value.is_empty() {
            continue;
        }
        let id = match &c.id {
            Some(id) if !id.is_empty() => id.clone(),
            _ => ItemId::random()?.to_string(),
        };
        m.insert(
            format!("{}{id}", keys::CUSTOM_PREFIX),
            FieldValue::Custom(CustomField {
                label: c.label.trim().to_string(),
                value: c.value.clone(),
                hidden: c.hidden,
            }),
        );
    }
    Ok(m)
}

impl<T> FieldPatch<T> {
    fn add(
        &self,
        desired: &mut BTreeMap<String, FieldValue>,
        key: &str,
        convert: impl FnOnce(&T) -> Result<FieldValue>,
    ) -> Result<()> {
        let value = match self {
            Self::Unchanged => return Ok(()),
            Self::Set(value) => convert(value)?,
            Self::Clear => FieldValue::Null,
        };
        desired.insert(key.to_string(), value);
        Ok(())
    }

    fn apply(&self, current: &mut T, clear: T)
    where
        T: Clone,
    {
        match self {
            Self::Unchanged => {}
            Self::Set(value) => current.clone_from(value),
            Self::Clear => *current = clear,
        }
    }
}

pub(crate) fn patch_fields(
    state: &VaultState,
    item: &ItemState,
    patch: &ItemPatch,
) -> Result<Vec<FieldSet>> {
    let mut desired = BTreeMap::new();
    if matches!(patch.title, FieldPatch::Clear) {
        return Err(EngineError::Invalid("title is required".into()));
    }
    patch
        .title
        .add(&mut desired, keys::TITLE, |value| title_field(value))?;
    patch
        .urls
        .add(&mut desired, keys::URLS, |value| Ok(urls_field(value)))?;
    patch
        .totp
        .add(&mut desired, keys::TOTP, |value| totp_field(value))?;
    patch
        .folder
        .add(&mut desired, keys::FOLDER, |value| folder_field(value))?;
    patch.favorite.add(&mut desired, keys::FAVORITE, |value| {
        Ok(FieldValue::Bool(*value))
    })?;
    patch
        .card
        .number
        .add(&mut desired, keys::CARD_NUMBER, |value| {
            Ok(card_number_field(value))
        })?;
    for (field, key) in [
        (&patch.username, keys::USERNAME),
        (&patch.password, keys::PASSWORD),
        (&patch.notes, keys::NOTES),
        (&patch.card.holder, keys::CARD_HOLDER),
        (&patch.card.brand, keys::CARD_BRAND),
        (&patch.card.exp_month, keys::CARD_EXP_MONTH),
        (&patch.card.exp_year, keys::CARD_EXP_YEAR),
        (&patch.card.cvv, keys::CARD_CVV),
    ] {
        field.add(&mut desired, key, |value| Ok(text(value)))?;
    }
    for change in &patch.custom {
        let (key, value) = match change {
            CustomFieldPatch::Remove { id } => {
                (format!("{}{id}", keys::CUSTOM_PREFIX), FieldValue::Null)
            }
            CustomFieldPatch::Upsert {
                id,
                label,
                value,
                hidden,
            } => {
                let (key, mut field) = match id {
                    Some(id) => {
                        let key = format!("{}{id}", keys::CUSTOM_PREFIX);
                        let current = state.reveal(item, &key)?;
                        let Some(FieldValue::Custom(field)) = current.as_deref() else {
                            return Err(EngineError::NotFound("custom field".into()));
                        };
                        (key, field.clone())
                    }
                    None => (
                        format!("{}{}", keys::CUSTOM_PREFIX, ItemId::random()?),
                        CustomField {
                            label: String::new(),
                            value: String::new(),
                            hidden: false,
                        },
                    ),
                };
                // The old strings are opened plaintext: wipe what gets replaced.
                if !matches!(label, FieldPatch::Unchanged) {
                    field.label.zeroize();
                }
                if let FieldPatch::Set(label) = label {
                    field.label = label.trim().to_owned();
                }
                if !matches!(value, FieldPatch::Unchanged) {
                    field.value.zeroize();
                }
                value.apply(&mut field.value, String::new());
                hidden.apply(&mut field.hidden, false);
                let value = if field.label.is_empty() && field.value.is_empty() {
                    FieldValue::Null
                } else {
                    FieldValue::Custom(field)
                };
                (key, value)
            }
        };
        if desired.insert(key, value).is_some() {
            return Err(EngineError::Invalid("duplicate custom field change".into()));
        }
    }
    diff_fields(state, item, desired)
}

/// Field sets that turn `current` into `desired` (custom fields missing from
/// `desired` are cleared). Each set records the value it replaces as its base.
pub(crate) fn diff(
    state: &VaultState,
    current: &ItemState,
    desired: BTreeMap<String, FieldValue>,
) -> Result<Vec<FieldSet>> {
    let mut sets = Vec::new();
    for (key, entries) in &current.fields {
        if key.starts_with(keys::CUSTOM_PREFIX) && current.has(key) && !desired.contains_key(key) {
            sets.push(FieldSet {
                key: key.clone(),
                value: FieldValue::Null,
                base: entries.last().map(|e| e.stamp.op_ref()),
            });
        }
    }
    sets.extend(diff_fields(state, current, desired)?);
    Ok(sets)
}

fn diff_fields(
    state: &VaultState,
    current: &ItemState,
    desired: BTreeMap<String, FieldValue>,
) -> Result<Vec<FieldSet>> {
    let mut sets = Vec::new();
    for (key, mut value) in desired {
        let unchanged = if value.is_null() {
            !current.has(&key)
        } else {
            state.value_is(current, &key, &value)?
        };
        if unchanged {
            value.wipe();
            continue;
        }
        sets.push(FieldSet {
            base: current.winner(&key).map(|w| w.stamp.op_ref()),
            key,
            value,
        });
    }
    Ok(sets)
}

pub(crate) fn summary(item: &ItemState) -> ItemSummary {
    let kind = item.text(keys::KIND).unwrap_or(kinds::LOGIN).to_string();
    let subtitle = if kind == kinds::CARD {
        let brand = item.text(keys::CARD_BRAND).unwrap_or("Card");
        match item.card_last4() {
            Some(last4) => format!("{brand} •••• {last4}"),
            None => brand.to_string(),
        }
    } else {
        item.text(keys::USERNAME).unwrap_or("").to_string()
    };
    ItemSummary {
        id: item.id.to_string(),
        kind,
        title: item.text(keys::TITLE).unwrap_or("(untitled)").to_string(),
        subtitle,
        url: item
            .get(keys::URLS)
            .and_then(FieldValue::as_list)
            .and_then(|l| l.first().cloned()),
        favorite: item.flag(keys::FAVORITE),
        folder: item.text(keys::FOLDER).map(str::to_string),
        has_password: item.has(keys::PASSWORD),
        has_totp: item.has(keys::TOTP),
        trashed: item.is_trashed(),
        updated_ms: item.updated.wall_ms(),
        conflicted: !item.conflicted_fields().is_empty(),
    }
}

fn value_text(v: &FieldValue) -> String {
    match v {
        FieldValue::Text(s) => s.clone(),
        FieldValue::Bool(b) => b.to_string(),
        FieldValue::List(l) => l.join("\n"),
        FieldValue::Custom(c) => c.value.clone(),
        FieldValue::Null => String::new(),
        FieldValue::Unknown => "(unsupported value)".into(),
    }
}

fn passkey_view(item: &ItemState, kind: &str) -> Option<PasskeyView> {
    let s = |key| item.text(key).unwrap_or("").to_string();
    (kind == kinds::PASSKEY).then(|| PasskeyView {
        rp_id: s(keys::PASSKEY_RP_ID),
        rp_name: s(keys::PASSKEY_RP_NAME),
        user_name: s(keys::PASSKEY_USER_NAME),
        user_display_name: s(keys::PASSKEY_USER_DISPLAY_NAME),
        created_ms: s(keys::PASSKEY_CREATED_MS).parse().unwrap_or(0),
    })
}

/// Maps each live custom field, opened one at a time.
fn custom_fields<T>(
    state: &VaultState,
    item: &ItemState,
    mut f: impl FnMut(&str, &CustomField) -> T,
) -> Result<Vec<T>> {
    let mut out = Vec::new();
    for key in item.fields.keys() {
        let Some(id) = key.strip_prefix(keys::CUSTOM_PREFIX) else {
            continue;
        };
        if let Some(value) = state.reveal(item, key)?
            && let FieldValue::Custom(field) = &*value
        {
            out.push(f(id, field));
        }
    }
    Ok(out)
}

/// Maps the latest 20 previous passwords, opened one at a time.
fn password_history<T>(
    state: &VaultState,
    item: &ItemState,
    mut f: impl FnMut(&FieldEntry, &str) -> T,
) -> Result<Vec<T>> {
    let mut out = Vec::new();
    for entry in item.history(keys::PASSWORD) {
        if out.len() == 20 {
            break;
        }
        let value = state.open_entry(item, keys::PASSWORD, entry)?;
        if let Some(text) = value.as_text() {
            out.push(f(entry, text));
        }
    }
    Ok(out)
}

fn can_show_conflict(field: &str) -> bool {
    // A passkey is registered as one operation, and its fields must not be mixed or revealed.
    !field.starts_with("passkey.") && !field.starts_with("file.")
}

fn card_present(item: &ItemState, kind: &str) -> bool {
    kind == kinds::CARD || item.fields.keys().any(|key| key.starts_with("card."))
}

fn urls(item: &ItemState) -> Vec<String> {
    item.get(keys::URLS)
        .and_then(FieldValue::as_list)
        .map(<[String]>::to_vec)
        .unwrap_or_default()
}

pub(crate) fn detail(state: &VaultState, item: &ItemState) -> Result<ItemDetail> {
    let s = |key| item.text(key).unwrap_or("").to_string();
    let kind = item.text(keys::KIND).unwrap_or(kinds::LOGIN).to_string();
    let version = |entry: &FieldEntry| ValueVersion {
        op: encode_op_ref(&entry.stamp.op_ref()),
        set_ms: entry.stamp.wall_ms(),
        device: device_label(state, &entry.stamp.author),
    };
    let card = card_present(item, &kind).then(|| CardDetail {
        holder: s(keys::CARD_HOLDER),
        brand: s(keys::CARD_BRAND),
        exp_month: s(keys::CARD_EXP_MONTH),
        exp_year: s(keys::CARD_EXP_YEAR),
        has_number: item.has(keys::CARD_NUMBER),
        has_cvv: item.has(keys::CARD_CVV),
    });
    let passkey = passkey_view(item, &kind);
    Ok(ItemDetail {
        id: item.id.to_string(),
        kind,
        title: s(keys::TITLE),
        username: s(keys::USERNAME),
        urls: urls(item),
        folder: item.text(keys::FOLDER).map(str::to_string),
        favorite: item.flag(keys::FAVORITE),
        trashed: item.is_trashed(),
        has_password: item.has(keys::PASSWORD),
        has_notes: item.has(keys::NOTES),
        has_totp: item.has(keys::TOTP),
        card,
        passkey,
        custom: custom_fields(state, item, |id, field| CustomFieldDetail {
            id: id.to_string(),
            label: field.label.clone(),
            hidden: field.hidden,
            has_value: !field.value.is_empty(),
            value: (!field.hidden).then(|| field.value.clone()),
        })?,
        created_ms: item.created.wall_ms(),
        updated_ms: item.updated.wall_ms(),
        updated_by: device_label(state, &item.updated.author),
        password_history: password_history(state, item, |entry, _| version(entry))?,
        conflicts: item
            .conflicted_fields()
            .into_iter()
            .filter(|field| can_show_conflict(field))
            .filter_map(|field| {
                Some(ConflictDetail {
                    field: field.to_string(),
                    current: version(item.winner(field)?),
                    alternatives: item.conflicts(field).into_iter().map(version).collect(),
                })
            })
            .collect(),
    })
}

pub(crate) fn reveal(
    state: &VaultState,
    item: &ItemState,
    secret: &ItemSecret,
) -> Result<Zeroizing<String>> {
    let field = match secret {
        ItemSecret::Password => keys::PASSWORD,
        ItemSecret::Notes => keys::NOTES,
        ItemSecret::Totp => keys::TOTP,
        ItemSecret::CardNumber => keys::CARD_NUMBER,
        ItemSecret::CardCvv => keys::CARD_CVV,
        ItemSecret::Custom { id } => {
            let key = format!("{}{id}", keys::CUSTOM_PREFIX);
            return match state.reveal(item, &key)?.as_deref() {
                Some(FieldValue::Custom(field)) => Ok(Zeroizing::new(field.value.clone())),
                _ => Err(EngineError::NotFound("custom field".into())),
            };
        }
        ItemSecret::PasswordHistory { op } => {
            let op = decode_op_ref(op)?;
            return password_history(state, item, |entry, value| {
                (entry.stamp.op_ref() == op).then(|| Zeroizing::new(value.to_string()))
            })?
            .into_iter()
            .flatten()
            .next()
            .ok_or_else(|| EngineError::NotFound("history value".into()));
        }
        ItemSecret::Conflict { field, op } => {
            let op = decode_op_ref(op)?;
            if can_show_conflict(field) {
                let alternatives = item.conflicts(field);
                if !alternatives.is_empty() {
                    let entry = alternatives
                        .into_iter()
                        .chain(item.winner(field))
                        .find(|entry| entry.stamp.op_ref() == op)
                        .ok_or_else(|| EngineError::NotFound("conflict value".into()))?;
                    let value = state.open_entry(item, field, entry)?;
                    return Ok(Zeroizing::new(value_text(&value)));
                }
            }
            return Err(EngineError::NotFound("conflict value".into()));
        }
    };
    state
        .reveal(item, field)?
        .and_then(|value| value.as_text().map(|t| Zeroizing::new(t.to_string())))
        .ok_or_else(|| EngineError::NotFound("field".into()))
}

pub(crate) fn view(state: &VaultState, item: &ItemState) -> Result<ItemView> {
    let s = |k: &str| item.text(k).unwrap_or("").to_string();
    let open = |k: &str| -> Result<String> {
        Ok(state
            .reveal(item, k)?
            .and_then(|v| v.as_text().map(str::to_string))
            .unwrap_or_default())
    };
    let kind = item.text(keys::KIND).unwrap_or(kinds::LOGIN).to_string();
    let card = card_present(item, &kind)
        .then(|| -> Result<CardFields> {
            Ok(CardFields {
                holder: s(keys::CARD_HOLDER),
                brand: s(keys::CARD_BRAND),
                number: open(keys::CARD_NUMBER)?,
                exp_month: s(keys::CARD_EXP_MONTH),
                exp_year: s(keys::CARD_EXP_YEAR),
                cvv: open(keys::CARD_CVV)?,
            })
        })
        .transpose()?;
    let passkey = passkey_view(item, &kind);
    let custom = custom_fields(state, item, |id, c| CustomFieldData {
        id: Some(id.to_string()),
        label: c.label.clone(),
        value: c.value.clone(),
        hidden: c.hidden,
    })?;
    let password_history = password_history(state, item, |e, value| HistoryEntry {
        value: value.to_string(),
        set_ms: e.stamp.wall_ms(),
        device: device_label(state, &e.stamp.author),
    })?;
    let mut conflicts = Vec::new();
    for field in item.conflicted_fields() {
        let Some(winner) = item.winner(field).filter(|_| can_show_conflict(field)) else {
            continue;
        };
        let to_value = |e: &FieldEntry| -> Result<ConflictValue> {
            Ok(ConflictValue {
                op: encode_op_ref(&e.stamp.op_ref()),
                value: value_text(&*state.open_entry(item, field, e)?),
                set_ms: e.stamp.wall_ms(),
                device: device_label(state, &e.stamp.author),
            })
        };
        conflicts.push(ConflictView {
            field: field.to_string(),
            current: to_value(winner)?,
            alternatives: item
                .conflicts(field)
                .into_iter()
                .map(to_value)
                .collect::<Result<_>>()?,
        });
    }
    Ok(ItemView {
        id: item.id.to_string(),
        kind,
        title: s(keys::TITLE),
        username: s(keys::USERNAME),
        password: open(keys::PASSWORD)?,
        urls: urls(item),
        notes: open(keys::NOTES)?,
        totp: open(keys::TOTP)?,
        folder: item.text(keys::FOLDER).map(str::to_string),
        favorite: item.flag(keys::FAVORITE),
        trashed: item.is_trashed(),
        card,
        passkey,
        custom,
        created_ms: item.created.wall_ms(),
        updated_ms: item.updated.wall_ms(),
        updated_by: device_label(state, &item.updated.author),
        password_history,
        conflicts,
    })
}

pub(crate) fn matches(item: &ItemState, q: &ItemQuery) -> bool {
    // Keep records from the removed development feature on disk, outside the supported UI.
    if item.text(keys::KIND) == Some("file") {
        return false;
    }
    if item.is_trashed() != q.trash {
        return false;
    }
    if q.favorites && !item.flag(keys::FAVORITE) {
        return false;
    }
    if let Some(folder) = q.folder.as_deref().filter(|f| !f.is_empty())
        && item.text(keys::FOLDER) != Some(folder)
    {
        return false;
    }
    match q.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => true,
        Some(needle) => {
            let needle = needle.to_lowercase();
            let hit = |k: &str| {
                item.text(k)
                    .is_some_and(|v| v.to_lowercase().contains(&needle))
            };
            // Notes are sealed and left out of search (owner decision).
            hit(keys::TITLE)
                || hit(keys::USERNAME)
                || item
                    .get(keys::URLS)
                    .and_then(FieldValue::as_list)
                    .is_some_and(|l| l.iter().any(|u| u.to_lowercase().contains(&needle)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wiping_an_item_view_clears_every_secret() {
        let secret = || "canary".to_string();
        let version = || ConflictValue {
            op: "op".into(),
            value: secret(),
            set_ms: 1,
            device: "Phone".into(),
        };
        let mut v = ItemView {
            id: "id".into(),
            kind: kinds::CARD.into(),
            title: "Title".into(),
            username: "alice".into(),
            password: secret(),
            urls: vec!["https://example.com".into()],
            notes: secret(),
            totp: secret(),
            folder: None,
            favorite: false,
            trashed: false,
            card: Some(CardFields {
                number: secret(),
                cvv: secret(),
                ..Default::default()
            }),
            passkey: None,
            custom: vec![CustomFieldData {
                id: None,
                label: secret(),
                value: secret(),
                hidden: true,
            }],
            created_ms: 1,
            updated_ms: 1,
            updated_by: "Phone".into(),
            password_history: vec![HistoryEntry {
                value: secret(),
                set_ms: 1,
                device: "Phone".into(),
            }],
            conflicts: vec![ConflictView {
                field: keys::PASSWORD.into(),
                current: version(),
                alternatives: vec![version(), version()],
            }],
        };
        assert_eq!(format!("{v:?}").matches("canary").count(), 11);
        v.wipe();
        assert!(!format!("{v:?}").contains("canary"), "{v:?}");
        assert_eq!((v.title.as_str(), v.username.as_str()), ("Title", "alice"));
    }
}
