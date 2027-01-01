// Dedicated Tokio <-> Makepad async bridge using crossbeam_channel + SignalToUI.
// Wires real Slice 1–7 backend clients: Discover, Search, Player, Danmaku, Auth,
// Space, Dynamic, Social, Message, Library, Live, OfflineCache, and lan-plugin-host.
// UI thread never blocks on network I/O, disk I/O, or image decoding.
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bili_core::api::danmaku::{DanmakuClient, ParsedDanmaku};
use bili_core::api::discover::{CoverImageData, DiscoverChannel, DiscoverClient, FeedCard};
use bili_core::api::dynamic::{
    DynamicClient, DynamicFeedFilter, DynamicFeedPage, DynamicUpPortalItem,
};
use bili_core::api::library::{
    BangumiFollowPage, BangumiFollowStatus, FavMediaPage, HistoryPage, LibraryClient,
    OgvSeasonDetail,
};
use bili_core::api::live::{LiveClient, LiveDanmuInfo, LiveRoomInfo};
use bili_core::api::message::{
    DmMessage, DmSessionSummary, MessageClient, MessageFeedKind, MessageFeedPage, UnreadCounts,
};
use bili_core::api::player::{CommentItem, CommentSortMode, PlayerClient, VideoDetail};
use bili_core::api::search::{HotSearchWord, SearchClient};
use bili_core::api::social::{
    CoinResult, CommentPostRequest, DanmakuPostRequest, FavFolderSummary, PostedComment,
    RelationAction, ReportRequest, SocialClient, TripleResult,
};
use bili_core::api::space::{
    SpaceAccountInfo, SpaceArchivePage, SpaceClient, SpaceDynamicPage, SpaceRelationStat,
    SpaceSeasonSeriesItem, SpaceSort,
};
use bili_core::auth::phone_region::PhoneRegion;
use bili_core::auth::transfer::{
    export_transfer_qr_payload, import_transfer_qr_payload, TransferPayload,
};
use bili_core::auth::{
    AuthService, CaptchaChallenge, OfficialQrAuthorizationResult, PasswordLoginOutcome,
    QrCodeChallenge, QrPollState, SafeCenterInfo, SafeCenterRiskChallenge, SmsLoginOutcome,
    UserCaptchaCompletion,
};
use bili_core::http::BiliHttpClient;
use bili_core::media::{OfflineCacheManager, OfflineEntry, OfflineStorageSummary};
use bili_core::session::{AccountCookieSession, MemorySessionStore, SessionManager};
use crossbeam_channel::{unbounded, Receiver, Sender};
use lan_plugin_host::{
    BpxRulePack, DanmakuContext, FeedItemContext, InstalledPlugin, PluginHost, RuleDecision,
    TrustBadge,
};
use makepad_widgets::SignalToUI;
use tokio::sync::{mpsc, Mutex, Semaphore};

const MAX_CONCURRENT_COVERS: usize = 6;

fn emit(tx: &Sender<CoreEvent>, event: CoreEvent) {
    let _ = tx.send(event);
    SignalToUI::set_ui_signal();
}

async fn require_active_session(sessions: &SessionManager) -> Result<AccountCookieSession, String> {
    sessions
        .active_session()
        .await
        .ok_or_else(|| "需要登录账号后才能执行该操作".to_string())
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u128::from(u64::MAX)) as u64
}

#[derive(Debug)]
pub enum CoreCommand {
    // --- Slices 1-3 (existing, unchanged) ---
    LoadChannel {
        channel: DiscoverChannel,
        page: u32,
    },
    FetchCover {
        url: String,
    },
    LoadTrending,
    SearchVideos {
        keyword: String,
        page: u32,
    },
    LoadVideoDetail {
        bvid: String,
    },
    LoadComments {
        aid: u64,
        sort: CommentSortMode,
        page: u32,
    },
    LoadNestedReplies {
        aid: u64,
        root_rpid: u64,
        page: u32,
    },
    RequestWebQr,
    PollWebQr {
        qrcode_key: String,
    },
    ImportCookie {
        raw_header: String,
    },
    Logout,

    // --- Slice 7: Search suggestions ---
    FetchSearchSuggest {
        term: String,
    },

    // --- Slice 7: UP Space ---
    LoadSpaceAccountInfo {
        mid: u64,
    },
    LoadSpaceRelationStat {
        mid: u64,
    },
    LoadSpaceArchives {
        mid: u64,
        sort: SpaceSort,
        keyword: Option<String>,
        pn: u32,
        ps: u32,
    },
    LoadSpaceDynamics {
        host_mid: u64,
        offset: Option<String>,
    },
    LoadSpaceSeasonsSeries {
        mid: u64,
        page_num: u32,
        page_size: u32,
    },

    // --- Slice 4: Dynamic portal & feed ---
    LoadDynamicPortal,
    LoadDynamicFeed {
        filter: DynamicFeedFilter,
        offset: Option<String>,
        host_mid: Option<u64>,
    },

    // --- Slice 4: Social write actions ---
    SocialSetLike {
        aid: u64,
        like: bool,
    },
    SocialTripleAction {
        aid: u64,
    },
    SocialAddCoin {
        aid: u64,
        multiply: u8,
        select_like: bool,
    },
    SocialListFavFolders {
        up_mid: u64,
        rid_aid: Option<u64>,
    },
    SocialUpdateFavFolders {
        rid_aid: u64,
        add_media_ids: Vec<u64>,
        del_media_ids: Vec<u64>,
    },
    SocialPostComment {
        req: CommentPostRequest,
    },
    SocialPostDanmaku {
        req: DanmakuPostRequest,
    },
    SocialModifyRelation {
        fid: u64,
        action: RelationAction,
    },
    SocialReportContent {
        req: ReportRequest,
    },

    // --- Slice 4: Messages & DM ---
    LoadUnreadCounts,
    LoadMessageFeed {
        kind: MessageFeedKind,
        cursor_id: Option<u64>,
        cursor_time: Option<i64>,
    },
    LoadDmSessions {
        size: u32,
    },
    LoadDmMessages {
        talker_id: u64,
        size: u32,
    },
    SendDmText {
        receiver_id: u64,
        sender_mid: u64,
        content: String,
        dev_id: String,
    },

