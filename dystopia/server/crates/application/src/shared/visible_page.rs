use super::cursor::{Cursor, Listed};

const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<Cursor>,
    pub has_more: bool,
}

pub fn page_limit(raw: i32) -> u32 {
    match u32::try_from(raw) {
        Ok(0) | Err(_) => DEFAULT_LIMIT,
        Ok(limit) => limit.min(MAX_LIMIT),
    }
}

pub async fn fill<T, E>(
    limit: u32,
    cursor: Option<Cursor>,
    mut fetch: impl AsyncFnMut(Option<Cursor>) -> Result<Vec<Listed<T>>, E>,
    mut keep: impl AsyncFnMut(Vec<Listed<T>>) -> Result<Vec<Listed<T>>, E>,
) -> Result<Page<T>, E> {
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
