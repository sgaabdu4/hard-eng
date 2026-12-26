//! What the statements told about each column, and which new type holds each old value.

use super::{Added, Dialect, Tables, is_computed};
use sqlparser::ast::{
    CharacterLength, ColumnOption, DataType, ExactNumberInfo, Expr, TimezoneInfo, Value,
};
use std::collections::{BTreeMap, BTreeSet};

/// A table and a column.
pub(super) type Key = (String, String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Int {
        bytes: u8,
        unsigned: bool,
    },
    /// The most characters, or no limit.
    Varchar(Option<u64>),
    /// `tinytext` is 1, `text` 2, `mediumtext` 3 and `longtext` 4.
    Text(u8),
    /// The precision and the scale, or no limit.
    Decimal(Option<(i128, i128)>),
    Enum(Vec<String>),
    Other(String),
}

#[derive(Clone, Debug)]
pub(super) struct Column {
    pub(super) kind: Type,
    /// `NOT NULL`, where `None` stands for not known.
    pub(super) is_required: Option<bool>,
    pub(super) is_key: bool,
    pub(super) has_default: bool,
    pub(super) is_computed: bool,
    pub(super) charset: Option<String>,
}

fn is_serial(data_type: &DataType) -> bool {
    matches!(data_type, DataType::Custom(name, _) if serial(&name.to_string()).is_some())
}

fn serial(name: &str) -> Option<u8> {
    match name.to_ascii_lowercase().as_str() {
        "smallserial" | "serial2" => Some(2),
        "serial" | "serial4" => Some(4),
        "bigserial" | "serial8" => Some(8),
        _ => None,
    }
}

/// A value that the database gives to a row whose insert leaves the column out.
fn has_default<'a>(
    data_type: &DataType,
    mut options: impl Iterator<Item = &'a ColumnOption>,
) -> bool {
    is_serial(data_type)
        || options.any(|one| match one {
            ColumnOption::Default(Expr::Value(value)) => value.value != Value::Null,
            ColumnOption::Default(_)
            | ColumnOption::Generated { .. }
            | ColumnOption::Identity(_) => true,
            ColumnOption::DialectSpecific(tokens) => tokens.iter().any(|token| {
                let word = token.to_string();
                word.eq_ignore_ascii_case("AUTO_INCREMENT")
                    || word.eq_ignore_ascii_case("AUTOINCREMENT")
            }),
            _ => false,
        })
}

fn length(of: Option<&CharacterLength>) -> Option<u64> {
    match of {
        Some(CharacterLength::IntegerLength { length, .. }) => Some(*length),
        Some(CharacterLength::Max) | None => None,
    }
}

impl Tables {
    fn type_of(&self, data_type: &DataType) -> Type {
        use DataType as D;
        let int = |bytes, unsigned| Type::Int { bytes, unsigned };
        let is_mysql = self.dialect == Dialect::MySql;
        match data_type {
            D::TinyInt(_) => int(1, false),
            D::Bool | D::Boolean if is_mysql => int(1, false),
            D::TinyIntUnsigned(_) | D::UTinyInt => int(1, true),
            D::SmallInt(_) | D::Int2(_) => int(2, false),
            D::SmallIntUnsigned(_) | D::Int2Unsigned(_) | D::USmallInt => int(2, true),
            D::MediumInt(_) => int(3, false),
            D::MediumIntUnsigned(_) => int(3, true),
            D::Int(_) | D::Int4(_) | D::Integer(_) => int(4, false),
            D::IntUnsigned(_) | D::Int4Unsigned(_) | D::IntegerUnsigned(_) => int(4, true),
            D::BigInt(_) | D::Int8(_) => int(8, false),
            D::BigIntUnsigned(_) | D::Int8Unsigned(_) | D::UBigInt => int(8, true),
            D::Varchar(of) | D::CharacterVarying(of) | D::CharVarying(of) | D::Nvarchar(of) => {
                Type::Varchar(length(of.as_ref()))
            }
            D::TinyText => Type::Text(1),
            D::Text => Type::Text(2),
            D::MediumText => Type::Text(3),
            D::LongText => Type::Text(4),
            D::Numeric(of) | D::Decimal(of) | D::Dec(of) => Type::Decimal(match of {
                ExactNumberInfo::None => is_mysql.then_some((10, 0)),
                ExactNumberInfo::Precision(precision) => Some((i128::from(*precision), 0)),
                ExactNumberInfo::PrecisionAndScale(precision, scale) => {
                    Some((i128::from(*precision), i128::from(*scale)))
                }
            }),
            D::Enum(members, _) => Type::Enum(
                members
                    .iter()
                    .map(|member| match member {
                        sqlparser::ast::EnumMember::Name(name)
                        | sqlparser::ast::EnumMember::NamedValue(name, _) => name.clone(),
                    })
                    .collect(),
            ),
            D::Custom(name, modifiers) => match serial(&name.to_string()) {
                Some(bytes) => int(bytes, false),
                None if modifiers.is_empty() => Type::Other(self.lasting(name)),
                None => Type::Other(format!("{}{modifiers:?}", self.lasting(name))),
            },
            D::Timestamp(precision, zone) => {
                let zone = matches!(zone, TimezoneInfo::Tz | TimezoneInfo::WithTimeZone);
                Type::Other(format!("timestamp {zone} {precision:?}"))
            }
            other => Type::Other(other.to_string().to_lowercase()),
        }
    }