    // --- Slice 5: Library (history, bangumi, favorites) ---
    LoadHistory {
        max: u64,
        view_at: i64,
        ps: u32,
    },
    DeleteHistoryItem {
        kid: String,
    },
    ClearHistory,
    LoadBangumiFollow {
        vmid: u64,
        follow_status: BangumiFollowStatus,
        pn: u32,
        ps: u32,
    },
    LoadOgvSeason {
        season_id: u64,
    },
    LoadFavMedia {
        media_id: u64,
        pn: u32,
        ps: u32,
    },

    // --- Slice 5: Live ---
    LoadLiveRoomInfo {
        room_id: u64,
    },
    LoadLiveDanmuInfo {
        room_id: u64,
    },

    // --- Slice 6/7: BiliPai Auth (all login methods) ---
    RequestAndroidHdQr,
    PollAndroidHdQr {
        auth_code: String,
    },
    RequestTvQr,
    PollTvQr {
        auth_code: String,
    },
    AuthorizeOfficialQr {
        qr_url: String,
    },
    FetchPhoneRegions,
    RequestCaptchaChallenge,
    SendSmsCode {
        cid: i64,
        tel: String,
        captcha: UserCaptchaCompletion,
    },
    LoginWithSms {
        cid: i64,
        tel: String,
        code: String,
    },
    LoginWithPassword {
        username: String,
        password: String,
    },
    FetchSafeCenterInfo {
        challenge: SafeCenterRiskChallenge,
    },
    SendSafeCenterSms {
        challenge: SafeCenterRiskChallenge,
    },
    VerifySafeCenterSms {
        challenge: SafeCenterRiskChallenge,
        code: String,
    },
    ExchangeSafeCenterToken {
        verify_token: String,
    },
    ExportTransferQr {
        pin: String,
        ttl_ms: u64,
    },
    ImportTransferQr {
        encoded: String,
        pin: String,
    },
    RefreshTvToken,
    SyncCurrentSession,

    // --- Slice 5: Offline cache manager ---
    OpenOfflineCache {
        root_dir: String,
    },
    ListOfflineEntries,
    EnqueueOfflineCache {
        bvid: String,
        cid: u64,
        title: String,
        up_name: String,
        quality_label: String,
        total_bytes: u64,
    },
    PauseOfflineCache {
        bvid: String,
        cid: u64,
    },
    ResumeOfflineCache {
        bvid: String,
        cid: u64,
    },
    RemoveOfflineCache {
        bvid: String,
        cid: u64,
    },

    // --- Slice 6: BPX plugin host ---
    OpenPluginHost {
        root_dir: String,
    },
    ListInstalledPlugins,
    SetPluginEnabled {
        id: String,
        enabled: bool,
    },
    InstallPluginJson {
        raw_json: String,
        trust: TrustBadge,
    },
    UninstallPlugin {
        id: String,
    },
    InstallBuiltinSamplePlugins,
    FilterFeedWithPluginRules {
        raw_rule_pack_json: String,
        cards: Vec<FeedCard>,
    },
    FilterDanmakuWithPluginRules {
        raw_rule_pack_json: String,
        items: Vec<ParsedDanmaku>,
    },
}

#[derive(Debug)]
pub enum CoreEvent {
    // --- Slices 1-3 (existing, unchanged) ---
    ChannelLoaded {
        channel: DiscoverChannel,
        page: u32,
        cards: Vec<FeedCard>,
        has_more: bool,
    },
    ChannelFailed {
        channel: DiscoverChannel,
        message: String,
    },
    CoverLoaded {
        url: String,
        image: CoverImageData,
    },
    CoverFailed {
        url: String,
    },
    TrendingLoaded {
        words: Vec<HotSearchWord>,
    },
    TrendingFailed,
    SearchResultsLoaded {
        keyword: String,
        cards: Vec<FeedCard>,
    },
    SearchFailed {
        keyword: String,
        message: String,
    },
    VideoDetailLoaded {
        detail: VideoDetail,
    },
    VideoDetailFailed {
        message: String,
    },
    DanmakuLoaded {
        cid: u64,
        items: Vec<ParsedDanmaku>,
    },
    CommentsLoaded {
        aid: u64,
        sort: CommentSortMode,
        items: Vec<CommentItem>,
    },
    CommentsFailed {
        aid: u64,
    },
    NestedRepliesLoaded {
        aid: u64,
        root_rpid: u64,
        items: Vec<CommentItem>,
    },
    NestedRepliesFailed {
        aid: u64,
        root_rpid: u64,
    },
    QrChallengeReady {
        challenge: QrCodeChallenge,
    },
    QrPollUpdated {
        state: QrPollState,
    },
    AuthSessionConfirmed {
        session: AccountCookieSession,
    },
    AuthFailed {
        message: String,
    },
    LoggedOut,

    // --- Slice 7: Search suggestions ---
    SearchSuggestLoaded {
        term: String,
        suggestions: Vec<String>,
    },
    SearchSuggestFailed {
        term: String,
        message: String,
    },

    // --- Slice 7: UP Space ---
    SpaceAccountInfoLoaded {
        mid: u64,
        info: SpaceAccountInfo,
    },
    SpaceRelationStatLoaded {
        mid: u64,
        stat: SpaceRelationStat,
    },
    SpaceArchivesLoaded {
        mid: u64,
        sort: SpaceSort,
        page: SpaceArchivePage,
    },
    SpaceDynamicsLoaded {
        host_mid: u64,
        page: SpaceDynamicPage,
    },
    SpaceSeasonsSeriesLoaded {
        mid: u64,
        items: Vec<SpaceSeasonSeriesItem>,
    },
    SpaceFailed {
        mid: u64,
        message: String,
    },

    // --- Slice 4: Dynamic portal & feed ---
    DynamicPortalLoaded {
        items: Vec<DynamicUpPortalItem>,
    },
    DynamicFeedLoaded {
        filter: DynamicFeedFilter,
        append: bool,
        page: DynamicFeedPage,
    },
    DynamicFailed {
        message: String,
    },

    // --- Slice 4: Social write actions ---
    SocialLikeUpdated {
        aid: u64,
        like: bool,
    },
    SocialTripleCompleted {
        aid: u64,
        result: TripleResult,
    },
    SocialCoinCompleted {
        aid: u64,
        result: CoinResult,
    },
    SocialFavFoldersLoaded {
        up_mid: u64,
        rid_aid: Option<u64>,
        folders: Vec<FavFolderSummary>,
    },
    SocialFavFoldersUpdated {
        rid_aid: u64,
        prompt: bool,
    },
    SocialCommentPosted {
        oid: u64,
        comment: PostedComment,
    },
    SocialDanmakuPosted {
        aid: u64,
        cid: u64,
        dmid: u64,
    },
    SocialRelationUpdated {
        fid: u64,
        action: RelationAction,
    },
    SocialReportSubmitted,
    SocialFailed {
        message: String,
    },

