use super::*;

impl Launcher {
// ------------------------------------------------------------------ settings: features

    /// One feature row: title, explanation, the "restart needed" badge; returns the row rect.
    fn feature_row(&self, ui: &mut Ui, w: f32, title: &str, sub: &str, restart: bool, changed: bool, control_w: f32, switches: &[&str]) -> Rect {
        let lang=self.config.language;
        let (label_title,label_sub)=lang.feature(title,sub);
        let r = Self::take(ui, w, 58.);
        let p = ui.painter().clone();
        card(&p, r, LINE);
        let notice = self.capability_notice(switches);
        let status = notice.map(|(label, unsupported)| (label, if unsupported { WARNING } else { TEXT_FAINT }))
            .or_else(|| restart.then(|| if changed { (lang.tr("restart the game to apply","перезапустите игру"), ACCENT) } else { (lang.tr("restart needed","нужен перезапуск"), TEXT_FAINT) }));
        let label_width = (w - control_w - 40.).max(20.);
        let title_width = text_width(ui, label_title, font(14.5, "semibold"));
        p.text(pos2(r.min.x + 18., r.center().y - 9.), Align2::LEFT_CENTER, fit(ui, label_title, font(14.5, "semibold"), label_width), font(14.5, "semibold"), TEXT);
        if let Some((text, color)) = status {
            let x = r.min.x + 18. + title_width + 10.;
            let remaining = (r.max.x - control_w - x - 12.).max(0.);
            if remaining > 48. {
                let shown = fit(ui, text, font(10.5, "semibold"), remaining - 14.);
                pill(ui, pos2(x, r.center().y - 9.), &shown, color);
            }
        }
        p.text(pos2(r.min.x + 18., r.center().y + 10.), Align2::LEFT_CENTER, fit(ui, label_sub, font(12., "regular"), w - control_w - 40.), font(12., "regular"), TEXT_MUTED);
        let help = lang.feature(title,crate::settings_search::feature_help(title).unwrap_or(sub)).1;
        let label = Rect::from_min_max(r.min, pos2((r.max.x - control_w).max(r.min.x + 36.), r.max.y));
        ui.interact(label, ui.id().with(("feature-help", title)), Sense::hover()).on_hover_ui(|ui| {
            ui.label(crate::i18n::catalog::tr(help));
            if let Some((notice, unsupported)) = notice {
                ui.colored_label(if unsupported { WARNING } else { TEXT_MUTED }, notice);
            }
        });
        r
    }

