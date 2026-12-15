/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Binds the values of a sea-query statement as rusqlite parameters.
// Based on sea-query-rusqlite 0.8.0 (MIT OR Apache-2.0), which requires rusqlite 0.38.

use rusqlite::ToSql;
use rusqlite::types::{Null, ToSqlOutput};
use sea_query::{
    DeleteStatement, InsertStatement, OptionEnum, QueryBuilder, SelectStatement, UpdateStatement,
    Value, WithQuery,
};

pub struct RusqliteValue(pub Value);

pub struct RusqliteValues(pub Vec<RusqliteValue>);

impl RusqliteValues {
    pub fn as_params(&self) -> Vec<&dyn ToSql> {
        self.0.iter().map(|value| value as &dyn ToSql).collect()
    }
}

pub trait RusqliteBinder {
    fn build_rusqlite<T: QueryBuilder>(&self, query_builder: T) -> (String, RusqliteValues);
}

macro_rules! impl_rusqlite_binder {
    ($statement:ident) => {
        impl RusqliteBinder for $statement {
            fn build_rusqlite<T: QueryBuilder>(
                &self,
                query_builder: T,
            ) -> (String, RusqliteValues) {
                let (query, values) = self.build(query_builder);
                (
                    query,
                    RusqliteValues(values.into_iter().map(RusqliteValue).collect()),
                )
            }
        }
    };
}

impl_rusqlite_binder!(SelectStatement);
impl_rusqlite_binder!(UpdateStatement);
impl_rusqlite_binder!(InsertStatement);
impl_rusqlite_binder!(DeleteStatement);
impl_rusqlite_binder!(WithQuery);

impl ToSql for RusqliteValue {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        match &self.0 {
            Value::Bool(value) => value.to_sql(),
            Value::TinyInt(value) => value.to_sql(),
            Value::SmallInt(value) => value.to_sql(),
            Value::Int(value) => value.to_sql(),
            Value::BigInt(value) => value.to_sql(),
            Value::TinyUnsigned(value) => value.to_sql(),
            Value::SmallUnsigned(value) => value.to_sql(),
            Value::Unsigned(value) => value.to_sql(),
            Value::BigUnsigned(value) => value.to_sql(),
            Value::Float(value) => value.to_sql(),
            Value::Double(value) => value.to_sql(),
            Value::String(value) => match value {
                Some(value) => value.as_str().to_sql(),
                None => Null.to_sql(),
            },
            Value::Enum(value) => match value {
                OptionEnum::Some(value) => value.value.as_ref().to_sql(),
                OptionEnum::None(_) => Null.to_sql(),
            },
            Value::Char(value) => match value {
                Some(value) => Ok(ToSqlOutput::from(value.to_string())),
                None => Null.to_sql(),
            },
            Value::Bytes(value) => match value {
                Some(value) => value.as_slice().to_sql(),
                None => Null.to_sql(),
            },
        }
    }
}