    pub(super) fn shape<'a>(
        &self,
        data_type: &DataType,
        options: impl Iterator<Item = &'a ColumnOption> + Clone,
    ) -> Column {
        let is_key = options
            .clone()
            .any(|one| matches!(one, ColumnOption::PrimaryKey(_)));
        let is_identity = options.clone().any(|one| {
            matches!(
                one,
                ColumnOption::Generated {
                    generation_expr: None,
                    ..
                }
            )
        });
        let is_required = is_key
            || is_identity
            || is_serial(data_type)
            || options
                .clone()
                .any(|one| matches!(one, ColumnOption::NotNull));
        let charset = options.clone().find_map(|one| match one {
            ColumnOption::CharacterSet(name) => Some(name.to_string().to_lowercase()),
            _ => None,
        });
        Column {
            kind: self.type_of(data_type),
            is_required: Some(is_required),
            is_key,
            has_default: has_default(data_type, options.clone()),
            is_computed: is_computed(options),
            charset,
        }
    }

    /// A column of which only the type is told.
    pub(super) fn of_type(&self, data_type: &DataType) -> Column {
        Column {
            kind: self.type_of(data_type),
            is_required: None,
            is_key: false,
            has_default: false,
            is_computed: false,
            charset: None,
        }
    }

    /// `true` when each value of the type `old` is a value of the type `new`.
    pub(super) fn holds(&self, old: &Type, new: &Type) -> bool {
        match (old, new) {
            (
                Type::Int { bytes, unsigned },
                Type::Int {
                    bytes: more,
                    unsigned: same,
                },
            ) => unsigned == same && more >= bytes,
            (Type::Varchar(old), Type::Varchar(new)) => {
                new.is_none_or(|new| old.is_some_and(|old| new >= old))
            }
            (Type::Varchar(_) | Type::Enum(_), Type::Text(rank)) => *rank >= 2,
            (Type::Text(old), Type::Text(new)) => new >= old,
            (Type::Text(_), Type::Varchar(None)) | (Type::Decimal(_), Type::Decimal(None)) => true,
            (Type::Decimal(Some((digits, scale))), Type::Decimal(Some((more, finer)))) => {
                finer >= scale && more - finer >= digits - scale
            }
            (Type::Enum(old), Type::Enum(new)) => old.iter().all(|value| new.contains(value)),
            // A type that this change makes under an old name is another type.
            (Type::Other(old), Type::Other(new)) => {
                old == new && !self.made.contains_key(&format!("type {new}"))
            }
            _ => old == new,
        }
    }

    /// What the column was before this change, when the statements told it.
    pub(super) fn base(&self, key: &Key) -> Option<&Column> {
        if self.is_unread(&key.0) {
            return None;
        }
        self.before.get(key).or_else(|| self.shapes.get(key))
    }

    /// Call before each change of a column, so that `base` still gives what it was.
    pub(super) fn keep_base(&mut self, key: &Key) {
        if let Some(column) = self.shapes.get(key) {
            self.before
                .entry(key.clone())
                .or_insert_with(|| column.clone());
        }
    }

    pub(super) fn forget_table(&mut self, table: &str) {
        self.added.retain(|(of, _), _| of != table);
        self.shapes.retain(|(of, _), _| of != table);
        self.before.retain(|(of, _), _| of != table);
        self.loosened.retain(|(of, _)| of != table);
    }

    pub(super) fn forget_column(&mut self, key: &Key) -> Option<Added> {
        self.shapes.remove(key);
        self.before.remove(key);
        self.loosened.remove(key);
        self.added.remove(key)
    }

    pub(super) fn move_table(&mut self, from: &str, to: &str) {
        let renamed = |key: &Key| (key.0 == from).then(|| (to.to_owned(), key.1.clone()));
        self.loosened = moved(&self.loosened, renamed);
        rekey(&mut self.added, renamed);
        rekey(&mut self.shapes, renamed);
        rekey(&mut self.before, renamed);
    }

    pub(super) fn move_column(&mut self, key: &Key, to: &str) {
        let renamed = |one: &Key| (one == key).then(|| (key.0.clone(), to.to_owned()));
        self.loosened = moved(&self.loosened, renamed);
        rekey(&mut self.added, renamed);
        rekey(&mut self.shapes, renamed);
        rekey(&mut self.before, renamed);
    }
}

fn moved(keys: &BTreeSet<Key>, renamed: impl Fn(&Key) -> Option<Key>) -> BTreeSet<Key> {
    let each = keys.iter();
    each.map(|key| renamed(key).unwrap_or_else(|| key.clone()))
        .collect()
}

fn rekey<T>(map: &mut BTreeMap<Key, T>, renamed: impl Fn(&Key) -> Option<Key>) {
    let moved: Vec<(Key, Key)> = map
        .keys()
        .filter_map(|key| Some((key.clone(), renamed(key)?)))
        .collect();
    for (from, to) in moved {
        if let Some(value) = map.remove(&from) {
            map.insert(to, value);
        }
    }
}
