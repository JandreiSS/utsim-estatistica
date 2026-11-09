//! `utsim-estatistica`: abre a janela do UTSim Estatística.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use eframe::egui;
use utsim_estatistica_app::{App, TITULO};

const ICONE: &[u8] = include_bytes!("../../../assets/icone/familia/estatistica_256.png");

fn main() -> ExitCode {
    if let Some(a) = std::env::args().nth(1) {
        match a.as_str() {
            "--versao" | "--version" | "-V" => {
                println!("utsim-estatistica {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--ajuda" | "--help" | "-h" => {
                println!("utsim-estatistica\n  abre a janela do UTSim Estatística");
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(TITULO)
        .with_inner_size([1200.0, 780.0])
        .with_min_inner_size([760.0, 480.0])
        .with_maximized(true);
    if let Some((w, h, rgba)) = utsim_ui_tema::familia::png_rgba(ICONE) {
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData {
            rgba,
            width: w as u32,
            height: h as u32,
        }));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        TITULO,
        options,
        Box::new(|cc| {
            utsim_ui_tema::install(&cc.egui_ctx);
            Ok(Box::new(App::new(
                utsim_estatistica_app::app::arquivo_config(),
            )))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro na janela: {e}");
            ExitCode::FAILURE
        }
    }
}
