//! A tela Modelo: o modelo do UTSim aberto para receber o que a análise decidiu, quem tem
//! a trava, os passos aplicados (com desfazer) e os campos de distribuição.

use crate::texto::{fx, tx, vx};
use eframe::egui;

use crate::app::{App, Dialogo};

const LARANJA: egui::Color32 = egui::Color32::from_rgb(230, 160, 40);

pub fn modelo(app: &mut App, ui: &mut egui::Ui) {
    let Some(m) = app.modelo.as_ref() else {
        ui.add_space(20.0);
        ui.label(tx("ui-modelo-nenhum_modelo_aberto_use_simulacao"));
        if ui.button(tx("ui-modelo-abrir_modelo")).clicked() {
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
    ui.heading(fx("ui-modelo-modelo", &[("nome", vx(&m.nome()))]));
    ui.weak(m.arquivo().display().to_string());
    match m.aviso_trava() {
        Some(a) => {
            ui.colored_label(LARANJA, a);
        }
        None => {
            ui.label(tx("ui-modelo-a_trava_e_deste_app"));
        }
    }
    let (mut desfazer, mut gravar, mut fechar, mut tentar) = (false, false, false, false);
    ui.horizontal(|ui| {
        desfazer = ui
            .add_enabled(pode_desfazer, egui::Button::new(tx("ui-modelo-desfazer")))
            .clicked();
        gravar = ui
            .add_enabled(
                editar && pendente,
                egui::Button::new(tx("ui-modelo-gravar_no_modelo")),
            )
            .clicked();
        if !editar {
            tentar = ui.button(tx("ui-modelo-tentar_editar")).clicked();
        }
        fechar = ui.button(tx("ui-modelo-fechar_solta_a_trava")).clicked();
    });
    if pendente {
        ui.colored_label(LARANJA, tx("ui-modelo-ha_mudancas_aplicadas_e_nao"));
    }
    ui.separator();
    ui.strong(tx("ui-modelo-passos_aplicados"));
    if m.passos.is_empty() {
        ui.weak(tx("ui-modelo-nenhum_aplique_a_proposta_de"));
    }
    for p in &m.passos {
        ui.monospace(p);
    }
    ui.add_space(8.0);
    ui.strong(fx(
        "ui-modelo-replicacoes_do_modelo",
        &[("replicacoes", vx(&m.replicacoes()))],
    ));
    ui.add_space(4.0);
    ui.strong(tx("ui-modelo-campos_de_distribuicao"));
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
                        ui.monospace(
                            m.dist_atual(&c)
                                .unwrap_or_else(|| tx("ui-modelo-vazio").into()),
                        );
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
                .avisar(tx("ui-modelo-trava_tomada_o_modelo_esta"));
        } else if let Some(a) = app.modelo.as_ref().and_then(|m| m.aviso_trava()) {
            app.sessao.falhar(a);
        }
    }
    if fechar {
        app.fechar_modelo();
    }
}
