//! A planilha na tela: cabeçalho com nome e tipo de cada coluna, células editáveis (as que
//! não combinam com o tipo ficam em vermelho) e a lista das planilhas da unidade.

use eframe::egui;

use crate::app::{App, Dialogo};
use crate::planilha::Tipo;

const LARGURA: f32 = 96.0;
const ALTURA: f32 = 22.0;
const VERMELHO: egui::Color32 = egui::Color32::from_rgb(230, 90, 80);

/// As planilhas gravadas na unidade.
pub fn lista(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Planilhas da unidade");
    if app.lista.is_empty() {
        ui.label("Nenhuma planilha ainda. Use Arquivo › Nova planilha ou Importar CSV ou xlsx.");
    }
    let mut abrir = None;
    egui::Grid::new("lista_planilhas")
        .striped(true)
        .num_columns(2)
        .show(ui, |ui| {
            for (id, nome) in &app.lista {
                ui.label(nome);
                if ui.button("Abrir").clicked() {
                    abrir = Some(id.clone());
                }
                ui.end_row();
            }
        });
    ui.horizontal(|ui| {
        if ui.button("Nova planilha").clicked() {
            app.dialogo = Some(Dialogo::NovaPlanilha {
                nome: String::new(),
            });
        }
        if ui.button("Importar CSV ou xlsx").clicked() {
            app.dialogo = Some(Dialogo::Importar {
                caminho: String::new(),
                abas: Vec::new(),
                aba: 0,
            });
        }
    });
    if let Some(id) = abrir {
        app.abrir_planilha(&id);
    }
}

pub fn planilha(app: &mut App, ui: &mut egui::Ui) {
    if app.sessao.unidade.is_none() {
        // Uma planilha aberta por --utsim-abrir aparece mesmo sem unidade; gravar e
        // analisar pedem a unidade.
        let vazia = app
            .planilha
            .colunas
            .iter()
            .all(|c| c.celulas.iter().all(|x| x.trim().is_empty()));
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                egui::Color32::from_rgb(230, 160, 40),
                "Nenhuma unidade aberta: abra ou crie uma para gravar a planilha e analisar.",
            );
            if ui.button("Ir para Unidade").clicked() {
                app.tela = crate::app::Tela::Unidade;
            }
        });
        if vazia {
            return;
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Nome:");
        if ui
            .add(egui::TextEdit::singleline(&mut app.planilha.nome).desired_width(220.0))
            .changed()
        {
            app.alterada = true;
        }
        ui.weak(format!("Origem: {}", app.planilha.origem.texto()));
        if ui.button("Gravar").clicked() {
            app.gravar_planilha();
        }
        if ui.button("+ coluna").clicked() {
            let n = app.planilha.colunas.len();
            app.dialogo = Some(Dialogo::NovaColuna {
                nome: app.planilha.nome_livre(&format!("C{}", n + 1)),
            });
        }
        if ui.button("+ 10 linhas").clicked() {
            app.planilha.adicionar_linhas(10);
        }
    });
    ui.separator();
    app.planilha.igualar();
    let ncol = app.planilha.colunas.len();
    let nlin = app.planilha.linhas();
    let invalidas: Vec<Vec<usize>> = (0..ncol).map(|c| app.planilha.invalidas(c)).collect();
    let mut acao: Option<(usize, &'static str)> = None;
    egui::ScrollArea::horizontal()
        .id_salt("planilha_h")
        .show(ui, |ui| {
            ui.vertical(|ui| {
                // Cabeçalho.
                ui.horizontal(|ui| {
                    ui.add_sized([40.0, ALTURA], egui::Label::new(""));
                    for c in 0..ncol {
                        let col = &mut app.planilha.colunas[c];
                        let sel = app.coluna_sel == Some(c);
                        ui.vertical(|ui| {
                            ui.set_width(LARGURA);
                            let r = ui.add_sized(
                                [LARGURA, ALTURA],
                                egui::Button::selectable(
                                    sel,
                                    egui::RichText::new(&col.nome).strong(),
                                ),
                            );
                            if r.clicked() {
                                app.coluna_sel = Some(c);
                            }
                            r.context_menu(|ui| {
                                if ui.button("Renomear…").clicked() {
                                    acao = Some((c, "renomear"));
                                }
                                if ui.button("Ordenar crescente").clicked() {
                                    acao = Some((c, "ordenar"));
                                }
                                if ui.button("Remover coluna").clicked() {
                                    acao = Some((c, "remover"));
                                }
                            });
                            let antes = col.tipo;
                            egui::ComboBox::from_id_salt(("tipo", c))
                                .width(LARGURA - 8.0)
                                .selected_text(col.tipo.nome())
                                .show_ui(ui, |ui| {
                                    for t in Tipo::TODOS {
                                        ui.selectable_value(&mut col.tipo, t, t.nome());
                                    }
                                });
                            if col.tipo != antes {
                                app.alterada = true;
                            }
                        });
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("planilha_v")
                    .auto_shrink([false, false])
                    .show_rows(ui, ALTURA + 2.0, nlin, |ui, linhas| {
                        for l in linhas {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [40.0, ALTURA],
                                    egui::Label::new(format!("{}", l + 1)),
                                );
                                for (c, inv) in invalidas.iter().enumerate() {
                                    let celula = &mut app.planilha.colunas[c].celulas[l];
                                    let mut te = egui::TextEdit::singleline(celula)
                                        .desired_width(LARGURA - 8.0);
                                    if inv.binary_search(&l).is_ok() {
                                        te = te.text_color(VERMELHO);
                                    }
                                    if ui.add_sized([LARGURA, ALTURA], te).changed() {
                                        app.alterada = true;
                                    }
                                }
                            });
                        }
                    });
            });
        });
    let total_inv: usize = invalidas.iter().map(Vec::len).sum();
    if total_inv > 0 {
        ui.colored_label(
            VERMELHO,
            format!("{total_inv} célula(s) em vermelho não combinam com o tipo da coluna e ficam de fora das contas."),
        );
    }
    if let Some((c, o)) = acao {
        match o {
            "renomear" => {
                app.dialogo = Some(Dialogo::Renomear {
                    col: c,
                    nome: app.planilha.colunas[c].nome.clone(),
                })
            }
            "ordenar" => {
                app.planilha.ordenar(c, true);
                app.alterada = true;
            }
            _ => {
                app.planilha.remover_coluna(c);
                app.coluna_sel = None;
                app.alterada = true;
            }
        }
    }
}
