use std::sync::Arc;
use std::sync::atomic::Ordering;

use dystopia_server::slices::media::repository::MediaRepository;
use dystopia_server::slices::media::storage::StorageError;
use dystopia_server::slices::media::use_cases::delete_media::{DeleteMedia, DeleteMediaError};
use dystopia_server::slices::media::use_cases::get_upload_url::{GetUploadUrl, GetUploadUrlError};
use dystopia_server::slices::media::use_cases::register_media::{
    RegisterMedia, RegisterMediaError, RegisterMediaInput,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::support::{Cleanup, FakeStorage, pool};

fn key_for(profile: Uuid, media: &str, extension: &str) -> String {
    format!("media/{profile}/{media}{extension}")
}

struct Fixture {
    cleanup: Cleanup,
    fake: Arc<FakeStorage>,
    pool: PgPool,
    repo: MediaRepository,
    profile: Uuid,
    account: Uuid,
}

impl Fixture {
    async fn new() -> Fixture {
        let pool = pool().await;
        Fixture {
            cleanup: Cleanup::new(),
            fake: Arc::new(FakeStorage::new()),
            repo: MediaRepository::new(pool.clone()),
            pool,
            profile: Uuid::now_v7(),
            account: Uuid::now_v7(),
        }
    }

    fn register_media(&self) -> RegisterMedia {
        RegisterMedia::new(self.repo.clone(), self.fake.clone())
    }

    fn delete_media(&self) -> DeleteMedia {
        DeleteMedia::new(self.repo.clone(), self.fake.clone())
    }

    fn media_id(&self) -> Uuid {
        let id = Uuid::now_v7();
        self.cleanup.track_media(id);
        id
    }

    fn input(&self, media_id: &str) -> RegisterMediaInput {
        RegisterMediaInput {
            profile_id: self.profile,
            account_id: self.account.to_string(),
            media_id: media_id.to_string(),
            media_key: key_for(self.profile, media_id, ".png"),
            media_type: "image".to_string(),
            filename: "a.png".to_string(),
            content_type: "image/png".to_string(),
            size_bytes: 10,
            thumbnail_key: None,
        }
    }

    fn nothing_is_tagged(&self) -> bool {
        self.fake.tagged.lock().unwrap().is_empty()
    }
}

#[tokio::test]
async fn get_upload_url_fails_with_invalid_input_for_a_bad_type_or_empty_name() {
    let use_case = GetUploadUrl::new(Arc::new(FakeStorage::new()));

    for (filename, content_type) in [
        ("a.txt", "text/plain"),
        ("a.png", ""),
        ("a.png", "image/pngé"),
        ("", "image/png"),
    ] {
        let error = use_case
            .call(filename, content_type, Uuid::now_v7())
            .await
            .unwrap_err();

        assert!(
            matches!(error, GetUploadUrlError::InvalidInput),
            "{filename:?} {content_type:?}: {error:?}"
        );
    }
}

#[tokio::test]
async fn register_media_fails_with_key_not_issued_for_a_key_of_another_profile() {
    let fx = Fixture::new().await;
    let media_id = fx.media_id().to_string();
    let input = RegisterMediaInput {
        media_key: key_for(Uuid::now_v7(), &media_id, ".png"),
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
    let fx = Fixture::new().await;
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
    let fx = Fixture::new().await;
    let media_id = fx.media_id().to_string();
    let input = RegisterMediaInput {
        thumbnail_key: Some(key_for(Uuid::now_v7(), &Uuid::now_v7().to_string(), ".jpg")),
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
    let fx = Fixture::new().await;
    let media_id = fx.media_id();
    let input = fx.input(&media_id.to_string());
    fx.fake
        .missing_keys
        .lock()
        .unwrap()
        .push(input.media_key.clone());

    let error = fx.register_media().call(input).await.unwrap_err();

    assert!(
        matches!(error, RegisterMediaError::UploadMissing),
        "{error:?}"
    );
    assert!(fx.repo.find_by_id(media_id).await.unwrap().is_none());
}

#[tokio::test]
async fn register_media_fails_with_invalid_owner_when_the_account_id_is_not_a_uuid() {
    let fx = Fixture::new().await;
    let media_id = fx.media_id();
    let input = RegisterMediaInput {
        account_id: "not-a-uuid".to_string(),
        ..fx.input(&media_id.to_string())
    };

    let error = fx.register_media().call(input).await.unwrap_err();

    assert!(
        matches!(error, RegisterMediaError::InvalidOwner(_)),
        "{error:?}"
    );
    assert!(
        fx.nothing_is_tagged(),
        "the owner is checked before tagging"
    );
    assert!(fx.repo.find_by_id(media_id).await.unwrap().is_none());
}

#[tokio::test]
async fn register_media_fails_with_storage_when_tagging_errors() {
    let fx = Fixture::new().await;
    let media_id = fx.media_id();
    fx.fake.erroring_tags.store(true, Ordering::SeqCst);

    let error = fx
        .register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .unwrap_err();

    assert!(
        matches!(error, RegisterMediaError::Storage(StorageError::Request(_))),
        "{error:?}"
    );
    assert!(fx.repo.find_by_id(media_id).await.unwrap().is_none());
}

#[tokio::test]
async fn delete_media_fails_with_storage_when_a_delete_errors() {
    let fx = Fixture::new().await;
    let media_id = fx.media_id();
    fx.register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");
    fx.fake.erroring_deletes.store(true, Ordering::SeqCst);

    let error = fx
        .delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .unwrap_err();

    assert!(
        matches!(error, DeleteMediaError::Storage(StorageError::Request(_))),
        "{error:?}"
    );
    assert!(fx.repo.find_by_id(media_id).await.unwrap().is_some());
}

#[tokio::test]
async fn delete_media_removes_the_row_when_the_uploader_deletes() {
    let fx = Fixture::new().await;
    let media_id = fx.media_id();
    fx.register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");

    fx.delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .expect("the media is deleted");

    assert!(fx.repo.find_by_id(media_id).await.unwrap().is_none());
}

#[tokio::test]
async fn delete_media_fails_with_not_found_for_an_unknown_id_and_an_id_that_is_not_a_uuid() {
    let fx = Fixture::new().await;

    for id in [
        Uuid::now_v7().to_string(),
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
    let fx = Fixture::new().await;
    let owned = fx.media_id();
    fx.register_media()
        .call(fx.input(&owned.to_string()))
        .await
        .expect("the media is registered");
    let unowned = fx.media_id();
    sqlx::query("INSERT INTO media.files (id, media_type, media_key) VALUES ($1, 'image', $2)")
        .bind(unowned)
        .bind(format!("media/image/{unowned}.png"))
        .execute(&fx.pool)
        .await
        .unwrap();

    for (media_id, profile) in [(owned, Uuid::now_v7()), (unowned, fx.profile)] {
        let error = fx
            .delete_media()
            .call(&media_id.to_string(), profile)
            .await
            .unwrap_err();

        assert!(matches!(error, DeleteMediaError::NotOwned), "{error:?}");
        assert!(fx.repo.find_by_id(media_id).await.unwrap().is_some());
    }
}

#[tokio::test]
async fn delete_media_fails_with_file_not_deleted_when_the_storage_refuses() {
    let fx = Fixture::new().await;
    let media_id = fx.media_id();
    fx.register_media()
        .call(fx.input(&media_id.to_string()))
        .await
        .expect("the media is registered");
    fx.fake.failing_deletes.store(true, Ordering::SeqCst);

    let error = fx
        .delete_media()
        .call(&media_id.to_string(), fx.profile)
        .await
        .unwrap_err();

    assert!(
        matches!(error, DeleteMediaError::FileNotDeleted),
        "{error:?}"
    );
    assert!(fx.repo.find_by_id(media_id).await.unwrap().is_some());
}
