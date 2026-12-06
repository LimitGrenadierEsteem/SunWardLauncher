//! Window composition, page transforms and input routing.
use super::header::{caption_drag, window_controls, HeaderLayout, HEADER_HEIGHT};
use super::layout::ShellLayout;
use super::settings::TAB_ORDER;
use super::tools::{is_tools_page, step_tools_page, tool_title};
use crate::theme::*;
use crate::{Launcher, Page, RunKind};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Stroke, Ui};
use std::time::Duration;

/// Logical page coordinates stay independent of the animated window transform.
struct PageLayout {
    page: Page,
    area: Rect,
    view: Rect,
    slide: f32,
    offset: f32,
    settings: bool,
    interactive: bool,
}

impl PageLayout {
    fn new(shell: ShellLayout, page: Page) -> Self {
        let schema=crate::providers::screens::screen(page);
        let home=schema.home();
        let settings=page==Page::Settings;
        let content = shell.content;
        let offset = if home { 0. } else { content.top() };
        let area = if home {
            content
        } else {
            // Fixed screens still use logical y coordinates. The page layer
            // maps them to the shared right-hand pane, not to the navigation.
            let w = (content.width() - 24.).min(schema.max_width);
            Rect::from_min_max(
                pos2(content.center().x - w * 0.5, 0.),
                pos2(content.center().x + w * 0.5, content.height() - 12.),
            )
        };
        let view = if home {
            area
        } else {
            Rect::from_min_max(pos2(area.left(), 52.), area.max)
        };
        Self {
            page,
            area,
            view,
            offset,
            settings,
            slide: 0.,
            interactive: true,
        }
    }

    fn home(&self) -> bool {
        self.page == Page::Play
    }
}

struct PageScroll {
    key: egui::Id,
    offset: f32,
    maximum: f32,
}

fn page_title(page:Page)->&'static str {crate::providers::screens::screen(page).title}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavigationKey {
    Home,
    Setup,
    Tools,
    Settings,
    ToggleSettings,
    Logs,
    Back,
}

fn navigation_key(ctx: &egui::Context) -> Option<NavigationKey> {
    if ctx.wants_keyboard_input() || ctx.memory(|m| m.any_popup_open()) {
        return None;
    }
    ctx.input_mut(|input| {
        if !input.focused {
            return None;
        }
        if input.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
            return Some(NavigationKey::Back);
        }
        for (key, action) in [
            (egui::Key::Num1, NavigationKey::Home),
            (egui::Key::Num2, NavigationKey::Setup),
            (egui::Key::Num3, NavigationKey::Tools),
            (egui::Key::Num4, NavigationKey::Settings),
            (egui::Key::Comma, NavigationKey::ToggleSettings),
            (egui::Key::L, NavigationKey::Logs),
        ] {
            if input.consume_key(egui::Modifiers::CTRL, key) {
                return Some(action);
            }
        }
        None
    })
}

