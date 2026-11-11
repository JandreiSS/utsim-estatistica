//! O resultado de uma análise (números, conclusão, tabelas e gráficos) e o histórico das
//! análises da unidade.

use eframe::egui;
use egui_plot::{
    Bar, BarChart, BoxElem, BoxPlot, BoxSpread, HLine, Legend, Line, Plot, PlotPoints, Points,
};

use crate::analise::{Grafico, Proposta, Tabela};
use crate::app::{App, Dialogo};
use crate::planilha::fmt;

const ALTURA_GRAFICO: f32 = 260.0;

pub(crate) fn tabela(ui: &mut egui::Ui, id: &str, t: &Tabela) {
    if !t.titulo.is_empty() {
        ui.strong(&t.titulo);
    }
    egui::Grid::new(id)
        .striped(true)
        .num_columns(t.cabecalho.len())
        .show(ui, |ui| {
            for h in &t.cabecalho {
                ui.strong(h);
            }
            ui.end_row();
            for l in &t.linhas {
                for c in l {
                    ui.label(c);
                }
                ui.end_row();
            }
        });
    ui.add_space(8.0);
}

pub fn grafico(ui: &mut egui::Ui, id: &str, g: &Grafico) {
    ui.strong(g.titulo());
    let plot = Plot::new(id)
        .height(ALTURA_GRAFICO)
        .legend(Legend::default())
        .allow_scroll(false);
    match g {
        Grafico::Histograma {
            bordas,
            contagens,
            esperadas,
            ..
        } => {
            let barras: Vec<Bar> = contagens
                .iter()
                .enumerate()
                .map(|(i, &n)| {
                    let (a, b) = (bordas[i], bordas[i + 1]);
                    Bar::new(0.5 * (a + b), n as f64).width((b - a) * 0.95)
                })
                .collect();
            let curva: Vec<[f64; 2]> = esperadas
                .iter()
                .enumerate()
                .filter(|(i, _)| i + 1 < bordas.len())
                .map(|(i, e)| [0.5 * (bordas[i] + bordas[i + 1]), *e])
                .collect();
            plot.show(ui, |p| {
                p.bar_chart(BarChart::new("frequência", barras));
                if !curva.is_empty() {
                    p.line(Line::new("esperada (ajuste)", PlotPoints::new(curva)));
                }
            });
        }
        Grafico::Caixas { caixas, .. } => {
            let elems: Vec<BoxElem> = caixas
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    BoxElem::new(
                        i as f64,
                        BoxSpread::new(c.bigode_inf, c.q1, c.mediana, c.q3, c.bigode_sup),
                    )
                    .name(&c.rotulo)
                })
                .collect();
            let atipicos: Vec<[f64; 2]> = caixas
                .iter()
                .enumerate()
                .flat_map(|(i, c)| c.atipicos.iter().map(move |v| [i as f64, *v]))
                .collect();
            let nomes: Vec<String> = caixas.iter().map(|c| c.rotulo.clone()).collect();
            plot.include_x(-0.6)
                .include_x(caixas.len() as f64 - 0.4)
                .x_axis_formatter(move |m, _| {
                    let i = m.value.round();
                    if (m.value - i).abs() < 1e-6 && i >= 0.0 {
                        nomes.get(i as usize).cloned().unwrap_or_default()
                    } else {
                        String::new()
                    }
                })
                .show(ui, |p| {
                    p.box_plot(BoxPlot::new("caixas", elems));
                    if !atipicos.is_empty() {
                        p.points(Points::new("atípicos", PlotPoints::new(atipicos)).radius(3.0));
                    }
                });
        }
        Grafico::ProbNormal {
            pontos,
            media,
            desvio,
            ..
        } => {
            let pts: Vec<[f64; 2]> = pontos.iter().map(|(x, z)| [*x, *z]).collect();
            let (zmin, zmax) = pontos
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (_, z)| {
                    (a.min(*z), b.max(*z))
                });
            let reta: Vec<[f64; 2]> = [zmin, zmax]
                .iter()
                .map(|z| [media + z * desvio, *z])
                .collect();
            plot.x_axis_label("valor")
                .y_axis_label("escore normal")
                .show(ui, |p| {
                    p.points(Points::new("dados", PlotPoints::new(pts)).radius(3.0));
                    p.line(Line::new("normal ajustada", PlotPoints::new(reta)));
                });
        }
        Grafico::Dispersao {
            x, y, pontos, reta, ..
        } => {
            let pts: Vec<[f64; 2]> = pontos.iter().map(|(a, b)| [*a, *b]).collect();
            let (xmin, xmax) = pontos
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (v, _)| {
                    (a.min(*v), b.max(*v))
                });
            plot.x_axis_label(x.clone())
                .y_axis_label(y.clone())
                .show(ui, |p| {
                    p.points(Points::new("pontos", PlotPoints::new(pts)).radius(3.0));
                    if let Some((a, b)) = reta {
                        p.line(Line::new(
                            "mínimos quadrados",
                            PlotPoints::new(vec![[xmin, a + b * xmin], [xmax, a + b * xmax]]),
                        ));
                    }
                });
        }
        Grafico::Linhas {
            barras,
            rotulos,
            series,
            referencias,
            ..
        } => {
            let nomes = rotulos.clone();
            plot.x_axis_formatter(move |m, _| {
                let i = m.value.round();
                if (m.value - i).abs() < 1e-6 && i >= 0.0 {
                    nomes.get(i as usize).cloned().unwrap_or_default()
                } else {
                    String::new()
                }
            })
            .show(ui, |p| {
                let k = series.len().max(1) as f64;
                for (s, (nome, v)) in series.iter().enumerate() {
                    if *barras {
                        let w = 0.8 / k;
                        let b: Vec<Bar> = v
                            .iter()
                            .enumerate()
                            .map(|(i, y)| {
                                Bar::new(i as f64 - 0.4 + w * (s as f64 + 0.5), *y).width(w)
                            })
                            .collect();
                        p.bar_chart(BarChart::new(nome.clone(), b));
                    } else {
                        let pts: Vec<[f64; 2]> = v
                            .iter()
                            .enumerate()
                            .filter(|(_, y)| y.is_finite())
                            .map(|(i, y)| [i as f64, *y])
                            .collect();
                        p.line(Line::new(nome.clone(), PlotPoints::new(pts)));
                    }
                }
                for (nome, y) in referencias {
                    p.hline(HLine::new(nome.clone(), *y));
                }
            });
        }
    }
    ui.add_space(10.0);
}

