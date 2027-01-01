pub(crate) mod common;
pub mod danmaku;
pub mod discover;
pub mod dynamic;
pub mod library;
pub mod live;
pub mod message;
pub mod player;
pub mod search;
pub mod social;
pub mod space;
pub mod ecosystem;

pub use danmaku::{
    decode_danmaku_payload, inflate_raw_deflate, parse_danmaku_xml, to_zig_danmaku_inputs,
    unescape_xml_entities, DanmakuClient, DanmakuMaskAsset, DanmakuWebViewMeta, ParsedDanmaku,
    MAX_DANMAKU_XML_BYTES, MAX_MASK_BYTES,
};
pub use discover::{
    format_count_cn, format_duration, generate_downsampled_blur_rgba, normalize_cover_url,
    rgba_to_bgra_u32, CoverImageData, DiscoverChannel, DiscoverClient, FeedCard,
};
pub use dynamic::{
    DynamicAuthor, DynamicCard, DynamicClient, DynamicFeedFilter, DynamicFeedPage, DynamicImage,
    DynamicMedia, DynamicStat, DynamicUpPortalItem,
};
pub use library::{
    BangumiFollowItem, BangumiFollowPage, BangumiFollowStatus, FavMediaItem, FavMediaPage,
    HistoryEntry, HistoryPage, LibraryClient, OgvEpisode, OgvSeasonDetail,
};
pub use live::{
    build_auth_packet, build_heartbeat_packet, decode_live_ws_frame, LiveClient, LiveDanmuInfo,
    LiveRoomEvent, LiveRoomInfo, LiveWsHost, LIVE_HEADER_LEN, LIVE_OP_AUTH, LIVE_OP_AUTH_REPLY,
    LIVE_OP_COMMAND, LIVE_OP_HEARTBEAT, LIVE_OP_HEARTBEAT_REPLY,
};
pub use message::{
    DmMessage, DmSessionSummary, MessageClient, MessageFeedItem, MessageFeedKind, MessageFeedPage,
    UnreadCounts,
};
pub use player::{
    CommentItem, CommentSortMode, DashStream, PlayUrlResult, PlayerClient, VideoDetail, VideoPart,
};
pub use search::{strip_highlight_tags, HotSearchWord, SearchClient};
pub use social::{
    CoinResult, CommentPostRequest, DanmakuPostRequest, DraftContext, FavFolderSummary,
    GuestDraftPool, PostedComment, RelationAction, ReportRequest, ReportTarget, SavedGuestDraft,
    SocialClient, TripleResult,
};
pub use space::{
    SpaceAccountInfo, SpaceArchiveItem, SpaceArchivePage, SpaceClient, SpaceDynamicItem,
    SpaceDynamicPage, SpaceRelationStat, SpaceSeasonSeriesItem, SpaceSort,
};
pub use ecosystem::{
    format_bv_share_text, parse_multi_search_results, parse_rich_comment_meta, parse_ugc_season,
    EcosystemClient, MultiSearchEntry, MultiSearchType, RelatedArchiveItem, RelationListClient,
    RelationTagItem, RelationUserItem, RelationUserPage, RichCommentMeta, SearchBangumiItem,
    SearchDurationFilter, SearchLiveItem, SearchSortOrder, SearchUserItem, UgcSeasonEpisode,
    UgcSeasonInfo, WatchLaterClient, WatchLaterItem,
};
