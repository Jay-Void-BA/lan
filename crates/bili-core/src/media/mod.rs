pub mod audio_queue;
pub mod backend;
pub mod native_bridge;
pub mod offline_cache;
pub mod proxy;
pub mod session;
pub mod slice9_runtime;

pub use audio_queue::{
    AudioInterruptionReason, AudioQueueController, AudioTickOutcome, AudioTrack, SleepTimer,
    SoftSuspendState, SOFT_SUSPEND_WINDOW_MS,
};
pub use backend::{
    NativeBridgeCapabilities, PlatformOs, PlaybackBackend, PlaybackClock, PlaybackError,
    PlaybackSource, PlaybackState,
};
pub use native_bridge::{
    create_platform_backend, select_best_audio_stream, select_best_video_stream,
    AndroidNdkBridgeBackend, AvSyncPolicy, BridgeDiagnostics, IosAvPlayerBridgeBackend,
    NativeDecodeConfig, PreviewClockBackend, VideoCodecPreference, ZeroCopySurfaceHandle,
};
pub use offline_cache::{
    OfflineCacheManager, OfflineEntry, OfflineMediaPaths, OfflineStorageSummary, OfflineTaskState,
};
pub use proxy::{
    generate_ios_fmp4_hls_master, generate_ios_fmp4_hls_media, HlsAudioRendition, HlsVariant,
    LoopbackProxy, DEFAULT_RING_CAPACITY_BYTES,
};
pub use session::{
    PlaybackSessionDiagnostics, PlaybackSessionHandle, PlaybackSessionOrchestrator,
    PlaybackSessionOptions,
};
pub use slice9_runtime::{
    compute_reconnect_backoff_ms, describe_native_surface_plan, resolve_player_layout,
    route_scanned_qr, LiveWsAction, LiveWsConnState, LiveWsRunner, NativeSurfacePlan,
    PipController, PipState, PlayerLayoutSpec, QrRouteTarget, QrScanSource,
    LANDSCAPE_RIGHT_DRAWER_DP, LIVE_HEARTBEAT_INTERVAL_MS, LIVE_RECONNECT_MAX_MS,
};
