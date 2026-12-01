use std::sync::atomic::Ordering;

use application::media::use_cases::{RegisterMediaError, RegisterMediaInput};
use application::profile::use_cases::ActingProfile;
use domain::media::entities::Media;
use domain::media::values::{MediaId, MediaKey, MediaKind};

use crate::media::support::{
    ACCOUNT, Fixture, OTHER_PROFILE, PROFILE, clock_time, key_for, legacy_media,
};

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
