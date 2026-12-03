use std::collections::HashSet;
use std::sync::Arc;

use domain::profile::values::ProfileId;
use domain::review::entities::Review;
use domain::review::policies::{VisibilityFacts, visibility};

use crate::profile::use_cases::ListVisibleProfileIds;
use crate::shared::{Listed, PortError};
use crate::social::use_cases::{
    ListBlockedProfileIds, ListLockPassableProfileIds, ListReachableProfileIds,
};

pub struct FilterVisibleReviews {
    visible: Arc<ListVisibleProfileIds>,
    reachable: Arc<ListReachableProfileIds>,
    passable: Arc<ListLockPassableProfileIds>,
    blocked: Arc<ListBlockedProfileIds>,
}

impl FilterVisibleReviews {
    pub fn new(
        visible: Arc<ListVisibleProfileIds>,
        reachable: Arc<ListReachableProfileIds>,
        passable: Arc<ListLockPassableProfileIds>,
        blocked: Arc<ListBlockedProfileIds>,
    ) -> FilterVisibleReviews {
        FilterVisibleReviews {
            visible,
            reachable,
            passable,
            blocked,
        }
    }

    pub async fn on_page(
        &self,
        viewer: ProfileId,
        owner: ProfileId,
        reviews: Vec<Listed<Review>>,
    ) -> Result<Vec<Listed<Review>>, PortError> {
        if reviews.is_empty() || viewer == owner {
            return Ok(reviews);
        }
        let mut facts = self.owner_facts(viewer, owner).await?;
        if !visibility::owner_shown(viewer, owner, &facts) {
            return Ok(Vec::new());
        }
        facts.blocked = self.blocked.call(viewer).await?;
        let targets: Vec<ProfileId> = reviews
            .iter()
            .map(|row| &row.item)
            .filter(|review| {
                review.author_profile == owner && !facts.blocked.contains(&review.target_profile)
            })
            .map(|review| review.target_profile)
            .collect();
        self.add_shown(viewer, &targets, &mut facts).await?;
        Ok(reviews
            .into_iter()
            .filter(|row| visibility::on_page(viewer, owner, &row.item, &facts))
            .collect())
    }

    pub async fn recent(
        &self,
        viewer: ProfileId,
        reviews: Vec<Listed<Review>>,
    ) -> Result<Vec<Listed<Review>>, PortError> {
        if reviews.is_empty() {
            return Ok(reviews);
        }
        let mut facts = no_facts();
        facts.blocked = self.blocked.call(viewer).await?;
        let targets: Vec<ProfileId> = reviews
            .iter()
            .map(|row| &row.item)
            .filter(|review| {
                !facts.blocked.contains(&review.author_profile)
                    && !facts.blocked.contains(&review.target_profile)
            })
            .map(|review| review.target_profile)
            .collect();
        self.add_shown(viewer, &targets, &mut facts).await?;
        Ok(reviews
            .into_iter()
            .filter(|row| visibility::in_recent(&row.item, &facts))
            .collect())
    }

    pub async fn readable(&self, viewer: ProfileId, review: &Review) -> Result<bool, PortError> {
        let mut facts = no_facts();
        self.add_shown(
            viewer,
            &[review.author_profile, review.target_profile],
            &mut facts,
        )
        .await?;
        facts.blocked = self.blocked.call(viewer).await?;
        Ok(visibility::readable(viewer, review, &facts))
    }

    pub async fn owner_shown(
        &self,
        viewer: ProfileId,
        owner: ProfileId,
    ) -> Result<bool, PortError> {
        let facts = self.owner_facts(viewer, owner).await?;
        Ok(visibility::owner_shown(viewer, owner, &facts))
    }

    pub async fn lock_passable(
        &self,
        viewer: ProfileId,
        profile: ProfileId,
    ) -> Result<bool, PortError> {
        Ok(self
            .passable
            .call(Some(viewer), &[profile])
            .await?
            .contains(&profile))
    }

    pub async fn blocked(&self, viewer: ProfileId, other: ProfileId) -> Result<bool, PortError> {
        Ok(self.blocked.call(viewer).await?.contains(&other))
    }

    async fn owner_facts(
        &self,
        viewer: ProfileId,
        owner: ProfileId,
    ) -> Result<VisibilityFacts, PortError> {
        let mut facts = no_facts();
        facts.reachable = self.reachable.call(viewer, &[owner]).await?;
        facts.passable = self.passable.call(Some(viewer), &[owner]).await?;
        Ok(facts)
    }

    async fn add_shown(
        &self,
        viewer: ProfileId,
        ids: &[ProfileId],
        facts: &mut VisibilityFacts,
    ) -> Result<(), PortError> {
        let active: Vec<ProfileId> = self.visible.call(ids).await?.into_iter().collect();
        facts
            .reachable
            .extend(self.reachable.call(viewer, &active).await?);
        facts
            .passable
            .extend(self.passable.call(Some(viewer), &active).await?);
        facts.active.extend(active);
        Ok(())
    }
}

fn no_facts() -> VisibilityFacts {
    VisibilityFacts {
        active: HashSet::new(),
        reachable: HashSet::new(),
        passable: HashSet::new(),
        blocked: HashSet::new(),
    }
}
