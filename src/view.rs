//! Launcher presentation modules. Business actions remain on `Launcher`;
//! each screen owns its layout, and shared UI primitives live in `theme`.
mod header;
mod layout;
mod status;
mod rail;
mod screens;
mod settings;
mod side_pane;
mod tools;
pub(crate) use tools::is_tools_page;
mod window;
