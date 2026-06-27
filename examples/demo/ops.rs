use dobt::DbMethod;
use serde::Serialize;

use crate::shared::DbError;

pub(crate) trait DemoDb {
    type Tx<'db>: DemoTx
    where
        Self: 'db;

    async fn begin(&self) -> Result<Self::Tx<'_>, DbError>;
}

#[dobt::db_tx_adapter]
pub(crate) trait DemoTx {
    async fn commit(self) -> Result<(), DbError>
    where
        Self: Sized;

    async fn insert_user(
        &mut self,
        params: <InsertUser as DbMethod>::Params,
    ) -> Result<<InsertUser as DbMethod>::Output, DbError>;

    async fn insert_org(
        &mut self,
        params: <InsertOrg as DbMethod>::Params,
    ) -> Result<<InsertOrg as DbMethod>::Output, DbError>;

    async fn get_account_summary(
        &mut self,
        params: <GetAccountSummary as DbMethod>::Params,
    ) -> Result<<GetAccountSummary as DbMethod>::Output, DbError>;
}

pub(crate) async fn create_account<T>(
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct UserId(pub(crate) u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct OrgId(pub(crate) u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct InsertUserParams {
    pub(crate) name: String,
}

impl InsertUserParams {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct InsertUserOutput {
    pub(crate) id: UserId,
}

pub(crate) struct InsertUser;

impl DbMethod for InsertUser {
    const NAME: &'static str = "user.insert";

    type Params = InsertUserParams;
    type Output = InsertUserOutput;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct InsertOrgParams {
    pub(crate) name: String,
}

impl InsertOrgParams {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct InsertOrgOutput {
    pub(crate) id: OrgId,
}

pub(crate) struct InsertOrg;

impl DbMethod for InsertOrg {
    const NAME: &'static str = "org.insert";

    type Params = InsertOrgParams;
    type Output = InsertOrgOutput;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AccountSummaryParams {
    pub(crate) user_name: String,
    pub(crate) org_name: String,
}

impl AccountSummaryParams {
    pub(crate) fn new(user_name: &str, org_name: &str) -> Self {
        Self {
            user_name: user_name.to_owned(),
            org_name: org_name.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct UserRow {
    pub(crate) id: UserId,
    pub(crate) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct OrgRow {
    pub(crate) id: OrgId,
    pub(crate) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AccountSummary {
    pub(crate) user: Option<UserRow>,
    pub(crate) org: Option<OrgRow>,
}

pub(crate) struct GetAccountSummary;

impl DbMethod for GetAccountSummary {
    const NAME: &'static str = "account.get_summary";

    type Params = AccountSummaryParams;
    type Output = AccountSummary;
}
