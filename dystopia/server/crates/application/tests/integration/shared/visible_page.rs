use std::convert::Infallible;

use application::shared::visible_page::fill;
use application::shared::{Cursor, Listed, page_limit};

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

#[tokio::test]
async fn fill_refetches_until_limit_after_filtering() {
    let mut requested = Vec::new();

    let page = fill::<&str, Infallible>(
        2,
        None,
        async |cursor: Option<Cursor>| {
            requested.push(cursor.clone());
            match cursor.as_ref().map(Cursor::as_str) {
                None => Ok(vec![
                    listed("hidden-1", "c1"),
                    listed("shown-1", "c2"),
                    listed("hidden-2", "c3"),
                ]),
                Some("c3") => Ok(vec![
                    listed("shown-2", "c4"),
                    listed("hidden-3", "c5"),
                    listed("shown-3", "c6"),
                ]),
                Some(other) => panic!("unexpected cursor {other}"),
            }
        },
        keep_shown,
    )
    .await
    .unwrap();

    assert_eq!(requested, vec![None, Some(Cursor::new("c3".to_string()))]);
    assert_eq!(page.items, vec!["shown-1", "shown-2"]);
    assert!(page.has_more);
    assert_eq!(page.next_cursor, Some(Cursor::new("c4".to_string())));
}

#[tokio::test]
async fn fill_stops_when_source_is_exhausted() {
    let mut fetches = 0;

    let page = fill::<&str, Infallible>(
        2,
        None,
        async |_cursor: Option<Cursor>| {
            fetches += 1;
            Ok(vec![listed("shown-1", "c1"), listed("shown-2", "c2")])
        },
        keep_shown,
    )
    .await
    .unwrap();

    assert_eq!(fetches, 1);
    assert_eq!(page.items, vec!["shown-1", "shown-2"]);
    assert!(!page.has_more);
    assert_eq!(page.next_cursor, None);
}

#[tokio::test]
async fn fill_stops_after_a_short_refetch() {
    let mut fetches = 0;

    let page = fill::<&str, Infallible>(
        2,
        None,
        async |cursor: Option<Cursor>| {
            fetches += 1;
            match cursor {
                None => Ok(vec![
                    listed("hidden-1", "c1"),
                    listed("shown-1", "c2"),
                    listed("hidden-2", "c3"),
                ]),
                Some(_) => Ok(vec![listed("shown-2", "c4")]),
            }
        },
        keep_shown,
    )
    .await
    .unwrap();

    assert_eq!(fetches, 2);
    assert_eq!(page.items, vec!["shown-1", "shown-2"]);
    assert!(!page.has_more);
    assert_eq!(page.next_cursor, None);
}
