use std::cell::{Cell, RefCell};
use std::convert::Infallible;
use std::sync::Arc;

use application::shared::visible_page::fill;
use application::shared::{Cursor, Listed, Page, limit_within, page_limit};
use async_trait::async_trait;

fn listed(item: &'static str, cursor: &str) -> Listed<&'static str> {
    Listed {
        item,
        cursor: Cursor::new(cursor.to_string()),
    }
}

async fn keep_shown(
    rows: Vec<Listed<&'static str>>,
) -> Result<Vec<Listed<&'static str>>, Infallible> {
    Ok(rows
        .into_iter()
        .filter(|row| row.item.starts_with("shown"))
        .collect())
}

#[test]
fn page_limit_defaults_and_caps() {
    assert_eq!(page_limit(0), 20);
    assert_eq!(page_limit(-1), 20);
    assert_eq!(page_limit(51), 50);
    assert_eq!(page_limit(7), 7);
}

#[test]
fn limit_within_uses_the_given_default_and_cap() {
    assert_eq!(limit_within(0, 50, 100), 50);
    assert_eq!(limit_within(-1, 50, 100), 50);
    assert_eq!(limit_within(101, 50, 100), 100);
    assert_eq!(limit_within(7, 50, 100), 7);
}

#[tokio::test]
async fn fill_refetches_until_limit_after_filtering() {
    let requested = RefCell::new(Vec::new());

    let page = fill(
        2,
        None,
        |cursor: Option<Cursor>| {
            requested.borrow_mut().push(cursor.clone());
            let rows = match cursor.as_ref().map(Cursor::as_str) {
                None => vec![
                    listed("hidden-1", "c1"),
                    listed("shown-1", "c2"),
                    listed("hidden-2", "c3"),
                ],
                Some("c3") => vec![
                    listed("shown-2", "c4"),
                    listed("hidden-3", "c5"),
                    listed("shown-3", "c6"),
                ],
                Some(other) => panic!("unexpected cursor {other}"),
            };
            async move { Ok(rows) }
        },
        keep_shown,
    )
    .await
    .unwrap();

    assert_eq!(
        requested.into_inner(),
        vec![None, Some(Cursor::new("c3".to_string()))]
    );
    assert_eq!(page.items, vec!["shown-1", "shown-2"]);
    assert!(page.has_more);
    assert_eq!(page.next_cursor, Some(Cursor::new("c4".to_string())));
}

#[tokio::test]
async fn fill_stops_when_source_is_exhausted() {
    let fetches = Cell::new(0);

    let page = fill(
        2,
        None,
        |_cursor: Option<Cursor>| {
            fetches.set(fetches.get() + 1);
            async { Ok(vec![listed("shown-1", "c1"), listed("shown-2", "c2")]) }
        },
        keep_shown,
    )
    .await
    .unwrap();

    assert_eq!(fetches.get(), 1);
    assert_eq!(page.items, vec!["shown-1", "shown-2"]);
    assert!(!page.has_more);
    assert_eq!(page.next_cursor, None);
}

#[tokio::test]
async fn fill_stops_after_a_short_refetch() {
    let fetches = Cell::new(0);

    let page = fill(
        2,
        None,
        |cursor: Option<Cursor>| {
            fetches.set(fetches.get() + 1);
            let rows = match cursor {
                None => vec![
                    listed("hidden-1", "c1"),
                    listed("shown-1", "c2"),
                    listed("hidden-2", "c3"),
                ],
                Some(_) => vec![listed("shown-2", "c4")],
            };
            async move { Ok(rows) }
        },
        keep_shown,
    )
    .await
    .unwrap();

    assert_eq!(fetches.get(), 2);
    assert_eq!(page.items, vec!["shown-1", "shown-2"]);
    assert!(!page.has_more);
    assert_eq!(page.next_cursor, None);
}

#[async_trait]
trait ReviewSource: Send + Sync {
    async fn page(&self, cursor: Option<Cursor>) -> Result<Vec<Listed<&'static str>>, Infallible>;

    async fn visible(
        &self,
        rows: Vec<Listed<&'static str>>,
    ) -> Result<Vec<Listed<&'static str>>, Infallible>;
}

struct FixedSource;

#[async_trait]
impl ReviewSource for FixedSource {
    async fn page(&self, _cursor: Option<Cursor>) -> Result<Vec<Listed<&'static str>>, Infallible> {
        Ok(vec![listed("shown-1", "c1")])
    }

    async fn visible(
        &self,
        rows: Vec<Listed<&'static str>>,
    ) -> Result<Vec<Listed<&'static str>>, Infallible> {
        Ok(rows)
    }
}

struct PageReviews {
    source: Arc<dyn ReviewSource>,
}

impl PageReviews {
    async fn call(&self, limit: u32) -> Result<Page<&'static str>, Infallible> {
        fill(
            limit,
            None,
            |cursor| self.source.page(cursor),
            |rows| self.source.visible(rows),
        )
        .await
    }
}

fn assert_send<T: Send>(_: T) {}

#[tokio::test]
async fn fill_future_is_send_when_it_borrows_a_use_case_holding_a_port() {
    let use_case = PageReviews {
        source: Arc::new(FixedSource),
    };

    assert_send(use_case.call(2));
    assert_eq!(use_case.call(2).await.unwrap().items, vec!["shown-1"]);
}
