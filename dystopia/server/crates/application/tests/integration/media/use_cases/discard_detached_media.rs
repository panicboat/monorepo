use std::sync::atomic::Ordering;

use application::media::use_cases::RegisterMediaInput;
use domain::media::values::MediaId;

use crate::media::support::{Fixture, PROFILE, key_for, legacy_media};

async fn register(fx: &Fixture, thumbnail: bool) -> (MediaId, Vec<String>) {
    let media_id = MediaId::generate();
    let thumbnail_key =
        thumbnail.then(|| key_for(PROFILE, &MediaId::generate().to_string(), ".jpg"));
    let input = RegisterMediaInput {
        thumbnail_key: thumbnail_key.clone(),
        ..fx.input(&media_id.to_string())
    };
    let mut keys = vec![input.key.clone()];
    keys.extend(thumbnail_key);
    fx.register_media()
        .call(input)
        .await
        .expect("the media is registered");
    (media_id, keys)
}

#[tokio::test]
async fn discard_removes_the_files_and_the_row_of_media_nothing_references() {
    let fx = Fixture::new();
    let (media_id, keys) = register(&fx, true).await;

    fx.discard_detached_media()
        .call(&[media_id])
        .await
        .expect("the media is discarded");

    assert_eq!(*fx.storage.deleted.lock().unwrap(), keys);
    assert!(fx.repository.stored(media_id).is_none());
}

#[tokio::test]
async fn discard_keeps_media_in_use() {
    let fx = Fixture::new();
    let (used, _) = register(&fx, false).await;
    let (detached, detached_keys) = register(&fx, false).await;
    fx.usage.mark_in_use(used);

    fx.discard_detached_media()
        .call(&[used, detached])
        .await
        .expect("the detached media is discarded");

    assert!(fx.repository.stored(used).is_some());
    assert!(fx.repository.stored(detached).is_none());
    assert_eq!(*fx.storage.deleted.lock().unwrap(), detached_keys);
}

#[tokio::test]
async fn discard_keeps_row_when_a_file_is_not_deleted() {
    for refused_index in [0, 1] {
        let fx = Fixture::new();
        let (media_id, keys) = register(&fx, true).await;
        fx.storage
            .refused_keys
            .lock()
            .unwrap()
            .push(keys[refused_index].clone());

        fx.discard_detached_media()
            .call(&[media_id])
            .await
            .expect("a refused delete is not an error");

        assert_eq!(
            *fx.storage.deleted.lock().unwrap(),
            keys,
            "refused {refused_index}: every key is tried"
        );
        assert!(
            fx.repository.stored(media_id).is_some(),
            "refused {refused_index}"
        );
    }
}

#[tokio::test]
async fn discard_continues_with_the_next_media_after_a_refused_file() {
    let fx = Fixture::new();
    let (refused, refused_keys) = register(&fx, false).await;
    let (accepted, _) = register(&fx, false).await;
    fx.storage
        .refused_keys
        .lock()
        .unwrap()
        .push(refused_keys[0].clone());

    fx.discard_detached_media()
        .call(&[refused, accepted])
        .await
        .expect("the media is discarded");

    assert!(fx.repository.stored(refused).is_some());
    assert!(fx.repository.stored(accepted).is_none());
}

#[tokio::test]
async fn discard_skips_missing_rows() {
    let fx = Fixture::new();
    let missing = MediaId::generate();
    let (present, keys) = register(&fx, false).await;

    fx.discard_detached_media()
        .call(&[missing, present])
        .await
        .expect("a missing row is skipped");

    assert_eq!(*fx.storage.deleted.lock().unwrap(), keys);
    assert!(fx.repository.stored(present).is_none());
}

#[tokio::test]
async fn discard_deletes_the_row_of_media_without_any_file() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let mut media = legacy_media(media_id, None);
    media.key = None;
    fx.repository.insert(media);

    fx.discard_detached_media()
        .call(&[media_id])
        .await
        .expect("the media is discarded");

    assert!(fx.storage.deleted.lock().unwrap().is_empty());
    assert!(fx.repository.stored(media_id).is_none());
}

#[tokio::test]
async fn discard_asks_for_each_id_once() {
    let fx = Fixture::new();
    let (media_id, keys) = register(&fx, false).await;

    fx.discard_detached_media()
        .call(&[media_id, media_id])
        .await
        .expect("the media is discarded");

    assert_eq!(*fx.usage.requests.lock().unwrap(), vec![vec![media_id]]);
    assert_eq!(*fx.storage.deleted.lock().unwrap(), keys);
}

#[tokio::test]
async fn discard_does_nothing_for_no_ids() {
    let fx = Fixture::new();
    fx.usage.erroring.store(true, Ordering::SeqCst);
    fx.repository.erroring_finds.store(true, Ordering::SeqCst);

    fx.discard_detached_media()
        .call(&[])
        .await
        .expect("no id needs no lookup");

    assert!(fx.usage.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn discard_does_not_look_up_rows_when_every_id_is_in_use() {
    let fx = Fixture::new();
    let (used, _) = register(&fx, false).await;
    fx.usage.mark_in_use(used);
    fx.repository.erroring_finds.store(true, Ordering::SeqCst);

    fx.discard_detached_media()
        .call(&[used])
        .await
        .expect("nothing is detached");

    assert!(fx.storage.deleted.lock().unwrap().is_empty());
    assert!(fx.repository.stored(used).is_some());
}

#[tokio::test]
async fn discard_fails_with_port_when_the_usage_cannot_be_read() {
    let fx = Fixture::new();
    let (media_id, _) = register(&fx, false).await;
    fx.usage.erroring.store(true, Ordering::SeqCst);

    let error = fx
        .discard_detached_media()
        .call(&[media_id])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
    assert!(fx.storage.deleted.lock().unwrap().is_empty());
    assert!(fx.repository.stored(media_id).is_some());
}

#[tokio::test]
async fn discard_fails_with_port_when_the_rows_cannot_be_read() {
    let fx = Fixture::new();
    let (media_id, _) = register(&fx, false).await;
    fx.repository.erroring_finds.store(true, Ordering::SeqCst);

    let error = fx
        .discard_detached_media()
        .call(&[media_id])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
    assert!(fx.storage.deleted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn discard_fails_with_port_when_a_delete_errors() {
    let fx = Fixture::new();
    let (media_id, _) = register(&fx, false).await;
    fx.storage.erroring_deletes.store(true, Ordering::SeqCst);

    let error = fx
        .discard_detached_media()
        .call(&[media_id])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
    assert!(fx.repository.stored(media_id).is_some());
}

#[tokio::test]
async fn discard_fails_with_port_when_the_row_cannot_be_deleted() {
    let fx = Fixture::new();
    let (media_id, keys) = register(&fx, false).await;
    fx.repository.erroring_deletes.store(true, Ordering::SeqCst);

    let error = fx
        .discard_detached_media()
        .call(&[media_id])
        .await
        .unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
    assert_eq!(*fx.storage.deleted.lock().unwrap(), keys);
    assert!(fx.repository.stored(media_id).is_some());
}
