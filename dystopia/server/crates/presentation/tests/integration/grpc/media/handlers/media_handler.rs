use std::sync::atomic::Ordering;

use chrono::{DateTime, Utc};
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use presentation::grpc::stub::media::v1 as pb;
use tonic::{Code, Status};
use uuid::Uuid;

use crate::support::{
    ACCOUNT, Harness, MEDIA, OTHER_PROFILE, PROFILE, key_for, profile, with_headers,
};

type Failure = fn(&Harness);
type Headers<'a> = &'a [(&'static str, &'a str)];

const IMAGE: i32 = pb::MediaType::Image as i32;
const VIDEO: i32 = pb::MediaType::Video as i32;

fn register_request(
    media_id: &str,
    media_key: &str,
    media_type: i32,
    thumbnail_key: &str,
) -> pb::RegisterMediaRequest {
    pb::RegisterMediaRequest {
        media_id: media_id.to_string(),
        media_key: media_key.to_string(),
        media_type,
        filename: "a.png".to_string(),
        content_type: "image/png".to_string(),
        size_bytes: 10,
        thumbnail_key: thumbnail_key.to_string(),
    }
}

fn upload_request(filename: &str, content_type: &str) -> pb::GetUploadUrlRequest {
    pb::GetUploadUrlRequest {
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        media_type: IMAGE,
    }
}

fn assert_status(status: &Status, code: Code, message: &str, scenario: &str) {
    assert_eq!(status.code(), code, "{scenario}: {status:?}");
    assert_eq!(status.message(), message, "{scenario}: {status:?}");
}

fn uploaded_by(uploader: &str) -> Media {
    Media {
        id: MediaId::parse(MEDIA).unwrap(),
        kind: MediaKind::Image,
        filename: None,
        content_type: None,
        size_bytes: None,
        key: MediaKey::stored(key_for(uploader, MEDIA, ".png")),
        thumbnail_key: None,
        created_at: DateTime::<Utc>::UNIX_EPOCH,
        uploader: Some(profile(uploader)),
        owner: None,
    }
}

impl Harness {
    async fn upload_url(
        &self,
        filename: &str,
        content_type: &str,
    ) -> Result<pb::GetUploadUrlResponse, Status> {
        self.client()
            .get_upload_url(self.request(upload_request(filename, content_type)))
            .await
            .map(|response| response.into_inner())
    }

    async fn register(&self, message: pb::RegisterMediaRequest) -> Result<pb::Media, Status> {
        let response = self.client().register_media(self.request(message)).await?;
        Ok(response.into_inner().media.expect("the media is returned"))
    }

    async fn register_own(&self, media_id: &str, thumbnail_key: &str) -> Result<pb::Media, Status> {
        let key = key_for(PROFILE, media_id, ".png");
        self.register(register_request(media_id, &key, IMAGE, thumbnail_key))
            .await
    }

    async fn delete(&self, id: &str) -> Result<bool, Status> {
        let message = pb::DeleteMediaRequest { id: id.to_string() };
        let response = self.client().delete_media(self.request(message)).await?;
        Ok(response.into_inner().success)
    }
}

#[tokio::test]
async fn issues_an_upload_target_under_the_acting_profile() {
    let harness = Harness::new();

    let issued = harness.upload_url("Photo.JPEG", "image/png").await.unwrap();

    let media_id = Uuid::parse_str(&issued.media_id).expect("the media id is a UUID");
    assert_eq!(media_id.get_version_num(), 7);
    assert_eq!(
        issued.media_key,
        format!("media/{PROFILE}/{}.jpeg", issued.media_id)
    );
    assert!(!issued.media_key.contains(ACCOUNT));
    assert!(
        issued
            .upload_url
            .contains(&issued.media_key.replace('/', "%2F")),
        "{}",
        issued.upload_url
    );
    assert!(issued.upload_url.contains("content_type=image%2Fpng"));
}

#[tokio::test]
async fn presents_the_registered_media_with_the_urls_of_the_use_case() {
    let harness = Harness::new();

    let media = harness.register_own(MEDIA, "").await.unwrap();

    assert_eq!(
        media,
        pb::Media {
            id: MEDIA.to_string(),
            media_type: IMAGE,
            url: format!("http://localhost:3000/uploads/media/{PROFILE}/{MEDIA}.png"),
            thumbnail_url: String::new(),
            filename: "a.png".to_string(),
            content_type: "image/png".to_string(),
            size_bytes: 10,
            created_at: "1970-01-01T00:00:00+00:00".to_string(),
        }
    );
    let stored = harness.repository.stored(MediaId::parse(MEDIA).unwrap());
    assert_eq!(stored.unwrap().thumbnail_key, None);
}

