pub mod backend;
pub mod native_bridge;
pub mod proxy;
pub mod session;

pub use backend::{
    NativeBridgeCapabilities, PlatformOs, PlaybackBackend, PlaybackClock, PlaybackError,
    PlaybackSource, PlaybackState,
};
pub use native_bridge::{
    create_platform_backend, select_best_audio_stream, select_best_video_stream,
    AndroidNdkBridgeBackend, AvSyncPolicy, BridgeDiagnostics, IosAvPlayerBridgeBackend,
    NativeDecodeConfig, PreviewClockBackend, VideoCodecPreference, ZeroCopySurfaceHandle,
};
pub use proxy::{
    generate_ios_fmp4_hls_master, generate_ios_fmp4_hls_media, HlsAudioRendition, HlsVariant,
    LoopbackProxy, DEFAULT_RING_CAPACITY_BYTES,
};
pub use session::{
    PlaybackSessionDiagnostics, PlaybackSessionHandle, PlaybackSessionOrchestrator,
    PlaybackSessionOptions,
};