pub fn resultado(app: &mut App, ui: &mut egui::Ui) {
    let Some(a) = app.atual.clone() else {
        ui.add_space(20.0);
        ui.label("Nenhuma análise ainda. Escolha uma no menu Estatística ou Gráficos.");
        return;
    };
    let reg = &a.registro;
    let r = &a.resultado;
    egui::ScrollArea::vertical()
        .id_salt("resultado")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.heading(&reg.titulo);
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!(
                    "Planilha {} · origem: {} · {} · {}",
                    reg.planilha_nome, reg.origem, reg.autor, reg.data
                ));
            });
            if let Some(av) = &a.aviso {
                ui.colored_label(egui::Color32::from_rgb(230, 160, 40), av);
            }
            ui.horizontal(|ui| {
                if ui.button("Relatório HTML e PDF").clicked() {
                    app.relatorio_atual();
                }
                if ui.button("Refazer com outras escolhas…").clicked() {
                    app.dialogo = Some(Dialogo::Analise(reg.pedido.clone()));
                }
            });
            ui.separator();
            if !r.conclusao.is_empty() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.strong("Conclusão");
                    ui.label(&r.conclusao);
                });
                ui.add_space(6.0);
            }
            if let Some(p) = &r.proposta {
                proposta(app, ui, p);
            }
            if !r.valores.is_empty() {
                egui::Grid::new("valores")
                    .striped(true)
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (l, v) in &r.valores {
                            ui.label(l);
                            ui.monospace(fmt(*v));
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
            }
            for (i, t) in r.tabelas.iter().enumerate() {
                tabela(ui, &format!("tabela_{i}"), t);
            }
            for (i, g) in r.graficos.iter().enumerate() {
                grafico(ui, &format!("grafico_{}_{i}", reg.id), g);
            }
            for n in &r.avisos {
                ui.weak(format!("Observação: {n}"));
            }
        });
}

