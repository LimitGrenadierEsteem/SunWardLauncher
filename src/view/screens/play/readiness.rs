use super::*;

impl Launcher {
    pub(super) fn play_readiness_header(&mut self, ui: &mut Ui, layout: PlayLayout, state: SessionReadiness) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p = ui.painter().clone();
        let lang = self.config.language;
        let PlayLayout { x, y, width, .. } = layout;
        let phase = crate::motion::entrance_for(ui.ctx(),self.page_at.elapsed().as_secs_f32(),crate::providers::design::MotionRole::Page);
        sunset_rule(&p, Rect::from_min_size(pos2(x, y + 4.), vec2(36. * phase, 3.)), 1.);
        spaced(
            &p,
            pos2(x + 48., y - 2.),
            Align2::LEFT_TOP,
            catalog::tr("WELCOME TO"),
            font(12., "semibold"),
            paint_tokens.color(SUNSET_PEACH),
            1.1,
        );
        p.text(
            pos2(x, y + 17.),
            Align2::LEFT_TOP,
            "LEONIDA.",
            font(63., "black"),
            paint_tokens.color(SUNSET_CREAM),
        );
        p.text(
            pos2(x, y + 86.),
            Align2::LEFT_TOP,
            catalog::tr("YOUR NEXT ADVENTURE"),
            font(12., "semibold"),
            TEXT_MUTED,
        );
        if let Some(run) = state.running {
            let mode = if run == RunKind::Play {
                catalog::tr("IN GAME")
            } else {
                catalog::tr("PREPARING")
            };
            p.text(pos2(x + width, y + 86.), Align2::RIGHT_TOP,
                fit(ui, mode, font(11., "semibold"), width * 0.32),
                font(11., "semibold"), paint_tokens.color(SUNSET_ROSE));
        }
        self.play_version(ui, layout);
        let (game_status, game_color) = if self.verify_busy {
            (lang.tr("Checking", "Проверка"), paint_tokens.color(ACCENT))
        } else if !state.game_found {
            (lang.tr("Not set", "Не задана"), WARNING)
        } else if !state.game_complete {
            (lang.tr("Missing files", "Нет файлов"), WARNING)
        } else {
            match self.verify.as_ref().map(|r| r.worst()) {
                Some(crate::verify::Level::Bad) => (lang.tr("Problems", "Проблемы"), DANGER),
                Some(crate::verify::Level::Warn) => (lang.tr("Warnings", "Замечания"), WARNING),
                Some(crate::verify::Level::Ok) => (lang.tr("Verified", "Проверены"), SUCCESS),
                None => (lang.tr("Found", "Найдены"), SUCCESS),
            }
        };
        let (shader_status, shader_color) = match state.stage {
            _ if !state.engine_ready || !state.game_complete => {
                (lang.tr("Waiting", "Ожидание"), TEXT_FAINT)
            }
            Stage::Ready => (lang.tr("Ready", "Готовы"), SUCCESS),
            Stage::BuildingShaders if self.paused() => (lang.tr("Paused", "Пауза"), WARNING),
            Stage::BuildingShaders => (lang.tr("Building", "Сборка"), paint_tokens.color(ACCENT)),
            Stage::ShadersNotBuilt => (lang.tr("Prepare", "Подготовить"), WARNING),
            Stage::GameNotSet => (lang.tr("Waiting", "Ожидание"), TEXT_FAINT),
        };
        let items = [
            (
                Icon::Folder,
                catalog::tr("Game files"),
                game_status,
                game_color,
            ),
            (
                Icon::Server,
                catalog::tr("Engine"),
                if state.engine_ready {
                    lang.tr("Ready", "Готов")
                } else {
                    lang.tr("Unavailable", "Недоступен")
                },
                if state.engine_ready { SUCCESS } else { WARNING },
            ),
            (
                Icon::Download,
                catalog::tr("Shaders"),
                shader_status,
                shader_color,
            ),
        ];
        let mut target = None;
        for (i, (lead, title, status, color)) in items.into_iter().enumerate() {
            let hit = layout.readiness_rect(i);
            let enabled = i != 1 || !self.engine_selection_locked();
            let response = ui.interact(
                hit,
                ui.id().with(("home-readiness", i)),
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, format!("{title}: {status}")));
            let clicked = crate::pad_nav::clicked(ui, &response, enabled);
            let f = Feedback::read(ui, &response, enabled, clicked);
            let r = f.rect(hit);
            vertical_fill(&p, r, 8., |t| mix(mix(paint_tokens.color(BG_200), paint_tokens.color(SUNSET_PLUM), f.hover * 0.70), paint_tokens.color(BG_100), t));
            p.rect_stroke(
                r,
                9,
                Stroke::new(1_f32, mix(paint_tokens.color(LINE), paint_tokens.color(SUNSET_PEACH), f.hover)),
                egui::StrokeKind::Inside,
            );
            let tile = Rect::from_center_size(pos2(r.left() + 19., r.center().y), vec2(27., 27.));
            p.rect_filled(tile, 7, fade(color, 0.13));
            icon(&p, lead, tile.center(), 15., color);
            p.text(
                pos2(r.left() + 36., r.top() + 8.),
                Align2::LEFT_TOP,
                fit(ui, title, font(11., "semibold"), r.width() - 51.),
                font(11., "semibold"),
                TEXT_MUTED,
            );
            p.text(
                pos2(r.left() + 36., r.top() + 25.),
                Align2::LEFT_TOP,
                fit(ui, status, font(13., "semibold"), r.width() - 51.),
                font(13., "semibold"),
                color,
            );
            if enabled {
                icon(
                    &p,
                    Icon::Chevron,
                    pos2(r.right() - 15. + f.hover * 2., r.center().y),
                    10.,
                    TEXT_FAINT,
                );
            }
            f.finish(&p, r, 8., paint_tokens.color(SUNSET_ROSE));
            if clicked {
                target = Some(i);
            }
            if enabled {
                hand(ui, &response);
            }
            response.on_hover_text(match i {
                0 => lang.tr(
                    "Open file verification and game folder controls",
                    "Открыть проверку файлов и настройки папки",
                ),
                1 => lang.tr(
                    "Manage installed engines",
                    "Управление установленными движками",
                ),
                _ => lang.tr("Open shader preparation", "Открыть подготовку шейдеров"),
            });
        }
        match target {
            Some(0) if self.game_ok => {
                self.dispatch(crate::providers::commands::Command::Navigate(Page::Verify));
                if self.verify.is_none() {
                    self.dispatch(crate::providers::commands::Command::VerifyFiles);
                }
            }
            Some(0) => {
                self.dispatch(crate::providers::commands::Command::OpenSettings(0));
            }
            Some(1) => self.dispatch(crate::providers::commands::Command::OpenEnginePicker),
            Some(2) => self.dispatch(crate::providers::commands::Command::Navigate(Page::Setup)),
            _ => {}
        }
    }
}
