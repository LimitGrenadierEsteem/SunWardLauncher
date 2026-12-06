use super::*;

impl Launcher {
    pub(super) fn setup_cards(&mut self,ui:&mut Ui,area:Rect){
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        use crate::i18n::catalog::tr;
        let state=self.session_view_model();
        let p=ui.painter().clone();
        let game_detail = if state.game_found {
            self.config.game_path.clone()
        } else {
            tr("No game folder selected").into()
        };
        let engine_detail = self.selected_engine_label();
        let player_detail = if self.config.player_name.trim().is_empty() {
            tr("Default name").into()
        } else {
            self.config.player_name.clone()
        };
        let game_status = if state.game_complete {
            SUCCESS
        } else {
            WARNING
        };
        let cards = [
            (
                Icon::Folder,
                "Game files",
                game_detail,
                game_status,
                if state.game_found {
                    "Verify files"
                } else {
                    "Select folder"
                },
            ),
            (
                Icon::Server,
                "Engine",
                engine_detail,
                if state.engine_ready { SUCCESS } else { WARNING },
                "Manage engines",
            ),
            (
                Icon::User,
                "Player name",
                player_detail,
                paint_tokens.color(ACCENT),
                "Change name",
            ),
        ];
        for (i, (lead, title, detail, color, action)) in cards.iter().enumerate() {
            let rect=setup_card_rect(area,i);
            p.rect_filled(rect, 10, fade(paint_tokens.color(BG_100), 0.88));
            p.rect_stroke(
                rect,
                10,
                Stroke::new(1.0_f32, fade(paint_tokens.color(LINE), 0.85)),
                egui::StrokeKind::Inside,
            );
            icon(&p, *lead, rect.min + vec2(18., 18.), 17., *color);
            p.text(
                rect.min + vec2(35., 18.),
                Align2::LEFT_CENTER,
                tr(title),
                font(14., "bold"),
                TEXT,
            );
            let detail_rect =
                Rect::from_min_size(rect.min + vec2(11., 32.), vec2(rect.width() - 22., 18.));
            p.text(
                detail_rect.min,
                Align2::LEFT_TOP,
                fit(ui, detail, font(12., "regular"), detail_rect.width()),
                font(12., "regular"),
                TEXT_MUTED,
            );
            ui.interact(
                detail_rect,
                ui.id().with(("prep-card-info", i)),
                egui::Sense::hover(),
            )
            .on_hover_text(detail);
            let action_rect =
                Rect::from_min_size(rect.min + vec2(10., 54.), vec2(rect.width() - 20., CONTROL));
            if button(
                ui,
                action_rect,
                ("prep-card", i),
                action,
                Kind::Secondary,
                state.idle(),
                Some(Icon::Chevron),
            ) {
                match i {
                    0 if self.game_ok => {
                        self.dispatch(crate::providers::commands::Command::Navigate(Page::Verify));
                        self.dispatch(crate::providers::commands::Command::VerifyFiles);
                    }
                    0 => self.dispatch(crate::providers::commands::Command::PickGameFolder),
                    1 => self.dispatch(crate::providers::commands::Command::OpenEnginePicker),
                    _ => {
                        self.wizard.step = 0;
                        self.dispatch(crate::providers::commands::Command::Navigate(Page::Welcome));
                    }
                }
            }
        }

    }
}
