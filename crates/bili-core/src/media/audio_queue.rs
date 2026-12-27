// Deterministic background audio queue, sleep timer, and 3-second Bluetooth soft-suspend state machine.
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};

/// Default soft-suspend grace window (3 seconds) after audio route disconnection.
pub const SOFT_SUSPEND_WINDOW_MS: u64 = 3_000;

/// Track metadata managed by `AudioQueueController`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioTrack {
    pub bvid: String,
    pub cid: u64,
    pub title: String,
    pub artist: String,
    pub cover_url: String,
    pub duration_secs: u64,
    pub is_live: bool,
    pub room_id: Option<u64>,
}

/// Sleep timer policy for background audio playback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SleepTimer {
    #[default]
    Off,
    AfterCurrentTrack,
    UntilEpochMs(u64),
}

/// Reason why the active audio output route was interrupted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioInterruptionReason {
    BluetoothDisconnected,
    HeadphonesUnplugged,
    TransientAudioFocusLoss,
}

/// State of the 3-second soft-suspend countdown window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoftSuspendState {
    #[default]
    Active,
    Suspended {
        started_at_ms: u64,
        deadline_ms: u64,
        reason: AudioInterruptionReason,
    },
    PausedByTimeout,
}

impl SoftSuspendState {
    /// Returns remaining soft-suspend milliseconds at `now_ms`, smoothly clamped to `0`.
    pub fn remaining_ms(self, now_ms: u64) -> u64 {
        match self {
            Self::Suspended { deadline_ms, .. } => deadline_ms.saturating_sub(now_ms),
            Self::Active | Self::PausedByTimeout => 0,
        }
    }
}

/// Transitions produced by a single deterministic `AudioQueueController::tick(now_ms)` call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioTickOutcome {
    pub soft_suspend_timed_out: bool,
    pub sleep_timer_expired: bool,
}

/// Pure deterministic controller for background audio queueing, sleep timer, and 3s soft-suspend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioQueueController {
    tracks: Vec<AudioTrack>,
    current_index: Option<usize>,
    is_playing: bool,
    sleep_timer: SleepTimer,
    soft_suspend: SoftSuspendState,
    soft_suspend_enabled: bool,
}

impl Default for AudioQueueController {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioQueueController {
    /// Creates an empty audio queue controller with 3-second soft-suspend enabled.
    pub fn new() -> Self {
        Self {
            tracks: Vec::new(),
            current_index: None,
            is_playing: false,
            sleep_timer: SleepTimer::Off,
            soft_suspend: SoftSuspendState::Active,
            soft_suspend_enabled: true,
        }
    }

    /// Configures whether route disconnection uses the 3-second soft-suspend window or pauses immediately.
    pub fn set_soft_suspend_enabled(&mut self, enabled: bool) {
        self.soft_suspend_enabled = enabled;
    }

    /// Returns whether the 3-second soft-suspend window is enabled.
    pub fn soft_suspend_enabled(&self) -> bool {
        self.soft_suspend_enabled
    }

    /// Returns all tracks currently in the queue.
    pub fn tracks(&self) -> &[AudioTrack] {
        &self.tracks
    }

    /// Returns the number of queued tracks.
    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    /// Returns `true` when the queue has no tracks.
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Returns the active track index, if any.
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Returns a reference to the active track, if any.
    pub fn current_track(&self) -> Option<&AudioTrack> {
        self.current_index.and_then(|idx| self.tracks.get(idx))
    }

    /// Returns whether playback is logically active (including during soft-suspend grace countdown).
    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    /// Returns `true` only when playing and NOT currently soft-suspended.
    pub fn is_actively_outputting_audio(&self) -> bool {
        self.is_playing && matches!(self.soft_suspend, SoftSuspendState::Active)
    }

    /// Returns the active sleep timer policy.
    pub fn sleep_timer(&self) -> SleepTimer {
        self.sleep_timer
    }

    /// Returns the current soft-suspend state.
    pub fn soft_suspend_state(&self) -> SoftSuspendState {
        self.soft_suspend
    }

    /// Returns remaining milliseconds in the soft-suspend countdown at `now_ms`.
    pub fn soft_suspend_remaining_ms(&self, now_ms: u64) -> u64 {
        self.soft_suspend.remaining_ms(now_ms)
    }

    /// Appends a track to the queue, selecting it if the queue was previously empty.
    pub fn enqueue(&mut self, track: AudioTrack) -> usize {
        self.tracks.push(track);
        let idx = self.tracks.len() - 1;
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
        idx
    }

    /// Immediately plays `track`, reusing an existing queue slot if the same media is already queued.
    pub fn play_now(&mut self, track: AudioTrack) -> usize {
        let existing = self.tracks.iter().position(|t| tracks_match(t, &track));
        let idx = match existing {
            Some(found) => {
                self.tracks[found] = track;
                found
            }
            None => {
                self.tracks.push(track);
                self.tracks.len() - 1
            }
        };
        self.current_index = Some(idx);
        self.is_playing = true;
        self.soft_suspend = SoftSuspendState::Active;
        idx
    }

    /// Removes the track at `index`, keeping `current_index` valid.
    pub fn remove(&mut self, index: usize) -> Option<AudioTrack> {
        if index >= self.tracks.len() {
            return None;
        }
        let removed = self.tracks.remove(index);
        if self.tracks.is_empty() {
            self.current_index = None;
            self.is_playing = false;
            self.soft_suspend = SoftSuspendState::Active;
        } else if let Some(cur) = self.current_index {
            if index < cur {
                self.current_index = Some(cur - 1);
            } else if cur >= self.tracks.len() {
                self.current_index = Some(self.tracks.len() - 1);
            }
        }
        Some(removed)
    }

