use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use domain::identity::values::AccountId;
use domain::media::values::{MediaId, MediaKind};
use domain::profile::values::ProfileId;
use domain::review::entities::Review;
use domain::review::policies::{Disclosure, DisclosureFacts, disclosure};
use domain::review::values::EventId;

use crate::media::use_cases::{GetMediaFiles, MediaFile};
use crate::profile::use_cases::{ProfileSummary, SummarizeProfiles};
use crate::shared::{Page, PortError};
use crate::social::use_cases::ListLockPassableProfileIds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewer {
    pub account: AccountId,
    pub profile: Option<ProfileId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventMediaView {
    pub media_id: MediaId,
    pub kind: MediaKind,
    pub url: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewView {
    pub review: Review,
    pub author: Option<ProfileSummary>,
    pub author_hidden: bool,
    pub author_id_shown: bool,
    pub target: Option<ProfileSummary>,
    pub is_mine: bool,
    pub media: HashMap<EventId, Vec<EventMediaView>>,
}

pub struct PresentReviews {
    summaries: Arc<SummarizeProfiles>,
    passable: Arc<ListLockPassableProfileIds>,
    media_files: Arc<GetMediaFiles>,
}

impl PresentReviews {
    pub fn new(
        summaries: Arc<SummarizeProfiles>,
        passable: Arc<ListLockPassableProfileIds>,
        media_files: Arc<GetMediaFiles>,
    ) -> PresentReviews {
        PresentReviews {
            summaries,
            passable,
            media_files,
        }
    }

    pub async fn call(
        &self,
        reviews: Vec<Review>,
        viewer: Viewer,
    ) -> Result<Vec<ReviewView>, PortError> {
        let lookups = self.look_up(&reviews, viewer).await?;
        Ok(reviews
            .into_iter()
            .map(|review| lookups.view(review, viewer))
            .collect())
    }

    pub async fn page(
        &self,
        page: Page<Review>,
        viewer: Viewer,
    ) -> Result<Page<ReviewView>, PortError> {
        Ok(Page {
            items: self.call(page.items, viewer).await?,
            next_cursor: page.next_cursor,
            has_more: page.has_more,
        })
    }

    pub async fn one(&self, review: Review, viewer: Viewer) -> Result<ReviewView, PortError> {
        let lookups = self.look_up(std::slice::from_ref(&review), viewer).await?;
        Ok(lookups.view(review, viewer))
    }

    async fn look_up(&self, reviews: &[Review], viewer: Viewer) -> Result<Lookups, PortError> {
        let parties: Vec<ProfileId> = reviews
            .iter()
            .flat_map(|review| [review.author_profile, review.target_profile])
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let summaries = self.summaries.call(&parties).await?;
        let nobody = HashSet::new();
        // Decided with no one passable first so the follow lookup covers only authors who would be masked
        let locked: Vec<ProfileId> = reviews
            .iter()
            .filter(|review| decide(review, viewer, &summaries, &nobody).author_hidden)
            .map(|review| review.author_profile)
            .collect();
        let passable = self.passable.call(viewer.profile, &locked).await?;
        let shown_media: Vec<MediaId> = reviews
            .iter()
            .filter(|review| decide(review, viewer, &summaries, &passable).media_shown)
            .flat_map(|review| review.media_ids())
            .collect();
        let files = self.media_files.call(&shown_media).await?;
        Ok(Lookups {
            summaries,
            passable,
            files,
        })
    }
}

struct Lookups {
    summaries: HashMap<ProfileId, ProfileSummary>,
    passable: HashSet<ProfileId>,
    files: HashMap<MediaId, MediaFile>,
}

impl Lookups {
    fn view(&self, review: Review, viewer: Viewer) -> ReviewView {
        let disclosure = decide(&review, viewer, &self.summaries, &self.passable);
        view(review, disclosure, viewer, &self.summaries, &self.files)
    }
}

fn decide(
    review: &Review,
    viewer: Viewer,
    summaries: &HashMap<ProfileId, ProfileSummary>,
    passable: &HashSet<ProfileId>,
) -> Disclosure {
    let author = summaries.get(&review.author_profile);
    let facts = DisclosureFacts {
        author_active: author.is_some(),
        author_private: author.is_some_and(|summary| summary.is_private),
        author_passable: passable.contains(&review.author_profile),
        target_active: summaries.contains_key(&review.target_profile),
    };
    disclosure::decide(review, viewer.account, viewer.profile, facts)
}

fn view(
    review: Review,
    disclosure: Disclosure,
    viewer: Viewer,
    summaries: &HashMap<ProfileId, ProfileSummary>,
    files: &HashMap<MediaId, MediaFile>,
) -> ReviewView {
    let author = if disclosure.author_shown {
        summaries.get(&review.author_profile).cloned()
    } else {
        None
    };
    let media = if disclosure.media_shown {
        review
            .events
            .iter()
            .map(|event| {
                let items = event
                    .media
                    .iter()
                    .filter_map(|item| {
                        files.get(&item.id).map(|file| EventMediaView {
                            media_id: item.id,
                            kind: item.kind,
                            url: file.url.clone(),
                            thumbnail_url: file.thumbnail_url.clone(),
                        })
                    })
                    .collect();
                (event.id, items)
            })
            .collect()
    } else {
        HashMap::new()
    };
    ReviewView {
        author,
        author_hidden: disclosure.author_hidden,
        author_id_shown: disclosure.author_id_shown,
        target: summaries.get(&review.target_profile).cloned(),
        is_mine: review.author_account == viewer.account,
        media,
        review,
    }
}
