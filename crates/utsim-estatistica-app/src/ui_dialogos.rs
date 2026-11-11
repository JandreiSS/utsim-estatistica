//! As janelas de diálogo: o formulário de cada análise, a importação e as operações de dados.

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
        .selected_text(v.clone().unwrap_or_else(|| "(escolha)".into()))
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
                (TipoCampo::Colunas { .. }, Valor::Colunas(lista)) => {
                    ui.vertical(|ui| {
                        for col in p.colunas.iter().filter(|c| c.tipo == Tipo::Numero) {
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
                    ui.add(egui::DragValue::new(x).speed(0.01).max_decimals(6));
                }
                (TipoCampo::Opcao { opcoes }, Valor::Opcao(i)) => {
                    egui::ComboBox::from_id_salt(("opcao", k))
                        .selected_text(opcoes.get(*i).copied().unwrap_or(""))
                        .show_ui(ui, |ui| {
                            for (j, o) in opcoes.iter().enumerate() {
                                ui.selectable_value(i, j, *o);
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
        Dialogo::NovaPlanilha { .. } => "Nova planilha".into(),
        Dialogo::Importar { .. } => "Importar CSV ou xlsx".into(),
        Dialogo::Renomear { .. } => "Renomear coluna".into(),
        Dialogo::NovaColuna { .. } => "Nova coluna".into(),
        Dialogo::Empilhar { .. } => "Empilhar colunas".into(),
        Dialogo::Desempilhar { .. } => "Desempilhar".into(),
        Dialogo::Codificar { .. } => "Codificar".into(),
        Dialogo::Subconjunto { .. } => "Subconjunto".into(),
        Dialogo::Ordenar { .. } => "Ordenar".into(),
        Dialogo::Calculadora { .. } => "Calculadora".into(),
        Dialogo::Qualidade { ferramenta, .. } => format!("{} (UTSim Qualidade)", ferramenta.nome()),
        Dialogo::Consolidado { .. } => "Relatório consolidado".into(),
        Dialogo::Simulacao { .. } => "Abrir replicações ou experimento do UTSim".into(),
        Dialogo::AbrirModelo { .. } => "Abrir modelo para gravar".into(),
        Dialogo::AplicarDist { .. } => "Gravar a distribuição no modelo".into(),
        Dialogo::DoeCriar(_) => "Criar plano de experimento".into(),
        Dialogo::RespostaQualidade { titulo, .. } => titulo.clone(),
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
            ui.weak(format!("Planilha: {}", p.nome));
            let pronto = formulario(ui, &p, ped);
            ui.separator();
            ui.add_enabled(pronto, egui::Button::new("Rodar")).clicked() && app.executar(ped)
        }
        Dialogo::NovaPlanilha { nome } => {
            ui.horizontal(|ui| {
                ui.label("Nome:");
                ui.text_edit_singleline(nome);
            });
            if app.alterada {
                ui.colored_label(
                    egui::Color32::from_rgb(230, 160, 40),
                    "A planilha aberta tem mudanças não gravadas: grave antes, ou elas se perdem.",
                );
            }
            if ui.button("Criar").clicked() {
                app.nova_planilha(nome);
                return true;
            }
            false
        }
        Dialogo::Importar { caminho, abas, aba } => {
            ui.label("Caminho do arquivo (.csv, .txt ou .xlsx):");
            let r = utsim_ui_tema::arquivos::campo(
                ui,
                caminho,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                "Escolha a planilha",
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
            ui.weak(
                "A primeira linha com texto vira o cabeçalho. CSV com ';' usa vírgula decimal; \
                 com ',' usa ponto. O tipo de cada coluna é deduzido e pode ser trocado depois.",
            );
            if ui
                .add_enabled(c.is_file(), egui::Button::new("Importar"))
                .clicked()
            {
                let nome_aba = abas.get(*aba).cloned();
                return app.importar(&c, nome_aba.as_deref().filter(|_| xlsx));
            }
            false
        }
        Dialogo::Renomear { col, nome } => {
            ui.text_edit_singleline(nome);
            if ui.button("Renomear").clicked() {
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
            if ui.button("Acrescentar").clicked() {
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
            ui.label("Colunas a empilhar:");
            for (m, c) in marcadas.iter_mut().zip(&p.colunas) {
                ui.checkbox(m, &c.nome);
            }
            ui.horizontal(|ui| {
                ui.label("Nome da coluna nova:");
                ui.text_edit_singleline(nome);
            });
            if ui.button("Empilhar").clicked() {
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
                        app.sessao.avisar("Colunas empilhadas.");
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::Desempilhar { valor, grupo } => {
            ui.horizontal(|ui| {
                ui.label("Valores:");
                indice_combo(ui, "valor", &p, valor);
            });
            ui.horizontal(|ui| {
                ui.label("Grupos:");
                indice_combo(ui, "grupo", &p, grupo);
            });
            if ui.button("Desempilhar").clicked() {
                match app.planilha.desempilhar(*valor, *grupo) {
                    Ok(v) => {
                        app.grade.registrar(p.colunas.clone());
                        app.alterada = true;
                        app.sessao.avisar(format!("{} colunas novas.", v.len()));
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::Codificar { col, codigos, nome } => {
            ui.horizontal(|ui| {
                ui.label("Coluna:");
                indice_combo(ui, "col", &p, col);
            });
            ui.label("Um código por linha, no formato  valor antigo = valor novo:");
            ui.add(
                egui::TextEdit::multiline(codigos)
                    .desired_rows(5)
                    .desired_width(320.0),
            );
            ui.horizontal(|ui| {
                ui.label("Nome da coluna nova:");
                ui.text_edit_singleline(nome);
            });
            if ui.button("Codificar").clicked() {
                let pares: Vec<(String, String)> = codigos
                    .lines()
                    .filter_map(|l| l.split_once('='))
                    .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
                    .collect();
                if pares.is_empty() {
                    app.sessao
                        .falhar("Escreva ao menos um código (antigo = novo).");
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
                ui.label("Manter as linhas em que");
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
            ui.weak("O subconjunto vira uma planilha nova, gravada na unidade.");
            if ui.button("Criar subconjunto").clicked() {
                match app.planilha.subconjunto(*col, *op, valor) {
                    Ok(s) => {
                        let n = s.linhas();
                        app.planilha = s;
                        app.grade = crate::grade::Grade::default();
                        app.alterada = true;
                        app.gravar_planilha();
                        app.sessao
                            .avisar(format!("Subconjunto com {n} linha(s) gravado."));
                        return true;
                    }
                    Err(e) => app.sessao.falhar(e),
                }
            }
            false
        }
        Dialogo::Ordenar { col, crescente } => {
            ui.horizontal(|ui| {
                ui.label("Coluna:");
                indice_combo(ui, "col", &p, col);
                ui.checkbox(crescente, "crescente");
            });
            if ui.button("Ordenar").clicked() {
                app.grade.registrar(p.colunas.clone());
                app.planilha.ordenar(*col, *crescente);
                app.alterada = true;
                return true;
            }
            false
        }
        Dialogo::Calculadora { expressao, nome } => {
            ui.label("Expressão (colunas pelo nome; nomes com espaço entre aspas simples):");
            ui.add(egui::TextEdit::singleline(expressao).desired_width(380.0));
            ui.weak(
                "+ − × ÷ ^, abs, raiz, ln, log10, exp, arred(x; casas); da coluna inteira: \
                 media, desvio, soma, min, max, n, mediana. Exemplo: (x − media(x)) / desvio(x)",
            );
            ui.horizontal(|ui| {
                ui.label("Coluna de resultado:");
                ui.text_edit_singleline(nome);
            });
            let previa = crate::calculadora::avaliar(expressao, &p);
            match &previa {
                Ok(v) => {
                    let n = v.iter().flatten().count();
                    ui.weak(format!("{n} valor(es) calculado(s)"));
                }
                Err(e) if !expressao.trim().is_empty() => {
                    ui.colored_label(egui::Color32::from_rgb(230, 160, 40), e);
                }
                Err(_) => {}
            }
            if ui
                .add_enabled(previa.is_ok(), egui::Button::new("Calcular"))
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
            ui.button("Fechar").clicked()
        }
        Dialogo::Qualidade {
            ferramenta,
            marcadas,
        } => {
            marcadas.resize(p.colunas.len(), false);
            ui.label(format!(
                "{} é feita no UTSim Qualidade, a tela única da família para essa ferramenta.",
                ferramenta.nome()
            ));
            ui.label(ferramenta.onde());
            ui.add_space(4.0);
            ui.weak(
                "Os dados vão num CSV gravado na unidade (estatistica/para_qualidade/), e o \
                 Qualidade abre um estudo com a ferramenta. Ao fechar o Qualidade, os \
                 indicadores do estudo voltam para cá.",
            );
            ui.label("Colunas para o CSV, na ordem:");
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
                "UTSim Qualidade encontrado neste computador."
            } else {
                "UTSim Qualidade não encontrado: instale pelo launcher. O CSV é gravado mesmo assim."
            });
            if ui
                .add_enabled(
                    !cols.is_empty(),
                    egui::Button::new("Abrir no Qualidade com estas colunas"),
                )
                .clicked()
            {
                return app.enviar_qualidade(*ferramenta, &cols).is_some();
            }
            false
        }
        Dialogo::Consolidado { titulo } => {
            ui.horizontal(|ui| {
                ui.label("Título:");
                ui.text_edit_singleline(titulo);
            });
            ui.label(format!(
                "{} análise(s) marcada(s) no histórico. Cada uma roda de novo com os dados de agora.",
                app.marcadas.len()
            ));
            if ui
                .add_enabled(
                    !app.marcadas.is_empty(),
                    egui::Button::new("Gravar HTML e PDF"),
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
            ui.label("Arquivo .ron do UTSim: um modelo ou um experimento (cenários):");
            utsim_ui_tema::arquivos::campo(
                ui,
                caminho,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                "Escolha o modelo do UTSim",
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
                        ui.label("Replicações (vazio: as do modelo):");
                        ui.add(egui::TextEdit::singleline(replicacoes).desired_width(60.0));
                    });
                    ui.radio_value(
                        medicoes,
                        false,
                        "Indicadores: uma linha por replicação, uma coluna por indicador",
                    );
                    ui.radio_value(
                        medicoes,
                        true,
                        "Medições de qualidade: uma linha por característica medida em cada peça",
                    );
                }
                Some(crate::simulacao::TipoArquivo::Experimento) => {
                    ui.weak(
                        "Uma linha por cenário e replicação, com as colunas dos fatores. Os \
                         cenários usam as mesmas sementes: a comparação pode ser pareada.",
                    );
                }
                None if c.is_file() => {
                    ui.colored_label(
                        egui::Color32::from_rgb(230, 160, 40),
                        "O arquivo não é um modelo nem um experimento do UTSim.",
                    );
                }
                None => {}
            }
            ui.weak(
                "A planilha fica com a origem \"Simulado\", o caminho e o SHA-256 do modelo. \
                 Modelos grandes podem levar alguns minutos.",
            );
            let reps = replicacoes.trim().parse::<u32>().ok().filter(|r| *r > 0);
            if ui
                .add_enabled(tipo.is_some(), egui::Button::new("Simular e abrir"))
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
        Dialogo::AbrirModelo { caminho } => {
            ui.label("Modelo .ron do UTSim que recebe a proposta:");
            utsim_ui_tema::arquivos::campo(
                ui,
                caminho,
                utsim_ui_tema::arquivos::Tipo::Abrir,
                "Escolha o modelo do UTSim",
                &[utsim_ui_tema::arquivos::RON],
                400.0,
            );
            let c = PathBuf::from(caminho.trim().trim_matches('"'));
            ui.weak(
                "O app toma a trava do modelo: enquanto estiver aberto aqui, outro app ou \
                 pessoa só lê. Se alguém já edita, ele abre só para leitura e diz quem.",
            );
            if ui
                .add_enabled(c.is_file(), egui::Button::new("Abrir"))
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
                ui.label("Nenhum modelo aberto.");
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
            ui.label(format!("Distribuição: {ron}"));
            if campos.is_empty() {
                ui.label("O modelo não tem campos de distribuição.");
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
            ui.weak(format!(
                "Hoje: {}",
                m.dist_atual(&campos[*campo])
                    .unwrap_or_else(|| "(vazio)".into())
            ));
            if let Some(a) = m.aviso_trava() {
                ui.colored_label(egui::Color32::from_rgb(230, 160, 40), a);
            }
            if ui
                .add_enabled(
                    m.pode_editar(),
                    egui::Button::new("Aplicar (desfaz na tela Modelo)"),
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

/// DOE > Criar plano: o tipo, os fatores, os centros e a semente; mostra o tamanho antes.
fn doe_criar(app: &mut App, ui: &mut egui::Ui, c: &mut crate::doe::Criar) -> bool {
    use crate::doe::{ALFAS, CORRIDAS_PB, PLANOS};
    egui::Grid::new("doe_criar").num_columns(2).show(ui, |ui| {
        ui.label("Plano");
        egui::ComboBox::from_id_salt("doe_plano")
            .width(220.0)
            .selected_text(PLANOS[c.plano.min(2)])
            .show_ui(ui, |ui| {
                for (k, n) in PLANOS.iter().enumerate() {
                    ui.selectable_value(&mut c.plano, k, *n);
                }
            });
        ui.end_row();
        let (min, max) = match c.plano {
            0 => (2, 23),
            1 => (2, utsim_doe::MAX_CCD_FACTORS),
            _ => (3, 5),
        };
        c.fatores = c.fatores.clamp(min, max);
        ui.label("Fatores");
        ui.add(egui::DragValue::new(&mut c.fatores).range(min..=max));
        ui.end_row();
        ui.label("Nomes dos fatores");
        ui.add(
            egui::TextEdit::singleline(&mut c.nomes)
                .hint_text("separados por vírgula (vazio: A, B, C...)")
                .desired_width(220.0),
        );
        ui.end_row();
        if c.plano == 0 {
            ui.label("Corridas");
            let rotulo = |n: usize| {
                if n == 0 {
                    "o menor que cabe".to_string()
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
            ui.label("Pontos axiais");
            egui::ComboBox::from_id_salt("doe_alfa")
                .width(220.0)
                .selected_text(ALFAS[c.alfa.min(2)])
                .show_ui(ui, |ui| {
                    for (k, n) in ALFAS.iter().enumerate() {
                        ui.selectable_value(&mut c.alfa, k, *n);
                    }
                });
            ui.end_row();
        }
        ui.label("Pontos centrais");
        ui.add(egui::DragValue::new(&mut c.centros).range(0..=20));
        ui.end_row();
        ui.label("Semente da ordem");
        ui.add(egui::DragValue::new(&mut c.semente));
        ui.end_row();
    });
    let plano = c.gerar();
    match &plano {
        Ok(d) => {
            let mut t = format!("{} corridas", d.points.len());
            if let Some(a) = d.alpha {
                t.push_str(&format!(", α = {}", crate::planilha::fmt(a)));
            }
            if d.blocks > 1 {
                t.push_str(&format!(", {} blocos", d.blocks));
            }
            ui.label(t);
            if c.plano == 0 && c.centros == 0 && d.points.len() <= c.fatores + 1 {
                ui.weak(
                    "Sem graus de liberdade para o erro: acrescente pontos centrais ou mais corridas para analisar os efeitos.",
                );
            }
        }
        Err(e) => {
            ui.colored_label(egui::Color32::from_rgb(230, 160, 40), e);
        }
    }
    ui.weak(
        "A planilha nova traz as corridas em ordem de execução, os fatores codificados (−1 e +1 nos níveis baixo e alto, 0 no centro) e a coluna Resposta para preencher.",
    );
    if app.alterada {
        ui.colored_label(
            egui::Color32::from_rgb(230, 160, 40),
            "A planilha aberta tem mudanças não gravadas: grave antes, ou elas se perdem.",
        );
    }
    ui.add_enabled(plano.is_ok(), egui::Button::new("Criar planilha"))
        .clicked()
        && app.criar_doe(c)
}
