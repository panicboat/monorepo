use std::collections::HashMap;
use std::sync::Arc;

use domain::media::values::MediaId;
use domain::profile::values::ProfileId;

use crate::media::use_cases::GetMediaFiles;
use crate::profile::ports::ProfileRepository;
use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    pub profile_id: ProfileId,
    pub username: String,
    pub display_name: String,
    pub avatar_url: String,
    pub is_private: bool,
    pub role: i32,
    pub industry: String,
}

pub struct SummarizeProfiles {
    repository: Arc<dyn ProfileRepository>,
    media_files: Arc<GetMediaFiles>,
}

impl SummarizeProfiles {
    pub fn new(
        repository: Arc<dyn ProfileRepository>,
        media_files: Arc<GetMediaFiles>,
    ) -> SummarizeProfiles {
        SummarizeProfiles {
            repository,
            media_files,
        }
    }

    pub async fn call(
        &self,
        ids: &[ProfileId],
    ) -> Result<HashMap<ProfileId, ProfileSummary>, PortError> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let records = self.repository.visible_records(ids).await?;
        let avatar_ids: Vec<MediaId> = records
            .iter()
            .filter_map(|record| record.avatar_media_id)
            .collect();
        let avatars = self.media_files.call(&avatar_ids).await?;
        Ok(records
            .into_iter()
            .map(|record| {
                let avatar_url = record
                    .avatar_media_id
                    .and_then(|id| avatars.get(&id))
                    .map(|file| file.url.clone())
                    .unwrap_or_default();
                let summary = ProfileSummary {
                    profile_id: record.id,
                    username: record.username.unwrap_or_default(),
                    display_name: record.display_name.unwrap_or_default(),
                    avatar_url,
                    is_private: record.is_private,
                    role: record.role_code,
                    industry: record.industry.unwrap_or_default(),
                };
                (record.id, summary)
            })
            .collect())
    }
}
