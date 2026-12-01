use std::sync::Arc;
use std::sync::atomic::Ordering;

use application::media::use_cases::{
    DeleteMedia, DeleteMediaError, GetUploadUrl, GetUploadUrlError, RegisterMedia,
    RegisterMediaError, RegisterMediaInput,
};
use application::profile::use_cases::ActingProfile;
use chrono::{DateTime, TimeZone, Utc};
use domain::identity::values::AccountId;
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};
use domain::profile::values::ProfileId;
use testing::{FakeMediaRepository, FakeMediaStorage, FixedClock};

const PROFILE: &str = "0190a000-0000-7000-8000-000000000001";
const OTHER_PROFILE: &str = "0190a000-0000-7000-8000-000000000002";
const ACCOUNT: &str = "0190a000-0000-7000-8000-0000000000c1";

fn profile(value: &str) -> ProfileId {
    ProfileId::parse(value).unwrap()
}

fn key_for(profile: &str, media: &str, extension: &str) -> String {
    format!("media/{profile}/{media}{extension}")
}

fn clock_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 9, 30, 15).unwrap()
}

struct Fixture {
    storage: Arc<FakeMediaStorage>,
    repository: Arc<FakeMediaRepository>,
    profile: ProfileId,
    account: AccountId,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            storage: Arc::new(FakeMediaStorage::new()),
            repository: Arc::new(FakeMediaRepository::new()),
            profile: profile(PROFILE),
            account: AccountId::parse(ACCOUNT).unwrap(),
        }
    }

    fn register_media(&self) -> RegisterMedia {
        RegisterMedia::new(
            self.repository.clone(),
            self.storage.clone(),
            Arc::new(FixedClock::new(clock_time())),
        )
    }

    fn delete_media(&self) -> DeleteMedia {
        DeleteMedia::new(self.repository.clone(), self.storage.clone())
    }

    fn input(&self, media_id: &str) -> RegisterMediaInput {
        RegisterMediaInput {
            acting: ActingProfile {
                account: self.account,
                account_text: ACCOUNT.to_string(),
                profile: self.profile,
            },
            media_id: media_id.to_string(),
            key: key_for(PROFILE, media_id, ".png"),
            kind: MediaKind::Image,
            filename: "a.png".to_string(),
            content_type: "image/png".to_string(),
            size_bytes: 10,
            thumbnail_key: None,
        }
    }

    fn nothing_is_tagged(&self) -> bool {
        self.storage.tagged.lock().unwrap().is_empty()
    }

    fn tags_of(&self, key: &str) -> Option<Vec<(String, String)>> {
        self.storage.tagged.lock().unwrap().get(key).cloned()
    }
}

fn legacy_media(id: MediaId, uploader: Option<ProfileId>) -> Media {
    Media {
        id,
        kind: MediaKind::Image,
        filename: None,
        content_type: None,
        size_bytes: None,
        key: MediaKey::stored(format!("media/image/{id}.png")),
        thumbnail_key: None,
        created_at: DateTime::<Utc>::UNIX_EPOCH,
        uploader,
        owner: None,
    }
}

#[tokio::test]
async fn get_upload_url_fails_with_invalid_input_for_a_bad_type_or_empty_name() {
    let use_case = GetUploadUrl::new(Arc::new(FakeMediaStorage::new()));

    for (filename, content_type) in [
        ("a.txt", "text/plain"),
        ("a.png", ""),
        ("a.png", "image/pngé"),
        ("", "image/png"),
    ] {
        let error = use_case
            .call(filename, content_type, profile(PROFILE))
            .await
            .unwrap_err();

        assert!(
            matches!(error, GetUploadUrlError::InvalidInput),
            "{filename:?} {content_type:?}: {error:?}"
        );
    }
}

#[tokio::test]
async fn get_upload_url_issues_a_new_key_under_the_profile_with_its_upload_url() {
    let use_case = GetUploadUrl::new(Arc::new(FakeMediaStorage::new()));

    let first = use_case
        .call("Photo.PNG", "image/png", profile(PROFILE))
        .await
        .expect("the upload is issued");
    let second = use_case
        .call("Photo.PNG", "image/png", profile(PROFILE))
        .await
        .expect("the upload is issued");

    assert_eq!(
        first.key.as_str(),
        key_for(PROFILE, &first.id.to_string(), ".png")
    );
    assert_eq!(
        first.url,
        format!(
            "http://localhost:3000/storage/upload?key=media%2F{PROFILE}%2F{}.png&content_type=image%2Fpng",
            first.id
        )
    );
    assert_ne!(first.id, second.id);
}

