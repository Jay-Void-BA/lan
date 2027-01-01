// Live mini-video bar pure-GPU motion veil.
// Overlays the frozen/animated cover thumbnail: animated diagonal cyan bands while playing,
// frozen (zero alpha) when paused. No WebView, no shader branching on UI state.
// SPDX-License-Identifier: GPL-3.0-only

use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // Transparent overlay that animates a GPU cyan sweep while the mini bar is playing.
    mod.widgets.MiniMotionWidgetBase = #(MiniMotionWidget::register_widget(vm))
    mod.widgets.MiniMotionWidget = set_type_default() do mod.widgets.MiniMotionWidgetBase {
        width: Fill
        height: Fill
        show_bg: true
        draw_bg +: {
            playing: uniform(1.0)
            time: uniform(0.0)
            pixel: fn() {
                let t = self.time
                let p = self.pos * self.rect_size
                let wave = (p.x / 16.0 + p.y / 10.0 - t * 1.4).sin() * 0.5 + 0.5
                let band = clamp(wave * 3.0 - 1.35 0.0 1.0)
                let a = band * self.playing * 0.36
                return vec4(0.106 * a 0.631 * a 0.886 * a a)
            }
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct MiniMotionWidget {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
}

impl MiniMotionWidget {
    /// Set playback state (`true` animates, `false` freezes) and the GPU clock in seconds.
    pub fn set_motion(&mut self, cx: &mut Cx, playing: bool, time: f32) {
        let v = if playing { 1.0f32 } else { 0.0f32 };
        self.view
            .draw_bg
            .draw_vars
            .set_uniform(cx, id!(playing), &[v]);
        self.view
            .draw_bg
            .draw_vars
            .set_uniform(cx, id!(time), &[time.clamp(0.0, 60.0)]);
        self.view.redraw(cx);
    }
}

impl Widget for MiniMotionWidget {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}
