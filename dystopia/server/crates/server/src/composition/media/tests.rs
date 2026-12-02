use super::*;

fn load(pairs: &'static [(&str, &str)]) -> Result<StorageConfig, VarError> {
    let vars = Vars::new(|key| {
        let pair = pairs.iter().find(|(name, _)| *name == key);
        pair.map(|(_, value)| value.to_string())
    });
    StorageConfig::from_vars(&vars)
}

#[test]
fn defaults_to_local_storage() {
    assert_eq!(
        load(&[]),
        Ok(StorageConfig::Local {
            app_url: "http://localhost:3000".to_string(),
            uploads_dir: PathBuf::from("../monolith/public/uploads"),
        })
    );
}

#[test]
fn reads_every_local_override() {
    assert_eq!(
        load(&[
            ("MEDIA_STORAGE", "local"),
            ("APP_URL", "https://example.test"),
            ("LOCAL_UPLOADS_DIR", "/var/uploads"),
        ]),
        Ok(StorageConfig::Local {
            app_url: "https://example.test".to_string(),
            uploads_dir: PathBuf::from("/var/uploads"),
        })
    );
}

#[test]
fn defaults_the_region_of_s3_storage() {
    assert_eq!(
        load(&[
            ("MEDIA_STORAGE", "s3"),
            ("MEDIA_BUCKET_NAME", "media-bucket")
        ]),
        Ok(StorageConfig::S3 {
            bucket: "media-bucket".to_string(),
            region: "ap-northeast-1".to_string(),
        })
    );
}

#[test]
fn reads_every_s3_override() {
    assert_eq!(
        load(&[
            ("MEDIA_STORAGE", "s3"),
            ("MEDIA_BUCKET_NAME", "media-bucket"),
            ("MEDIA_BUCKET_REGION", "us-east-1"),
        ]),
        Ok(StorageConfig::S3 {
            bucket: "media-bucket".to_string(),
            region: "us-east-1".to_string(),
        })
    );
}

#[test]
fn requires_the_bucket_for_s3_storage() {
    assert_eq!(
        load(&[("MEDIA_STORAGE", "s3")]),
        Err(VarError::Missing("MEDIA_BUCKET_NAME"))
    );
}

#[test]
fn rejects_an_unknown_storage() {
    let error = load(&[("MEDIA_STORAGE", "gcs")]).unwrap_err();

    assert_eq!(
        error.to_string(),
        "MEDIA_STORAGE must be `local` or `s3`, got `gcs`"
    );
}
