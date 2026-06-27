use std::{
    error::Error,
    fmt,
    future::Future,
    pin::pin,
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
};

use crate::ops::{OrgId, OrgRow, UserId, UserRow};

#[derive(Debug)]
pub(crate) enum DbError {
    EmptyName(&'static str),
    TransactionAlreadyFinished,
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(entity) => write!(f, "{entity} name cannot be empty"),
            Self::TransactionAlreadyFinished => write!(f, "transaction is already finished"),
        }
    }
}

impl Error for DbError {}

#[derive(Debug, Default)]
pub(crate) struct MockStore {
    next_user_id: u64,
    next_org_id: u64,
    pub(crate) users: Vec<(UserId, String)>,
    pub(crate) orgs: Vec<(OrgId, String)>,
}

impl MockStore {
    pub(crate) fn allocate_user_id(&mut self) -> UserId {
        self.next_user_id += 1;
        UserId(self.next_user_id)
    }

    pub(crate) fn allocate_org_id(&mut self) -> OrgId {
        self.next_org_id += 1;
        OrgId(self.next_org_id)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct StoreSnapshot {
    pub(crate) users: Vec<(UserId, String)>,
    pub(crate) orgs: Vec<(OrgId, String)>,
}

impl StoreSnapshot {
    pub(crate) fn from_store(store: &MockStore) -> Self {
        Self {
            users: store.users.clone(),
            orgs: store.orgs.clone(),
        }
    }
}

pub(crate) fn validate_name<'name>(
    entity: &'static str,
    name: &'name str,
) -> Result<&'name str, DbError> {
    let name = name.trim();

    if name.is_empty() {
        Err(DbError::EmptyName(entity))
    } else {
        Ok(name)
    }
}

pub(crate) fn find_user_row(
    staged_users: &[(UserId, String)],
    snapshot_users: &[(UserId, String)],
    name: &str,
) -> Option<UserRow> {
    staged_users
        .iter()
        .chain(snapshot_users.iter())
        .find_map(|(id, stored_name)| {
            (stored_name == name).then(|| UserRow {
                id: *id,
                name: stored_name.clone(),
            })
        })
}

pub(crate) fn find_org_row(
    staged_orgs: &[(OrgId, String)],
    snapshot_orgs: &[(OrgId, String)],
    name: &str,
) -> Option<OrgRow> {
    staged_orgs
        .iter()
        .chain(snapshot_orgs.iter())
        .find_map(|(id, stored_name)| {
            (stored_name == name).then(|| OrgRow {
                id: *id,
                name: stored_name.clone(),
            })
        })
}

pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::from(Arc::new(NoopWake));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);

    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

struct NoopWake;

impl Wake for NoopWake {
    fn wake(self: Arc<Self>) {}
}
