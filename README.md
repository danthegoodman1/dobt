# dobt

[docs.rs](https://docs.rs/dobt) | [crates.io](https://crates.io/crates/dobt)

**DB Ops By Tx**: define your database operations on the transaction handle.

`dobt` is for Rust apps that want to support multiple database backends without
pretending SQL is portable. Instead of writing one "database agnostic" SQL layer,
you define one app-level transaction trait and let each backend implement it with
native SQL and native transaction types.

The shape is:

```rust
let mut tx = db.begin().await?;
create_account(&mut tx, "Dan", "Acme").await?;
tx.commit().await?;
```

Higher-level code depends on the transaction capability it needs:

```rust
async fn create_account<T>(
    tx: &mut T,
    user_name: &str,
    org_name: &str,
) -> Result<(UserId, OrgId), DbError>
where
    T: DemoTx,
{
    let user = tx.insert_user(InsertUserParams::new(user_name)).await?;
    let org = tx.insert_org(InsertOrgParams::new(org_name)).await?;
    Ok((user.id, org.id))
}
```

At runtime, you can still choose SQLite, Postgres, or another backend through an
enum adapter generated from the same transaction trait.

## Crates

```text
dobt           typed method descriptors and public proc macro re-exports
dobt-macros    proc macro implementation
```

Most users depend on `dobt` only.

```bash
cargo add dobt
```

## Define The Interface

Your app owns the database and transaction traits:

```rust
use dobt::DbMethod;

trait DemoDb {
    type Tx<'db>: DemoTx
    where
        Self: 'db;

    async fn begin(&self) -> Result<Self::Tx<'_>, DbError>;
}

#[dobt::db_tx_adapter]
trait DemoTx {
    async fn commit(self) -> Result<(), DbError)
    where
        Self: Sized;

    async fn insert_user(
        &mut self,
        params: <InsertUser as DbMethod>::Params,
    ) -> Result<<InsertUser as DbMethod>::Output, DbError>;

    async fn get_account_summary(
        &mut self,
        params: <GetAccountSummary as DbMethod>::Params,
    ) -> Result<<GetAccountSummary as DbMethod>::Output, DbError>;
}
```

`DemoTx` is the contract. If you add a method to it, every backend transaction
must implement that method.

## Define Methods

Each operation has one params type, one output type, and one stable name:

```rust
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct InsertUserParams {
    name: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct InsertUserOutput {
    id: UserId,
}

struct InsertUser;

impl DbMethod for InsertUser {
    const NAME: &'static str = "user.insert";

    type Params = InsertUserParams;
    type Output = InsertUserOutput;
}
```

For methods that return nothing, use unit:

```rust
type Output = ();
```

## Implement A Backend

Each backend implements the app's DB and transaction traits using its own SQL,
driver, pool, transaction type, and error handling.

```rust
struct SqliteDb {
    // real code would hold a pool or connection factory
}

struct SqliteTx<'db> {
    // real code would hold the actual SQLite transaction
}

impl DemoDb for SqliteDb {
    type Tx<'db> = SqliteTx<'db>;

    async fn begin(&self) -> Result<Self::Tx<'_>, DbError> {
        // start a SQLite transaction
        Ok(SqliteTx { /* ... */ })
    }
}

impl DemoTx for SqliteTx<'_> {
    async fn commit(self) -> Result<(), DbError> {
        // commit SQLite transaction
        Ok(())
    }

    async fn insert_user(
        &mut self,
        params: InsertUserParams,
    ) -> Result<InsertUserOutput, DbError> {
        // SQLite-specific SQL goes here.
        Ok(InsertUserOutput { id })
    }
}
```

A Postgres backend implements the same `DemoTx` methods with Postgres-specific
SQL. The point is not to hide backend differences. The point is to keep those
differences behind one app-level transaction interface.

## Runtime Backend Choice

`#[dobt::db_tx_adapter]` reads the transaction trait. `runtime_adapter_for!`
uses that trait to generate the runtime-selected DB and transaction enums.

```rust
use dobt::runtime_adapter_for;

runtime_adapter_for! {
    trait crate::ops::DemoTx;

    #[derive(Debug)]
    enum Db;

    #[derive(Debug)]
    enum DbTx<'db>;

    impl DemoDb for Db;
    impl DemoTx for DbTx<'_>;
    error DbError;

    variants {
        Sqlite(SqliteDb, SqliteTx<'db>),
        Pg(PgDb, PgTx<'db>),
    }
}
```

This generates:

- `enum Db`
- `enum DbTx<'db>`
- `impl DemoDb for Db`
- `impl DemoTx for DbTx<'_>`

Every generated transaction method forwards to every backend variant. If one
backend transaction does not implement a required operation, the runtime adapter
does not compile.

If you need to name the generated adapter macro directly, you can override the default:

```rust
#[dobt::db_tx_adapter(adapter_macro = my_runtime_adapter)]
trait DemoTx { /* ... */ }
```

## Rules

- Put app database operations on the transaction handle.
- Keep `Db` mostly as a transaction factory.
- Let every backend write native SQL for the same app-level operation.
- Give every method one serializable params type and one serializable output type.
- Use `()` for methods with no meaningful output.
- Use `runtime_adapter_for!` when backend selection is runtime-configured.

## Demo

This repository includes a mock SQLite/Postgres walkthrough:

```bash
cargo run --example demo
cargo test --workspace
```

The demo does not connect to real databases. It exists to show the type shape,
runtime adapter generation, and compile-time enforcement that each backend
implements the same transaction interface.
