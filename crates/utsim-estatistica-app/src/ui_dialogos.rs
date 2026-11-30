//! As janelas de diálogo: o formulário de cada análise, a importação e as operações de dados.

use crate::texto::{fx, tx, vx};
use std::path::PathBuf;

use eframe::egui;

use crate::analise::{Pedido, TipoCampo, Valor};
use crate::app::{App, Dialogo};
use crate::planilha::{Operador, Planilha, Tipo};

/// Uma caixa de escolha de coluna (`numerica`: só as de números).
fn escolher_coluna(
    ui: &mut egui::Ui,
    id: impl egui::AsIdSalt,
    p: &Planilha,
    numerica: bool,
    v: &mut Option<String>,
) {
    egui::ComboBox::from_id_salt(id)
        .width(200.0)
        .selected_text(
            v.clone()
                .unwrap_or_else(|| tx("ui-dialogos-escolha").into()),
        )
        .show_ui(ui, |ui| {
            for c in &p.colunas {
                if numerica && c.tipo != Tipo::Numero {
                    continue;
                }
                ui.selectable_value(
                    v,
                    Some(c.nome.clone()),
                    format!("{} ({})", c.nome, c.tipo.nome()),
                );
            }
        });
}

fn indice_combo(ui: &mut egui::Ui, id: impl egui::AsIdSalt, p: &Planilha, i: &mut usize) {
    let atual = p
        .colunas
        .get(*i)
        .map(|c| c.nome.clone())
        .unwrap_or_default();
    egui::ComboBox::from_id_salt(id)
        .width(200.0)
        .selected_text(atual)
        .show_ui(ui, |ui| {
            for (k, c) in p.colunas.iter().enumerate() {
                ui.selectable_value(i, k, &c.nome);
            }
        });
}

/// O formulário da análise. Devolve `true` quando o pedido está pronto para rodar.
fn formulario(ui: &mut egui::Ui, p: &Planilha, ped: &mut Pedido) -> bool {
    let campos = ped.tipo.campos();
    egui::Grid::new("formulario").num_columns(2).show(ui, |ui| {
        for (k, (c, v)) in campos.iter().zip(ped.valores.iter_mut()).enumerate() {
            ui.label(c.rotulo);
            match (c.tipo, v) {
                (TipoCampo::Coluna { numerica }, Valor::Coluna(sel)) => {
                    escolher_coluna(ui, ("campo", k), p, numerica, sel);
                }
                (TipoCampo::Colunas { numerica, .. }, Valor::Colunas(lista)) => {
                    ui.vertical(|ui| {
                        for col in p
                            .colunas
                            .iter()
                            .filter(|c| !numerica || c.tipo == Tipo::Numero)
                        {
                            let mut m = lista.contains(&col.nome);
                            if ui.checkbox(&mut m, &col.nome).changed() {
                                if m {
                                    lista.push(col.nome.clone());
                                } else {
                                    lista.retain(|x| x != &col.nome);
                                }
                            }
                        }
                    });
                }
                (TipoCampo::Numero { .. }, Valor::Numero(x)) => {
                    ui.add(
                        egui::DragValue::new(x)
                            .speed(0.01)
                            .max_decimals(6)
                            .custom_parser(utsim_ui_tema::campos::ler_numero),
                    );
                }
                (TipoCampo::Opcao { opcoes }, Valor::Opcao(i)) => {
                    egui::ComboBox::from_id_salt(("opcao", k))
                        .selected_text(opcoes.get(*i).map_or("", |o| tx(o)))
                        .show_ui(ui, |ui| {
                            for (j, o) in opcoes.iter().enumerate() {
                                ui.selectable_value(i, j, tx(o));
                            }
                        });
                }
                _ => {
                    ui.label("?");
                }
            }
            ui.end_row();
        }
    });
    match ped.validar(p) {
        Ok(()) => true,
        Err(e) => {
            ui.colored_label(egui::Color32::from_rgb(230, 160, 40), e);
            false
        }
    }
}

