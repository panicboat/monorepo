use std::sync::Arc;

use domain::identity::values::Role;
use domain::messaging::policies::{SendRestriction, send_restriction};
use domain::profile::values::ProfileId;

use crate::profile::use_cases::GetVisibleRole;
use crate::shared::PortError;
use crate::social::use_cases::{FollowsApproved, ListBlockedProfileIds};

pub struct CheckSendRestriction {
    blocked: Arc<ListBlockedProfileIds>,
    role: Arc<GetVisibleRole>,
    follows: Arc<FollowsApproved>,
}

impl CheckSendRestriction {
    pub fn new(
        blocked: Arc<ListBlockedProfileIds>,
        role: Arc<GetVisibleRole>,
        follows: Arc<FollowsApproved>,
    ) -> CheckSendRestriction {
        CheckSendRestriction {
            blocked,
            role,
            follows,
        }
    }

    pub async fn call(
        &self,
        sender: ProfileId,
        recipient: ProfileId,
    ) -> Result<Option<SendRestriction>, PortError> {
        let blocked_either_way = self.blocked.call(sender).await?.contains(&recipient);
        let sender_is_cast =
            !blocked_either_way && self.role.call(sender).await? == Some(Role::Cast);
        let sender_follows_recipient_approved =
            !blocked_either_way && !sender_is_cast && self.follows.call(sender, recipient).await?;
        Ok(send_restriction::decide(
            blocked_either_way,
            sender_is_cast,
            sender_follows_recipient_approved,
        ))
    }
}
