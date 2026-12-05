//! Launcher presentation modules. Business actions remain on `Launcher`;
//! each screen owns its layout, and shared UI primitives live in `theme`.
mod header;
pub(crate) use header::update_staged_label;
pub(crate) use presentation::draw_preset_selector;
mod layout;
mod status;
mod rail;
mod screens;
mod settings;
mod side_pane;
mod tools;
mod presentation;
mod presentation_tree;
pub(crate) use tools::is_tools_page;
mod window;
