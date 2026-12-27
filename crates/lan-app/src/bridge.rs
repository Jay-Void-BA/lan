// Dedicated Tokio <-> Makepad async bridge using crossbeam_channel + SignalToUI.
// Wires real Slice 1 + Slice 2 + Slice 3 backend clients: Discover, Search, Player, Auth.
// UI thread never blocks on network I/O or image decoding.
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use bili_core::api::danmaku::{DanmakuClient, ParsedDanmaku};
use bili_core::api::discover::{CoverImageData, DiscoverChannel, DiscoverClient, FeedCard};
use bili_core::api::player::{CommentItem, CommentSortMode, PlayerClient, VideoDetail};
use bili_core::api::search::{HotSearchWord, SearchClient};
use bili_core::auth::{AuthService, QrCodeChallenge, QrPollState};
use bili_core::http::BiliHttpClient;
use bili_core::session::{AccountCookieSession, MemorySessionStore, SessionManager};
use crossbeam_channel::{unbounded, Receiver, Sender};
use makepad_widgets::SignalToUI;
use tokio::sync::{mpsc, Semaphore};

const MAX_CONCURRENT_COVERS: usize = 6;

#[derive(Debug)]
pub enum CoreCommand {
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
}

#[derive(Debug)]
pub enum CoreEvent {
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
                        let _ = event_tx.send(CoreEvent::ChannelFailed {
                            channel: DiscoverChannel::Recommend,
                            message: format!("后台运行时启动失败: {err}"),
                        });
                        SignalToUI::set_ui_signal();
                        return;
                    }
                };

                rt.block_on(async move {
                    let discover = match DiscoverClient::new_guest() {
                        Ok(c) => Arc::new(c),
                        Err(err) => {
                            let _ = event_tx.send(CoreEvent::ChannelFailed {
                                channel: DiscoverChannel::Recommend,
                                message: format!("游客客户端初始化失败: {err}"),
                            });
                            SignalToUI::set_ui_signal();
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

                    let cover_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_COVERS));

                    while let Some(cmd) = cmd_rx.recv().await {
                        match cmd {
                            CoreCommand::LoadChannel { channel, page } => {
                                let client = Arc::clone(&discover);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match client.fetch_channel(channel, page).await {
                                        Ok(cards) => {
                                            let has_more = channel != DiscoverChannel::Partition
                                                && !cards.is_empty();
                                            let _ = tx.send(CoreEvent::ChannelLoaded {
                                                channel,
                                                page,
                                                cards,
                                                has_more,
                                            });
                                        }
                                        Err(err) => {
                                            let _ = tx.send(CoreEvent::ChannelFailed {
                                                channel,
                                                message: err.to_string(),
                                            });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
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
                                    match client.fetch_cover(&url).await {
                                        Ok(image) => {
                                            let _ = tx.send(CoreEvent::CoverLoaded { url, image });
                                        }
                                        Err(_) => {
                                            let _ = tx.send(CoreEvent::CoverFailed { url });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::LoadTrending => {
                                let Some(search) = search_client.as_ref().map(Arc::clone) else {
                                    let _ = event_tx.send(CoreEvent::TrendingFailed);
                                    SignalToUI::set_ui_signal();
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match search.fetch_trending().await {
                                        Ok(words) => {
                                            let _ = tx.send(CoreEvent::TrendingLoaded { words });
                                        }
                                        Err(_) => {
                                            let _ = tx.send(CoreEvent::TrendingFailed);
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::SearchVideos { keyword, page } => {
                                let Some(search) = search_client.as_ref().map(Arc::clone) else {
                                    let _ = event_tx.send(CoreEvent::SearchFailed {
                                        keyword,
                                        message: "搜索服务未就绪".to_string(),
                                    });
                                    SignalToUI::set_ui_signal();
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match search.search_videos(&keyword, page).await {
                                        Ok(cards) => {
                                            let _ = tx.send(CoreEvent::SearchResultsLoaded {
                                                keyword,
                                                cards,
                                            });
                                        }
                                        Err(err) => {
                                            let _ = tx.send(CoreEvent::SearchFailed {
                                                keyword,
                                                message: err.to_string(),
                                            });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::LoadVideoDetail { bvid } => {
                                let Some(player) = player_client.as_ref().map(Arc::clone) else {
                                    let _ = event_tx.send(CoreEvent::VideoDetailFailed {
                                        message: "播放器接口未就绪".to_string(),
                                    });
                                    SignalToUI::set_ui_signal();
                                    continue;
                                };
                                let dm_client = danmaku_client.as_ref().map(Arc::clone);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match player.fetch_video_detail(&bvid).await {
                                        Ok(detail) => {
                                            let cid = detail.cid;
                                            let _ =
                                                tx.send(CoreEvent::VideoDetailLoaded { detail });
                                            SignalToUI::set_ui_signal();
                                            if cid > 0 {
                                                if let Some(dm) = dm_client {
                                                    if let Ok(items) =
                                                        dm.fetch_danmaku_list(cid).await
                                                    {
                                                        if !items.is_empty() {
                                                            let _ = tx.send(
                                                                CoreEvent::DanmakuLoaded {
                                                                    cid,
                                                                    items,
                                                                },
                                                            );
                                                            SignalToUI::set_ui_signal();
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        Err(err) => {
                                            let _ = tx.send(CoreEvent::VideoDetailFailed {
                                                message: err.to_string(),
                                            });
                                            SignalToUI::set_ui_signal();
                                        }
                                    }
                                });
                            }
                            CoreCommand::LoadComments { aid, sort, page } => {
                                let Some(player) = player_client.as_ref().map(Arc::clone) else {
                                    let _ = event_tx.send(CoreEvent::CommentsFailed { aid });
                                    SignalToUI::set_ui_signal();
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match player.fetch_comments(aid, sort, page).await {
                                        Ok(items) => {
                                            let _ = tx.send(CoreEvent::CommentsLoaded {
                                                aid,
                                                sort,
                                                items,
                                            });
                                        }
                                        Err(_) => {
                                            let _ = tx.send(CoreEvent::CommentsFailed { aid });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::LoadNestedReplies {
                                aid,
                                root_rpid,
                                page,
                            } => {
                                let Some(player) = player_client.as_ref().map(Arc::clone) else {
                                    let _ = event_tx.send(CoreEvent::NestedRepliesFailed {
                                        aid,
                                        root_rpid,
                                    });
                                    SignalToUI::set_ui_signal();
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match player.fetch_nested_replies(aid, root_rpid, page).await {
                                        Ok(items) => {
                                            let _ = tx.send(CoreEvent::NestedRepliesLoaded {
                                                aid,
                                                root_rpid,
                                                items,
                                            });
                                        }
                                        Err(_) => {
                                            let _ = tx.send(CoreEvent::NestedRepliesFailed {
                                                aid,
                                                root_rpid,
                                            });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::RequestWebQr => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    let _ = event_tx.send(CoreEvent::AuthFailed {
                                        message: "认证服务未就绪".to_string(),
                                    });
                                    SignalToUI::set_ui_signal();
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match auth.request_web_qr().await {
                                        Ok(challenge) => {
                                            let _ =
                                                tx.send(CoreEvent::QrChallengeReady { challenge });
                                        }
                                        Err(err) => {
                                            let _ = tx.send(CoreEvent::AuthFailed {
                                                message: err.to_string(),
                                            });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::PollWebQr { qrcode_key } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match auth.poll_web_qr(&qrcode_key).await {
                                        Ok(state) => {
                                            let _ = tx.send(CoreEvent::QrPollUpdated { state });
                                        }
                                        Err(err) => {
                                            let _ = tx.send(CoreEvent::AuthFailed {
                                                message: err.to_string(),
                                            });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::ImportCookie { raw_header } => {
                                let Some(auth) = auth_service.as_ref().map(Arc::clone) else {
                                    let _ = event_tx.send(CoreEvent::AuthFailed {
                                        message: "认证服务未就绪".to_string(),
                                    });
                                    SignalToUI::set_ui_signal();
                                    continue;
                                };
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match auth.import_cookie(&raw_header).await {
                                        Ok(session) => {
                                            let _ = tx
                                                .send(CoreEvent::AuthSessionConfirmed { session });
                                        }
                                        Err(err) => {
                                            let _ = tx.send(CoreEvent::AuthFailed {
                                                message: err.to_string(),
                                            });
                                        }
                                    }
                                    SignalToUI::set_ui_signal();
                                });
                            }
                            CoreCommand::Logout => {
                                let sessions = sessions.clone();
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    let _ = sessions.logout_active().await;
                                    let _ = tx.send(CoreEvent::LoggedOut);
                                    SignalToUI::set_ui_signal();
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
