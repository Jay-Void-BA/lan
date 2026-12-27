// Standalone pure-GPU OLED Metro QR Code widget using VecBGRAu8_32.
// Zero WebView and zero external image dependencies.
// SPDX-License-Identifier: GPL-3.0-only

use bili_core::auth::qr_matrix::QrMatrix;
use makepad_widgets::*;

const QUIET_ZONE_MODULES: usize = 4;
const TARGET_TEXTURE_PX: usize = 264;
const MIN_MODULE_SCALE: usize = 4;
const DARK_MODULE_BGRA: u32 = 0xFF_00_00_00;
const LIGHT_MODULE_BGRA: u32 = 0xFF_FF_FF_FF;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.QrCodeViewBase = #(QrCodeView::register_widget(vm))
    mod.widgets.QrCodeView = set_type_default() do mod.widgets.QrCodeViewBase {
        width: 220
        height: 220
        flow: Overlay
        align: Align { x: 0.5 y: 0.5 }
        show_bg: true
        draw_bg.color: #x0A0B0D

        qr_image := Image {
            width: Fill
            height: Fill
            fit: ImageFit.Smallest
            visible: false
        }
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct QrCodeView {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    current_url: Option<String>,
    #[rust]
    matrix_size: usize,
}

impl QrCodeView {
    pub fn set_qr_url(&mut self, cx: &mut Cx, url: &str) -> Result<(), String> {
        let matrix = QrMatrix::encode_url(url).map_err(|err| err.to_string())?;
        let total_modules = matrix.size.saturating_add(QUIET_ZONE_MODULES * 2);
        let scale = (TARGET_TEXTURE_PX / total_modules).max(MIN_MODULE_SCALE);
        let tex_dim = total_modules.saturating_mul(scale);

        let mut pixels = vec![LIGHT_MODULE_BGRA; tex_dim * tex_dim];
        for row in 0..matrix.size {
            for col in 0..matrix.size {
                if !matrix.is_dark(row, col) {
                    continue;
                }
                let py0 = (row + QUIET_ZONE_MODULES) * scale;
                let px0 = (col + QUIET_ZONE_MODULES) * scale;
                for dy in 0..scale {
                    let row_start = (py0 + dy) * tex_dim + px0;
                    for slot in &mut pixels[row_start..(row_start + scale)] {
                        *slot = DARK_MODULE_BGRA;
                    }
                }
            }
        }

        let texture = Texture::new_with_format(
            cx,
            TextureFormat::VecBGRAu8_32 {
                width: tex_dim,
                height: tex_dim,
                data: Some(pixels),
                updated: TextureUpdated::Full,
            },
        );

        let img_ref = self.view.image(cx, ids!(qr_image));
        img_ref.set_visible(cx, true);
        if let Some(mut img) = img_ref.borrow_mut() {
            img.set_texture(Some(texture), 0);
        }

        self.current_url = Some(url.to_string());
        self.matrix_size = matrix.size;
        self.view.redraw(cx);
        Ok(())
    }

    #[allow(dead_code)]
    pub fn clear(&mut self, cx: &mut Cx) {
        let img_ref = self.view.image(cx, ids!(qr_image));
        if let Some(mut img) = img_ref.borrow_mut() {
            img.set_texture(None, 0);
        }
        img_ref.set_visible(cx, false);
        self.current_url = None;
        self.matrix_size = 0;
        self.view.redraw(cx);
    }

    #[allow(dead_code)]
    pub fn current_url(&self) -> Option<&str> {
        self.current_url.as_deref()
    }

    #[allow(dead_code)]
    pub fn matrix_size(&self) -> usize {
        self.matrix_size
    }
}

impl Widget for QrCodeView {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}
