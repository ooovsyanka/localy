#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod cores;
mod java;
mod server;
mod ui;
mod updater;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, IconData, ViewportBuilder};
use std::sync::Arc;
use ui::LocalyApp;

const UNBOUNDED_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Unbounded-Medium.ttf");
const UNBOUNDED_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Unbounded-SemiBold.ttf");
const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const MONTSERRAT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Montserrat-Medium.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn main() -> eframe::Result<()> {
    updater::cleanup_old_binary();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("localy beta")
            .with_inner_size([1040.0, 630.0])
            .with_min_inner_size([740.0, 460.0])
            .with_icon(Arc::new(load_app_icon())),
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 0,
        ..Default::default()
    };

    eframe::run_native(
        "localy beta",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(LocalyApp::new(cc)))
        }),
    )
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();

    fonts
        .font_data
        .insert("inter".to_owned(), FontData::from_static(INTER_REGULAR));
    fonts.font_data.insert(
        "montserrat".to_owned(),
        FontData::from_static(MONTSERRAT_MEDIUM),
    );
    fonts.font_data.insert(
        "unbounded_medium".to_owned(),
        FontData::from_static(UNBOUNDED_MEDIUM),
    );
    fonts.font_data.insert(
        "unbounded_semibold".to_owned(),
        FontData::from_static(UNBOUNDED_SEMIBOLD),
    );
    fonts.font_data.insert(
        "jetbrains_mono".to_owned(),
        FontData::from_static(JETBRAINS_MONO),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec!["inter".to_owned(), "montserrat".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec!["jetbrains_mono".to_owned(), "inter".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("unbounded".into()),
        vec!["unbounded_medium".to_owned(), "inter".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("unbounded_bold".into()),
        vec!["unbounded_semibold".to_owned(), "inter".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("montserrat".into()),
        vec!["montserrat".to_owned(), "inter".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("inter".into()),
        vec!["inter".to_owned(), "montserrat".to_owned()],
    );

    ctx.set_fonts(fonts);
}

fn load_app_icon() -> IconData {
    if let Ok(img) = image::load_from_memory(APP_ICON_PNG) {
        let resized = if img.width() > 64 || img.height() > 64 {
            img.resize(64, 64, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let rgba = resized.to_rgba8();
        let (width, height) = rgba.dimensions();
        return IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        };
    }
    IconData {
        rgba: vec![0, 0, 0, 255],
        width: 1,
        height: 1,
    }
}
