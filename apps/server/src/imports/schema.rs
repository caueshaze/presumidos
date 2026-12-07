use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An omitted field is different from an explicit JSON null.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Field<T> {
    #[default]
    Missing,
    Null,
    Value(T),
}
impl<T> Field<T> {
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing)
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Option::<T>::deserialize(d).map(|v| v.map_or(Self::Null, Self::Value))
    }
}
impl<T: Serialize> Serialize for Field<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Missing | Self::Null => s.serialize_none(),
            Self::Value(v) => v.serialize(s),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkImport {
    pub format: String,
    pub schema_version: u32,
    pub event: BulkEvent,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artists: Vec<BulkArtist>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entities: Vec<BulkArtist>,
    pub categories: Vec<BulkCategory>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkEvent {
    pub key: String,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub name: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub year: Field<u32>,
    pub lock_at: String,
    pub reveal_at: String,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub description: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub image_url: Field<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkArtist {
    pub key: String,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub name: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub kind: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub image_url: Field<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkCategory {
    pub key: String,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub name: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub group: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub lock_at: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub reveal_at: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub options: Field<Vec<BulkOption>>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkOption {
    pub key: String,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub name: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub image_url: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub visual_entity_key: Field<String>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub artists: Field<Vec<BulkCredit>>,
    #[serde(default, skip_serializing_if = "Field::is_missing")]
    pub entities: Field<Vec<BulkCredit>>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BulkCredit {
    pub key: String,
    #[serde(default)]
    pub roles: Vec<String>,
}

/// Adapt V1 (`artists`) documents into the canonical V2 (`entities`) structure.
pub fn adapt_v1_to_v2(source: &BulkImport) -> BulkImport {
    let mut out = source.clone();
    if out.schema_version == 1 {
        out.schema_version = 2;
        out.entities = std::mem::take(&mut out.artists);
        for category in &mut out.categories {
            if let Field::Value(options) = &mut category.options {
                for option in options {
                    option.entities = std::mem::replace(&mut option.artists, Field::Missing);
                }
            }
        }
    }
    for entity in &mut out.entities {
        if let Field::Value(kind) = &mut entity.kind {
            let norm = kind.trim().to_lowercase();
            *kind = if norm == "artist" || norm.is_empty() {
                "person".into()
            } else {
                norm
            };
        }
    }
    out
}
