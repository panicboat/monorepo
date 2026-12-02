use std::sync::atomic::Ordering;

use application::media::use_cases::{DeleteMediaError, RegisterMediaInput};
use domain::media::values::MediaId;

use crate::media::support::{Fixture, OTHER_PROFILE, PROFILE, key_for, legacy_media, profile};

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
