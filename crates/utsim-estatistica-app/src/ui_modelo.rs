//! A tela Modelo: o modelo do UTSim aberto para receber o que a análise decidiu, quem tem
//! a trava, os passos aplicados (com desfazer) e os campos de distribuição.

use eframe::egui;

use crate::app::{App, Dialogo};

const LARANJA: egui::Color32 = egui::Color32::from_rgb(230, 160, 40);

pub fn modelo(app: &mut App, ui: &mut egui::Ui) {
    let Some(m) = app.modelo.as_ref() else {
        ui.add_space(20.0);
        ui.label("Nenhum modelo aberto. Use Simulação > Abrir modelo para gravar.");
        if ui.button("Abrir modelo…").clicked() {
            app.dialogo = Some(Dialogo::AbrirModelo {
                caminho: app
                    .modelo_sugerido()
                    .map(|c| c.display().to_string())
                    .unwrap_or_default(),
            });
        }
        return;
    };
    let editar = m.pode_editar();
    let pendente = m.pendente();
    let pode_desfazer = m.pode_desfazer();
    ui.heading(format!("Modelo: {}", m.nome()));
    ui.weak(m.arquivo().display().to_string());
    match m.aviso_trava() {
        Some(a) => {
            ui.colored_label(LARANJA, a);
        }
        None => {
            ui.label("A trava é deste app: só ele grava o modelo enquanto estiver aberto aqui.");
        }
    }
    let (mut desfazer, mut gravar, mut fechar, mut tentar) = (false, false, false, false);
    ui.horizontal(|ui| {
        desfazer = ui
            .add_enabled(pode_desfazer, egui::Button::new("Desfazer"))
            .clicked();
        gravar = ui
            .add_enabled(editar && pendente, egui::Button::new("Gravar no modelo"))
            .clicked();
        if !editar {
            tentar = ui.button("Tentar editar").clicked();
        }
        fechar = ui.button("Fechar (solta a trava)").clicked();
    });
    if pendente {
        ui.colored_label(
            LARANJA,
            "Há mudanças aplicadas e não gravadas. O UTSim só as vê depois de \"Gravar no modelo\".",
        );
    }
    ui.separator();
    ui.strong("Passos aplicados");
    if m.passos.is_empty() {
        ui.weak("Nenhum. Aplique a proposta de um ajuste de distribuição ou de uma precisão.");
    }
    for p in &m.passos {
        ui.monospace(p);
    }
    ui.add_space(8.0);
    ui.strong(format!("Replicações do modelo: {}", m.replicacoes()));
    ui.add_space(4.0);
    ui.strong("Campos de distribuição");
    egui::ScrollArea::vertical()
        .id_salt("campos_modelo")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("campos_grade")
                .striped(true)
                .num_columns(2)
                .show(ui, |ui| {
                    for c in m.campos() {
                        ui.label(&c);
                        ui.monospace(m.dist_atual(&c).unwrap_or_else(|| "(vazio)".into()));
                        ui.end_row();
                    }
                });
        });
    if desfazer {
        app.desfazer_modelo();
    }
    if gravar {
        app.gravar_modelo();
    }
    if tentar {
        let ok = app.modelo.as_mut().is_some_and(|m| m.tentar_editar());
        if ok {
            app.sessao
                .avisar("Trava tomada: o modelo está aberto para edição.");
        } else if let Some(a) = app.modelo.as_ref().and_then(|m| m.aviso_trava()) {
            app.sessao.falhar(a);
        }
    }
    if fechar {
        app.fechar_modelo();
    }
}
