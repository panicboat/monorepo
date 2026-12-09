pub mod footprints {
    pub mod v1 {
        include!("footprints.v1.rs");
        include!("footprints.v1.tonic.rs");
    }
}
pub mod media {
    pub mod v1 {
        include!("media.v1.rs");
        include!("media.v1.tonic.rs");
    }
}
pub mod messaging {
    pub mod v1 {
        include!("messaging.v1.rs");
        include!("messaging.v1.tonic.rs");
    }
}
pub mod notifications {
    pub mod v1 {
        include!("notifications.v1.rs");
        include!("notifications.v1.tonic.rs");
    }
}
pub mod profile {
    pub mod v1 {
        include!("profile.v1.rs");
        include!("profile.v1.tonic.rs");
    }
}
pub mod review {
    pub mod v1 {
        include!("review.v1.rs");
        include!("review.v1.tonic.rs");
    }
}