impl Launcher {
    pub(crate) fn draw(&mut self, ctx: &egui::Context) {
        let preparing = matches!(self.running, Some(RunKind::Precompile | RunKind::Pipelines))
            || self.verify_busy
            || self.launch_loading();
        ctx.request_repaint_after(Duration::from_millis(
            if preparing && !self.config.reduced_motion {
                33
            } else {
                250
            },
        ));
        crate::motion::set_reduced(ctx, self.config.reduced_motion);
        self.navigation_input(ctx);
        let time = self.started.elapsed().as_secs_f32();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.draw_window(ui, time));
        use crate::providers::modals::{ModalId,MODALS};
        for modal in MODALS {
            if !self.modal_state().open(modal.id){crate::motion::modal(ctx,egui::Id::new(modal.key),false);}
            match modal.id {
                ModalId::Preparation if self.modal_state().open(modal.id)=>self.precompile_modal(ctx),
                ModalId::Engines if self.modal_state().open(modal.id)=>self.engine_picker_modal(ctx),
                // Always prime the launch animation when closed.
                ModalId::LaunchCheck=>self.play_check_modal(ctx,time),
                // Crash restoration/rendering remains in the native window lifecycle.
                _=>{}
            }
        }
    }

    fn navigation_input(&mut self, ctx: &egui::Context) {
        let modal=self.modal_state().blocks();
        let pad = crate::pad_nav::begin(ctx, modal);
        if self.launch_modal_open() && pad.back {
            self.dispatch(crate::providers::commands::Command::CancelPlayCheck);
            return;
        }
        if modal || self.folder_busy {
            return;
        }
        if let Some(key) = navigation_key(ctx) {
            if self.dd.is_some() {
                if key == NavigationKey::Back {
                    self.dd = None;
                }
            } else {
                match key {
                    NavigationKey::Home => self.dispatch(crate::providers::commands::Command::Navigate(Page::Play)),
                    NavigationKey::Setup => self.dispatch(crate::providers::commands::Command::Navigate(Page::Setup)),
                    NavigationKey::Tools => self.dispatch(crate::providers::commands::Command::PrimaryPage(Page::Session)),
                    NavigationKey::Settings => self.dispatch(crate::providers::commands::Command::Navigate(Page::Settings)),
                    NavigationKey::ToggleSettings => self.dispatch(crate::providers::commands::Command::Navigate(if self.page == Page::Settings {
                        self.settings_return
                    } else {
                        Page::Settings
                    })),
                    NavigationKey::Logs => self.dispatch(crate::providers::commands::Command::Navigate(Page::Logs)),
                    NavigationKey::Back if self.page == Page::Settings => {
                        self.dispatch(crate::providers::commands::Command::Navigate(self.settings_return))
                    }
                    NavigationKey::Back if self.page != Page::Welcome => self.dispatch(crate::providers::commands::Command::Navigate(Page::Play)),
                    NavigationKey::Back => {}
                }
                crate::pad_nav::reset(ctx);
            }
            return;
        }
        if pad.back && self.dd.is_some() {
            self.dd = None;
        } else if (pad.back && self.page != Page::Play) || pad.settings {
            let target = if self.page == Page::Settings {
                self.settings_return
            } else if pad.settings {
                Page::Settings
            } else {
                Page::Play
            };
            self.dispatch(crate::providers::commands::Command::Navigate(target));
            crate::pad_nav::reset(ctx);
        }
        if self.page == Page::Settings && pad.tab_delta != 0 {
            let index = TAB_ORDER
                .iter()
                .position(|&tab| tab == self.settings_tab)
                .unwrap_or(0);
            let tab = TAB_ORDER
                [(index as i32 + pad.tab_delta).rem_euclid(TAB_ORDER.len() as i32) as usize];
            self.dispatch(crate::providers::commands::Command::SettingsTab(tab));
            crate::pad_nav::reset(ctx);
        } else if is_tools_page(self.page) && pad.tab_delta != 0 {
            self.dispatch(crate::providers::commands::Command::Navigate(step_tools_page(self.page, pad.tab_delta)));
            crate::pad_nav::reset(ctx);
        }
    }

    fn draw_window(&mut self, ui: &mut Ui, time: f32) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let window = ui.max_rect();
        crate::skin::background(ui, &self.art, window);
        let header = HeaderLayout::new(window);
        if !self.modal_state().blocks() {
            // An empty activity slot is part of the draggable caption.
            caption_drag(ui, &header, self.header_has_activity());
        }
        let p = ui.painter().clone();
        let palette = crate::providers::theme_provider::palette(ui.ctx());
        vertical_fill(&p, header.bounds, 0., |v| {
            let top = if palette.artwork { mix(paint_tokens.color(BG_000), paint_tokens.color(SUNSET_PLUM), 0.34) } else { palette.panel };
            mix(fade(top, 0.98), fade(palette.background, 0.98), v)
        });
        sunset_rule(
            &p,
            Rect::from_min_size(
                pos2(header.bounds.left(), header.bounds.bottom() - 1.),
                vec2(header.bounds.width(), 1.),
            ),
            0.55,
        );
        self.top_bar(ui, &header);
        let shell = self.layout_schema().shell(window);
        let blocked=self.modal_state().blocks();
        ui.add_enabled_ui(!blocked, |ui| self.navigation_rail(ui, shell));
        let layout = PageLayout::new(shell, self.page);
        self.page_backdrop(ui, window, &layout);
        self.draw_page(ui, window, &layout, time);
        let ctx = ui.ctx().clone();
        if window_controls(ui, &header, &ctx) {
            self.dispatch(crate::providers::commands::Command::MinimizeWindow);
        }
        p.rect_stroke(
            window,
            0,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 220, 220, 25)),
            egui::StrokeKind::Inside,
        );
    }

    fn page_backdrop(&mut self, ui: &mut Ui, window: Rect, layout: &PageLayout) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        if layout.home() {
            let r = layout.area;
            let right = (self.layout_schema().home_card(r).left() - 8.).max(r.left());
            self.story_title(ui, Rect::from_min_max(r.min, pos2(right, r.bottom())));
            return;
        }
        let p = ui.painter().with_clip_rect(Rect::from_min_max(
            pos2(window.min.x, HEADER_HEIGHT),
            window.max,
        ));
        let area = layout.area;
        let panel = Rect::from_min_max(
            pos2(area.min.x - 12., layout.offset),
            pos2(area.max.x + 12., layout.offset + area.bottom() + 12.),
        )
        .translate(vec2(layout.slide, 0.));
        let palette = crate::providers::theme_provider::palette(ui.ctx());
        vertical_fill(&p, panel, paint_tokens.large_radius() as f32, |v| {
            let top = if palette.artwork { mix(paint_tokens.color(BG_200), paint_tokens.color(SUNSET_PLUM), 0.38) } else { palette.field };
            mix(fade(top, 0.96), fade(palette.background, 0.98), v)
        });
        p.rect_stroke(
            panel,
            paint_tokens.large_radius(),
            Stroke::new(1.0_f32, fade(paint_tokens.color(LINE_HOVER), 0.5)),
            egui::StrokeKind::Inside,
        );
        let phase = crate::motion::entrance_for(ui.ctx(),self.page_at.elapsed().as_secs_f32(),crate::providers::design::MotionRole::Page);
        p.rect_filled(
            Rect::from_min_size(panel.min + vec2(1., 13.), vec2(3., 36.)),
            1,
            paint_tokens.color(SUNSET_ROSE),
        );
        sunset_rule(&p, Rect::from_min_size(
            pos2(area.min.x + layout.slide, layout.offset + 46.), vec2(108. * phase, 2.)), 0.88);
        let title_width = if layout.settings {
            area.width() - 245.
        } else if is_tools_page(layout.page) || layout.page == Page::Setup {
            area.width() - 148.
        } else {
            area.width() - 32.
        };
        let title = fit(
            ui,
            crate::i18n::catalog::tr(tool_title(layout.page).unwrap_or_else(|| page_title(layout.page))),
            font(30., "bold"),
            title_width.max(80.),
        );
        p.text(
            pos2(area.min.x + layout.slide, layout.offset + 8.),
            Align2::LEFT_TOP,
            title.as_str(),
            font(30., "bold"),
            paint_tokens.color(SUNSET_CREAM),
        );
        let hint = if layout.settings {
            Some("PREFERENCES  /  ESC TO CLOSE")
        } else if is_tools_page(layout.page) || layout.page == Page::Setup {
            Some("ESC  /  HOME")
        } else {
            None
        };
        if let Some(hint) = hint {
            p.text(
                pos2(area.max.x + layout.slide - 4., layout.offset + 26.),
                Align2::RIGHT_CENTER,
                crate::i18n::catalog::tr(hint),
                font(11., "semibold"),
                TEXT_FAINT,
            );
        }
    }

    fn page_scroll(&self, ui: &Ui, layout: &PageLayout) -> PageScroll {
        let tab = if layout.settings && !self.settings_search.trim().is_empty() {
            7
        } else if layout.settings {
            self.settings_tab
        } else {
            0
        };
        let key = egui::Id::new(("page-scroll", layout.page as u8, tab));
        let previous_bottom: f32 = ui
            .ctx()
            .data(|d| d.get_temp(key.with("bottom")).unwrap_or(0.));
        let maximum = if layout.home() || layout.settings || layout.page==Page::Updates || is_tools_page(layout.page) {
            0.
        } else {
            (previous_bottom - layout.view.max.y + 12.).max(0.)
        };
        let mut offset: f32 = ui.ctx().data(|d| d.get_temp(key).unwrap_or(0.));
        if layout.interactive && maximum > 0. && self.dd.is_none() {
            offset += crate::pad_nav::scroll(ui.ctx());
            if !self.confirm_precompile
                && ui
                    .rect_contains_pointer(layout.view.translate(vec2(layout.slide, layout.offset)))
            {
                offset -= ui.input(|i| i.smooth_scroll_delta.y);
            }
        }
        offset = offset.clamp(0., maximum);
        ui.ctx().data_mut(|d| d.insert_temp(key, offset));
        PageScroll {
            key,
            offset,
            maximum,
        }
    }

    fn draw_page(&mut self, ui: &mut Ui, window: Rect, layout: &PageLayout, time: f32) {
        let phase = crate::motion::entrance_for(ui.ctx(),self.page_at.elapsed().as_secs_f32(),crate::providers::design::MotionRole::Page);
        let opacity=crate::motion::opacity(phase);
        let scroll = self.page_scroll(ui, layout);
        self.page_bottom = 0.;
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("page-layer"));
        ui.ctx().set_transform_layer(
            layer,
            egui::emath::TSTransform::from_translation(vec2(
                layout.slide,
                layout.offset - scroll.offset,
            )),
        );
        let clip = layout
            .view
            .translate(vec2(0., scroll.offset))
            .intersect(window.translate(vec2(-layout.slide, scroll.offset - layout.offset)));
        let mut page = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(layout.area));
        page.set_clip_rect(clip);
        page.set_opacity(opacity);
        if !layout.interactive || self.launch_modal_open() {
            page.disable();
        }
        draw_scrollbar(ui, layout, &scroll);
        self.page_content(&mut page, layout.page, layout.area, time);
        self.remember_page_extent(ui.ctx(), layer, clip, layout, scroll.key);
    }

    fn page_content(&mut self, ui: &mut Ui, page: Page, area: Rect, time: f32) {
        if page==Page::Updates { self.draw_updates_page(ui,area); return; }
        let target=crate::providers::presentation::Target::from_page(page);
        if is_tools_page(page){self.tools_page(ui,area,time,page);}
        else{self.presentation_page(ui,area,target,time);}

    }

    fn remember_page_extent(
        &mut self,
        ctx: &egui::Context,
        layer: egui::LayerId,
        clip: Rect,
        layout: &PageLayout,
        key: egui::Id,
    ) {
        if !layout.home() && !layout.settings && layout.page != Page::Updates && !is_tools_page(layout.page) {
            let drawn = ctx.graphics(|g| {
                g.get(layer).map_or(0., |l| {
                    l.all_entries()
                        .filter(|c| c.clip_rect.intersects(clip))
                        .map(|c| c.shape.visual_bounding_rect().max.y)
                        .filter(|y| y.is_finite())
                        .fold(0_f32, f32::max)
                })
            });
            if drawn > layout.view.max.y + 0.5 {
                self.page_bottom = self.page_bottom.max(drawn);
            }
        }
        ctx.data_mut(|d| d.insert_temp(key.with("bottom"), self.page_bottom));
    }
}

