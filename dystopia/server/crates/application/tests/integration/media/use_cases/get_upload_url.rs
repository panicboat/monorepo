use std::sync::Arc;

use application::media::use_cases::{GetUploadUrl, GetUploadUrlError};
use testing::media::FakeMediaStorage;

use crate::media::support::{PROFILE, key_for, profile};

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
