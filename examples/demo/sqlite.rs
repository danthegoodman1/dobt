use std::cell::RefCell;

use crate::{
    ops::{
        AccountSummary, AccountSummaryParams, DemoDb, DemoTx, InsertOrgOutput, InsertOrgParams,
        InsertUserOutput, InsertUserParams, OrgId, UserId,
    },
    shared::{DbError, MockStore, StoreSnapshot, find_org_row, find_user_row, validate_name},
};

#[derive(Debug, Default)]
pub(crate) struct SqliteDb {
    store: RefCell<MockStore>,
}

impl SqliteDb {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn snapshot(&self) -> StoreSnapshot {
        StoreSnapshot::from_store(&self.store.borrow())
    }
}

impl DemoDb for SqliteDb {
    type Tx<'db> = SqliteTx<'db>;

    async fn begin(&self) -> Result<Self::Tx<'_>, DbError> {
        Ok(SqliteTx::new(&self.store))
    }
}

#[derive(Debug)]
pub(crate) struct SqliteTx<'db> {
    store: &'db RefCell<MockStore>,
    snapshot_users: Vec<(UserId, String)>,
    snapshot_orgs: Vec<(OrgId, String)>,
    staged_users: Vec<(UserId, String)>,
    staged_orgs: Vec<(OrgId, String)>,
    finished: bool,
}

impl<'db> SqliteTx<'db> {
    fn new(store: &'db RefCell<MockStore>) -> Self {
        let (snapshot_users, snapshot_orgs) = {
            let snapshot = store.borrow();
            (snapshot.users.clone(), snapshot.orgs.clone())
        };

        Self {
            store,
            snapshot_users,
            snapshot_orgs,
            staged_users: Vec::new(),
            staged_orgs: Vec::new(),
            finished: false,
        }
    }

    fn ensure_open(&self) -> Result<(), DbError> {
        if self.finished {
            Err(DbError::TransactionAlreadyFinished)
        } else {
            Ok(())
        }
    }
}

impl DemoTx for SqliteTx<'_> {
    async fn commit(mut self) -> Result<(), DbError> {
        self.ensure_open()?;

        let mut store = self.store.borrow_mut();
        store.users.append(&mut self.staged_users);
        store.orgs.append(&mut self.staged_orgs);
        self.finished = true;

        println!("sqlite: COMMIT");
        Ok(())
    }

    async fn insert_user(&mut self, params: InsertUserParams) -> Result<InsertUserOutput, DbError> {
        self.ensure_open()?;
        let name = validate_name("user", &params.name)?;
        let user_id = self.store.borrow_mut().allocate_user_id();

        println!(
            "sqlite: INSERT INTO users (name) VALUES (?1) RETURNING id; -- {:?}, {name}",
            user_id
        );

        self.staged_users.push((user_id, name.to_owned()));
        Ok(InsertUserOutput { id: user_id })
    }

    async fn insert_org(&mut self, params: InsertOrgParams) -> Result<InsertOrgOutput, DbError> {
        self.ensure_open()?;
        let name = validate_name("org", &params.name)?;
        let org_id = self.store.borrow_mut().allocate_org_id();

        println!(
            "sqlite: INSERT INTO orgs (name) VALUES (?1) RETURNING id; -- {:?}, {name}",
            org_id
        );

        self.staged_orgs.push((org_id, name.to_owned()));
        Ok(InsertOrgOutput { id: org_id })
    }

    async fn get_account_summary(
        &mut self,
        params: AccountSummaryParams,
    ) -> Result<AccountSummary, DbError> {
        self.ensure_open()?;

        println!(
            "sqlite: SELECT user/org summary WHERE user.name = ?1 AND org.name = ?2; -- {}, {}",
            params.user_name, params.org_name
        );

        Ok(AccountSummary {
            user: find_user_row(&self.staged_users, &self.snapshot_users, &params.user_name),
            org: find_org_row(&self.staged_orgs, &self.snapshot_orgs, &params.org_name),
        })
    }
}