#[tokio::test]
async fn registers_the_thumbnail_the_message_names() {
    let harness = Harness::new();
    let thumbnail = key_for(PROFILE, "0190a000-0000-7000-8000-0000000000a2", ".jpg");

    let media = harness.register_own(MEDIA, &thumbnail).await.unwrap();

    assert_eq!(
        media.thumbnail_url,
        format!("http://localhost:3000/uploads/{thumbnail}")
    );
    let stored = harness.repository.stored(MediaId::parse(MEDIA).unwrap());
    assert_eq!(
        stored
            .unwrap()
            .thumbnail_key
            .map(|key| key.as_str().to_string()),
        Some(thumbnail)
    );
}

#[tokio::test]
async fn passes_the_media_type_to_the_use_case_and_back() {
    let harness = Harness::new();
    let cases = [
        (IMAGE, MediaKind::Image, IMAGE),
        (VIDEO, MediaKind::Video, VIDEO),
        (0, MediaKind::Unknown, pb::MediaType::Unspecified as i32),
        (99, MediaKind::Unknown, pb::MediaType::Unspecified as i32),
    ];

    for (index, (sent, kind, returned)) in cases.into_iter().enumerate() {
        let media_id = format!("0190a000-0000-7000-8000-0000000000b{index}");
        let key = key_for(PROFILE, &media_id, ".png");

        let media = harness
            .register(register_request(&media_id, &key, sent, ""))
            .await
            .unwrap();

        assert_eq!(media.media_type, returned, "sent {sent}");
        let stored = harness
            .repository
            .stored(MediaId::parse(&media_id).unwrap());
        assert_eq!(stored.unwrap().kind, kind, "sent {sent}");
    }
}

#[tokio::test]
async fn reads_media_types_as_kinds() {
    let harness = Harness::new();
    let cases = [
        (1, MediaKind::Image),
        (2, MediaKind::Video),
        (0, MediaKind::Unknown),
        (99, MediaKind::Unknown),
        (-1, MediaKind::Unknown),
    ];

    for (index, (sent, kind)) in cases.into_iter().enumerate() {
        let media_id = format!("0190a000-0000-7000-8000-0000000000e{index}");
        let key = key_for(PROFILE, &media_id, ".png");

        harness
            .register(register_request(&media_id, &key, sent, ""))
            .await
            .unwrap();

        let stored = harness
            .repository
            .stored(MediaId::parse(&media_id).unwrap());
        assert_eq!(stored.unwrap().kind, kind, "sent {sent}");
    }
}

#[tokio::test]
async fn tags_the_object_with_the_account_as_received() {
    let harness = Harness::new();
    let uppercase = ACCOUNT.to_uppercase();
    let key = key_for(PROFILE, MEDIA, ".png");
    let request = with_headers(
        register_request(MEDIA, &key, IMAGE, ""),
        &[("x-user-id", &uppercase)],
    );

    harness.client().register_media(request).await.unwrap();

    assert_eq!(
        harness.storage.tagged.lock().unwrap().get(&key),
        Some(&vec![("owner-account-id".to_string(), uppercase)])
    );
}

#[tokio::test]
async fn deletes_the_media_the_acting_profile_uploaded() {
    let harness = Harness::new();
    harness.register_own(MEDIA, "").await.unwrap();

    assert!(harness.delete(MEDIA).await.unwrap());

    assert!(
        harness
            .repository
            .stored(MediaId::parse(MEDIA).unwrap())
            .is_none()
    );
    assert_eq!(
        *harness.storage.deleted.lock().unwrap(),
        [key_for(PROFILE, MEDIA, ".png")]
    );
}

#[tokio::test]
async fn maps_every_use_case_error_to_its_status() {
    maps_every_get_upload_url_error().await;
    maps_every_register_media_error().await;
    maps_every_delete_media_error().await;
}

async fn maps_every_get_upload_url_error() {
    let harness = Harness::new();
    let status = harness.upload_url("", "image/png").await.unwrap_err();
    assert_status(
        &status,
        Code::InvalidArgument,
        "Invalid input",
        "InvalidInput",
    );

    harness
        .storage
        .erroring_uploads
        .store(true, Ordering::SeqCst);
    let status = harness.upload_url("a.png", "image/png").await.unwrap_err();
    assert_status(&status, Code::Internal, "Internal error", "Port");
}

