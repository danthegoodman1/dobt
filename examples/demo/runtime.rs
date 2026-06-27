use dobt::{DbMethod, runtime_adapter_for};

use crate::{
    ops::*,
    postgres::{PgDb, PgTx},
    shared::{DbError, StoreSnapshot},
    sqlite::{SqliteDb, SqliteTx},
};

runtime_adapter_for! {
    trait crate::ops::DemoTx;

    #[derive(Debug)]
    pub(crate) enum Db;

    #[derive(Debug)]
    pub(crate) enum DbTx<'db>;

    impl DemoDb for Db;
    impl DemoTx for DbTx<'_>;
    error DbError;

    variants {
        Sqlite(SqliteDb, SqliteTx<'db>),
        Pg(PgDb, PgTx<'db>),
    }
}

impl Db {
    pub(crate) fn sqlite() -> Self {
        Self::Sqlite(SqliteDb::new())
    }

    pub(crate) fn postgres() -> Self {
        Self::Pg(PgDb::new())
    }

    pub(crate) fn snapshot(&self) -> StoreSnapshot {
        match self {
            Self::Sqlite(db) => db.snapshot(),
            Self::Pg(db) => db.snapshot(),
        }
    }
}