    // --- Slice 4: Messages & DM ---
    UnreadCountsLoaded {
        counts: UnreadCounts,
    },
    MessageFeedLoaded {
        kind: MessageFeedKind,
        append: bool,
        page: MessageFeedPage,
    },
    DmSessionsLoaded {
        sessions: Vec<DmSessionSummary>,
    },
    DmMessagesLoaded {
        talker_id: u64,
        messages: Vec<DmMessage>,
    },
    DmSent {
        receiver_id: u64,
        msg_key: u64,
    },
    MessageFailed {
        message: String,
    },

    // --- Slice 5: Library ---
    HistoryLoaded {
        append: bool,
        page: HistoryPage,
    },
    HistoryItemDeleted {
        kid: String,
    },
    HistoryCleared,
    BangumiFollowLoaded {
        follow_status: BangumiFollowStatus,
        append: bool,
        page: BangumiFollowPage,
    },
    OgvSeasonLoaded {
        detail: OgvSeasonDetail,
    },
    FavMediaLoaded {
        media_id: u64,
        append: bool,
        page: FavMediaPage,
    },
    LibraryFailed {
        message: String,
    },

    // --- Slice 5: Live ---
    LiveRoomInfoLoaded {
        info: LiveRoomInfo,
    },
    LiveDanmuInfoLoaded {
        room_id: u64,
        info: LiveDanmuInfo,
    },
    LiveFailed {
        room_id: u64,
        message: String,
    },

    // --- Slice 6/7: BiliPai Auth ---
    OfficialQrAuthorized {
        result: OfficialQrAuthorizationResult,
    },
    PhoneRegionsLoaded {
        regions: Vec<PhoneRegion>,
    },
    AuthCaptchaRequired {
        challenge: CaptchaChallenge,
    },
    SmsCodeSent {
        cid: i64,
        tel: String,
    },
    SafeCenterRiskRequired {
        challenge: SafeCenterRiskChallenge,
    },
    SafeCenterInfoLoaded {
        info: SafeCenterInfo,
    },
    SafeCenterSmsSent,
    SafeCenterSmsVerified {
        verify_token: String,
    },
    TransferQrExported {
        encoded: String,
    },
    TransferQrImported {
        payload: TransferPayload,
    },
    AuthSessionRefreshNoop,

    // --- Slice 5: Offline cache manager ---
    OfflineCacheReady {
        root_dir: String,
        entries: Vec<OfflineEntry>,
        summary: OfflineStorageSummary,
    },
    OfflineEntriesLoaded {
        entries: Vec<OfflineEntry>,
        summary: OfflineStorageSummary,
    },
    OfflineEntryUpdated {
        entry: OfflineEntry,
    },
    OfflineEntryRemoved {
        bvid: String,
        cid: u64,
        existed: bool,
    },
    OfflineCacheFailed {
        message: String,
    },

    // --- Slice 6: BPX plugin host ---
    PluginHostReady {
        root_dir: String,
        plugins: Vec<InstalledPlugin>,
    },
    PluginsListed {
        plugins: Vec<InstalledPlugin>,
    },
    PluginInstalled {
        plugin: InstalledPlugin,
    },
    PluginEnabledChanged {
        id: String,
        enabled: bool,
    },
    PluginUninstalled {
        id: String,
    },
    PluginFeedFiltered {
        decisions: Vec<RuleDecision>,
    },
    PluginDanmakuFiltered {
        decisions: Vec<RuleDecision>,
    },
    PluginFailed {
        message: String,
    },
}

pub struct CoreBridge {
    cmd_tx: mpsc::UnboundedSender<CoreCommand>,
    pub event_rx: Receiver<CoreEvent>,
}

