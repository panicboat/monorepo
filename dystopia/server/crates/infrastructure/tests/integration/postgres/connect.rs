use infrastructure::postgres::connect;
use testing::shared::postgres::database_url;

#[tokio::test]
async fn connects_with_at_most_two_connections() {
    let pool = connect(&database_url()).await.unwrap();

    assert_eq!(pool.options().get_max_connections(), 2);
    let one: i32 = sqlx::query_scalar("SELECT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(one, 1);
}

#[tokio::test]
async fn reports_a_failure_to_connect() {
    let error = connect("not a database url").await.unwrap_err();

    assert!(
        error.starts_with("failed to connect to the database: "),
        "{error}"
    );
}
