mod ops;
mod postgres;
mod runtime;
mod shared;
mod sqlite;

#[cfg(test)]
mod demo_tests;

use std::error::Error;

use crate::{
    ops::{AccountSummaryParams, DemoDb, DemoTx, create_account},
    postgres::PgDb,
    runtime::Db,
    shared::block_on,
};

async fn create_account_in_runtime_selected_db(
    db: &Db,
    user_name: &str,
    org_name: &str,
) -> Result<(ops::UserId, ops::OrgId), Box<dyn Error>> {
    let mut tx = db.begin().await?;
    let ids = create_account(&mut tx, user_name, org_name).await?;
    tx.commit().await?;
    Ok(ids)
}

async fn demo() -> Result<(), Box<dyn Error>> {
    let sqlite = Db::sqlite();
    let pg = Db::postgres();

    println!("--- runtime-selected sqlite ---");
    let sqlite_ids = create_account_in_runtime_selected_db(&sqlite, "Dan", "Acme").await?;
    println!("created via sqlite adapter: {sqlite_ids:?}");
    println!("sqlite snapshot after commit: {:?}\n", sqlite.snapshot());

    println!("--- query inside a runtime-selected sqlite tx ---");
    let mut tx = sqlite.begin().await?;
    let params = AccountSummaryParams::new("Dan", "Acme");
    let first = tx.get_account_summary(params).await?;
    let second = tx
        .get_account_summary(AccountSummaryParams::new("Dan", "Acme"))
        .await?;
    println!("first read: {first:?}");
    println!("second read: {second:?}");
    tx.commit().await?;
    println!();

    println!("--- runtime-selected postgres ---");
    let pg_ids = create_account_in_runtime_selected_db(&pg, "Ada", "Northwind").await?;
    println!("created via postgres adapter: {pg_ids:?}");
    println!("postgres snapshot after commit: {:?}\n", pg.snapshot());

    println!("--- concrete tx also works with the same generic function ---");
    let concrete_pg = PgDb::new();
    let mut tx = concrete_pg.begin().await?;
    let direct_ids = create_account(&mut tx, "Grace", "Compiler Labs").await?;
    tx.commit().await?;
    println!("created through concrete PgTx: {direct_ids:?}");
    println!("concrete postgres snapshot: {:?}", concrete_pg.snapshot());

    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    block_on(demo())
}