#[tokio::test]
async fn register_media_fails_with_key_not_issued_for_a_key_of_another_profile() {
    let fx = Fixture::new();
    let media_id = MediaId::generate().to_string();
    let input = RegisterMediaInput {
        key: key_for(OTHER_PROFILE, &media_id, ".png"),
        ..fx.input(&media_id)
    };

    let error = fx.register_media().call(input).await.unwrap_err();

    assert!(
        matches!(error, RegisterMediaError::KeyNotIssued),
        "{error:?}"
    );
    assert!(fx.nothing_is_tagged());
}

#[tokio::test]
async fn register_media_fails_with_key_not_issued_for_a_media_id_that_is_not_a_uuid() {
    let fx = Fixture::new();
    let input = fx.input("not-a-uuid");

    let error = fx.register_media().call(input).await.unwrap_err();

    assert!(
        matches!(error, RegisterMediaError::KeyNotIssued),
        "{error:?}"
    );
    assert!(fx.nothing_is_tagged());
}

#[tokio::test]
async fn register_media_fails_with_key_not_issued_for_a_thumbnail_of_another_profile() {
    let fx = Fixture::new();
    let media_id = MediaId::generate().to_string();
    let input = RegisterMediaInput {
        thumbnail_key: Some(key_for(
            OTHER_PROFILE,
            &MediaId::generate().to_string(),
            ".jpg",
        )),
        ..fx.input(&media_id)
    };

    let error = fx.register_media().call(input).await.unwrap_err();

    assert!(
        matches!(error, RegisterMediaError::KeyNotIssued),
        "{error:?}"
    );
    assert!(fx.nothing_is_tagged(), "the media key must not be tagged");
}

#[tokio::test]
async fn register_media_fails_with_upload_missing_when_the_object_cannot_be_tagged() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let input = fx.input(&media_id.to_string());
    fx.storage
        .missing_keys
        .lock()
        .unwrap()
        .push(input.key.clone());

    let error = fx.register_media().call(input).await.unwrap_err();

    assert!(
        matches!(error, RegisterMediaError::UploadMissing),
        "{error:?}"
    );
    assert!(fx.repository.stored(media_id).is_none());
}

#[tokio::test]
async fn register_media_fails_with_port_when_tagging_errors() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.storage.erroring_tags.store(true, Ordering::SeqCst);

    let error = fx
        .register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .unwrap_err();

    assert!(matches!(error, RegisterMediaError::Port(_)), "{error:?}");
    assert_eq!(error.to_string(), "the connection closed");
    assert!(fx.repository.stored(media_id).is_none());
}

#[tokio::test]
async fn tags_with_the_account_text_as_received() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let uppercase_account = ACCOUNT.to_uppercase();
    let input = RegisterMediaInput {
        acting: ActingProfile {
            account: fx.account,
            account_text: uppercase_account.clone(),
            profile: fx.profile,
        },
        ..fx.input(&media_id.to_string())
    };

    let view = fx
        .register_media()
        .call(input.clone())
        .await
        .expect("the media is registered");

    assert_eq!(
        fx.tags_of(&input.key),
        Some(vec![("owner-account-id".to_string(), uppercase_account)])
    );
    assert_eq!(view.media.owner, Some(fx.account));
}

#[tokio::test]
async fn accepts_an_uppercase_media_id_with_an_equally_uppercase_key() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let uppercase_id = media_id.to_string().to_uppercase();
    let input = fx.input(&uppercase_id);
    assert!(input.key.ends_with(&format!("{uppercase_id}.png")));
    fx.storage
        .missing_keys
        .lock()
        .unwrap()
        .push(input.key.clone());

    let error = fx.register_media().call(input.clone()).await.unwrap_err();
    assert!(
        matches!(error, RegisterMediaError::UploadMissing),
        "the issued check passes and only the missing upload refuses: {error:?}"
    );

    fx.storage.missing_keys.lock().unwrap().clear();
    let view = fx
        .register_media()
        .call(input.clone())
        .await
        .expect("the media is registered");

    assert_eq!(view.media.id, media_id);
    assert_eq!(
        view.media.key.as_ref().map(MediaKey::as_str),
        Some(input.key.as_str())
    );
    assert!(fx.tags_of(&input.key).is_some());
}

