pub fn decide(
    is_self: bool,
    blocked_either_way: bool,
    visitor_records_visits: bool,
    visited_is_visible: bool,
) -> bool {
    !is_self && !blocked_either_way && visitor_records_visits && visited_is_visible
}