async fn maps_every_register_media_error() {
    let harness = Harness::new();
    let foreign_key = key_for(OTHER_PROFILE, MEDIA, ".png");
    let status = harness
        .register(register_request(MEDIA, &foreign_key, IMAGE, ""))
        .await
        .unwrap_err();
    assert_status(
        &status,
        Code::InvalidArgument,
        "Invalid input",
        "KeyNotIssued",
    );

    let harness = Harness::new();
    let key = key_for(PROFILE, MEDIA, ".png");
    harness.storage.missing_keys.lock().unwrap().push(key);
    let status = harness.register_own(MEDIA, "").await.unwrap_err();
    assert_status(
        &status,
        Code::FailedPrecondition,
        "The file has not been uploaded",
        "UploadMissing",
    );

    let port_failures: [(&str, Failure); 3] = [
        ("Port from the tag", |harness| {
            harness.storage.erroring_tags.store(true, Ordering::SeqCst)
        }),
        ("Port from the row", |harness| {
            harness
                .repository
                .erroring_creates
                .store(true, Ordering::SeqCst)
        }),
        ("Port from the url", |harness| {
            harness
                .storage
                .erroring_downloads
                .store(true, Ordering::SeqCst)
        }),
    ];
    for (scenario, fail) in port_failures {
        let harness = Harness::new();
        fail(&harness);
        let status = harness.register_own(MEDIA, "").await.unwrap_err();
        assert_status(&status, Code::Internal, "Internal error", scenario);
    }
}

async fn maps_every_delete_media_error() {
    let harness = Harness::new();
    harness.repository.insert(uploaded_by(PROFILE));
    assert!(
        !harness
            .delete("0190a000-0000-7000-8000-0000000000ff")
            .await
            .unwrap(),
        "NotFound"
    );
    assert!(!harness.delete("not-a-uuid").await.unwrap(), "NotFound");

    let harness = Harness::new();
    harness.repository.insert(uploaded_by(OTHER_PROFILE));
    assert!(!harness.delete(MEDIA).await.unwrap(), "NotOwned");
    assert!(
        harness
            .repository
            .stored(MediaId::parse(MEDIA).unwrap())
            .is_some()
    );

    let harness = Harness::new();
    harness.repository.insert(uploaded_by(PROFILE));
    harness
        .storage
        .failing_deletes
        .store(true, Ordering::SeqCst);
    assert!(!harness.delete(MEDIA).await.unwrap(), "FileNotDeleted");
    assert!(
        harness
            .repository
            .stored(MediaId::parse(MEDIA).unwrap())
            .is_some()
    );

    let port_failures: [(&str, Failure); 3] = [
        ("Port from the find", |harness| {
            harness
                .repository
                .erroring_finds
                .store(true, Ordering::SeqCst)
        }),
        ("Port from the file", |harness| {
            harness
                .storage
                .erroring_deletes
                .store(true, Ordering::SeqCst)
        }),
        ("Port from the row", |harness| {
            harness
                .repository
                .erroring_deletes
                .store(true, Ordering::SeqCst)
        }),
    ];
    for (scenario, fail) in port_failures {
        let harness = Harness::new();
        harness.repository.insert(uploaded_by(PROFILE));
        fail(&harness);
        let status = harness.delete(MEDIA).await.unwrap_err();
        assert_status(&status, Code::Internal, "Internal error", scenario);
    }
}

#[tokio::test]
async fn refuses_every_rpc_without_an_acting_profile() {
    let stranger = "0190a000-0000-7000-8000-0000000000d1";
    let cases: [(Headers, Code, &str); 3] = [
        (&[], Code::Unauthenticated, "Authentication required"),
        (
            &[("x-user-id", stranger)],
            Code::FailedPrecondition,
            "Active profile required",
        ),
        (
            &[("x-user-id", ACCOUNT), ("x-profile-id", OTHER_PROFILE)],
            Code::PermissionDenied,
            "Profile is not available",
        ),
    ];

    for (headers, code, message) in cases {
        let harness = Harness::new();
        let mut client = harness.client();
        let upload = client
            .get_upload_url(with_headers(upload_request("a.png", "image/png"), headers))
            .await
            .unwrap_err();
        let register = client
            .register_media(with_headers(
                register_request(MEDIA, &key_for(PROFILE, MEDIA, ".png"), IMAGE, ""),
                headers,
            ))
            .await
            .unwrap_err();
        let delete = client
            .delete_media(with_headers(
                pb::DeleteMediaRequest {
                    id: MEDIA.to_string(),
                },
                headers,
            ))
            .await
            .unwrap_err();

        for status in [upload, register, delete] {
            assert_status(&status, code, message, "refused");
        }
        assert!(harness.storage.tagged.lock().unwrap().is_empty());
        assert!(harness.storage.deleted.lock().unwrap().is_empty());
    }
}
