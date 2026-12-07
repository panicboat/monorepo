use std::future::Future;

use super::cursor::{Cursor, Listed};

const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<Cursor>,
    pub has_more: bool,
}

impl<T> Page<T> {
    pub fn empty() -> Page<T> {
        Page {
            items: Vec::new(),
            next_cursor: None,
            has_more: false,
        }
    }
}

pub fn page_limit(raw: i32) -> u32 {
    limit_within(raw, DEFAULT_LIMIT, MAX_LIMIT)
}

pub fn limit_within(raw: i32, default: u32, max: u32) -> u32 {
    match u32::try_from(raw) {
        Ok(0) | Err(_) => default,
        Ok(limit) => limit.min(max),
    }
}

// Not AsyncFnMut: it makes the returned future non-Send when the closures borrow a use case
pub async fn fill<T, E, F, FF, K, KF>(
    limit: u32,
    cursor: Option<Cursor>,
    mut fetch: F,
    mut keep: K,
) -> Result<Page<T>, E>
where
    F: FnMut(Option<Cursor>) -> FF,
    FF: Future<Output = Result<Vec<Listed<T>>, E>>,
    K: FnMut(Vec<Listed<T>>) -> KF,
    KF: Future<Output = Result<Vec<Listed<T>>, E>>,
{
    let limit = limit as usize;
    let mut cursor = cursor;
    let mut kept = Vec::new();
    loop {
        let rows = fetch(cursor).await?;
        let fetched = rows.len();
        let resume = rows.last().map(|row| row.cursor.clone());
        kept.extend(keep(rows).await?);
        if kept.len() > limit || fetched <= limit {
            break;
        }
        cursor = resume;
    }
    let has_more = kept.len() > limit;
    kept.truncate(limit);
    let next_cursor = if has_more {
        kept.last().map(|row| row.cursor.clone())
    } else {
        None
    };
    Ok(Page {
        items: kept.into_iter().map(|row| row.item).collect(),
        next_cursor,
        has_more,
    })
}