#[tokio::test]
async fn tags_before_creating_the_row() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let input = fx.input(&media_id.to_string());
    fx.repository.erroring_creates.store(true, Ordering::SeqCst);

    let error = fx.register_media().call(input.clone()).await.unwrap_err();

    assert!(matches!(error, RegisterMediaError::Port(_)), "{error:?}");
    assert!(
        fx.tags_of(&input.key).is_some(),
        "the object is tagged before the row is created"
    );
    assert!(fx.repository.stored(media_id).is_none());
}

#[tokio::test]
async fn register_media_returns_the_created_media_with_urls_built_at_the_clock_time() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let thumbnail_key = key_for(PROFILE, &MediaId::generate().to_string(), ".jpg");
    let input = RegisterMediaInput {
        thumbnail_key: Some(thumbnail_key.clone()),
        ..fx.input(&media_id.to_string())
    };

    let view = fx
        .register_media()
        .call(input.clone())
        .await
        .expect("the media is registered");

    assert_eq!(view.media.id, media_id);
    assert_eq!(view.media.kind, MediaKind::Image);
    assert_eq!(view.media.filename.as_deref(), Some("a.png"));
    assert_eq!(view.media.content_type.as_deref(), Some("image/png"));
    assert_eq!(view.media.size_bytes, Some(10));
    assert!(view.media.uploaded_by(fx.profile));
    assert_eq!(
        view.url,
        format!("http://localhost:3000/uploads/{}", input.key)
    );
    assert_eq!(
        view.thumbnail_url,
        format!("http://localhost:3000/uploads/{thumbnail_key}")
    );
    assert_eq!(
        *fx.storage.download_requests.lock().unwrap(),
        vec![
            (input.key.clone(), clock_time()),
            (thumbnail_key, clock_time())
        ]
    );
    assert_eq!(fx.repository.stored(media_id), Some(view.media));
    assert_eq!(
        fx.tags_of(&input.key),
        Some(vec![("owner-account-id".to_string(), ACCOUNT.to_string())])
    );
    assert_eq!(
        fx.storage.tagged.lock().unwrap().len(),
        1,
        "the thumbnail is not tagged"
    );
}

#[tokio::test]
async fn presents_no_url_for_a_media_without_a_key() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();

    let view = fx
        .register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");
    assert_eq!(view.thumbnail_url, "");
    assert_eq!(fx.storage.download_requests.lock().unwrap().len(), 1);

    let fx = Fixture::new();
    fx.repository.returning_on_create(Media {
        key: None,
        ..legacy_media(media_id, Some(fx.profile))
    });

    let view = fx
        .register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");

    assert_eq!(view.url, "");
    assert_eq!(view.thumbnail_url, "");
    assert!(fx.storage.download_requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn delete_media_fails_with_port_when_a_delete_errors() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");
    fx.storage.erroring_deletes.store(true, Ordering::SeqCst);

    let error = fx
        .delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .unwrap_err();

    assert!(matches!(error, DeleteMediaError::Port(_)), "{error:?}");
    assert_eq!(error.to_string(), "the connection closed");
    assert!(fx.repository.stored(media_id).is_some());
}

#[tokio::test]
async fn delete_media_fails_with_port_when_the_repository_cannot_find_the_media() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");
    fx.repository.erroring_finds.store(true, Ordering::SeqCst);

    let error = fx
        .delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .unwrap_err();

    assert!(matches!(error, DeleteMediaError::Port(_)), "{error:?}");
    assert_eq!(error.to_string(), "the connection closed");
    assert!(fx.storage.deleted.lock().unwrap().is_empty());
    assert!(fx.repository.stored(media_id).is_some());
}