pub fn dialogos(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.dialogo.take() else {
        return;
    };
    let mut aberto = true;
    let mut fechar = false;
    let titulo = match &d {
        Dialogo::Analise(p) => p.tipo.titulo().to_string(),
        Dialogo::NovaPlanilha { .. } => tx("ui-dialogos-nova_planilha").into(),
        Dialogo::Importar { .. } => tx("ui-dialogos-importar_csv_ou_xlsx").into(),
        Dialogo::Renomear { .. } => tx("ui-dialogos-renomear_coluna").into(),
        Dialogo::NovaColuna { .. } => tx("ui-dialogos-nova_coluna").into(),
        Dialogo::Empilhar { .. } => tx("ui-dialogos-empilhar_colunas").into(),
        Dialogo::Desempilhar { .. } => tx("ui-dialogos-desempilhar").into(),
        Dialogo::Codificar { .. } => tx("ui-dialogos-codificar").into(),
        Dialogo::Subconjunto { .. } => tx("ui-dialogos-subconjunto").into(),
        Dialogo::Ordenar { .. } => tx("ui-dialogos-ordenar").into(),
        Dialogo::Calculadora { .. } => tx("ui-dialogos-calculadora").into(),
        Dialogo::Qualidade { ferramenta, .. } => fx(
            "ui-dialogos-utsim_qualidade",
            &[("nome", vx(&ferramenta.nome()))],
        ),
        Dialogo::Consolidado { .. } => tx("ui-dialogos-relatorio_consolidado").into(),
        Dialogo::Simulacao { .. } => tx("ui-dialogos-abrir_replicacoes_ou_experimento_do").into(),
        Dialogo::AbrirModelo { .. } => tx("ui-dialogos-abrir_modelo_para_gravar").into(),
        Dialogo::AplicarDist { .. } => tx("ui-dialogos-gravar_a_distribuicao_no_modelo").into(),
        Dialogo::DoeCriar(_) => tx("ui-dialogos-criar_plano_de_experimento").into(),
        Dialogo::DoeRodar(_) => tx("ui-dialogos-rodar_o_plano_no_modelo").into(),
        Dialogo::Gemeo(_) => tx("gemeo-dlg_titulo").into(),
        Dialogo::GemeoAoVivo { .. } => tx("gemeo-dlg_ao_vivo_titulo").into(),
        Dialogo::RespostaQualidade { titulo, .. } => titulo.clone(),
        Dialogo::TrocarPlanilha { .. } => tx("ui-dialogos-mudancas_nao_gravadas").into(),
    };
    egui::Window::new(titulo)
        .collapsible(false)
        .resizable(true)
        .open(&mut aberto)
        .default_width(420.0)
        .show(ctx, |ui| {
            fechar = conteudo(app, ui, &mut d);
        });
    if aberto && !fechar {
        app.dialogo = Some(d);
    }
}

