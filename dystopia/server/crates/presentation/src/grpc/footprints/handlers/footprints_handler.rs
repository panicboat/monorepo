use application::footprints::use_cases::{
    GetUnreadCount, GetUnreadCountError, ListFootprints, ListFootprintsError, MarkRead,
    MarkReadError, RecordVisit, RecordVisitError,
};
use application::shared::Cursor;
use async_trait::async_trait;
use tonic::{Request, Response, Status};

use crate::grpc::footprints::presenters::FootprintPresenter;
use crate::grpc::shared::caller::acting_profile;
use crate::grpc::shared::status::unexpected;
use crate::grpc::stub::footprints::v1 as pb;
use crate::grpc::stub::footprints::v1::footprints_service_server::FootprintsService;

const SERVICE: &str = "footprints.v1.footprints_service";

pub struct FootprintsHandler {
    record_visit: RecordVisit,
    list_footprints: ListFootprints,
    get_unread_count: GetUnreadCount,
    mark_read: MarkRead,
}

impl FootprintsHandler {
    pub fn new(
        record_visit: RecordVisit,
        list_footprints: ListFootprints,
        get_unread_count: GetUnreadCount,
        mark_read: MarkRead,
    ) -> FootprintsHandler {
        FootprintsHandler {
            record_visit,
            list_footprints,
            get_unread_count,
            mark_read,
        }
    }
}

#[async_trait]
impl FootprintsService for FootprintsHandler {
    async fn record_visit(
        &self,
        request: Request<pb::RecordVisitRequest>,
    ) -> Result<Response<pb::RecordVisitResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        self.record_visit
            .call(acting.profile, &message.visited_profile_id)
            .await
            .map_err(|error| match error {
                RecordVisitError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::RecordVisitResponse {}))
    }

    async fn list_footprints(
        &self,
        request: Request<pb::ListFootprintsRequest>,
    ) -> Result<Response<pb::ListFootprintsResponse>, Status> {
        let acting = acting_profile(&request)?;
        let message = request.into_inner();
        let page = self
            .list_footprints
            .call(acting.profile, message.limit, cursor_from(message.cursor))
            .await
            .map_err(|error| match error {
                ListFootprintsError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(FootprintPresenter::page(&page)))
    }

    async fn get_unread_count(
        &self,
        request: Request<pb::GetUnreadCountRequest>,
    ) -> Result<Response<pb::GetUnreadCountResponse>, Status> {
        let acting = acting_profile(&request)?;
        let count =
            self.get_unread_count
                .call(acting.profile)
                .await
                .map_err(|error| match error {
                    GetUnreadCountError::Port(error) => unexpected(SERVICE, error),
                })?;
        Ok(Response::new(pb::GetUnreadCountResponse { count }))
    }

    async fn mark_read(
        &self,
        request: Request<pb::MarkReadRequest>,
    ) -> Result<Response<pb::MarkReadResponse>, Status> {
        let acting = acting_profile(&request)?;
        self.mark_read
            .call(acting.profile)
            .await
            .map_err(|error| match error {
                MarkReadError::Port(error) => unexpected(SERVICE, error),
            })?;
        Ok(Response::new(pb::MarkReadResponse {}))
    }
}

fn cursor_from(value: String) -> Option<Cursor> {
    (!value.is_empty()).then(|| Cursor::new(value))
}