    pub(crate) fn settings_features(&mut self, ui: &mut Ui, c: Rect) {
        let fsr = tuning::fsr_available(&self.scarlett_dir(), std::path::Path::new(&self.config.game_path));
        self.scrolled(ui, c, "ft-scroll", |me, ui, w| {
            let w = w.min(720.);
            let p = ui.painter().clone();
            let r = Self::take(ui, w, 34.);
            caption(&p, r.min, Align2::LEFT_TOP, "Game features");
            let toml = crate::runtime::data_dir().join("scarlett.toml");
            p.text(pos2(r.min.x, r.min.y + 18.), Align2::LEFT_TOP, crate::i18n::catalog::tr("Set as SCARLETT_* variables and written to the runtime's scarlett.toml at each start."), font(12., "regular"), TEXT_FAINT);
            if link(ui, pos2(r.max.x, r.min.y + 18.), Align2::RIGHT_TOP, "ft-toml", "open scarlett.toml") {
                crate::saves::reveal(&toml);
            }
            let at_start = me.tuning_at_start.clone();
            let t0 = me.config.tuning.clone();
            let ch = |f: &dyn Fn(&tuning::Tuning) -> String| at_start.as_ref().is_some_and(|s| f(s) != f(&t0));
            let mut t = t0.clone();
            let sw = |ui: &mut Ui, r: Rect, id: &str, v: &mut bool| switch(ui, Rect::from_center_size(pos2(r.max.x - 40., r.center().y), vec2(40., 24.)), id, v);

            let r = me.feature_row(ui, w, "Performance overlay", "World engine: top-right FPS, frame-time and memory stats. F1 shows and hides the panel.", true, ch(&|x| x.overlay.to_string()), 70., &["SCARLETT_PANEL"]);
            sw(ui, r, "ft-panel", &mut t.overlay);
            let r = me.feature_row(ui, w, "Ray tracing", "The game's own ray-traced indirect light (SCARLETT_BVH_BUILDER): lit interiors, about a third slower.", true, ch(&|x| x.ray_tracing.to_string()), 70., &["SCARLETT_BVH_BUILDER"]);
            sw(ui, r, "ft-rt", &mut t.ray_tracing);
            let r = me.feature_row(ui, w, "Full textures", "Use the full-resolution texture set (SCARLETT_TEXTURES=full). Increases RAM and VRAM requirements.", true, ch(&|x| x.full_textures.to_string()), 70., &["SCARLETT_TEXTURES"]);
            sw(ui, r, "ft-tex", &mut t.full_textures);
            let r = me.feature_row(ui, w, "HDR", "HDR10/scRGB output when Windows HDR is on (SCARLETT_HDR, [display] hdr). Turn HDR on in the game too.", true, ch(&|x| x.hdr.to_string()), 70., &["SCARLETT_HDR"]);
            sw(ui, r, "ft-hdr", &mut t.hdr);
            let r = me.feature_row(ui, w, "Input profile", "PC uses keyboard and mouse. Choose Xbox, PlayStation or automatic controller detection.", true, ch(&|x| x.input_profile.value().into()), 350., &["SCARLETT_PC_NATIVE_INPUT"]);
            let selected = tuning::InputProfile::ALL.iter().position(|profile| *profile == t.input_profile);
            if let Some(index) = segs(ui, r.max.x - 14., r.center().y, "ft-input-profile", &["PC", "Xbox", "PlayStation", "Auto"], selected, &[true; 4], 80.) {
                t.input_profile = tuning::InputProfile::ALL[index];
            }
            let r = me.feature_row(ui, w, "Rumble", "Pad vibration and its strength (SCARLETT_RUMBLE, SCARLETT_RUMBLE_STRENGTH; [game]).", true, ch(&|x| format!("{}{}", x.rumble, x.rumble_strength)), 330., &["SCARLETT_RUMBLE", "SCARLETT_RUMBLE_STRENGTH"]);
            sw(ui, r, "ft-rumble", &mut t.rumble);
            let strengths = [0.5_f32, 1.0, 1.5, 2.0];
            let sel = strengths.iter().position(|s| (s - t.rumble_strength).abs() < 0.01);
            if let Some(k) = segs(ui, r.max.x - 76., r.center().y, "ft-rs", &["50%", "100%", "150%", "200%"], sel, &[t.rumble; 4], 56.) {
                t.rumble_strength = strengths[k];
            }
            let r = me.feature_row(ui, w, "Mouse look", "PC: F2 switches between menu pointer and camera control. Esc releases the pointer. Adjust camera sensitivity here.", true, ch(&|x| format!("{}{}", x.mouse_look, x.mouse_sensitivity)), 330., &["SCARLETT_MOUSE_LOOK"]);
            sw(ui, r, "ft-mouse", &mut t.mouse_look);
            let speeds = [0.5_f32, 1.0, 1.5, 2.0];
            let sel = speeds.iter().position(|s| (s - t.mouse_sensitivity).abs() < 0.01);
            if let Some(k) = segs(ui, r.max.x - 76., r.center().y, "ft-ms", &["0.5x", "1x", "1.5x", "2x"], sel, &[t.mouse_look; 4], 56.) {
                t.mouse_sensitivity = speeds[k];
            }
            let r = me.feature_row(ui, w, "Keep the PC responsive", "Runs the game below normal priority, so the desktop, Task Manager and other apps stay usable while it plays. Off gives the game every core first.", false, false, 70., &[]);
            sw(ui, r, "ft-friendly", &mut t.friendly);
            let r = me.feature_row(ui, w, "Leave 2 cores for the desktop", "The game runs on every logical core but two (on PCs with 6 or more), so clicks and other apps stay quick. Off lets the game use every core.", false, false, 70., &[]);
            sw(ui, r, "ft-cores", &mut t.free_cores);
            let r = me.feature_row(ui, w, "Keyboard hints", "The on-screen key legend for keyboard and mouse (SCARLETT_KBM_HINTS, [game] kbm_hints).", true, ch(&|x| x.kbm_hints.clone()), 260., &["SCARLETT_KBM_HINTS"]);
            let sel = tuning::HINTS.iter().position(|h| *h == t.kbm_hints);
            if let Some(k) = segs(ui, r.max.x - 14., r.center().y, "ft-hints", &["Off", "Auto", "Always"], sel, &[true; 3], 76.) {
                t.kbm_hints = tuning::HINTS[k].into();
            }
            let r = me.feature_row(ui, w, "Frame cap", "Pace frames to a fixed rate (SCARLETT_PACE, SCARLETT_PACE_FPS; [pace]). Off: the runtime's own pacing.", true, ch(&|x| x.frame_cap.to_string()), 260., &["SCARLETT_PACE", "SCARLETT_PACE_FPS"]);
            let sel = tuning::CAPS.iter().position(|c| *c == t.frame_cap);
            if let Some(k) = segs(ui, r.max.x - 14., r.center().y, "ft-cap", &["Off", "30", "60"], sel, &[true; 3], 76.) {
                t.frame_cap = tuning::CAPS[k];
            }

            ui.add_space(4.);
            let r = Self::take(ui, w, 22.);
            caption(&p, pos2(r.min.x, r.min.y + 4.), Align2::LEFT_TOP, "Upscaling");
            if !fsr {
                let r = Self::take(ui, w, 40.);
                card(&p, r, fade(WARNING, 0.6));
                icon(&p, Icon::Warning, pos2(r.min.x + 20., r.center().y), 16., WARNING);
                let note = "FSR is unavailable: install PcFidelityFX.dll, amd_fidelityfx_loader_dx12.dll and amd_fidelityfx_upscaler_dx12.dll in the game libraries folder.".to_string();
                p.text(pos2(r.min.x + 38., r.center().y), Align2::LEFT_CENTER, fit(ui, crate::i18n::catalog::tr(&note), font(12., "regular"), w - 60.), font(12., "regular"), TEXT_MUTED);
            }
            let r = me.feature_row(ui, w, "Upscaler", "Default keeps the runtime's choice. Title: the game's own; Stretch: plain scaling; FSR: AMD FidelityFX (SCARLETT_UPSCALER).", true, ch(&|x| x.upscaler.clone()), 360., &["SCARLETT_UPSCALER"]);
            let sel = tuning::UPSCALERS.iter().position(|u| *u == t.upscaler);
            if let Some(k) = segs(ui, r.max.x - 14., r.center().y, "ft-up", &["Default", "Title", "Stretch", "FSR"], sel, &[true, true, true, fsr], 80.) {
                t.upscaler = tuning::UPSCALERS[k].into();
            }
            let fsr_on = fsr && t.upscaler == "fsr";
            ui.scope(|ui| {
                if !fsr_on {
                    ui.disable();
                    ui.set_opacity(0.45);
                }
                let r = me.feature_row(ui, w, "FSR quality", "Render scale for FSR (SCARLETT_UPSCALE_QUALITY).", true, ch(&|x| x.quality.clone()), 430., &["SCARLETT_UPSCALE_QUALITY"]);
                let sel = tuning::QUALITIES.iter().position(|q| *q == t.quality);
                if let Some(k) = segs(ui, r.max.x - 14., r.center().y, "ft-q", &["Native", "Quality", "Balanced", "Perf.", "Ultra"], sel, &[fsr_on; 5], 80.) {
                    t.quality = tuning::QUALITIES[k].into();
                }
                let r = me.feature_row(ui, w, "FSR sharpness", "Sharpening after the upscale, 0 to 1 (SCARLETT_UPSCALE_SHARPNESS).", true, ch(&|x| format!("{}", x.sharpness)), 330., &["SCARLETT_UPSCALE_SHARPNESS"]);
                let steps = [0.0_f32, 0.2, 0.4, 0.6, 0.8, 1.0];
                let sel = steps.iter().position(|s| (s - t.sharpness).abs() < 0.01);
                if let Some(k) = segs(ui, r.max.x - 14., r.center().y, "ft-sharp", &["0", ".2", ".4", ".6", ".8", "1"], sel, &[fsr_on; 6], 46.) {
                    t.sharpness = steps[k];
                }
                let r = me.feature_row(ui, w, "Frame generation", "FSR 3 frame generation (SCARLETT_FRAMEGEN). Only at a base rate of 15 fps or more.", true, ch(&|x| x.framegen.to_string()), 70., &["SCARLETT_FRAMEGEN"]);
                let mut fg = t.framegen;
                if sw(ui, r, "ft-fg", &mut fg) && fsr_on {
                    t.framegen = fg;
                }
            });

            ui.add_space(4.);
            let r = Self::take(ui, w, 22.);
            caption(&p, pos2(r.min.x, r.min.y + 4.), Align2::LEFT_TOP, "Launcher");
            let r = me.feature_row(ui, w, "Discord presence", "Shows Sunward PC and what you are doing in your Discord status. Applies at once.", false, false, 70., &[]);
            let mut d = me.config.discord;
            if sw(ui, r, "ft-discord", &mut d) {
                me.config.discord = d;
                me.save();
            }
            let r = me.feature_row(ui, w, "Performance readout", "Logs frame times (SCARLETT_LOG gains scarlett_gpu::host=info) so each run ends with fps, worst frame and time to world.", true, ch(&|x| x.perf_log.to_string()), 70., &[]);
            sw(ui, r, "ft-perf", &mut t.perf_log);

            if t != me.config.tuning {
                me.config.tuning = t;
                me.save();
            }
        });
    }
}
