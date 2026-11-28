//! Source-derived identities shared by every host, independent of target.
pub const ENGINE: &str = env!("OG_BUILD_ID");

/// Content hashes of the cook's source areas, never hand-bumped revisions.
pub const COOK: [&str; 19] = [
    env!("OG_BUILD_BLOB"),
    env!("OG_BUILD_TEXTURE"),
    env!("OG_BUILD_MODEL"),
    env!("OG_BUILD_ANIM"),
    env!("OG_BUILD_FRACTURE"),
    env!("OG_BUILD_AUDIO"),
    env!("OG_BUILD_FONT"),
    env!("OG_BUILD_VIDEO"),
    env!("OG_BUILD_VECTOR"),
    env!("OG_BUILD_SCENE"),
    env!("OG_BUILD_DATA"),
    env!("OG_BUILD_NAV"),
    env!("OG_BUILD_LOOK"),
    env!("OG_BUILD_SHADER"),
    env!("OG_BUILD_UI"),
    env!("OG_BUILD_EFFECT"),
    env!("OG_BUILD_LIGHTING"),
    env!("OG_BUILD_TERRAIN"),
    env!("OG_BUILD_HLOD"),
];
