use application::footprints::use_cases::{FootprintPage, FootprintView};

use crate::grpc::profile::presenters::ProfileSummaryPresenter;
use crate::grpc::shared::timestamp::protobuf_timestamp;
use crate::grpc::stub::footprints::v1 as pb;

pub struct FootprintPresenter;

impl FootprintPresenter {
    pub fn footprint(view: &FootprintView) -> pb::Footprint {
        pb::Footprint {
            visitor: Some(ProfileSummaryPresenter::summary(&view.visitor)),
            last_visited_at: Some(protobuf_timestamp(view.last_visited_at)),
            is_unread: view.is_unread,
            visit_count: view.visit_count,
        }
    }

    pub fn page(page: &FootprintPage) -> pb::ListFootprintsResponse {
        pb::ListFootprintsResponse {
            footprints: page
                .footprints
                .iter()
                .map(FootprintPresenter::footprint)
                .collect(),
            next_cursor: page
                .next_cursor
                .as_ref()
                .map_or_else(String::new, |cursor| cursor.as_str().to_string()),
            has_more: page.has_more,
        }
    }
}