fn draw_scrollbar(ui: &Ui, layout: &PageLayout, scroll: &PageScroll) {
    if scroll.maximum <= 0. {
        return;
    }
    let view = layout.view;
    let track = Rect::from_min_max(
        pos2(
            view.max.x + layout.slide + 8.,
            view.min.y + layout.offset + 8.,
        ),
        pos2(
            view.max.x + layout.slide + 12.,
            view.max.y + layout.offset - 8.,
        ),
    );
    let height = (track.height() * view.height() / (view.height() + scroll.maximum)).max(30.);
    let y = track.min.y + (track.height() - height) * scroll.offset / scroll.maximum;
    ui.painter().rect_filled(
        Rect::from_min_size(pos2(track.min.x, y), vec2(4., height)),
        2,
        TEXT_FAINT,
    );
}

#[cfg(test)]
mod navigation_tests {
    use super::*;
    #[test]
    fn keyboard_navigation_consumes_only_the_documented_shortcuts() {
        for (key, modifiers, expected) in [
            (
                egui::Key::Num1,
                egui::Modifiers::CTRL,
                Some(NavigationKey::Home),
            ),
            (
                egui::Key::Num2,
                egui::Modifiers::CTRL,
                Some(NavigationKey::Setup),
            ),
            (
                egui::Key::Num3,
                egui::Modifiers::CTRL,
                Some(NavigationKey::Tools),
            ),
            (
                egui::Key::Num4,
                egui::Modifiers::CTRL,
                Some(NavigationKey::Settings),
            ),
            (
                egui::Key::L,
                egui::Modifiers::CTRL,
                Some(NavigationKey::Logs),
            ),
            (
                egui::Key::Comma,
                egui::Modifiers::CTRL,
                Some(NavigationKey::ToggleSettings),
            ),
            (
                egui::Key::Escape,
                egui::Modifiers::NONE,
                Some(NavigationKey::Back),
            ),
            (egui::Key::Num1, egui::Modifiers::NONE, None),
        ] {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                modifiers,
                focused: true,
                events: vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                assert!(navigation_key(ctx) == expected);
                assert!(navigation_key(ctx).is_none());
            });
        }
    }
}
