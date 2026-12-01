use application::shared::Clock;
use chrono::Utc;
use infrastructure::system::SystemClock;

#[test]
fn reports_the_current_time() {
    let before = Utc::now();
    let now = SystemClock.now();
    let after = Utc::now();

    assert!(before <= now && now <= after, "{before} {now} {after}");
}
