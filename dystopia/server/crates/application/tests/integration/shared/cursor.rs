use application::shared::{Cursor, Listed};

#[test]
fn cursor_exposes_the_string_it_was_created_from() {
    assert_eq!(Cursor::new("opaque".to_string()).as_str(), "opaque");
}

#[test]
fn listed_pairs_an_item_with_the_cursor_that_resumes_after_it() {
    let listed = Listed {
        item: "review",
        cursor: Cursor::new("after-review".to_string()),
    };

    assert_eq!(listed.item, "review");
    assert_eq!(listed.cursor, Cursor::new("after-review".to_string()));
}
