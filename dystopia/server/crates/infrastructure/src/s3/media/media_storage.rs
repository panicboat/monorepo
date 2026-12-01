use std::time::{Duration, SystemTime, UNIX_EPOCH};

use application::media::ports::MediaStorage;
use application::shared::PortError;
use async_trait::async_trait;
use aws_sdk_s3::Client;
use aws_sdk_s3::error::{DisplayErrorContext, SdkError};
use aws_sdk_s3::presigning::PresigningConfig;
use aws_sdk_s3::types::{Tag, Tagging};
use chrono::{DateTime, Utc};
use domain::media::values::{MediaKey, UploadContentType};

const UPLOAD_URL_EXPIRES_IN: Duration = Duration::from_secs(300);
const DOWNLOAD_URL_EXPIRES_IN: Duration = Duration::from_secs(7200);
const SIGNING_WINDOW_SECS: u64 = 3600;

fn signing_time(now: SystemTime) -> SystemTime {
    // FALLBACK: a clock before the epoch signs at the epoch.
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    UNIX_EPOCH + Duration::from_secs(seconds - seconds % SIGNING_WINDOW_SECS)
}

pub struct S3MediaStorage {
    client: Client,
    bucket: String,
}

impl S3MediaStorage {
    pub async fn new(bucket: String, region: String) -> S3MediaStorage {
        let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_config::Region::new(region))
            .load()
            .await;
        S3MediaStorage::with_client(Client::new(&config), bucket)
    }

    pub fn with_client(client: Client, bucket: String) -> S3MediaStorage {
        S3MediaStorage { client, bucket }
    }
}

fn presign_error(error: impl std::error::Error) -> PortError {
    PortError::new(format!(
        "failed to presign the request: {}",
        DisplayErrorContext(error)
    ))
}

fn request_error(error: impl std::error::Error) -> PortError {
    PortError::new(format!(
        "the storage request failed: {}",
        DisplayErrorContext(error)
    ))
}

#[async_trait]
impl MediaStorage for S3MediaStorage {
    async fn upload_url(
        &self,
        key: &MediaKey,
        content_type: &UploadContentType,
    ) -> Result<String, PortError> {
        let config = PresigningConfig::expires_in(UPLOAD_URL_EXPIRES_IN).map_err(presign_error)?;
        let request = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(key.as_str())
            .content_type(content_type.as_str())
            .presigned(config)
            .await
            .map_err(presign_error)?;
        Ok(request.uri().to_string())
    }

    // Signed at the start of the hour so the URL stays the same for an hour and browsers can cache the media.
    async fn download_url(&self, key: &MediaKey, now: DateTime<Utc>) -> Result<String, PortError> {
        let config = PresigningConfig::builder()
            .start_time(signing_time(now.into()))
            .expires_in(DOWNLOAD_URL_EXPIRES_IN)
            .build()
            .map_err(presign_error)?;
        let request = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key.as_str())
            .presigned(config)
            .await
            .map_err(presign_error)?;
        Ok(request.uri().to_string())
    }

    async fn delete(&self, key: &MediaKey) -> Result<bool, PortError> {
        match self
            .client
            .delete_object()
            .bucket(&self.bucket)
            .key(key.as_str())
            .send()
            .await
        {
            Ok(_) => Ok(true),
            // Only a ServiceError is swallowed: Ruby rescues only Aws::S3::Errors::ServiceError, so other failures stay errors.
            Err(error @ SdkError::ServiceError(_)) => {
                eprintln!(
                    "[Storage::S3Storage] Failed to delete {}: {}",
                    key.as_str(),
                    DisplayErrorContext(&error)
                );
                // FALLBACK: Return false when deletion fails.
                Ok(false)
            }
            Err(error) => Err(request_error(error)),
        }
    }

    async fn tag(&self, key: &MediaKey, tags: &[(&str, &str)]) -> Result<bool, PortError> {
        let tag_set = tags
            .iter()
            .map(|(name, value)| Tag::builder().key(*name).value(*value).build())
            .collect::<Result<Vec<_>, _>>()
            .map_err(request_error)?;
        let tagging = Tagging::builder()
            .set_tag_set(Some(tag_set))
            .build()
            .map_err(request_error)?;
        match self
            .client
            .put_object_tagging()
            .bucket(&self.bucket)
            .key(key.as_str())
            .tagging(tagging)
            .send()
            .await
        {
            Ok(_) => Ok(true),
            Err(error @ SdkError::ServiceError(_)) => {
                eprintln!(
                    "[Storage::S3Storage] Failed to tag {}: {}",
                    key.as_str(),
                    DisplayErrorContext(&error)
                );
                // FALLBACK: Return false when the object is missing or cannot be tagged.
                Ok(false)
            }
            Err(error) => Err(request_error(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(rfc3339: &str) -> SystemTime {
        DateTime::parse_from_rfc3339(rfc3339).unwrap().into()
    }

    #[test]
    fn signing_time_rounds_down_to_the_hour() {
        assert_eq!(
            signing_time(at("2026-11-28T10:59:59Z")),
            at("2026-11-28T10:00:00Z")
        );
        assert_eq!(
            signing_time(at("2026-11-28T10:00:00Z")),
            at("2026-11-28T10:00:00Z")
        );
        assert_eq!(
            signing_time(at("2026-11-28T11:00:00Z")),
            at("2026-11-28T11:00:00Z")
        );
    }
}