impl CoreBridge {
    pub fn spawn() -> Self {
        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<CoreCommand>();
        let (event_tx, event_rx): (Sender<CoreEvent>, Receiver<CoreEvent>) = unbounded();

        std::thread::Builder::new()
            .name("lan-bili-core".to_string())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        emit(
                            &event_tx,
                            CoreEvent::ChannelFailed {
                                channel: DiscoverChannel::Recommend,
                                message: format!("后台运行时启动失败: {err}"),
                            },
                        );
                        return;
                    }
                };

                rt.block_on(async move {
                    let discover = match DiscoverClient::new_guest() {
                        Ok(c) => Arc::new(c),
                        Err(err) => {
                            emit(
                                &event_tx,
                                CoreEvent::ChannelFailed {
                                    channel: DiscoverChannel::Recommend,
                                    message: format!("游客客户端初始化失败: {err}"),
                                },
                            );
                            return;
                        }
                    };

                    // In-memory session store until platform secure keystore is supplied.
                    let store = Arc::new(MemorySessionStore::new());
                    let sessions = SessionManager::new(store);
                    let api_http = BiliHttpClient::new(sessions.clone()).ok();
                    let search_client = api_http
                        .as_ref()
                        .map(|h| Arc::new(SearchClient::new(h.clone())));
                    let player_client = api_http
                        .as_ref()
                        .map(|h| Arc::new(PlayerClient::new(h.clone())));
                    let danmaku_client = api_http
                        .as_ref()
                        .map(|h| Arc::new(DanmakuClient::new(h.clone())));
                    let auth_service = api_http
                        .as_ref()
                        .map(|h| Arc::new(AuthService::new(h.clone())));

                    let space_client = SpaceClient::new().ok().map(Arc::new);
                    let dynamic_client = DynamicClient::new().ok().map(Arc::new);
                    let social_client = SocialClient::new().ok().map(Arc::new);
                    let message_client = MessageClient::new().ok().map(Arc::new);
                    let library_client = LibraryClient::new().ok().map(Arc::new);
                    let live_client = LiveClient::new().ok().map(Arc::new);
                    let offline_cache = Arc::new(Mutex::new(None::<OfflineCacheManager>));
                    let plugin_host = Arc::new(Mutex::new(None::<PluginHost>));

                    let cover_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_COVERS));

                    while let Some(cmd) = cmd_rx.recv().await {
                        match cmd {
                            // --- Slices 1-3 ---
                            CoreCommand::LoadChannel { channel, page } => {
                                let client = Arc::clone(&discover);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match client.fetch_channel(channel, page).await {
                                        Ok(cards) => {
                                            let has_more = channel != DiscoverChannel::Partition
                                                && !cards.is_empty();
                                            CoreEvent::ChannelLoaded {
                                                channel,
                                                page,
                                                cards,
                                                has_more,
                                            }
                                        }
                                        Err(err) => CoreEvent::ChannelFailed {
                                            channel,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::FetchCover { url } => {
                                let client = Arc::clone(&discover);
                                let sem = Arc::clone(&cover_sem);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let Ok(_permit) = sem.acquire_owned().await else {
                                        return;
                                    };
                                    let event = match client.fetch_cover(&url).await {
                                        Ok(image) => CoreEvent::CoverLoaded { url, image },
                                        Err(_) => CoreEvent::CoverFailed { url },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadTrending => {
                                let Some(search) = search_client.as_ref().map(Arc::clone) else {
                                    emit(&event_tx, CoreEvent::TrendingFailed);
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match search.fetch_trending().await {
                                        Ok(words) => CoreEvent::TrendingLoaded { words },
                                        Err(_) => CoreEvent::TrendingFailed,
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SearchVideos { keyword, page } => {
                                let Some(search) = search_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SearchFailed {
                                            keyword,
                                            message: "搜索服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match search.search_videos(&keyword, page).await {
                                        Ok(cards) => {
                                            CoreEvent::SearchResultsLoaded { keyword, cards }
                                        }
                                        Err(err) => CoreEvent::SearchFailed {
                                            keyword,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadVideoDetail { bvid } => {
                                let Some(player) = player_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::VideoDetailFailed {
                                            message: "播放器接口未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let dm_client = danmaku_client.as_ref().map(Arc::clone);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match player.fetch_video_detail(&bvid).await {
                                        Ok(detail) => {
                                            let cid = detail.cid;
                                            emit(&tx, CoreEvent::VideoDetailLoaded { detail });
                                            if cid > 0 {
                                                if let Some(dm) = dm_client {
                                                    if let Ok(items) =
                                                        dm.fetch_danmaku_list(cid).await
                                                    {
                                                        if !items.is_empty() {
                                                            emit(
                                                                &tx,
                                                                CoreEvent::DanmakuLoaded {
                                                                    cid,
                                                                    items,
                                                                },
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        Err(err) => {
                                            emit(
                                                &tx,
                                                CoreEvent::VideoDetailFailed {
                                                    message: err.to_string(),
                                                },
                                            );
                                        }
                                    }
                                });
                            }
                            CoreCommand::LoadComments { aid, sort, page } => {
                                let Some(player) = player_client.as_ref().map(Arc::clone) else {
                                    emit(&event_tx, CoreEvent::CommentsFailed { aid });
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match player.fetch_comments(aid, sort, page).await {
                                        Ok(items) => {
                                            CoreEvent::CommentsLoaded { aid, sort, items }
                                        }
                                        Err(_) => CoreEvent::CommentsFailed { aid },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadNestedReplies {
                                aid,
                                root_rpid,
                                page,
                            } => {
                                let Some(player) = player_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::NestedRepliesFailed { aid, root_rpid },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match player
                                        .fetch_nested_replies(aid, root_rpid, page)
                                        .await
                                    {
                                        Ok(items) => CoreEvent::NestedRepliesLoaded {
                                            aid,
                                            root_rpid,
                                            items,
                                        },
                                        Err(_) => {
                                            CoreEvent::NestedRepliesFailed { aid, root_rpid }
                                        }
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::RequestWebQr => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.request_web_qr().await {
                                        Ok(challenge) => CoreEvent::QrChallengeReady { challenge },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::PollWebQr { qrcode_key } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.poll_web_qr(&qrcode_key).await {
                                        Ok(state) => CoreEvent::QrPollUpdated { state },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ImportCookie { raw_header } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.import_cookie(&raw_header).await {
                                        Ok(session) => CoreEvent::AuthSessionConfirmed { session },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::Logout => {
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let _ = sessions.logout_active().await;
                                    emit(&tx, CoreEvent::LoggedOut);
                                });
                            }

                            // --- Search suggestions ---
                            CoreCommand::FetchSearchSuggest { term } => {
                                let Some(search) = search_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SearchSuggestFailed {
                                            term,
                                            message: "搜索服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match search.fetch_suggest(&term).await {
                                        Ok(suggestions) => CoreEvent::SearchSuggestLoaded {
                                            term,
                                            suggestions,
                                        },
                                        Err(err) => CoreEvent::SearchSuggestFailed {
                                            term,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- UP Space ---
                            CoreCommand::LoadSpaceAccountInfo { mid } => {
                                let Some(space) = space_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SpaceFailed {
                                            mid,
                                            message: "空间服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match space.fetch_account_info(mid).await {
                                        Ok(info) => CoreEvent::SpaceAccountInfoLoaded { mid, info },
                                        Err(err) => CoreEvent::SpaceFailed {
                                            mid,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadSpaceRelationStat { mid } => {
                                let Some(space) = space_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SpaceFailed {
                                            mid,
                                            message: "空间服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match space.fetch_relation_stat(mid).await {
                                        Ok(stat) => {
                                            CoreEvent::SpaceRelationStatLoaded { mid, stat }
                                        }
                                        Err(err) => CoreEvent::SpaceFailed {
                                            mid,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadSpaceArchives {
                                mid,
                                sort,
                                keyword,
                                pn,
                                ps,
                            } => {
                                let Some(space) = space_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SpaceFailed {
                                            mid,
                                            message: "空间服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match space
                                        .fetch_archives(mid, sort, keyword.as_deref(), pn, ps)
                                        .await
                                    {
                                        Ok(page) => {
                                            CoreEvent::SpaceArchivesLoaded { mid, sort, page }
                                        }
                                        Err(err) => CoreEvent::SpaceFailed {
                                            mid,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadSpaceDynamics { host_mid, offset } => {
                                let Some(space) = space_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SpaceFailed {
                                            mid: host_mid,
                                            message: "空间服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match space
                                        .fetch_dynamics(host_mid, offset.as_deref())
                                        .await
                                    {
                                        Ok(page) => {
                                            CoreEvent::SpaceDynamicsLoaded { host_mid, page }
                                        }
                                        Err(err) => CoreEvent::SpaceFailed {
                                            mid: host_mid,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadSpaceSeasonsSeries {
                                mid,
                                page_num,
                                page_size,
                            } => {
                                let Some(space) = space_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SpaceFailed {
                                            mid,
                                            message: "空间服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match space
                                        .fetch_seasons_series(mid, page_num, page_size)
                                        .await
                                    {
                                        Ok(items) => {
                                            CoreEvent::SpaceSeasonsSeriesLoaded { mid, items }
                                        }
                                        Err(err) => CoreEvent::SpaceFailed {
                                            mid,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- Dynamic portal & feed ---
                            CoreCommand::LoadDynamicPortal => {
                                let Some(dynamic) = dynamic_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::DynamicFailed {
                                            message: "动态服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = sessions.active_session().await;
                                    let event = match dynamic.fetch_portal(session.as_ref()).await {
                                        Ok(items) => CoreEvent::DynamicPortalLoaded { items },
                                        Err(err) => CoreEvent::DynamicFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadDynamicFeed {
                                filter,
                                offset,
                                host_mid,
                            } => {
                                let Some(dynamic) = dynamic_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::DynamicFailed {
                                            message: "动态服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let append = offset.as_deref().is_some_and(|s| !s.trim().is_empty());
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = sessions.active_session().await;
                                    let event = match dynamic
                                        .fetch_feed(
                                            session.as_ref(),
                                            filter,
                                            offset.as_deref(),
                                            host_mid,
                                        )
                                        .await
                                    {
                                        Ok(page) => CoreEvent::DynamicFeedLoaded {
                                            filter,
                                            append,
                                            page,
                                        },
                                        Err(err) => CoreEvent::DynamicFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- Social write actions ---
                            CoreCommand::SocialSetLike { aid, like } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match social.set_like(&session, aid, like).await {
                                        Ok(()) => CoreEvent::SocialLikeUpdated { aid, like },
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialTripleAction { aid } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match social.triple_action(&session, aid).await {
                                        Ok(result) => {
                                            CoreEvent::SocialTripleCompleted { aid, result }
                                        }
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialAddCoin {
                                aid,
                                multiply,
                                select_like,
                            } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match social
                                        .add_coin(&session, aid, multiply, select_like)
                                        .await
                                    {
                                        Ok(result) => {
                                            CoreEvent::SocialCoinCompleted { aid, result }
                                        }
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialListFavFolders { up_mid, rid_aid } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match social
                                        .list_fav_folders(&session, up_mid, rid_aid)
                                        .await
                                    {
                                        Ok(folders) => CoreEvent::SocialFavFoldersLoaded {
                                            up_mid,
                                            rid_aid,
                                            folders,
                                        },
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialUpdateFavFolders {
                                rid_aid,
                                add_media_ids,
                                del_media_ids,
                            } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match social
                                        .update_fav_folders(
                                            &session,
                                            rid_aid,
                                            &add_media_ids,
                                            &del_media_ids,
                                        )
                                        .await
                                    {
                                        Ok(prompt) => CoreEvent::SocialFavFoldersUpdated {
                                            rid_aid,
                                            prompt,
                                        },
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialPostComment { req } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let oid = req.oid;
                                    let event = match social.post_comment(&session, &req).await {
                                        Ok(comment) => {
                                            CoreEvent::SocialCommentPosted { oid, comment }
                                        }
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialPostDanmaku { req } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let aid = req.aid;
                                    let cid = req.cid;
                                    let event = match social.post_danmaku(&session, &req).await {
                                        Ok(dmid) => {
                                            CoreEvent::SocialDanmakuPosted { aid, cid, dmid }
                                        }
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialModifyRelation { fid, action } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match social
                                        .modify_relation(&session, fid, action)
                                        .await
                                    {
                                        Ok(()) => CoreEvent::SocialRelationUpdated { fid, action },
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SocialReportContent { req } => {
                                let Some(social) = social_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::SocialFailed {
                                            message: "互动服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::SocialFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match social.report_content(&session, &req).await {
                                        Ok(()) => CoreEvent::SocialReportSubmitted,
                                        Err(err) => CoreEvent::SocialFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- Messages & DM ---
                            CoreCommand::LoadUnreadCounts => {
                                let Some(messages) = message_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::MessageFailed {
                                            message: "消息服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::MessageFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match messages.fetch_unread(&session).await {
                                        Ok(counts) => CoreEvent::UnreadCountsLoaded { counts },
                                        Err(err) => CoreEvent::MessageFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadMessageFeed {
                                kind,
                                cursor_id,
                                cursor_time,
                            } => {
                                let Some(messages) = message_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::MessageFailed {
                                            message: "消息服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let append = cursor_id.is_some() || cursor_time.is_some();
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::MessageFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match messages
                                        .fetch_feed(&session, kind, cursor_id, cursor_time)
                                        .await
                                    {
                                        Ok(page) => {
                                            CoreEvent::MessageFeedLoaded { kind, append, page }
                                        }
                                        Err(err) => CoreEvent::MessageFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadDmSessions { size } => {
                                let Some(messages) = message_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::MessageFailed {
                                            message: "消息服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::MessageFailed { message });
                                            return;
                                        }
                                    };
                                    let event =
                                        match messages.fetch_dm_sessions(&session, size).await {
                                            Ok(sessions) => {
                                                CoreEvent::DmSessionsLoaded { sessions }
                                            }
                                            Err(err) => CoreEvent::MessageFailed {
                                                message: err.to_string(),
                                            },
                                        };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadDmMessages { talker_id, size } => {
                                let Some(messages) = message_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::MessageFailed {
                                            message: "消息服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::MessageFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match messages
                                        .fetch_dm_messages(&session, talker_id, size)
                                        .await
                                    {
                                        Ok(messages) => CoreEvent::DmMessagesLoaded {
                                            talker_id,
                                            messages,
                                        },
                                        Err(err) => CoreEvent::MessageFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SendDmText {
                                receiver_id,
                                sender_mid,
                                content,
                                dev_id,
                            } => {
                                let Some(messages) = message_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::MessageFailed {
                                            message: "消息服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::MessageFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match messages
                                        .send_dm_text(
                                            &session,
                                            receiver_id,
                                            sender_mid,
                                            &content,
                                            &dev_id,
                                        )
                                        .await
                                    {
                                        Ok(msg_key) => CoreEvent::DmSent {
                                            receiver_id,
                                            msg_key,
                                        },
                                        Err(err) => CoreEvent::MessageFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- Library ---
                            CoreCommand::LoadHistory { max, view_at, ps } => {
                                let Some(library) = library_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LibraryFailed {
                                            message: "媒体库服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let append = max > 0 || view_at > 0;
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::LibraryFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match library
                                        .fetch_history(&session, max, view_at, ps)
                                        .await
                                    {
                                        Ok(page) => CoreEvent::HistoryLoaded { append, page },
                                        Err(err) => CoreEvent::LibraryFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::DeleteHistoryItem { kid } => {
                                let Some(library) = library_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LibraryFailed {
                                            message: "媒体库服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::LibraryFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match library
                                        .delete_history_item(&session, &kid)
                                        .await
                                    {
                                        Ok(()) => CoreEvent::HistoryItemDeleted { kid },
                                        Err(err) => CoreEvent::LibraryFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ClearHistory => {
                                let Some(library) = library_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LibraryFailed {
                                            message: "媒体库服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::LibraryFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match library.clear_history(&session).await {
                                        Ok(()) => CoreEvent::HistoryCleared,
                                        Err(err) => CoreEvent::LibraryFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadBangumiFollow {
                                vmid,
                                follow_status,
                                pn,
                                ps,
                            } => {
                                let Some(library) = library_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LibraryFailed {
                                            message: "媒体库服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let append = pn > 1;
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::LibraryFailed { message });
                                            return;
                                        }
                                    };
                                    let event = match library
                                        .fetch_bangumi_follow(&session, vmid, follow_status, pn, ps)
                                        .await
                                    {
                                        Ok(page) => CoreEvent::BangumiFollowLoaded {
                                            follow_status,
                                            append,
                                            page,
                                        },
                                        Err(err) => CoreEvent::LibraryFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadOgvSeason { season_id } => {
                                let Some(library) = library_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LibraryFailed {
                                            message: "媒体库服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = sessions.active_session().await;
                                    let event = match library
                                        .fetch_ogv_season(session.as_ref(), season_id)
                                        .await
                                    {
                                        Ok(detail) => CoreEvent::OgvSeasonLoaded { detail },
                                        Err(err) => CoreEvent::LibraryFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadFavMedia { media_id, pn, ps } => {
                                let Some(library) = library_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LibraryFailed {
                                            message: "媒体库服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let append = pn > 1;
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = sessions.active_session().await;
                                    let event = match library
                                        .fetch_fav_media(session.as_ref(), media_id, pn, ps)
                                        .await
                                    {
                                        Ok(page) => CoreEvent::FavMediaLoaded {
                                            media_id,
                                            append,
                                            page,
                                        },
                                        Err(err) => CoreEvent::LibraryFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- Live ---
                            CoreCommand::LoadLiveRoomInfo { room_id } => {
                                let Some(live) = live_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LiveFailed {
                                            room_id,
                                            message: "直播服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = sessions.active_session().await;
                                    let event = match live
                                        .fetch_room_info(session.as_ref(), room_id)
                                        .await
                                    {
                                        Ok(info) => CoreEvent::LiveRoomInfoLoaded { info },
                                        Err(err) => CoreEvent::LiveFailed {
                                            room_id,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoadLiveDanmuInfo { room_id } => {
                                let Some(live) = live_client.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::LiveFailed {
                                            room_id,
                                            message: "直播服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = sessions.active_session().await;
                                    let event = match live
                                        .fetch_danmu_info(session.as_ref(), room_id)
                                        .await
                                    {
                                        Ok(info) => {
                                            CoreEvent::LiveDanmuInfoLoaded { room_id, info }
                                        }
                                        Err(err) => CoreEvent::LiveFailed {
                                            room_id,
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- BiliPai Auth (all login methods) ---
                            CoreCommand::RequestAndroidHdQr => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.request_android_hd_qr().await {
                                        Ok(challenge) => CoreEvent::QrChallengeReady { challenge },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::PollAndroidHdQr { auth_code } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.poll_android_hd_qr(&auth_code).await {
                                        Ok(state) => CoreEvent::QrPollUpdated { state },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::RequestTvQr => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.request_tv_qr().await {
                                        Ok(challenge) => CoreEvent::QrChallengeReady { challenge },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::PollTvQr { auth_code } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.poll_tv_qr(&auth_code).await {
                                        Ok(state) => CoreEvent::QrPollUpdated { state },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::AuthorizeOfficialQr { qr_url } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.authorize_official_qr(&qr_url).await {
                                        Ok(result) => CoreEvent::OfficialQrAuthorized { result },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::FetchPhoneRegions => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.fetch_phone_regions().await {
                                        Ok(regions) => CoreEvent::PhoneRegionsLoaded { regions },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::RequestCaptchaChallenge => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.request_captcha_challenge().await {
                                        Ok(challenge) => {
                                            CoreEvent::AuthCaptchaRequired { challenge }
                                        }
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SendSmsCode { cid, tel, captcha } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.send_sms_code(cid, &tel, &captcha).await
                                    {
                                        Ok(()) => CoreEvent::SmsCodeSent { cid, tel },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoginWithSms { cid, tel, code } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.login_with_sms(cid, &tel, &code).await {
                                        Ok(SmsLoginOutcome::Success(session)) => {
                                            CoreEvent::AuthSessionConfirmed { session }
                                        }
                                        Ok(SmsLoginOutcome::NeedCaptcha(challenge)) => {
                                            CoreEvent::AuthCaptchaRequired { challenge }
                                        }
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::LoginWithPassword { username, password } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth
                                        .login_with_password(&username, &password)
                                        .await
                                    {
                                        Ok(PasswordLoginOutcome::Success(session)) => {
                                            CoreEvent::AuthSessionConfirmed { session }
                                        }
                                        Ok(PasswordLoginOutcome::NeedCaptcha(challenge)) => {
                                            CoreEvent::AuthCaptchaRequired { challenge }
                                        }
                                        Ok(PasswordLoginOutcome::NeedSafeCenterRisk(challenge)) => {
                                            CoreEvent::SafeCenterRiskRequired { challenge }
                                        }
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::FetchSafeCenterInfo { challenge } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.fetch_safecenter_info(&challenge).await {
                                        Ok(info) => CoreEvent::SafeCenterInfoLoaded { info },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SendSafeCenterSms { challenge } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.send_safecenter_sms(&challenge).await {
                                        Ok(()) => CoreEvent::SafeCenterSmsSent,
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::VerifySafeCenterSms { challenge, code } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth
                                        .verify_safecenter_sms(&challenge, &code)
                                        .await
                                    {
                                        Ok(verify_token) => {
                                            CoreEvent::SafeCenterSmsVerified { verify_token }
                                        }
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ExchangeSafeCenterToken { verify_token } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth
                                        .exchange_safecenter_token(&verify_token)
                                        .await
                                    {
                                        Ok(session) => CoreEvent::AuthSessionConfirmed { session },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ExportTransferQr { pin, ttl_ms } => {
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let session = match require_active_session(&sessions).await {
                                        Ok(s) => s,
                                        Err(message) => {
                                            emit(&tx, CoreEvent::AuthFailed { message });
                                            return;
                                        }
                                    };
                                    let payload =
                                        TransferPayload::new(&session, now_unix_ms(), ttl_ms);
                                    let event = match export_transfer_qr_payload(&payload, &pin) {
                                        Ok(encoded) => CoreEvent::TransferQrExported { encoded },
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ImportTransferQr { encoded, pin } => {
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let payload = match import_transfer_qr_payload(
                                        &encoded,
                                        &pin,
                                        now_unix_ms(),
                                    ) {
                                        Ok(p) => p,
                                        Err(err) => {
                                            emit(
                                                &tx,
                                                CoreEvent::AuthFailed {
                                                    message: err.to_string(),
                                                },
                                            );
                                            return;
                                        }
                                    };
                                    let session = payload.session.to_session();
                                    let cookies = session.seed_cookie_map();
                                    if let Err(err) =
                                        sessions.upsert_and_activate(session.clone(), cookies).await
                                    {
                                        emit(
                                            &tx,
                                            CoreEvent::AuthFailed {
                                                message: err.to_string(),
                                            },
                                        );
                                        return;
                                    }
                                    emit(&tx, CoreEvent::TransferQrImported { payload });
                                    emit(&tx, CoreEvent::AuthSessionConfirmed { session });
                                });
                            }
                            CoreCommand::RefreshTvToken => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.refresh_tv_token().await {
                                        Ok(Some(session)) => {
                                            CoreEvent::AuthSessionConfirmed { session }
                                        }
                                        Ok(None) => CoreEvent::AuthSessionRefreshNoop,
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SyncCurrentSession => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    emit(
                                        &event_tx,
                                        CoreEvent::AuthFailed {
                                            message: "认证服务未就绪".to_string(),
                                        },
                                    );
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match auth.sync_current_account_session().await {
                                        Ok(Some(session)) => {
                                            CoreEvent::AuthSessionConfirmed { session }
                                        }
                                        Ok(None) => CoreEvent::AuthSessionRefreshNoop,
                                        Err(err) => CoreEvent::AuthFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- Offline cache manager ---
                            CoreCommand::OpenOfflineCache { root_dir } => {
                                let cache = Arc::clone(&offline_cache);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = cache.lock_owned().await;
                                    let dir_for_open = root_dir.clone();
                                    let res = tokio::task::spawn_blocking(move || {
                                        let mgr = OfflineCacheManager::open(dir_for_open)?;
                                        let entries = mgr.list_entries();
                                        let summary = mgr.storage_summary();
                                        Ok::<_, bili_core::BiliError>((mgr, entries, summary))
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok((mgr, entries, summary))) => {
                                            *guard = Some(mgr);
                                            CoreEvent::OfflineCacheReady {
                                                root_dir,
                                                entries,
                                                summary,
                                            }
                                        }
                                        Ok(Err(err)) => CoreEvent::OfflineCacheFailed {
                                            message: err.to_string(),
                                        },
                                        Err(err) => CoreEvent::OfflineCacheFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ListOfflineEntries => {
                                let cache = Arc::clone(&offline_cache);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let guard = cache.lock().await;
                                    let event = match guard.as_ref() {
                                        Some(mgr) => CoreEvent::OfflineEntriesLoaded {
                                            entries: mgr.list_entries(),
                                            summary: mgr.storage_summary(),
                                        },
                                        None => CoreEvent::OfflineCacheFailed {
                                            message: "离线缓存尚未初始化".to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::EnqueueOfflineCache {
                                bvid,
                                cid,
                                title,
                                up_name,
                                quality_label,
                                total_bytes,
                            } => {
                                let cache = Arc::clone(&offline_cache);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = cache.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(mgr) = guard.as_mut() else {
                                            return Err("离线缓存尚未初始化".to_string());
                                        };
                                        mgr.enqueue(
                                            bvid,
                                            cid,
                                            title,
                                            up_name,
                                            quality_label,
                                            total_bytes,
                                        )
                                        .map_err(|err| err.to_string())
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok(entry)) => CoreEvent::OfflineEntryUpdated { entry },
                                        Ok(Err(message)) => {
                                            CoreEvent::OfflineCacheFailed { message }
                                        }
                                        Err(err) => CoreEvent::OfflineCacheFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::PauseOfflineCache { bvid, cid } => {
                                let cache = Arc::clone(&offline_cache);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = cache.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(mgr) = guard.as_mut() else {
                                            return Err("离线缓存尚未初始化".to_string());
                                        };
                                        mgr.pause(&bvid, cid).map_err(|err| err.to_string())?;
                                        mgr.get(&bvid, cid)
                                            .cloned()
                                            .ok_or_else(|| "离线任务不存在".to_string())
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok(entry)) => CoreEvent::OfflineEntryUpdated { entry },
                                        Ok(Err(message)) => {
                                            CoreEvent::OfflineCacheFailed { message }
                                        }
                                        Err(err) => CoreEvent::OfflineCacheFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ResumeOfflineCache { bvid, cid } => {
                                let cache = Arc::clone(&offline_cache);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = cache.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(mgr) = guard.as_mut() else {
                                            return Err("离线缓存尚未初始化".to_string());
                                        };
                                        mgr.resume(&bvid, cid).map_err(|err| err.to_string())?;
                                        mgr.get(&bvid, cid)
                                            .cloned()
                                            .ok_or_else(|| "离线任务不存在".to_string())
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok(entry)) => CoreEvent::OfflineEntryUpdated { entry },
                                        Ok(Err(message)) => {
                                            CoreEvent::OfflineCacheFailed { message }
                                        }
                                        Err(err) => CoreEvent::OfflineCacheFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::RemoveOfflineCache { bvid, cid } => {
                                let cache = Arc::clone(&offline_cache);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = cache.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(mgr) = guard.as_mut() else {
                                            return Err("离线缓存尚未初始化".to_string());
                                        };
                                        let existed = mgr
                                            .cancel_and_delete(&bvid, cid)
                                            .map_err(|err| err.to_string())?;
                                        Ok((bvid, cid, existed))
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok((bvid, cid, existed))) => {
                                            CoreEvent::OfflineEntryRemoved { bvid, cid, existed }
                                        }
                                        Ok(Err(message)) => {
                                            CoreEvent::OfflineCacheFailed { message }
                                        }
                                        Err(err) => CoreEvent::OfflineCacheFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }

                            // --- BPX plugin host ---
                            CoreCommand::OpenPluginHost { root_dir } => {
                                let host_slot = Arc::clone(&plugin_host);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = host_slot.lock_owned().await;
                                    let dir_for_open = root_dir.clone();
                                    let res = tokio::task::spawn_blocking(move || {
                                        let host = PluginHost::open(dir_for_open)
                                            .map_err(|err| err.to_string())?;
                                        let plugins = host
                                            .list_installed()
                                            .map_err(|err| err.to_string())?;
                                        Ok::<_, String>((host, plugins))
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok((host, plugins))) => {
                                            *guard = Some(host);
                                            CoreEvent::PluginHostReady { root_dir, plugins }
                                        }
                                        Ok(Err(message)) => CoreEvent::PluginFailed { message },
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::ListInstalledPlugins => {
                                let host_slot = Arc::clone(&plugin_host);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let guard = host_slot.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(host) = guard.as_ref() else {
                                            return Err("插件宿主尚未初始化".to_string());
                                        };
                                        host.list_installed().map_err(|err| err.to_string())
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok(plugins)) => CoreEvent::PluginsListed { plugins },
                                        Ok(Err(message)) => CoreEvent::PluginFailed { message },
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::SetPluginEnabled { id, enabled } => {
                                let host_slot = Arc::clone(&plugin_host);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = host_slot.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(host) = guard.as_mut() else {
                                            return Err("插件宿主尚未初始化".to_string());
                                        };
                                        host.set_enabled(&id, enabled)
                                            .map_err(|err| err.to_string())?;
                                        Ok((id, enabled))
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok((id, enabled))) => {
                                            CoreEvent::PluginEnabledChanged { id, enabled }
                                        }
                                        Ok(Err(message)) => CoreEvent::PluginFailed { message },
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::InstallPluginJson { raw_json, trust } => {
                                let host_slot = Arc::clone(&plugin_host);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = host_slot.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(host) = guard.as_mut() else {
                                            return Err("插件宿主尚未初始化".to_string());
                                        };
                                        host.install_bpx_json(&raw_json, trust)
                                            .map_err(|err| err.to_string())
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok(plugin)) => CoreEvent::PluginInstalled { plugin },
                                        Ok(Err(message)) => CoreEvent::PluginFailed { message },
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::UninstallPlugin { id } => {
                                let host_slot = Arc::clone(&plugin_host);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = host_slot.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(host) = guard.as_mut() else {
                                            return Err("插件宿主尚未初始化".to_string());
                                        };
                                        host.uninstall(&id).map_err(|err| err.to_string())?;
                                        Ok(id)
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok(id)) => CoreEvent::PluginUninstalled { id },
                                        Ok(Err(message)) => CoreEvent::PluginFailed { message },
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::InstallBuiltinSamplePlugins => {
                                let host_slot = Arc::clone(&plugin_host);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let mut guard = host_slot.lock_owned().await;
                                    let res = tokio::task::spawn_blocking(move || {
                                        let Some(host) = guard.as_mut() else {
                                            return Err("插件宿主尚未初始化".to_string());
                                        };
                                        host.manager_mut()
                                            .install_builtin_samples()
                                            .map_err(|err| err.to_string())
                                    })
                                    .await;
                                    let event = match res {
                                        Ok(Ok(plugins)) => CoreEvent::PluginsListed { plugins },
                                        Ok(Err(message)) => CoreEvent::PluginFailed { message },
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::FilterFeedWithPluginRules {
                                raw_rule_pack_json,
                                cards,
                            } => {
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match BpxRulePack::from_json(&raw_rule_pack_json) {
                                        Ok(pack) => {
                                            let empty_tags: [String; 0] = [];
                                            let contexts: Vec<FeedItemContext<'_>> = cards
                                                .iter()
                                                .map(|card| FeedItemContext {
                                                    bvid: &card.bvid,
                                                    title: &card.title,
                                                    up_name: &card.up_name,
                                                    up_mid: card.up_mid,
                                                    tags: &empty_tags,
                                                    duration_sec: card.duration_secs,
                                                    view_count: card.view_count,
                                                })
                                                .collect();
                                            let decisions = pack.filter_feed_items(&contexts);
                                            CoreEvent::PluginFeedFiltered { decisions }
                                        }
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                            CoreCommand::FilterDanmakuWithPluginRules {
                                raw_rule_pack_json,
                                items,
                            } => {
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let event = match BpxRulePack::from_json(&raw_rule_pack_json) {
                                        Ok(pack) => {
                                            let contexts: Vec<DanmakuContext<'_>> = items
                                                .iter()
                                                .map(|item| DanmakuContext {
                                                    text: &item.text,
                                                    user_mid: 0,
                                                })
                                                .collect();
                                            let decisions = pack.filter_danmaku(&contexts);
                                            CoreEvent::PluginDanmakuFiltered { decisions }
                                        }
                                        Err(err) => CoreEvent::PluginFailed {
                                            message: err.to_string(),
                                        },
                                    };
                                    emit(&tx, event);
                                });
                            }
                        }
                    }
                });
            })
            .expect("failed to spawn lan-bili-core thread");

        Self { cmd_tx, event_rx }
    }

    pub fn send(&self, cmd: CoreCommand) {
        let _ = self.cmd_tx.send(cmd);
    }
}
