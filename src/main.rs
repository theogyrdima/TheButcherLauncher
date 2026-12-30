#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod acrylic;
mod app;
mod audio;
mod cloud;
mod firebase;
mod chat_webview;
mod discord;
mod friends;
mod fx;
mod game_backup;
mod game_update;
mod icons;
#[cfg(windows)]
mod mibucks_webview;
mod platform;
#[cfg(windows)]
mod profile_webview;
mod settings;
mod snow;
mod theme;
mod views;
mod wallet;
mod widgets;

use app::{DemoMode, LauncherApp, LaunchOptions, Page, WIN_H, WIN_W};
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;

fn parse_cli() -> LaunchOptions {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = LaunchOptions::default();
    let mut has_time = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" if i + 1 < args.len() => {
                opts.screenshot = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--page" if i + 1 < args.len() => {
                opts.initial_page = match args[i + 1].to_lowercase().as_str() {
                    "settings" => Page::Settings,
                    "mibucks" => Page::MiBucks,
                    "friends" => Page::Friends,
                    "help" => Page::Help,
                    "account" => Page::Account,
                    _ => Page::Home,
                };
                i += 2;
            }
            "--demo" if i + 1 < args.len() => {
                opts.demo = match args[i + 1].to_lowercase().as_str() {
                    "running" => DemoMode::Running,
                    "starting" => DemoMode::Starting,
                    "missing" => DemoMode::Missing,
                    "toast-ok" => DemoMode::ToastOk,
                    "toast-error" => DemoMode::ToastError,
                    "toast-info" => DemoMode::ToastInfo,
                    _ => DemoMode::None,
                };
                i += 2;
            }
            "--time" if i + 1 < args.len() => {
                if let Ok(v) = args[i + 1].parse::<f32>() {
                    opts.time_offset = v;
                    has_time = true;
                }
                i += 2;
            }
            "--launch" | "--play" => {
                opts.auto_launch = true;
                i += 1;
            }
            "--hidden" | "--tray" | "--background" => {
                opts.start_hidden = true;
                i += 1;
            }
            "--frames" if i + 1 < args.len() => {
                if let Ok(v) = args[i + 1].parse::<u32>() {
                    opts.wait_frames = v.max(4);
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    if opts.screenshot.is_some() && !has_time {
        opts.time_offset = 6.0;
    }
    opts
}

fn load_window_icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/icon_256.png")) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            egui::IconData {
                rgba: rgba.into_raw(),
                width: w,
                height: h,
            }
        }
        Err(_) => egui::IconData::default(),
    }
}

fn main() -> eframe::Result<()> {
    let opts = parse_cli();

    let start_hidden = opts.start_hidden && opts.screenshot.is_none();
    let viewport = egui::ViewportBuilder::default()
        .with_title(settings::APP_NAME)
        .with_inner_size([WIN_W, WIN_H])
        .with_min_inner_size([WIN_W, WIN_H])
        .with_max_inner_size([WIN_W, WIN_H])
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(true)
        .with_visible(!start_hidden)
        .with_icon(Arc::new(load_window_icon()));

    let native_options = eframe::NativeOptions {
        viewport,
        centered: true,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        settings::APP_NAME,
        native_options,
        Box::new(move |cc| Ok(Box::new(LauncherApp::new(cc, opts)))),
    )
}