#[tokio::test]
async fn delete_media_fails_with_port_when_the_repository_cannot_delete_the_row() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let input = fx.input(&media_id.to_string());
    fx.register_media()
        .call(input.clone())
        .await
        .expect("the media is registered");
    fx.repository.erroring_deletes.store(true, Ordering::SeqCst);

    let error = fx
        .delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .unwrap_err();

    assert!(matches!(error, DeleteMediaError::Port(_)), "{error:?}");
    assert_eq!(error.to_string(), "the connection closed");
    assert_eq!(*fx.storage.deleted.lock().unwrap(), vec![input.key]);
    assert!(fx.repository.stored(media_id).is_some());
}

#[tokio::test]
async fn delete_media_removes_the_row_when_the_uploader_deletes() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");

    fx.delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .expect("the media is deleted");

    assert!(fx.repository.stored(media_id).is_none());
}

#[tokio::test]
async fn delete_media_fails_with_not_found_for_an_unknown_id_and_an_id_that_is_not_a_uuid() {
    let fx = Fixture::new();

    for id in [
        MediaId::generate().to_string(),
        "not-a-uuid".to_string(),
        String::new(),
    ] {
        let error = fx.delete_media().call(&id, fx.profile).await.unwrap_err();

        assert!(
            matches!(error, DeleteMediaError::NotFound),
            "{id:?}: {error:?}"
        );
    }
}

#[tokio::test]
async fn delete_media_fails_with_not_owned_for_another_uploader_or_a_row_without_one() {
    let fx = Fixture::new();
    let owned = MediaId::generate();
    fx.register_media()
        .call(fx.input(&owned.to_string()))
        .await
        .expect("the media is registered");
    let unowned = MediaId::generate();
    fx.repository.insert(legacy_media(unowned, None));

    for (media_id, profile) in [(owned, profile(OTHER_PROFILE)), (unowned, fx.profile)] {
        let error = fx
            .delete_media()
            .call(&media_id.to_string(), profile)
            .await
            .unwrap_err();

        assert!(matches!(error, DeleteMediaError::NotOwned), "{error:?}");
        assert!(fx.repository.stored(media_id).is_some());
        assert!(
            fx.storage.deleted.lock().unwrap().is_empty(),
            "no file is touched"
        );
    }
}

#[tokio::test]
async fn delete_media_fails_with_file_not_deleted_when_the_storage_refuses() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");
    fx.storage.failing_deletes.store(true, Ordering::SeqCst);

    let error = fx
        .delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .unwrap_err();

    assert!(
        matches!(error, DeleteMediaError::FileNotDeleted),
        "{error:?}"
    );
    assert!(fx.repository.stored(media_id).is_some());
}

#[tokio::test]
async fn tries_every_file_before_answering_that_one_remains() {
    for refused_index in [0, 1] {
        let fx = Fixture::new();
        let media_id = MediaId::generate();
        let thumbnail_key = key_for(PROFILE, &MediaId::generate().to_string(), ".jpg");
        let input = RegisterMediaInput {
            thumbnail_key: Some(thumbnail_key.clone()),
            ..fx.input(&media_id.to_string())
        };
        let keys = vec![input.key.clone(), thumbnail_key];
        fx.register_media()
            .call(input)
            .await
            .expect("the media is registered");
        fx.storage
            .refused_keys
            .lock()
            .unwrap()
            .push(keys[refused_index].clone());

        let error = fx
            .delete_media()
            .call(&media_id.to_string(), fx.profile)
            .await
            .unwrap_err();

        assert!(
            matches!(error, DeleteMediaError::FileNotDeleted),
            "refused {refused_index}: {error:?}"
        );
        assert_eq!(
            *fx.storage.deleted.lock().unwrap(),
            keys,
            "refused {refused_index}"
        );
        assert!(
            fx.repository.stored(media_id).is_some(),
            "refused {refused_index}"
        );
    }
}

#[tokio::test]
async fn delete_media_removes_both_files_and_the_row() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let thumbnail_key = key_for(PROFILE, &MediaId::generate().to_string(), ".jpg");
    let input = RegisterMediaInput {
        thumbnail_key: Some(thumbnail_key.clone()),
        ..fx.input(&media_id.to_string())
    };
    fx.register_media()
        .call(input.clone())
        .await
        .expect("the media is registered");

    fx.delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .expect("the media is deleted");

    assert_eq!(
        *fx.storage.deleted.lock().unwrap(),
        vec![input.key, thumbnail_key]
    );
    assert!(fx.repository.stored(media_id).is_none());
}
