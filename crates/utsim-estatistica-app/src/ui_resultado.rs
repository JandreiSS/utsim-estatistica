//! O resultado de uma análise (números, conclusão, tabelas e gráficos) e o histórico das
//! análises da unidade.

use crate::texto::{fx, tx, vx};
use eframe::egui;
use egui_plot::{
    Bar, BarChart, BoxElem, BoxPlot, BoxSpread, HLine, Legend, Line, Plot, PlotPoints, Points,
};

use crate::analise::{Grafico, Proposta, Tabela};
use crate::app::{App, Dialogo};
use crate::planilha::fmt;

const ALTURA_GRAFICO: f32 = 260.0;

/// Acima disto a tabela desenha só as linhas visíveis, numa rolagem própria.
const LINHAS_GRADE: usize = 50;

pub(crate) fn tabela(ui: &mut egui::Ui, id: &str, t: &Tabela) {
    if !t.titulo.is_empty() {
        ui.strong(&t.titulo);
    }
    if t.linhas.len() > LINHAS_GRADE {
        tabela_longa(ui, id, t);
        return;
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

/// Uma tabela longa (os valores transformados de milhares de linhas, por exemplo): a grade
/// desenharia todas as células a cada quadro; aqui só as linhas à vista são desenhadas, com
/// a largura das colunas fixada pelo texto mais comprido de cada uma.
fn tabela_longa(ui: &mut egui::Ui, id: &str, t: &Tabela) {
    let fonte = egui::TextStyle::Body.resolve(ui.style());
    let letra = fonte.size * 0.62;
    let larguras: Vec<f32> = (0..t.cabecalho.len())
        .map(|j| {
            let n = t
                .linhas
                .iter()
                .filter_map(|l| l.get(j))
                .chain(t.cabecalho.get(j))
                .map(|s| s.chars().count())
                .max()
                .unwrap_or(1);
            (n as f32 * letra + 12.0).clamp(40.0, 320.0)
        })
        .collect();
    // A altura sem o espaçamento: o `show_rows` soma o espaçamento entre as linhas.
    let altura = ui.text_style_height(&egui::TextStyle::Body);
    let linha = |ui: &mut egui::Ui, cel: &[String], forte: bool| {
        ui.horizontal(|ui| {
            for (c, w) in cel.iter().zip(&larguras) {
                let txt = if forte {
                    egui::RichText::new(c).strong()
                } else {
                    egui::RichText::new(c)
                };
                ui.add_sized([*w, altura], egui::Label::new(txt).truncate());
            }
        });
    };
    linha(ui, &t.cabecalho, true);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(altura * 20.0)
        .auto_shrink([false, true])
        .show_rows(ui, altura, t.linhas.len(), |ui, faixa| {
            for l in &t.linhas[faixa] {
                linha(ui, l, false);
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
                p.bar_chart(BarChart::new(tx("ui-resultado-frequencia"), barras));
                if !curva.is_empty() {
                    p.line(Line::new(
                        tx("ui-resultado-esperada_ajuste"),
                        PlotPoints::new(curva),
                    ));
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
                    p.box_plot(BoxPlot::new(tx("ui-resultado-caixas"), elems));
                    if !atipicos.is_empty() {
                        p.points(
                            Points::new(tx("ui-resultado-atipicos"), PlotPoints::new(atipicos))
                                .radius(3.0),
                        );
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
            plot.x_axis_label(tx("ui-resultado-valor"))
                .y_axis_label(tx("ui-resultado-escore_normal"))
                .show(ui, |p| {
                    p.points(
                        Points::new(tx("ui-resultado-dados"), PlotPoints::new(pts)).radius(3.0),
                    );
                    p.line(Line::new(
                        tx("ui-resultado-normal_ajustada"),
                        PlotPoints::new(reta),
                    ));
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
                    p.points(
                        Points::new(tx("ui-resultado-pontos"), PlotPoints::new(pts)).radius(3.0),
                    );
                    if let Some((a, b)) = reta {
                        p.line(Line::new(
                            tx("ui-resultado-minimos_quadrados"),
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
        ui.label(tx("ui-resultado-nenhuma_analise_ainda_escolha_uma"));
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
                ui.weak(fx(
                    "ui-resultado-planilha_origem",
                    &[
                        ("planilha_nome", vx(&reg.planilha_nome)),
                        ("origem", vx(&reg.origem)),
                        ("autor", vx(&reg.autor)),
                        ("data", vx(&reg.data)),
                    ],
                ));
            });
            if let Some(av) = &a.aviso {
                ui.colored_label(egui::Color32::from_rgb(230, 160, 40), av);
            }
            ui.horizontal(|ui| {
                if ui.button(tx("ui-resultado-relatorio_html_e_pdf")).clicked() {
                    app.relatorio_atual();
                }
                if ui
                    .button(tx("ui-resultado-refazer_com_outras_escolhas"))
                    .clicked()
                {
                    app.dialogo = Some(Dialogo::Analise(reg.pedido.clone()));
                }
            });
            ui.separator();
            if !r.conclusao.is_empty() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.strong(tx("ui-resultado-conclusao"));
                    ui.label(&r.conclusao);
                });
                ui.add_space(6.0);
            }
            if let Some(p) = &r.proposta {
                proposta(app, ui, p);
            }
            if !r.colunas.is_empty() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.strong(tx("ui-resultado-gravar_na_planilha"));
                    let nomes: Vec<&str> = r.colunas.iter().map(|c| c.nome.as_str()).collect();
                    ui.label(fx(
                        "ui-resultado-colunas_novas",
                        &[("nomes", vx(&nomes.join(", ")))],
                    ));
                    if ui.button(tx("ui-resultado-gravar_as_colunas")).clicked() {
                        app.gravar_colunas();
                    }
                });
                ui.add_space(6.0);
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
                ui.weak(fx("ui-resultado-observacao", &[("n", vx(&n))]));
            }
        });
}

/// A proposta de mudança no modelo (ajuste de distribuição, precisão) e o botão de aplicar.
fn proposta(app: &mut App, ui: &mut egui::Ui, p: &Proposta) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.strong(tx("ui-resultado-gravar_no_modelo_do_utsim"));
        let texto = match p {
            Proposta::Dist { familia, ron } => fx(
                "ui-resultado-distribuicao_escolhida",
                &[("familia", vx(&familia)), ("ron", vx(&ron))],
            ),
            Proposta::Replicacoes(n) => fx("ui-resultado-run_replications", &[("n", vx(&n))]),
            Proposta::Valores(v) => v
                .iter()
                .map(|(k, x)| fx("doe-fator_igual", &[("n", vx(&k)), ("v", vx(&x))]))
                .collect::<Vec<_>>()
                .join("\n"),
        };
        ui.monospace(texto);
        match app.modelo.as_ref() {
            None => {
                ui.weak(tx("ui-resultado-abra_o_modelo_para_aplicar"));
                if ui.button(tx("ui-resultado-abrir_modelo")).clicked() {
                    app.dialogo = Some(Dialogo::AbrirModelo {
                        caminho: app
                            .modelo_sugerido()
                            .map(|c| c.display().to_string())
                            .unwrap_or_default(),
                    });
                }
            }
            Some(m) => {
                ui.weak(fx(
                    "ui-resultado-modelo_aberto",
                    &[("arquivo", vx(&m.arquivo().display()))],
                ));
                if let Some(a) = m.aviso_trava() {
                    ui.colored_label(egui::Color32::from_rgb(230, 160, 40), a);
                }
                let pode = m.pode_editar();
                let clicou = ui
                    .add_enabled(
                        pode,
                        egui::Button::new(tx("ui-resultado-aplicar_ao_modelo")),
                    )
                    .clicked();
                if clicou {
                    match p {
                        Proposta::Dist { .. } => {
                            app.dialogo = Some(Dialogo::AplicarDist { campo: 0 });
                        }
                        Proposta::Replicacoes(_) | Proposta::Valores(_) => {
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
    if app.sessao.unidade.is_none() {
        ui.label(tx("ui-resultado-abra_uma_unidade_na_tela"));
        return;
    }
    let regs = app.historico();
    ui.heading(tx("ui-resultado-historico_de_analises"));
    ui.label(tx("ui-resultado-cada_analise_guarda_a_planilha"));
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                !app.marcadas.is_empty(),
                egui::Button::new(tx("ui-resultado-relatorio_consolidado")),
            )
            .clicked()
        {
            app.dialogo = Some(Dialogo::Consolidado {
                titulo: tx("ui-resultado-relatorio_de_analises").into(),
            });
        }
        ui.weak(fx(
            "ui-resultado-marcada_s",
            &[("marcadas", vx(&app.marcadas.len()))],
        ));
    });
    ui.separator();
    if regs.is_empty() {
        ui.label(tx("ui-resultado-nenhuma_analise_ainda"));
        return;
    }
    let mut rodar = None;
    let mut remover = None;
    // Renomear: (id, nome) ao confirmar; `None` dentro cancela.
    let mut renomear: Option<Option<(String, String)>> = None;
    let mut comecar = None;
    egui::ScrollArea::vertical()
        .id_salt("historico")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("historico_grade")
                .striped(true)
                .num_columns(6)
                .show(ui, |ui| {
                    for h in [
                        "",
                        tx("ui-resultado-analise"),
                        tx("ui-resultado-planilha"),
                        tx("ui-resultado-quando"),
                        tx("ui-resultado-conclusao"),
                        "",
                    ] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for r in regs.iter() {
                        let mut m = app.marcadas.contains(&r.id);
                        if ui.checkbox(&mut m, "").changed() {
                            if m {
                                app.marcadas.insert(r.id.clone());
                            } else {
                                app.marcadas.remove(&r.id);
                            }
                        }
                        match &mut app.renomeando {
                            Some((id, texto)) if *id == r.id => {
                                let e = ui.add(
                                    egui::TextEdit::singleline(texto)
                                        .id_salt(("renomear", &r.id))
                                        .desired_width(220.0),
                                );
                                if !e.has_focus() && !e.lost_focus() {
                                    e.request_focus();
                                }
                                if e.lost_focus() {
                                    renomear = Some(
                                        ui.input(|i| !i.key_pressed(egui::Key::Escape))
                                            .then(|| (id.clone(), texto.clone())),
                                    );
                                }
                            }
                            _ => {
                                if ui
                                    .add(egui::Label::new(&r.titulo).sense(egui::Sense::click()))
                                    .on_hover_text(tx("ui-resultado-renomear_dica"))
                                    .double_clicked()
                                {
                                    comecar = Some(r.id.clone());
                                }
                            }
                        }
                        ui.label(&r.planilha_nome);
                        ui.label(format!("{} · {}", r.data, r.autor));
                        ui.add(egui::Label::new(&r.conclusao).wrap());
                        ui.horizontal(|ui| {
                            // Sem a planilha (apagada), não há o que rodar de novo.
                            let existe = app.lista.iter().any(|(i, _)| *i == r.planilha_id);
                            if ui
                                .add_enabled(
                                    existe,
                                    egui::Button::new(tx("ui-resultado-rodar_de_novo")),
                                )
                                .on_disabled_hover_text(tx("ui-resultado-planilha_apagada"))
                                .clicked()
                            {
                                rodar = Some(r.id.clone());
                            }
                            if ui
                                .button(tx("ui-resultado-renomear"))
                                .on_hover_text(tx("ui-resultado-renomear_dica"))
                                .clicked()
                            {
                                comecar = Some(r.id.clone());
                            }
                            if utsim_ui_tema::campos::botao_confirmado_com_aviso(
                                ui,
                                tx("ui-resultado-tirar"),
                                tx("ui-resultado-tirar_aviso"),
                                ("historico", &r.id),
                            ) {
                                remover = Some(r.id.clone());
                            }
                        });
                        ui.end_row();
                    }
                });
        });
    if let Some(id) = comecar
        && let Some(r) = regs.iter().find(|r| r.id == id)
    {
        app.renomeando = Some((id, r.titulo.clone()));
    }
    if let Some(r) = renomear {
        app.renomeando = None;
        if let Some((id, titulo)) = r {
            app.renomear_analise(&id, &titulo);
        }
    }
    if let Some(id) = rodar {
        app.rodar_de_novo(&id);
    }
    if let Some(id) = remover {
        app.remover_do_historico(&id);
    }
}
