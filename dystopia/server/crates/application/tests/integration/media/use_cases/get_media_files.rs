use std::sync::atomic::Ordering;

use application::media::use_cases::{MediaFile, RegisterMediaInput};
use domain::media::values::MediaId;

use crate::media::support::{Fixture, PROFILE, clock_time, key_for, legacy_media};

#[tokio::test]
async fn get_media_files_returns_urls_keyed_by_id() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let thumbnail_key = key_for(PROFILE, &MediaId::generate().to_string(), ".jpg");
    let input = RegisterMediaInput {
        thumbnail_key: Some(thumbnail_key.clone()),
        ..fx.input(&media_id.to_string())
    };
    let key = input.key.clone();
    fx.register_media()
        .call(input)
        .await
        .expect("the media is registered");
    fx.storage.download_requests.lock().unwrap().clear();

    let files = fx.get_media_files().call(&[media_id]).await.unwrap();

    assert_eq!(files.len(), 1);
    assert_eq!(
        files[&media_id],
        MediaFile {
            id: media_id,
            url: format!("http://localhost:3000/uploads/{key}"),
            thumbnail_url: Some(format!("http://localhost:3000/uploads/{thumbnail_key}")),
        }
    );
    assert_eq!(
        *fx.storage.download_requests.lock().unwrap(),
        vec![(key, clock_time()), (thumbnail_key, clock_time())]
    );
}

#[tokio::test]
async fn get_media_files_has_no_thumbnail_url_without_a_thumbnail_key() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.repository.insert(legacy_media(media_id, None));

    let files = fx.get_media_files().call(&[media_id]).await.unwrap();

    assert_eq!(files[&media_id].thumbnail_url, None);
    assert_eq!(
        files[&media_id].url,
        format!("http://localhost:3000/uploads/media/image/{media_id}.png")
    );
}

#[tokio::test]
async fn get_media_files_has_an_empty_url_without_a_key() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    let mut media = legacy_media(media_id, None);
    media.key = None;
    fx.repository.insert(media);

    let files = fx.get_media_files().call(&[media_id]).await.unwrap();

    assert_eq!(files[&media_id].url, "");
    assert_eq!(files[&media_id].thumbnail_url, None);
}

#[tokio::test]
async fn get_media_files_omits_missing_media() {
    let fx = Fixture::new();
    let present = MediaId::generate();
    let missing = MediaId::generate();
    fx.repository.insert(legacy_media(present, None));

    let files = fx
        .get_media_files()
        .call(&[present, missing])
        .await
        .unwrap();

    assert_eq!(files.keys().copied().collect::<Vec<_>>(), vec![present]);
}

#[tokio::test]
async fn get_media_files_returns_nothing_for_no_ids_without_a_lookup() {
    let fx = Fixture::new();
    fx.repository.erroring_finds.store(true, Ordering::SeqCst);

    let files = fx.get_media_files().call(&[]).await.unwrap();

    assert!(files.is_empty());
}

#[tokio::test]
async fn get_media_files_fails_with_port_when_the_rows_cannot_be_read() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.repository.insert(legacy_media(media_id, None));
    fx.repository.erroring_finds.store(true, Ordering::SeqCst);

    let error = fx.get_media_files().call(&[media_id]).await.unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}

#[tokio::test]
async fn get_media_files_fails_with_port_when_a_url_cannot_be_issued() {
    let fx = Fixture::new();
    let media_id = MediaId::generate();
    fx.repository.insert(legacy_media(media_id, None));
    fx.storage.erroring_downloads.store(true, Ordering::SeqCst);

    let error = fx.get_media_files().call(&[media_id]).await.unwrap_err();

    assert_eq!(error.to_string(), "the connection closed");
}
