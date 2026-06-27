use crate::{
    create_account_in_runtime_selected_db,
    ops::{
        AccountSummary, AccountSummaryParams, DemoDb, DemoTx, OrgId, OrgRow, UserId, UserRow,
        create_account,
    },
    postgres::PgDb,
    runtime::Db,
    shared::{StoreSnapshot, block_on},
    sqlite::SqliteDb,
};

#[test]
fn sqlite_runtime_tx_commits_generic_account_creation() {
    block_on(async {
        let db = Db::sqlite();
        let ids = create_account_in_runtime_selected_db(&db, "Dan", "Acme")
            .await
            .unwrap();

        assert_eq!(ids, (UserId(1), OrgId(1)));
        assert_eq!(
            db.snapshot(),
            StoreSnapshot {
                users: vec![(UserId(1), "Dan".to_owned())],
                orgs: vec![(OrgId(1), "Acme".to_owned())],
            }
        );
    });
}

#[test]
fn postgres_runtime_tx_commits_generic_account_creation() {
    block_on(async {
        let db = Db::postgres();
        let ids = create_account_in_runtime_selected_db(&db, "Ada", "Northwind")
            .await
            .unwrap();

        assert_eq!(ids, (UserId(1), OrgId(1)));
        assert_eq!(
            db.snapshot(),
            StoreSnapshot {
                users: vec![(UserId(1), "Ada".to_owned())],
                orgs: vec![(OrgId(1), "Northwind".to_owned())],
            }
        );
    });
}

#[test]
fn concrete_tx_uses_the_same_composable_function() {
    block_on(async {
        let db = PgDb::new();
        let mut tx = db.begin().await.unwrap();

        let ids = create_account(&mut tx, "Grace", "Compiler Labs")
            .await
            .unwrap();
        tx.commit().await.unwrap();

        assert_eq!(ids, (UserId(1), OrgId(1)));
        assert_eq!(
            db.snapshot(),
            StoreSnapshot {
                users: vec![(UserId(1), "Grace".to_owned())],
                orgs: vec![(OrgId(1), "Compiler Labs".to_owned())],
            }
        );
    });
}

#[test]
fn uncommitted_tx_does_not_modify_the_store() {
    block_on(async {
        let db = SqliteDb::new();
        let mut tx = db.begin().await.unwrap();

        create_account(&mut tx, "Linus", "Kernel Shop")
            .await
            .unwrap();
        drop(tx);

        assert_eq!(
            db.snapshot(),
            StoreSnapshot {
                users: Vec::new(),
                orgs: Vec::new(),
            }
        );
    });
}

#[test]
fn repeated_query_inside_tx_returns_the_same_snapshot_result() {
    block_on(async {
        let db = SqliteDb::new();
        let mut setup = db.begin().await.unwrap();
        create_account(&mut setup, "Dan", "Acme").await.unwrap();
        setup.commit().await.unwrap();

        let mut tx = db.begin().await.unwrap();
        let first = tx
            .get_account_summary(AccountSummaryParams::new("Dan", "Acme"))
            .await
            .unwrap();
        let second = tx
            .get_account_summary(AccountSummaryParams::new("Dan", "Acme"))
            .await
            .unwrap();

        assert_eq!(first, second);
    });
}

#[test]
fn runtime_tx_exposes_account_ops_when_all_variants_execute_the_operation() {
    block_on(async {
        let db = Db::sqlite();
        create_account_in_runtime_selected_db(&db, "Dan", "Acme")
            .await
            .unwrap();

        let mut tx = db.begin().await.unwrap();
        let summary = tx
            .get_account_summary(AccountSummaryParams::new("Dan", "Acme"))
            .await
            .unwrap();

        assert_eq!(
            summary,
            AccountSummary {
                user: Some(UserRow {
                    id: UserId(1),
                    name: "Dan".to_owned(),
                }),
                org: Some(OrgRow {
                    id: OrgId(1),
                    name: "Acme".to_owned(),
                }),
            }
        );
    });
}

#[test]
fn transaction_reads_its_own_writes() {
    block_on(async {
        let db = PgDb::new();
        let mut tx = db.begin().await.unwrap();

        let before = tx
            .get_account_summary(AccountSummaryParams::new("Dan", "Acme"))
            .await
            .unwrap();
        assert_eq!(
            before,
            AccountSummary {
                user: None,
                org: None,
            }
        );

        create_account(&mut tx, "Dan", "Acme").await.unwrap();

        let after = tx
            .get_account_summary(AccountSummaryParams::new("Dan", "Acme"))
            .await
            .unwrap();
        assert_eq!(
            after,
            AccountSummary {
                user: Some(UserRow {
                    id: UserId(1),
                    name: "Dan".to_owned(),
                }),
                org: Some(OrgRow {
                    id: OrgId(1),
                    name: "Acme".to_owned(),
                }),
            }
        );
    });
}
