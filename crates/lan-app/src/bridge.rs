// Dedicated Tokio <-> Makepad async bridge using crossbeam_channel + SignalToUI.
// UI thread never blocks on network I/O or image decoding.
// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use bili_core::api::discover::{CoverImageData, DiscoverChannel, DiscoverClient, FeedCard};
use crossbeam_channel::{unbounded, Receiver, Sender};
use makepad_widgets::SignalToUI;
use tokio::sync::{mpsc, Semaphore};

const MAX_CONCURRENT_COVERS: usize = 6;

#[derive(Debug)]
pub enum CoreCommand {
    LoadChannel {
        channel: DiscoverChannel,
        page: u32,
        #[allow(dead_code)]
        force_refresh: bool,
    },
    FetchCover {
        url: String,
    },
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
                    let client = match DiscoverClient::new_guest() {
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
                    let cover_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_COVERS));

                    while let Some(cmd) = cmd_rx.recv().await {
                        match cmd {
                            CoreCommand::LoadChannel {
                                channel,
                                page,
                                force_refresh: _,
                            } => {
                                let client = Arc::clone(&client);
                                let tx = event_tx.clone();
                                tokio::spawn(async move {
                                    match client.fetch_channel(channel, page).await {
                                        Ok(cards) => {
                                            // ranking/v2 (Partition) returns a single snapshot list.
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
                                let client = Arc::clone(&client);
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
