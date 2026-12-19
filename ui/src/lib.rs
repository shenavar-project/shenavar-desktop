//! Shenavar's Leptos UI. Screens read DTOs from `/api` and only format them: no attendance
//! math happens here, so every number on screen is the one `rules` computed.

pub mod api;
pub mod app;
pub mod art;
pub mod changelog;
pub mod ctxmenu;
pub mod disclaimer;
pub mod exp;
pub mod fields;
pub mod format;
pub mod info;
pub mod look;
pub mod lotus;
pub mod motion;
pub mod noted;
mod pages;
pub mod pair;
pub mod party;
pub mod profile;
pub mod quick;
pub mod report;
pub mod season;
pub mod secret;
pub mod send;
pub mod split;
pub mod status;
pub mod titlebar;
pub mod tour;
pub mod update;
pub mod widget;