/// A proposta de mudança no modelo (ajuste de distribuição, precisão) e o botão de aplicar.
fn proposta(app: &mut App, ui: &mut egui::Ui, p: &Proposta) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong("Gravar no modelo do UTSim");
        let texto = match p {
            Proposta::Dist { familia, ron } => {
                format!("Distribuição escolhida ({familia}): {ron}")
            }
            Proposta::Replicacoes(n) => format!("run.replications = {n}"),
        };
        ui.monospace(texto);
        match app.modelo.as_ref() {
            None => {
                ui.weak(
                    "Abra o modelo para aplicar. A mudança vira um passo de desfazer e só vai \
                     ao arquivo quando você grava.",
                );
                if ui.button("Abrir modelo…").clicked() {
                    app.dialogo = Some(Dialogo::AbrirModelo {
                        caminho: app
                            .modelo_sugerido()
                            .map(|c| c.display().to_string())
                            .unwrap_or_default(),
                    });
                }
            }
            Some(m) => {
                ui.weak(format!("Modelo aberto: {}", m.arquivo().display()));
                if let Some(a) = m.aviso_trava() {
                    ui.colored_label(egui::Color32::from_rgb(230, 160, 40), a);
                }
                let pode = m.pode_editar();
                let clicou = ui
                    .add_enabled(pode, egui::Button::new("Aplicar ao modelo…"))
                    .clicked();
                if clicou {
                    match p {
                        Proposta::Dist { .. } => {
                            app.dialogo = Some(Dialogo::AplicarDist { campo: 0 });
                        }
                        Proposta::Replicacoes(_) => {
                            app.aplicar_proposta(None);
                        }
                    }
                }
            }
        }
    });
    ui.add_space(6.0);
}

pub fn historico(app: &mut App, ui: &mut egui::Ui) {
    let Some(u) = app.sessao.unidade.as_ref() else {
        ui.label("Abra uma unidade na tela Início.");
        return;
    };
    let regs = crate::projeto::historico(u);
    ui.heading("Histórico de análises");
    ui.label(
        "Cada análise guarda a planilha e o hash dos dados. \"Rodar de novo\" recalcula com a \
         planilha de agora e avisa se os dados mudaram. Marque análises para o relatório \
         consolidado.",
    );
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                !app.marcadas.is_empty(),
                egui::Button::new("Relatório consolidado…"),
            )
            .clicked()
        {
            app.dialogo = Some(Dialogo::Consolidado {
                titulo: "Relatório de análises".into(),
            });
        }
        ui.weak(format!("{} marcada(s)", app.marcadas.len()));
    });
    ui.separator();
    if regs.is_empty() {
        ui.label("Nenhuma análise ainda.");
        return;
    }
    let mut rodar = None;
    let mut remover = None;
    egui::ScrollArea::vertical()
        .id_salt("historico")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("historico_grade")
                .striped(true)
                .num_columns(6)
                .show(ui, |ui| {
                    for h in ["", "Análise", "Planilha", "Quando", "Conclusão", ""] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for r in &regs {
                        let mut m = app.marcadas.contains(&r.id);
                        if ui.checkbox(&mut m, "").changed() {
                            if m {
                                app.marcadas.insert(r.id.clone());
                            } else {
                                app.marcadas.remove(&r.id);
                            }
                        }
                        ui.label(&r.titulo);
                        ui.label(&r.planilha_nome);
                        ui.label(format!("{} · {}", r.data, r.autor));
                        ui.add(egui::Label::new(&r.conclusao).wrap());
                        ui.horizontal(|ui| {
                            if ui.button("Rodar de novo").clicked() {
                                rodar = Some(r.id.clone());
                            }
                            if ui.small_button("Tirar").clicked() {
                                remover = Some(r.id.clone());
                            }
                        });
                        ui.end_row();
                    }
                });
        });
    if let Some(id) = rodar {
        app.rodar_de_novo(&id);
    }
    if let Some(id) = remover {
        app.remover_do_historico(&id);
    }
}