    /// Advances to the next track in the queue, returning it if available.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<&AudioTrack> {
        let cur = self.current_index?;
        let next_idx = cur + 1;
        if next_idx >= self.tracks.len() {
            return None;
        }
        self.current_index = Some(next_idx);
        if self.is_playing {
            self.soft_suspend = SoftSuspendState::Active;
        }
        self.tracks.get(next_idx)
    }

    /// Moves to the previous track in the queue, returning it if available.
    pub fn prev(&mut self) -> Option<&AudioTrack> {
        let cur = self.current_index?;
        if cur == 0 {
            return None;
        }
        let prev_idx = cur - 1;
        self.current_index = Some(prev_idx);
        if self.is_playing {
            self.soft_suspend = SoftSuspendState::Active;
        }
        self.tracks.get(prev_idx)
    }

    /// Toggles playback state when at least one track is queued. Returns the new `is_playing` flag.
    pub fn toggle_play(&mut self) -> bool {
        if self.tracks.is_empty() {
            self.is_playing = false;
            return false;
        }
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
        if self.is_playing && matches!(self.soft_suspend, SoftSuspendState::Suspended { .. }) {
            // Toggling during soft-suspend explicitly resumes active playback.
            self.soft_suspend = SoftSuspendState::Active;
            return true;
        }
        self.is_playing = !self.is_playing;
        if self.is_playing {
            self.soft_suspend = SoftSuspendState::Active;
        }
        self.is_playing
    }

    /// Sets or clears the sleep timer.
    pub fn set_sleep_timer(&mut self, timer: SleepTimer) {
        self.sleep_timer = timer;
    }

    /// Handles natural end-of-track completion, respecting `SleepTimer::AfterCurrentTrack`.
    pub fn on_track_finished(&mut self) -> Option<&AudioTrack> {
        if self.sleep_timer == SleepTimer::AfterCurrentTrack {
            self.is_playing = false;
            self.sleep_timer = SleepTimer::Off;
            self.soft_suspend = SoftSuspendState::Active;
            return None;
        }
        if let Some(cur) = self.current_index {
            let next_idx = cur + 1;
            if next_idx < self.tracks.len() {
                self.current_index = Some(next_idx);
                self.soft_suspend = SoftSuspendState::Active;
                return self.tracks.get(next_idx);
            }
        }
        self.is_playing = false;
        self.soft_suspend = SoftSuspendState::Active;
        None
    }

    /// Handles audio output disconnection (Bluetooth / wired headphones / transient focus loss).
    ///
    /// When actively playing and soft-suspend is enabled, enters a 3-second countdown window
    /// (`SOFT_SUSPEND_WINDOW_MS`) before transitioning to `PausedByTimeout` in `tick(now_ms)`.
    pub fn on_audio_route_disconnected(
        &mut self,
        now_ms: u64,
        reason: AudioInterruptionReason,
    ) -> SoftSuspendState {
        if !self.is_playing {
            return self.soft_suspend;
        }
        if !self.soft_suspend_enabled {
            self.is_playing = false;
            self.soft_suspend = SoftSuspendState::PausedByTimeout;
            return self.soft_suspend;
        }
        let state = SoftSuspendState::Suspended {
            started_at_ms: now_ms,
            deadline_ms: now_ms.saturating_add(SOFT_SUSPEND_WINDOW_MS),
            reason,
        };
        self.soft_suspend = state;
        state
    }

    /// Cancels an active soft-suspend countdown and immediately resumes playback (or resumes from paused).
    pub fn resume_from_soft_suspend(&mut self, _now_ms: u64) -> bool {
        if self.current_index.is_none() || self.tracks.is_empty() {
            return false;
        }
        match self.soft_suspend {
            SoftSuspendState::Suspended { .. } | SoftSuspendState::PausedByTimeout => {
                self.soft_suspend = SoftSuspendState::Active;
                self.is_playing = true;
                true
            }
            SoftSuspendState::Active => {
                if !self.is_playing {
                    self.is_playing = true;
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Advances deterministic timers at `now_ms`, firing soft-suspend timeout and sleep timer expiry.
    pub fn tick(&mut self, now_ms: u64) -> AudioTickOutcome {
        let mut outcome = AudioTickOutcome::default();

        if let SoftSuspendState::Suspended { deadline_ms, .. } = self.soft_suspend {
            if now_ms >= deadline_ms {
                self.soft_suspend = SoftSuspendState::PausedByTimeout;
                self.is_playing = false;
                outcome.soft_suspend_timed_out = true;
            }
        }

        if let SleepTimer::UntilEpochMs(end_ms) = self.sleep_timer {
            if now_ms >= end_ms {
                self.sleep_timer = SleepTimer::Off;
                self.is_playing = false;
                if matches!(self.soft_suspend, SoftSuspendState::Suspended { .. }) {
                    self.soft_suspend = SoftSuspendState::Active;
                }
                outcome.sleep_timer_expired = true;
            }
        }

        outcome
    }
}

fn tracks_match(a: &AudioTrack, b: &AudioTrack) -> bool {
    if a.is_live && b.is_live {
        return a.room_id.is_some() && a.room_id == b.room_id;
    }
    !a.bvid.is_empty() && a.bvid == b.bvid && a.cid == b.cid
}
