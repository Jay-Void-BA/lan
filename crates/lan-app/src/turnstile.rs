// Interruptible offscreen pseudo-3D Turnstile & Cold-Launch Stagger widget.
// Enables ViewOptimize::Texture ONLY while animating (or preview-locked);
// restores ViewOptimize::None immediately upon settling for zero idle overhead.
// SPDX-License-Identifier: GPL-3.0-only

use makepad_widgets::*;

const ENTER_DURATION_S: f64 = 0.22;
const EXIT_DURATION_S: f64 = 0.16;
const LAUNCH_DURATION_S: f64 = 0.70;
pub const LAUNCH_STAGGER_STEP_S: f64 = 0.075;
const ENTER_START_DEG: f32 = 18.0;
const ENTER_START_TX: f32 = 28.0;
const LAUNCH_START_DEG: f32 = 24.0;
const LAUNCH_START_TX: f32 = 42.0;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.TurnstileViewBase = #(TurnstileView::register_widget(vm))
    mod.widgets.TurnstileView = set_type_default() do mod.widgets.TurnstileViewBase {
        width: Fill
        height: Fill
        draw_bg +: {
            image: texture_2d(float)
            scale: varying(vec2(0))
            shift: varying(vec2(0))
            turnstile_angle: uniform(0.0)
            turnstile_tx: uniform(0.0)
            turnstile_alpha: uniform(1.0)
            turnstile_pivot_x: uniform(0.0)
            vertex: fn() {
                let dpi = self.draw_pass.dpi_factor
                let ceil_size = ceil(self.rect_size * dpi) / dpi
                let floor_pos = floor(self.rect_pos * dpi) / dpi
                self.scale = self.rect_size / ceil_size
                self.shift = (self.rect_pos - floor_pos) / ceil_size
                let hinge_x = self.rect_pos.x + self.turnstile_pivot_x * self.rect_size.x
                let center_y = self.rect_pos.y + 0.5 * self.rect_size.y
                let local_x = (self.geom.pos.x - self.turnstile_pivot_x) * self.rect_size.x
                let local_y = (self.geom.pos.y - 0.5) * self.rect_size.y
                let ca = cos(self.turnstile_angle)
                let sa = sin(self.turnstile_angle)
                let wx = hinge_x + local_x * ca + self.turnstile_tx
                let wy = center_y + local_y
                let z = self.draw_depth + self.draw_call.zbias
                self.pos = self.geom.pos
                let w_hinge = self.draw_list.view_transform * vec4(hinge_x + self.turnstile_tx center_y z 1.0)
                let w_pt = self.draw_list.view_transform * vec4(wx wy z 1.0)
                let clip_hinge = self.draw_pass.camera_projection * (self.draw_pass.camera_view * w_hinge)
                let clip_pt = self.draw_pass.camera_projection * (self.draw_pass.camera_view * w_pt)
                let w_persp = max(1.0 + (local_x * sa) / 950.0 0.35)
                let delta = clip_pt.xy - clip_hinge.xy
                return vec4(clip_hinge.xy * w_persp + delta clip_pt.z * w_persp w_persp)
            }
            pixel: fn() {
                let col = self.image.sample(self.pos * self.scale + self.shift)
                return col * self.turnstile_alpha
            }
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct TurnstileView {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    angle_rad: f32,
    #[rust]
    target_angle_rad: f32,
    #[rust]
    tx: f32,
    #[rust]
    target_tx: f32,
    #[rust(1.0)]
    alpha: f32,
    #[rust(1.0)]
    target_alpha: f32,
    #[rust]
    pivot_x: f32,
    #[rust]
    animating: bool,
    #[rust]
    reduce_motion: bool,
    #[rust]
    forced_angle_deg: Option<f32>,
    #[rust]
    last_time: Option<f64>,
    #[rust]
    next_frame: NextFrame,
    #[rust(ENTER_DURATION_S)]
    duration_s: f64,
    #[rust]
    launch_wave: bool,
    #[rust]
    launch_elapsed_s: f64,
}

impl TurnstileView {
    pub fn set_reduce_motion(&mut self, reduce: bool) {
        self.reduce_motion = reduce;
        if reduce && self.forced_angle_deg.is_none() {
            self.angle_rad = 0.0;
            self.target_angle_rad = 0.0;
            self.tx = 0.0;
            self.target_tx = 0.0;
        }
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }

    pub fn lock_preview_angle(&mut self, cx: &mut Cx, deg: f32) {
        self.forced_angle_deg = Some(deg);
        self.angle_rad = deg.to_radians();
        self.target_angle_rad = self.angle_rad;
        self.tx = 6.0;
        self.target_tx = 6.0;
        self.alpha = 1.0;
        self.target_alpha = 1.0;
        self.pivot_x = 0.0;
        self.animating = false;
        self.launch_wave = false;
        self.launch_elapsed_s = 0.0;
        self.last_time = None;
        self.view.set_visible(cx, true);
        self.view.set_optimize(cx, ViewOptimize::Texture);
        self.apply_uniforms(cx);
        self.view.redraw(cx);
    }

    /// Subtle background recede for paired dual-layer Turnstile (e.g., main shell behind Settings/Player).
    pub fn set_background_recede(&mut self, cx: &mut Cx, deg: f32, alpha: f32) {
        self.forced_angle_deg = Some(deg);
        self.angle_rad = deg.to_radians();
        self.target_angle_rad = self.angle_rad;
        self.tx = 0.0;
        self.target_tx = 0.0;
        self.alpha = alpha.clamp(0.0, 1.0);
        self.target_alpha = self.alpha;
        self.pivot_x = 0.0;
        self.animating = false;
        self.launch_wave = false;
        self.launch_elapsed_s = 0.0;
        self.last_time = None;
        self.view.set_visible(cx, true);
        self.view.set_optimize(cx, ViewOptimize::Texture);
        self.apply_uniforms(cx);
        self.view.redraw(cx);
    }

    /// Ceremonial cold-launch left-hinge 3D Turnstile wave (`~700ms`, `24 deg -> 0`, `tx: +42 -> 0`).
    /// Paired with staggered header/sub-bar/content/dock wave offsets in `App::handle_anim_frame`.
    /// Instantly interruptible on any touch via `interrupt_launch`.
    pub fn trigger_cold_launch(&mut self, cx: &mut Cx) {
        if self.forced_angle_deg.is_some() || self.reduce_motion {
            self.show_settled(cx);
            return;
        }
        self.view.set_visible(cx, true);
        self.pivot_x = 0.0;
        self.duration_s = LAUNCH_DURATION_S;
        self.launch_wave = true;
        self.launch_elapsed_s = 0.0;
        self.angle_rad = LAUNCH_START_DEG.to_radians();
        self.target_angle_rad = 0.0;
        self.tx = LAUNCH_START_TX;
        self.target_tx = 0.0;
        self.alpha = 0.22;
        self.target_alpha = 1.0;
        self.animating = true;
        self.last_time = None;
        self.view.set_optimize(cx, ViewOptimize::Texture);
        self.apply_uniforms(cx);
        self.next_frame = cx.new_next_frame();
        self.view.redraw(cx);
    }

    /// Freeze the cold-launch 3D Turnstile at a normalized progress `t` in `[0.0, 1.0]` for previews.
    pub fn lock_launch_preview(&mut self, cx: &mut Cx, t: f32) {
        let clamped = t.clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - clamped).powi(2);
        let deg = LAUNCH_START_DEG * (1.0 - ease);
        let tx = LAUNCH_START_TX * (1.0 - ease);
        let alpha = 0.22 + 0.78 * ease;
        self.forced_angle_deg = Some(deg);
        self.launch_wave = false;
        self.launch_elapsed_s = 0.0;
        self.angle_rad = deg.to_radians();
        self.target_angle_rad = self.angle_rad;
        self.tx = tx;
        self.target_tx = tx;
        self.alpha = alpha;
        self.target_alpha = alpha;
        self.pivot_x = 0.0;
        self.animating = false;
        self.last_time = None;
        self.view.set_visible(cx, true);
        self.view.set_optimize(cx, ViewOptimize::Texture);
        self.apply_uniforms(cx);
        self.view.redraw(cx);
    }

    pub fn interrupt_launch(&mut self, cx: &mut Cx) {
        if !self.animating || self.forced_angle_deg.is_some() {
            return;
        }
        self.launch_wave = false;
        self.show_settled(cx);
    }

    pub fn start_enter(&mut self, cx: &mut Cx) {
        if let Some(deg) = self.forced_angle_deg {
            self.lock_preview_angle(cx, deg);
            return;
        }
        let was_visible = self.view.visible();
        self.view.set_visible(cx, true);
        self.pivot_x = 0.0;
        self.launch_wave = false;
        self.duration_s = ENTER_DURATION_S;
        if !was_visible || !self.animating {
            if self.reduce_motion {
                self.angle_rad = 0.0;
                self.tx = 0.0;
            } else {
                self.angle_rad = ENTER_START_DEG.to_radians();
                self.tx = ENTER_START_TX;
            }
            self.alpha = 0.0;
        }
        self.target_angle_rad = 0.0;
        self.target_tx = 0.0;
        self.target_alpha = 1.0;
        self.animating = true;
        self.last_time = None;
        self.view.set_optimize(cx, ViewOptimize::Texture);
        self.apply_uniforms(cx);
        self.next_frame = cx.new_next_frame();
        self.view.redraw(cx);
    }

    pub fn start_exit(&mut self, cx: &mut Cx) {
        self.forced_angle_deg = None;
        if !self.view.visible() {
            return;
        }
        self.pivot_x = 0.0;
        self.launch_wave = false;
        self.duration_s = EXIT_DURATION_S;
        if self.reduce_motion {
            self.target_angle_rad = 0.0;
            self.target_tx = 0.0;
        } else {
            self.target_angle_rad = ENTER_START_DEG.to_radians();
            self.target_tx = ENTER_START_TX;
        }
        self.target_alpha = 0.0;
        self.animating = true;
        self.last_time = None;
        self.view.set_optimize(cx, ViewOptimize::Texture);
        self.apply_uniforms(cx);
        self.next_frame = cx.new_next_frame();
        self.view.redraw(cx);
    }

    pub fn show_settled(&mut self, cx: &mut Cx) {
        self.forced_angle_deg = None;
        self.angle_rad = 0.0;
        self.target_angle_rad = 0.0;
        self.tx = 0.0;
        self.target_tx = 0.0;
        self.alpha = 1.0;
        self.target_alpha = 1.0;
        self.animating = false;
        self.launch_wave = false;
        self.launch_elapsed_s = 0.0;
        self.last_time = None;
        self.view.set_visible(cx, true);
        self.view.set_optimize(cx, ViewOptimize::None);
        self.apply_uniforms(cx);
        self.view.redraw(cx);
    }

    fn apply_uniforms(&mut self, cx: &mut Cx) {
        self.view
            .draw_bg
            .draw_vars
            .set_uniform(cx, id!(turnstile_angle), &[self.angle_rad]);
        self.view
            .draw_bg
            .draw_vars
            .set_uniform(cx, id!(turnstile_tx), &[self.tx]);
        self.view
            .draw_bg
            .draw_vars
            .set_uniform(cx, id!(turnstile_alpha), &[self.alpha]);
        self.view
            .draw_bg
            .draw_vars
            .set_uniform(cx, id!(turnstile_pivot_x), &[self.pivot_x]);
    }
}

impl Widget for TurnstileView {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.animating {
            if let Some(ne) = self.next_frame.is_event(event) {
                let dt = match self.last_time {
                    Some(prev) => (ne.time - prev).clamp(0.0, 0.05) as f32,
                    None => 1.0 / 60.0,
                };
                self.last_time = Some(ne.time);
                let settled = if self.launch_wave {
                    self.launch_elapsed_s += dt as f64;
                    let p = (self.launch_elapsed_s / self.duration_s.max(0.05)).clamp(0.0, 1.0) as f32;
                    let ease = 1.0 - (1.0 - p).powi(2);
                    self.angle_rad = (LAUNCH_START_DEG * (1.0 - ease)).to_radians();
                    self.tx = LAUNCH_START_TX * (1.0 - ease);
                    self.alpha = 0.22 + 0.78 * ease;
                    p >= 1.0
                } else {
                    let rate = 6.2 / self.duration_s.max(0.05) as f32;
                    let k = 1.0 - (-dt * rate).exp();

                    self.angle_rad += (self.target_angle_rad - self.angle_rad) * k;
                    self.tx += (self.target_tx - self.tx) * k;
                    self.alpha += (self.target_alpha - self.alpha) * k;

                    (self.angle_rad - self.target_angle_rad).abs() < 0.001
                        && (self.tx - self.target_tx).abs() < 0.15
                        && (self.alpha - self.target_alpha).abs() < 0.005
                };

                if settled {
                    self.angle_rad = self.target_angle_rad;
                    self.tx = self.target_tx;
                    self.alpha = self.target_alpha;
                    self.animating = false;
                    self.launch_wave = false;
                    self.last_time = None;
                    if self.forced_angle_deg.is_none() {
                        self.view.set_optimize(cx, ViewOptimize::None);
                    }
                    if self.target_alpha <= 0.001 {
                        self.view.set_visible(cx, false);
                    }
                } else {
                    self.next_frame = cx.new_next_frame();
                }

                self.apply_uniforms(cx);
                self.view.redraw(cx);
            }
        }
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        if !self.view.visible() {
            return DrawStep::done();
        }
        self.apply_uniforms(cx);
        self.view.draw_walk(cx, scope, walk)
    }
}
