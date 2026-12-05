use std::sync::Arc;

use domain::identity::values::AccountId;
use domain::profile::values::ProfileId;

use crate::profile::ports::CallerProfiles;
use crate::shared::PortError;

#[derive(Debug, Clone, PartialEq)]
pub struct Caller {
    pub account: Option<String>,
    pub profile: Option<ProfileId>,
    pub profile_denied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActingProfile {
    pub account: AccountId,
    pub account_text: String,
    pub profile: ProfileId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CallerError {
    #[error("the caller is not authenticated")]
    Unauthenticated,
    #[error("the requested profile is not available to the caller")]
    ProfileNotPermitted,
    #[error("an active profile is required")]
    ProfileRequired,
}

impl Caller {
    pub fn acting_profile(&self) -> Result<ActingProfile, CallerError> {
        let Some(account_text) = &self.account else {
            return Err(CallerError::Unauthenticated);
        };
        if let (Some(profile), Some(account)) = (self.profile, AccountId::parse(account_text)) {
            return Ok(ActingProfile {
                account,
                account_text: account_text.clone(),
                profile,
            });
        }
        if self.profile_denied {
            return Err(CallerError::ProfileNotPermitted);
        }
        Err(CallerError::ProfileRequired)
    }

    // An account that is not a UUID owns no row, so it counts as no account rather than a usable one.
    pub fn acting_account(&self) -> Result<AccountId, CallerError> {
        self.account
            .as_deref()
            .and_then(AccountId::parse)
            .ok_or(CallerError::Unauthenticated)
    }
}

pub struct ResolveCaller {
    profiles: Arc<dyn CallerProfiles>,
}

impl ResolveCaller {
    pub fn new(profiles: Arc<dyn CallerProfiles>) -> ResolveCaller {
        ResolveCaller { profiles }
    }

    pub async fn call(
        &self,
        account: Option<String>,
        requested_profile: Option<String>,
    ) -> Result<Caller, PortError> {
        let Some(account) = account else {
            return Ok(Caller {
                account: None,
                profile: None,
                profile_denied: false,
            });
        };
        let requested = requested_profile.filter(|value| !value.is_empty());
        let (profile, profile_denied) = match requested {
            None => (self.only_visible_profile(&account).await?, false),
            Some(requested) => {
                let profile = self.requested_profile(&requested, &account).await?;
                (profile, profile.is_none())
            }
        };
        Ok(Caller {
            account: Some(account),
            profile,
            profile_denied,
        })
    }

    async fn only_visible_profile(&self, account: &str) -> Result<Option<ProfileId>, PortError> {
        let Some(account) = AccountId::parse(account) else {
            return Ok(None);
        };
        // Two are enough to know that no single profile is visible, so a third is never read.
        let visible = self.profiles.visible_of(account, 2).await?;
        // Several profiles are not narrowed to one, so a missing header never acts as an unintended profile.
        Ok(match visible.as_slice() {
            [only] => Some(*only),
            _ => None,
        })
    }

    async fn requested_profile(
        &self,
        requested: &str,
        account: &str,
    ) -> Result<Option<ProfileId>, PortError> {
        let Some(profile) = ProfileId::parse(requested) else {
            return Ok(None);
        };
        let owner = self.profiles.visible_owner_of(profile).await?;
        // Compared as text: Ruby compares the header string as is, so an uppercase x-user-id never owns a profile.
        Ok(owner
            .filter(|owner| owner.to_string() == account)
            .map(|_| profile))
    }
}