/// O corpo de cada diálogo. Devolve `true` para fechar.
fn conteudo(app: &mut App, ui: &mut egui::Ui, d: &mut Dialogo) -> bool {
    let p = app.planilha.clone();
    match d {
        Dialogo::Analise(ped) => {
            ui.weak(fx("ui-dialogos-planilha", &[("nome", vx(&p.nome))]));
            let pronto = formulario(ui, &p, ped);
            ui.separator();
            ui.add_enabled(pronto, egui::Button::new(tx("ui-dialogos-rodar")))
                .clicked()
                && app.executar(ped)
        }
        Dialogo::TrocarPlanilha { id } => {
            ui.label(fx(
                "ui-dialogos-a_planilha_tem_mudancas_nao_gravadas",
                &[("nome", vx(&p.nome))],
            ));
            let mut fechar = false;
            ui.horizontal(|ui| {
                if ui.button(tx("ui-dialogos-gravar_e_abrir")).clicked() {
                    if app.gravar_planilha() {
                        app.abrir_planilha(id);
                    }
                    fechar = true;
                }
                if ui
                    .button(
                        egui::RichText::new(tx("ui-dialogos-abrir_sem_gravar"))
                            .color(ui.visuals().error_fg_color),
                    )
                    .clicked()
                {
                    app.abrir_planilha(id);
                    fechar = true;
                }
                if ui.button(tx("ui-dialogos-cancelar")).clicked() {
                    fechar = true;
                }
            });
            fechar
        }
        Dialogo::NovaPlanilha { nome } => {
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-nome"));
                ui.text_edit_singleline(nome);
            });
            if app.alterada {
                ui.colored_label(
                    egui::Color32::from_rgb(230, 160, 40),
                    tx("ui-dialogos-a_planilha_aberta_tem_mudancas"),
                );
            }
            if ui.button(tx("ui-dialogos-criar")).clicked() {
                app.nova_planilha(nome);
                return true;
            }
            false
        }
        Dialogo::Importar { caminho, abas, aba } => {
            ui.label(tx("ui-dialogos-caminho_do_arquivo_csv_txt"));
            let r = utsim_ui_tema::arquivos::campo(
                ui,
                caminho,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                tx("ui-dialogos-escolha_a_planilha"),
                &[utsim_ui_tema::arquivos::PLANILHA],
                400.0,
            );
            let c = PathBuf::from(caminho.trim().trim_matches('"'));
            let xlsx = c
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("xlsx") || e.eq_ignore_ascii_case("xlsm"));
            if r.changed() {
                abas.clear();
                *aba = 0;
            }
            if xlsx && abas.is_empty() && c.is_file() {
                *abas = std::fs::read(&c)
                    .ok()
                    .and_then(|b| crate::importar::abas_xlsx(&b).ok())
                    .unwrap_or_default();
            }
            if xlsx && abas.len() > 1 {
                egui::ComboBox::from_id_salt("aba")
                    .selected_text(abas.get(*aba).cloned().unwrap_or_default())
                    .show_ui(ui, |ui| {
                        for (k, n) in abas.iter().enumerate() {
                            ui.selectable_value(aba, k, n);
                        }
                    });
            }
            ui.weak(tx("ui-dialogos-a_primeira_linha_com_texto"));
            if ui
                .add_enabled(c.is_file(), egui::Button::new(tx("ui-dialogos-importar")))
                .clicked()
            {
                let nome_aba = abas.get(*aba).cloned();
                return app.importar(&c, nome_aba.as_deref().filter(|_| xlsx));
            }
            false
        }
        Dialogo::Renomear { col, nome } => {
            ui.text_edit_singleline(nome);
            if ui.button(tx("ui-dialogos-renomear")).clicked() {
                match app.planilha.renomear(*col, nome) {
                    Ok(()) => {
                        app.grade.registrar(p.colunas.clone());
                        app.alterada = true;
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::NovaColuna { nome } => {
            ui.text_edit_singleline(nome);
            if ui.button(tx("ui-dialogos-acrescentar")).clicked() {
                app.grade.registrar(p.colunas.clone());
                let i = app.planilha.inserir_coluna(nome, Tipo::Numero);
                app.grade.ir(crate::grade::Pos::new(0, i), false);
                app.alterada = true;
                return true;
            }
            false
        }
        Dialogo::Empilhar { marcadas, nome } => {
            marcadas.resize(p.colunas.len(), false);
            ui.label(tx("ui-dialogos-colunas_a_empilhar"));
            for (m, c) in marcadas.iter_mut().zip(&p.colunas) {
                ui.checkbox(m, &c.nome);
            }
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-nome_da_coluna_nova"));
                ui.text_edit_singleline(nome);
            });
            if ui.button(tx("ui-dialogos-empilhar")).clicked() {
                let cols: Vec<usize> = marcadas
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| **m)
                    .map(|(i, _)| i)
                    .collect();
                match app.planilha.empilhar(&cols, nome) {
                    Ok(_) => {
                        app.grade.registrar(p.colunas.clone());
                        app.alterada = true;
                        app.sessao.avisar(tx("ui-dialogos-colunas_empilhadas"));
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::Desempilhar { valor, grupo } => {
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-valores"));
                indice_combo(ui, "valor", &p, valor);
            });
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-grupos"));
                indice_combo(ui, "grupo", &p, grupo);
            });
            if ui.button(tx("ui-dialogos-desempilhar")).clicked() {
                match app.planilha.desempilhar(*valor, *grupo) {
                    Ok(v) => {
                        app.grade.registrar(p.colunas.clone());
                        app.alterada = true;
                        app.sessao
                            .avisar(fx("ui-dialogos-colunas_novas", &[("v", vx(&v.len()))]));
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::Codificar { col, codigos, nome } => {
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-coluna"));
                indice_combo(ui, "col", &p, col);
            });
            ui.label(tx("ui-dialogos-um_codigo_por_linha_no"));
            ui.add(
                egui::TextEdit::multiline(codigos)
                    .desired_rows(5)
                    .desired_width(320.0),
            );
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-nome_da_coluna_nova"));
                ui.text_edit_singleline(nome);
            });
            if ui.button(tx("ui-dialogos-codificar")).clicked() {
                let pares: Vec<(String, String)> = codigos
                    .lines()
                    .filter_map(|l| l.split_once('='))
                    .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
                    .collect();
                if pares.is_empty() {
                    app.sessao
                        .falhar(tx("ui-dialogos-escreva_ao_menos_um_codigo"));
                    return false;
                }
                match app.planilha.codificar(*col, &pares, nome) {
                    Ok(_) => {
                        app.grade.registrar(p.colunas.clone());
                        app.alterada = true;
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::Subconjunto { col, op, valor } => {
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-manter_as_linhas_em_que"));
                indice_combo(ui, "col", &p, col);
                egui::ComboBox::from_id_salt("op")
                    .selected_text(op.simbolo())
                    .show_ui(ui, |ui| {
                        for o in Operador::TODOS {
                            ui.selectable_value(op, o, o.simbolo());
                        }
                    });
                ui.add(egui::TextEdit::singleline(valor).desired_width(120.0));
            });
            ui.weak(tx("ui-dialogos-o_subconjunto_vira_uma_planilha"));
            if ui.button(tx("ui-dialogos-criar_subconjunto")).clicked() {
                match app.planilha.subconjunto(*col, *op, valor) {
                    Ok(s) => {
                        let n = s.linhas();
                        app.planilha = s;
                        app.grade = crate::grade::Grade::default();
                        app.alterada = true;
                        app.gravar_planilha();
                        app.sessao.avisar(fx(
                            "ui-dialogos-subconjunto_com_linha_s_gravado",
                            &[("n", vx(&n))],
                        ));
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::Ordenar { col, crescente } => {
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-coluna"));
                indice_combo(ui, "col", &p, col);
                ui.checkbox(crescente, tx("ui-dialogos-crescente"));
            });
            if ui.button(tx("ui-dialogos-ordenar")).clicked() {
                app.grade.registrar(p.colunas.clone());
                app.planilha.ordenar(*col, *crescente);
                app.alterada = true;
                return true;
            }
            false
        }
        Dialogo::Calculadora { expressao, nome } => {
            ui.label(tx("ui-dialogos-expressao_colunas_pelo_nome_nomes"));
            ui.add(egui::TextEdit::singleline(expressao).desired_width(380.0));
            ui.weak(tx("ui-dialogos-abs_raiz_ln_log10_exp"));
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-coluna_de_resultado"));
                ui.text_edit_singleline(nome);
            });
            let previa = crate::calculadora::avaliar(expressao, &p);
            match &previa {
                Ok(v) => {
                    let n = v.iter().flatten().count();
                    ui.weak(fx("ui-dialogos-valor_es_calculado_s", &[("n", vx(&n))]));
                }
                Err(e) if !expressao.trim().is_empty() => {
                    ui.colored_label(egui::Color32::from_rgb(230, 160, 40), e);
                }
                Err(_) => {}
            }
            if ui
                .add_enabled(
                    previa.is_ok(),
                    egui::Button::new(tx("ui-dialogos-calcular")),
                )
                .clicked()
            {
                match app.planilha.calcular(expressao, nome) {
                    Ok(i) => {
                        app.grade.registrar(p.colunas.clone());
                        app.grade.ir(crate::grade::Pos::new(0, i), false);
                        app.alterada = true;
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::DoeCriar(c) => doe_criar(app, ui, c),
        Dialogo::DoeRodar(r) => doe_rodar(app, ui, r),
        Dialogo::RespostaQualidade { resultado, .. } => {
            ui.label(&resultado.conclusao);
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    for (k, t) in resultado.tabelas.iter().enumerate() {
                        crate::ui_resultado::tabela(ui, &format!("resposta_qualidade_{k}"), t);
                    }
                    for a in &resultado.avisos {
                        ui.colored_label(egui::Color32::from_rgb(230, 160, 40), a);
                    }
                });
            ui.separator();
            ui.button(tx("ui-dialogos-fechar")).clicked()
        }
        Dialogo::Qualidade {
            ferramenta,
            marcadas,
        } => {
            marcadas.resize(p.colunas.len(), false);
            ui.label(fx(
                "ui-dialogos-e_feita_no_utsim_qualidade",
                &[("nome", vx(&ferramenta.nome()))],
            ));
            ui.label(ferramenta.onde());
            ui.add_space(4.0);
            ui.weak(tx("ui-dialogos-os_dados_vao_num_csv"));
            ui.label(tx("ui-dialogos-colunas_para_o_csv_na"));
            for (m, c) in marcadas.iter_mut().zip(&p.colunas) {
                ui.checkbox(m, &c.nome);
            }
            let cols: Vec<usize> = marcadas
                .iter()
                .enumerate()
                .filter(|(_, m)| **m)
                .map(|(i, _)| i)
                .collect();
            let instalado = crate::qualidade::localizar().is_some();
            ui.weak(if instalado {
                tx("ui-dialogos-utsim_qualidade_encontrado_neste_computador")
            } else {
                tx("ui-dialogos-utsim_qualidade_nao_encontrado_instale")
            });
            if ui
                .add_enabled(
                    !cols.is_empty(),
                    egui::Button::new(tx("ui-dialogos-abrir_no_qualidade_com_estas")),
                )
                .clicked()
            {
                return app.enviar_qualidade(*ferramenta, &cols).is_some();
            }
            false
        }
        Dialogo::Consolidado { titulo } => {
            ui.horizontal(|ui| {
                ui.label(tx("ui-dialogos-titulo"));
                ui.text_edit_singleline(titulo);
            });
            ui.label(fx(
                "ui-dialogos-analise_s_marcada_s_no",
                &[("marcadas", vx(&app.marcadas.len()))],
            ));
            if ui
                .add_enabled(
                    !app.marcadas.is_empty(),
                    egui::Button::new(tx("ui-dialogos-gravar_html_e_pdf")),
                )
                .clicked()
            {
                return app.relatorio_consolidado(titulo).is_some();
            }
            false
        }
        Dialogo::Simulacao {
            caminho,
            replicacoes,
            medicoes,
        } => {
            ui.label(tx("ui-dialogos-arquivo_ron_do_utsim_um"));
            utsim_ui_tema::arquivos::campo(
                ui,
                caminho,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                tx("ui-dialogos-escolha_o_modelo_do_utsim"),
                &[utsim_ui_tema::arquivos::RON],
                400.0,
            );
            let c = PathBuf::from(caminho.trim().trim_matches('"'));
            let tipo = c
                .is_file()
                .then(|| crate::simulacao::tipo_arquivo(&c).ok())
                .flatten();
            match tipo {
                Some(crate::simulacao::TipoArquivo::Modelo) => {
                    ui.horizontal(|ui| {
                        ui.label(tx("ui-dialogos-replicacoes_vazio_as_do_modelo"));
                        ui.add(egui::TextEdit::singleline(replicacoes).desired_width(60.0));
                    });
                    ui.radio_value(
                        medicoes,
                        false,
                        tx("ui-dialogos-indicadores_uma_linha_por_replicacao"),
                    );
                    ui.radio_value(
                        medicoes,
                        true,
                        tx("ui-dialogos-medicoes_de_qualidade_uma_linha"),
                    );
                }
                Some(crate::simulacao::TipoArquivo::Experimento) => {
                    ui.weak(tx("ui-dialogos-uma_linha_por_cenario_e"));
                }
                None if c.is_file() => {
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 160, 40),
                        tx("ui-dialogos-o_arquivo_nao_e_um"),
                    );
                }
                None => {}
            }
            ui.weak(tx("ui-dialogos-a_planilha_fica_com_a"));
            let reps = replicacoes.trim().parse::<u32>().ok().filter(|r| *r > 0);
            if ui
                .add_enabled(
                    tipo.is_some(),
                    egui::Button::new(tx("ui-dialogos-simular_e_abrir")),
                )
                .clicked()
            {
                let leitura = if *medicoes {
                    crate::simulacao::Leitura::Medicoes
                } else {
                    crate::simulacao::Leitura::Indicadores
                };
                app.simular_em_fundo(c, reps, leitura);
                return true;
            }
            false
        }
        Dialogo::Gemeo(a) => {
            use crate::gemeo::Leitura;
            ui.label(tx("gemeo-dlg_pasta"));
            utsim_ui_tema::arquivos::campo(
                ui,
                &mut a.gravacao,
                utsim_ui_tema::arquivos::Tipo::Pasta,
                tx("gemeo-dlg_escolha_a_pasta"),
                &[],
                400.0,
            );
            // A pasta só é olhada de novo quando o texto muda.
            let visto = a.olhar().clone();
            match &visto.sessao {
                Some(s) => {
                    ui.weak(fx("gemeo-dlg_sessao", &[("sessao", vx(s))]));
                }
                None if visto.existe => {
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 160, 40),
                        tx("gemeo-dlg_sem_sessao"),
                    );
                }
                None => {}
            }
            ui.add_space(4.0);
            ui.label(tx("gemeo-dlg_o_que_ler"));
            ui.radio_value(
                &mut a.leitura,
                Leitura::Janelas,
                tx("gemeo-dlg_kpis_por_janela"),
            );
            ui.radio_value(&mut a.leitura, Leitura::Leituras, tx("gemeo-dlg_leituras"));
            ui.radio_value(
                &mut a.leitura,
                Leitura::RealSimulado,
                tx("gemeo-dlg_real_e_simulado"),
            );
            match a.leitura {
                Leitura::Janelas => {}
                Leitura::Leituras => {
                    ui.horizontal(|ui| {
                        ui.label(tx("gemeo-dlg_filtro"));
                        ui.add(egui::TextEdit::singleline(&mut a.filtro).desired_width(140.0));
                    });
                }
                Leitura::RealSimulado => {
                    ui.label(tx("gemeo-dlg_modelo"));
                    utsim_ui_tema::arquivos::campo(
                        ui,
                        &mut a.modelo,
                        utsim_ui_tema::arquivos::Tipo::Abrir,
                        tx("ui-dialogos-escolha_o_modelo_do_utsim"),
                        &[utsim_ui_tema::arquivos::RON],
                        400.0,
                    );
                    if a.modelo.trim().is_empty()
                        && let Some(m) = &visto.modelo
                    {
                        ui.weak(fx(
                            "gemeo-dlg_modelo_achado",
                            &[("modelo", vx(&m.display()))],
                        ));
                    }
                    ui.horizontal(|ui| {
                        ui.label(tx("gemeo-dlg_replicacoes"));
                        ui.add(egui::TextEdit::singleline(&mut a.replicacoes).desired_width(60.0));
                    });
                }
            }
            ui.add_space(4.0);
            ui.weak(tx("gemeo-dlg_so_leitura"));
            // As leituras abrem também de um `.jsonl` solto.
            let pronto = app.lendo_gemeo.is_none()
                && (visto.sessao.is_some() || (visto.arquivo && a.leitura == Leitura::Leituras));
            if ui
                .add_enabled(pronto, egui::Button::new(tx("gemeo-dlg_abrir")))
                .clicked()
            {
                app.gemeo_em_fundo(a.clone());
                return true;
            }
            false
        }
        Dialogo::GemeoAoVivo { endereco } => {
            ui.label(tx("gemeo-dlg_endereco"));
            ui.add(egui::TextEdit::singleline(endereco).desired_width(300.0));
            ui.add_space(4.0);
            ui.weak(tx("gemeo-dlg_ao_vivo_explica"));
            if ui
                .add_enabled(
                    !endereco.trim().is_empty(),
                    egui::Button::new(tx("gemeo-dlg_acompanhar")),
                )
                .clicked()
            {
                app.acompanhar_painel(endereco);
                return true;
            }
            false
        }
        Dialogo::AbrirModelo { caminho } => {
            ui.label(tx("ui-dialogos-modelo_ron_do_utsim_que"));
            utsim_ui_tema::arquivos::campo(
                ui,
                caminho,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                tx("ui-dialogos-escolha_o_modelo_do_utsim"),
                &[utsim_ui_tema::arquivos::RON],
                400.0,
            );
            let c = PathBuf::from(caminho.trim().trim_matches('"'));
            ui.weak(tx("ui-dialogos-o_app_toma_a_trava"));
            if ui
                .add_enabled(c.is_file(), egui::Button::new(tx("ui-dialogos-abrir")))
                .clicked()
                && app.abrir_modelo(&c)
            {
                app.tela = crate::app::Tela::Modelo;
                return true;
            }
            false
        }
        Dialogo::AplicarDist { campo } => {
            let Some(m) = app.modelo.as_ref() else {
                ui.label(tx("ui-dialogos-nenhum_modelo_aberto"));
                return false;
            };
            let campos = m.campos();
            let ron = app
                .atual
                .as_ref()
                .and_then(|a| match &a.resultado.proposta {
                    Some(crate::analise::Proposta::Dist { ron, .. }) => Some(ron.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            ui.label(fx("ui-dialogos-distribuicao", &[("ron", vx(&ron))]));
            if campos.is_empty() {
                ui.label(tx("ui-dialogos-o_modelo_nao_tem_campos"));
                return false;
            }
            *campo = (*campo).min(campos.len() - 1);
            egui::ComboBox::from_id_salt("campo_dist")
                .width(300.0)
                .selected_text(&campos[*campo])
                .show_ui(ui, |ui| {
                    for (k, c) in campos.iter().enumerate() {
                        ui.selectable_value(campo, k, c);
                    }
                });
            ui.weak(fx(
                "ui-dialogos-hoje",
                &[(
                    "vazio",
                    vx(&m
                        .dist_atual(&campos[*campo])
                        .unwrap_or_else(|| "(vazio)".into())),
                )],
            ));
            if let Some(a) = m.aviso_trava() {
                ui.colored_label(egui::Color32::from_rgb(230, 160, 40), a);
            }
            if ui
                .add_enabled(
                    m.pode_editar(),
                    egui::Button::new(tx("ui-dialogos-aplicar_desfaz_na_tela_modelo")),
                )
                .clicked()
            {
                let c = campos[*campo].clone();
                return app.aplicar_proposta(Some(&c));
            }
            false
        }
    }
}

/// DOE > Rodar o plano no modelo: o modelo, as replicações e o campo de cada fator.
fn doe_rodar(app: &mut App, ui: &mut egui::Ui, r: &mut crate::doe::Rodar) -> bool {
    let Some(fatores) = crate::doe::colunas_de_fator(&app.planilha) else {
        ui.label(tx("doe-a_planilha_nao_e_um_plano"));
        return false;
    };
    let nomes: Vec<String> = fatores
        .iter()
        .map(|&i| app.planilha.colunas[i].nome.clone())
        .collect();
    r.campos
        .resize(nomes.len(), crate::doe::CampoModelo::default());
    ui.label(tx("ui-dialogos-modelo_do_utsim"));
    utsim_ui_tema::arquivos::campo(
        ui,
        &mut r.modelo,
        utsim_ui_tema::arquivos::Tipo::Abrir,
        tx("ui-dialogos-escolha_o_modelo_do_utsim"),
        &[utsim_ui_tema::arquivos::RON],
        400.0,
    );
    ui.horizontal(|ui| {
        ui.label(tx("ui-dialogos-replicacoes_por_corrida"));
        ui.add(egui::DragValue::new(&mut r.replicacoes).range(1..=1000));
    });
    egui::Grid::new("doe_rodar")
        .num_columns(4)
        .striped(true)
        .show(ui, |ui| {
            ui.strong(tx("doe-fator"));
            ui.strong(tx("ui-dialogos-campo_do_modelo"));
            ui.strong(tx("ui-dialogos-valor_em_ron"));
            ui.strong(tx("ui-dialogos-inteiro"));
            ui.end_row();
            for (n, c) in nomes.iter().zip(r.campos.iter_mut()) {
                ui.label(n);
                ui.add(
                    egui::TextEdit::singleline(&mut c.chave)
                        .hint_text(tx("ui-dialogos-objeto_campo"))
                        .desired_width(160.0),
                );
                ui.add(egui::TextEdit::singleline(&mut c.valor).desired_width(160.0));
                ui.checkbox(&mut c.inteiro, "");
                ui.end_row();
            }
        });
    ui.weak(fx(
        "ui-dialogos-cada_linha_do_plano_vira_uma_corrida",
        &[("marca", vx(&crate::doe::MARCA_NIVEL))],
    ));
    let caminho = PathBuf::from(r.modelo.trim().trim_matches('"'));
    let pronto = caminho.is_file() && app.simulando.is_none();
    if ui
        .add_enabled(pronto, egui::Button::new(tx("ui-dialogos-rodar_no_modelo")))
        .clicked()
    {
        app.rodar_doe_em_fundo(r.clone());
        return true;
    }
    false
}

/// DOE > Criar plano: o tipo, os fatores, os centros e a semente; mostra o tamanho antes.
fn doe_criar(app: &mut App, ui: &mut egui::Ui, c: &mut crate::doe::Criar) -> bool {
    use crate::doe::{ALFAS, CORRIDAS_PB, PLANOS};
    egui::Grid::new("doe_criar").num_columns(2).show(ui, |ui| {
        ui.label(tx("ui-dialogos-plano"));
        egui::ComboBox::from_id_salt("doe_plano")
            .width(220.0)
            .selected_text(tx(PLANOS[c.plano.min(2)]))
            .show_ui(ui, |ui| {
                for (k, n) in PLANOS.iter().enumerate() {
                    ui.selectable_value(&mut c.plano, k, tx(n));
                }
            });
        ui.end_row();
        let (min, max) = match c.plano {
            0 => (2, 23),
            1 => (2, utsim_doe::MAX_CCD_FACTORS),
            _ => (3, 5),
        };
        c.fatores = c.fatores.clamp(min, max);
        ui.label(tx("ui-dialogos-fatores"));
        ui.add(egui::DragValue::new(&mut c.fatores).range(min..=max));
        ui.end_row();
        ui.label(tx("ui-dialogos-nomes_dos_fatores"));
        ui.add(
            egui::TextEdit::singleline(&mut c.nomes)
                .hint_text(tx("ui-dialogos-separados_por_virgula_vazio_a"))
                .desired_width(220.0),
        );
        ui.end_row();
        ui.label(tx("ui-dialogos-nivel_baixo_no_processo"));
        ui.add(
            egui::TextEdit::singleline(&mut c.baixos)
                .hint_text(tx("ui-dialogos-niveis_separados_por_ponto_e_virgula"))
                .desired_width(220.0),
        );
        ui.end_row();
        ui.label(tx("ui-dialogos-nivel_alto_no_processo"));
        ui.add(
            egui::TextEdit::singleline(&mut c.altos)
                .hint_text(tx("ui-dialogos-niveis_separados_por_ponto_e_virgula"))
                .desired_width(220.0),
        );
        ui.end_row();
        if c.plano == 0 {
            ui.label(tx("ui-dialogos-corridas"));
            let rotulo = |n: usize| {
                if n == 0 {
                    tx("ui-dialogos-o_menor_que_cabe").to_string()
                } else {
                    n.to_string()
                }
            };
            egui::ComboBox::from_id_salt("doe_corridas")
                .width(220.0)
                .selected_text(rotulo(CORRIDAS_PB[c.corridas.min(5)]))
                .show_ui(ui, |ui| {
                    for (k, n) in CORRIDAS_PB.iter().enumerate() {
                        ui.selectable_value(&mut c.corridas, k, rotulo(*n));
                    }
                });
            ui.end_row();
        }
        if c.plano == 1 {
            ui.label(tx("ui-dialogos-pontos_axiais"));
            egui::ComboBox::from_id_salt("doe_alfa")
                .width(220.0)
                .selected_text(tx(ALFAS[c.alfa.min(2)]))
                .show_ui(ui, |ui| {
                    for (k, n) in ALFAS.iter().enumerate() {
                        ui.selectable_value(&mut c.alfa, k, tx(n));
                    }
                });
            ui.end_row();
        }
        ui.label(tx("ui-dialogos-pontos_centrais"));
        ui.add(egui::DragValue::new(&mut c.centros).range(0..=20));
        ui.end_row();
        ui.label(tx("ui-dialogos-semente_da_ordem"));
        ui.add(egui::DragValue::new(&mut c.semente));
        ui.end_row();
    });
    let plano = c.gerar();
    match &plano {
        Ok(d) => {
            let mut t = fx("ui-dialogos-corridas-2", &[("points", vx(&d.points.len()))]);
            if let Some(a) = d.alpha {
                t.push_str(&fx(
                    "ui-dialogos-texto",
                    &[("a", vx(&crate::planilha::fmt(a)))],
                ));
            }
            if d.blocks > 1 {
                t.push_str(&fx("ui-dialogos-blocos", &[("blocks", vx(&d.blocks))]));
            }
            ui.label(t);
            if c.plano == 0 && c.centros == 0 && d.points.len() <= c.fatores + 1 {
                ui.weak(tx("ui-dialogos-sem_graus_de_liberdade_para"));
            }
        }
        Err(e) => {
            ui.colored_label(egui::Color32::from_rgb(230, 160, 40), e);
        }
    }
    ui.weak(tx("ui-dialogos-a_planilha_nova_traz_as"));
    ui.weak(tx("ui-dialogos-com_os_niveis_no_processo"));
    if app.alterada {
        ui.colored_label(
            egui::Color32::from_rgb(230, 160, 40),
            tx("ui-dialogos-a_planilha_aberta_tem_mudancas"),
        );
    }
    ui.add_enabled(
        plano.is_ok(),
        egui::Button::new(tx("ui-dialogos-criar_planilha")),
    )
    .clicked()
        && app.criar_doe(c)
}
