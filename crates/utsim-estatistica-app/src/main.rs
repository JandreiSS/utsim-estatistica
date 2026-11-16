//! `utsim-estatistica`: abre a janela do UTSim Estatística.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use eframe::egui;
use utsim_estatistica_app::{App, ICONE, TITULO};

/// `--utsim-abrir=<arquivo>`, em qualquer posição (também depois de `--`).
fn arquivo_a_abrir() -> Option<std::path::PathBuf> {
    std::env::args()
        .find_map(|a| {
            a.strip_prefix("--utsim-abrir=")
                .map(std::path::PathBuf::from)
        })
        .filter(|c| !c.as_os_str().is_empty())
}

fn main() -> ExitCode {
    utsim_idiomas::definir(utsim_idiomas::Idioma::inicial());
    if let Some(a) = std::env::args().nth(1) {
        match a.as_str() {
            "--versao" | "--version" | "-V" => {
                println!("utsim-estatistica {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--ajuda" | "--help" | "-h" => {
                println!(
                    "utsim-estatistica [--utsim-abrir=<arquivo.csv|arquivo.xlsx>] \
                     [--utsim-pedido=<id.utsim-pedido.json>]\n  abre a janela do UTSim \
                     Estatística; com --utsim-abrir, já numa planilha com o arquivo; com \
                     --utsim-pedido, atende o pedido de outro app (planejar_experimento)"
                );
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
            utsim_ui_tema::usar_cor_do_app(&cc.egui_ctx, utsim_estatistica_app::app::COR_APP);
            let mut app = App::new(utsim_estatistica_app::app::arquivo_config());
            if let Some(c) = utsim_troca::caminho_do_pedido(std::env::args().skip(1)) {
                app.atender_pedido(&c);
            } else if let Some(c) = arquivo_a_abrir() {
                app.abrir_externo(&c);
            }
            Ok(Box::new(app))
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
