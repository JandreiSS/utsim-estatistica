//! A janela: menus, telas (unidade, planilha, resultado, histórico) e as ações, que também
//! servem aos testes sem janela.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use eframe::egui;
use utsim_posto_ui::{Sessao, TelaInicial};

use crate::analise::{self, Grupo, Pedido, Resultado, Tipo};
use crate::planilha::{Operador, Planilha};
use crate::projeto::{self, Registro};
use crate::qualidade::Ferramenta;
use crate::relatorio::{self, Item};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tela {
    Unidade,
    Planilha,
    Resultado,
    Historico,
}

/// A janela de diálogo aberta.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialogo {
    Analise(Pedido),
    NovaPlanilha {
        nome: String,
    },
    Importar {
        caminho: String,
        abas: Vec<String>,
        aba: usize,
    },
    Renomear {
        col: usize,
        nome: String,
    },
    NovaColuna {
        nome: String,
    },
    Empilhar {
        marcadas: Vec<bool>,
        nome: String,
    },
    Desempilhar {
        valor: usize,
        grupo: usize,
    },
    Codificar {
        col: usize,
        codigos: String,
        nome: String,
    },
    Subconjunto {
        col: usize,
        op: Operador,
        valor: String,
    },
    Ordenar {
        col: usize,
        crescente: bool,
    },
    Calculadora {
        expressao: String,
        nome: String,
    },
    Qualidade {
        ferramenta: Ferramenta,
        marcadas: Vec<bool>,
    },
    Consolidado {
        titulo: String,
    },
}

/// O resultado mostrado.
#[derive(Clone, Debug)]
pub struct Atual {
    pub registro: Registro,
    pub resultado: Resultado,
    /// Aviso de "rodar de novo" quando os dados mudaram.
    pub aviso: Option<String>,
}

pub struct App {
    pub sessao: Sessao,
    pub tela: Tela,
    pub inicial: TelaInicial,
    /// A planilha aberta.
    pub planilha: Planilha,
    /// Mudou desde a última gravação.
    pub alterada: bool,
    /// As planilhas da unidade (id e nome).
    pub lista: Vec<(String, String)>,
    pub dialogo: Option<Dialogo>,
    pub atual: Option<Atual>,
    /// Análises marcadas no histórico para o consolidado.
    pub marcadas: BTreeSet<String>,
    /// Os últimos arquivos gravados (relatórios, CSV), para a barra de estado.
    pub gravados: Vec<PathBuf>,
    /// Coluna selecionada na planilha.
    pub coluna_sel: Option<usize>,
    /// Abre outros programas da família (o UTSim Qualidade). Os testes desligam.
    pub abrir_apps: bool,
    versao_lida: u64,
}

/// O arquivo de configuração do app (`.../UTSim/estatistica.json`).
pub fn arquivo_config() -> Option<PathBuf> {
    utsim_posto_ui::sessao::arquivo_padrao().map(|p| p.with_file_name("estatistica.json"))
}

impl App {
    pub fn new(config: Option<PathBuf>) -> App {
        App {
            sessao: Sessao::nova(config),
            tela: Tela::Unidade,
            inicial: TelaInicial::default(),
            planilha: Planilha::nova("Planilha 1", 30),
            alterada: false,
            lista: Vec::new(),
            dialogo: None,
            atual: None,
            marcadas: BTreeSet::new(),
            gravados: Vec::new(),
            coluna_sel: None,
            abrir_apps: true,
            versao_lida: u64::MAX,
        }
    }

    fn autor(&self) -> String {
        self.sessao
            .unidade
            .as_ref()
            .map(|u| u.autor().to_string())
            .unwrap_or_default()
    }

    /// Relê a lista de planilhas quando a unidade muda.
    pub fn sincronizar(&mut self) {
        if self.versao_lida == self.sessao.versao {
            return;
        }
        self.versao_lida = self.sessao.versao;
        self.lista = self
            .sessao
            .unidade
            .as_ref()
            .map(projeto::planilhas)
            .unwrap_or_default();
    }

    fn recarregar_lista(&mut self) {
        self.versao_lida = u64::MAX;
        self.sincronizar();
    }

    // --- planilhas -----------------------------------------------------------------------

    pub fn nova_planilha(&mut self, nome: &str) {
        let nome = if nome.trim().is_empty() {
            format!("Planilha {}", self.lista.len() + 1)
        } else {
            nome.trim().to_string()
        };
        self.planilha = Planilha::nova(&nome, 30);
        self.alterada = true;
        self.coluna_sel = None;
        self.tela = Tela::Planilha;
        self.sessao
            .avisar(format!("Planilha '{nome}' criada (ainda não gravada)."));
    }

    /// Grava a planilha aberta na unidade.
    pub fn gravar_planilha(&mut self) -> bool {
        let Some(u) = self.sessao.unidade.as_ref() else {
            self.sessao.falhar("Abra uma unidade para gravar.");
            return false;
        };
        let mut p = self.planilha.clone();
        p.aparar();
        match projeto::gravar_planilha(u, &mut p) {
            Ok(_) => {
                self.planilha.id = p.id;
                self.alterada = false;
                self.sessao
                    .avisar(format!("Planilha '{}' gravada.", self.planilha.nome));
                self.recarregar_lista();
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    pub fn abrir_planilha(&mut self, id: &str) -> bool {
        let Some(u) = self.sessao.unidade.as_ref() else {
            return false;
        };
        match projeto::ler_planilha(u, id) {
            Ok(mut p) => {
                let extra = 20usize.saturating_sub(p.linhas());
                p.adicionar_linhas(extra.max(5));
                self.sessao.avisar(format!("Planilha '{}' aberta.", p.nome));
                self.planilha = p;
                self.alterada = false;
                self.coluna_sel = None;
                self.tela = Tela::Planilha;
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Importa um CSV ou xlsx como planilha nova e grava na unidade.
    pub fn importar(&mut self, caminho: &Path, aba: Option<&str>) -> bool {
        match crate::importar::arquivo(caminho, aba) {
            Ok(mut p) => {
                p.adicionar_linhas(5);
                let (l, c) = (p.linhas() - 5, p.colunas.len());
                self.planilha = p;
                self.alterada = true;
                self.coluna_sel = None;
                self.tela = Tela::Planilha;
                let ok = self.gravar_planilha();
                if ok {
                    self.sessao.avisar(format!(
                        "Importadas {l} linhas e {c} colunas de {}.",
                        caminho.display()
                    ));
                }
                ok
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    // --- análises ------------------------------------------------------------------------

    /// Roda a análise sobre a planilha aberta, grava no histórico e mostra o resultado.
    pub fn executar(&mut self, pedido: &Pedido) -> bool {
        if self.sessao.unidade.is_none() {
            self.sessao.falhar("Abra uma unidade antes de analisar.");
            return false;
        }
        // O histórico cita a planilha gravada.
        if (self.alterada || self.planilha.id.is_empty()) && !self.gravar_planilha() {
            return false;
        }
        let mut p = self.planilha.clone();
        p.aparar();
        let r = match analise::executar(pedido, &p) {
            Ok(r) => r,
            Err(e) => {
                self.sessao.falhar(format!("{}: {e}", pedido.tipo.titulo()));
                return false;
            }
        };
        let mut reg =
            projeto::registro(pedido, &p, &r, &self.autor(), &utsim_posto_ui::util::hoje());
        let u = self.sessao.unidade.as_mut().expect("unidade");
        match projeto::registrar(u, &reg) {
            Ok(id) => reg.id = id,
            Err(e) => {
                self.sessao.falhar(e);
                return false;
            }
        }
        self.sessao.mudou();
        self.sessao.avisar(format!(
            "{} feita e guardada no histórico.",
            pedido.tipo.titulo()
        ));
        self.atual = Some(Atual {
            registro: reg,
            resultado: r,
            aviso: None,
        });
        self.tela = Tela::Resultado;
        true
    }

    /// Roda de novo uma análise do histórico.
    pub fn rodar_de_novo(&mut self, id: &str) -> bool {
        let Some(u) = self.sessao.unidade.as_ref() else {
            return false;
        };
        let Some(reg) = projeto::historico(u).into_iter().find(|r| r.id == id) else {
            self.sessao.falhar("análise não encontrada no histórico");
            return false;
        };
        match projeto::rodar_de_novo(u, &reg) {
            Ok(x) => {
                let aviso = x.mudou.then(|| {
                    "Os dados da planilha mudaram desde a análise original: os números abaixo são \
                     os de agora."
                        .to_string()
                });
                self.sessao
                    .avisar(format!("'{}' rodada de novo.", reg.titulo));
                self.atual = Some(Atual {
                    registro: reg,
                    resultado: x.resultado,
                    aviso,
                });
                self.tela = Tela::Resultado;
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    pub fn remover_do_historico(&mut self, id: &str) {
        if let Some(u) = self.sessao.unidade.as_mut() {
            let r = projeto::remover(u, id);
            self.sessao.resultado(r, "Análise tirada do histórico.");
            self.marcadas.remove(id);
        }
    }

    // --- relatórios ----------------------------------------------------------------------

    fn nome_unidade(&self) -> String {
        self.sessao
            .unidade
            .as_ref()
            .map(|u| u.manifesto.nome.clone())
            .unwrap_or_default()
    }

    /// HTML e PDF do resultado mostrado, em `relatorios/` da unidade.
    pub fn relatorio_atual(&mut self) -> Option<(PathBuf, PathBuf)> {
        let a = self.atual.as_ref()?;
        let u = self.sessao.unidade.as_ref()?;
        let doc = relatorio::documento(
            &Item {
                registro: &a.registro,
                resultado: &a.resultado,
            },
            &u.manifesto.nome,
        );
        let nome = format!("estatistica_{}_{}", a.registro.titulo, a.registro.id);
        let r = projeto::gravar_relatorio(u, &nome, &doc, &utsim_posto_ui::util::hoje());
        self.registrar_gravacao(r)
    }

    /// O consolidado das análises marcadas no histórico (cada uma rodada de novo).
    pub fn relatorio_consolidado(&mut self, titulo: &str) -> Option<(PathBuf, PathBuf)> {
        let u = self.sessao.unidade.as_ref()?;
        let regs: Vec<Registro> = projeto::historico(u)
            .into_iter()
            .filter(|r| self.marcadas.contains(&r.id))
            .rev()
            .collect();
        if regs.is_empty() {
            self.sessao
                .falhar("Marque no histórico as análises do relatório.");
            return None;
        }
        let mut res = Vec::new();
        for r in &regs {
            match projeto::rodar_de_novo(u, r) {
                Ok(x) => res.push(x.resultado),
                Err(e) => {
                    self.sessao.falhar(format!("{}: {e}", r.titulo));
                    return None;
                }
            }
        }
        let itens: Vec<Item> = regs
            .iter()
            .zip(&res)
            .map(|(registro, resultado)| Item {
                registro,
                resultado,
            })
            .collect();
        let titulo = if titulo.trim().is_empty() {
            "Relatório de análises".to_string()
        } else {
            titulo.trim().to_string()
        };
        let hoje = utsim_posto_ui::util::hoje();
        let doc =
            relatorio::consolidado(&itens, &titulo, &self.nome_unidade(), &self.autor(), &hoje);
        let r = projeto::gravar_relatorio(u, &format!("estatistica_{titulo}"), &doc, &hoje);
        self.registrar_gravacao(r)
    }

    fn registrar_gravacao(
        &mut self,
        r: Result<(PathBuf, PathBuf), String>,
    ) -> Option<(PathBuf, PathBuf)> {
        match r {
            Ok((h, p)) => {
                self.sessao.avisar(format!(
                    "Relatório gravado: {} e {}",
                    h.display(),
                    p.display()
                ));
                self.gravados = vec![h.clone(), p.clone()];
                Some((h, p))
            }
            Err(e) => {
                self.sessao.falhar(e);
                None
            }
        }
    }

    /// Grava as colunas num CSV para o UTSim Qualidade e tenta abrir o Qualidade.
    pub fn enviar_qualidade(&mut self, f: Ferramenta, cols: &[usize]) -> Option<PathBuf> {
        let raiz = self.sessao.unidade.as_ref()?.raiz().to_path_buf();
        let texto = match crate::qualidade::csv(&self.planilha, cols) {
            Ok(t) => t,
            Err(e) => {
                self.sessao.falhar(e);
                return None;
            }
        };
        let nome = format!("{}_{}", f.chave(), self.planilha.nome);
        match crate::qualidade::gravar_csv(&raiz, &nome, &texto) {
            Ok(c) => {
                let aberto = if self.abrir_apps {
                    crate::qualidade::abrir()
                } else {
                    Err("abrir o UTSim Qualidade está desligado".into())
                };
                let msg = match aberto {
                    Ok(()) => format!(
                        "CSV gravado em {}; o UTSim Qualidade foi aberto.",
                        c.display()
                    ),
                    Err(e) => format!("CSV gravado em {}. {e}.", c.display()),
                };
                self.sessao.avisar(msg);
                self.gravados = vec![c.clone()];
                Some(c)
            }
            Err(e) => {
                self.sessao.falhar(e);
                None
            }
        }
    }

    // --- desenho -------------------------------------------------------------------------

    fn menus(&mut self, ui: &mut egui::Ui) {
        let aberta = self.sessao.unidade.is_some();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Arquivo", |ui| {
                if ui.button("Unidade…").clicked() {
                    self.tela = Tela::Unidade;
                }
                ui.add_enabled_ui(aberta, |ui| {
                    if ui.button("Nova planilha…").clicked() {
                        self.dialogo = Some(Dialogo::NovaPlanilha {
                            nome: String::new(),
                        });
                    }
                    if ui.button("Importar CSV ou xlsx…").clicked() {
                        self.dialogo = Some(Dialogo::Importar {
                            caminho: String::new(),
                            abas: Vec::new(),
                            aba: 0,
                        });
                    }
                    if ui.button("Gravar planilha").clicked() {
                        self.gravar_planilha();
                    }
                    ui.menu_button("Abrir planilha", |ui| {
                        if self.lista.is_empty() {
                            ui.weak("Nenhuma planilha gravada.");
                        }
                        for (id, nome) in self.lista.clone() {
                            if ui.button(&nome).clicked() {
                                self.abrir_planilha(&id);
                            }
                        }
                    });
                });
                ui.separator();
                if ui.button("Sair").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.add_enabled_ui(aberta, |ui| {
                ui.menu_button("Dados", |ui| {
                    let n = self.planilha.colunas.len();
                    if ui.button("Nova coluna…").clicked() {
                        self.dialogo = Some(Dialogo::NovaColuna {
                            nome: self.planilha.nome_livre(&format!("C{}", n + 1)),
                        });
                    }
                    if ui.button("Acrescentar 10 linhas").clicked() {
                        self.planilha.adicionar_linhas(10);
                    }
                    ui.separator();
                    if ui.button("Empilhar colunas…").clicked() {
                        self.dialogo = Some(Dialogo::Empilhar {
                            marcadas: vec![false; n],
                            nome: "Empilhado".into(),
                        });
                    }
                    if ui.button("Desempilhar…").clicked() {
                        self.dialogo = Some(Dialogo::Desempilhar {
                            valor: 0,
                            grupo: n.saturating_sub(1),
                        });
                    }
                    if ui.button("Codificar…").clicked() {
                        self.dialogo = Some(Dialogo::Codificar {
                            col: self.coluna_sel.unwrap_or(0),
                            codigos: String::new(),
                            nome: String::new(),
                        });
                    }
                    if ui.button("Subconjunto…").clicked() {
                        self.dialogo = Some(Dialogo::Subconjunto {
                            col: self.coluna_sel.unwrap_or(0),
                            op: Operador::Igual,
                            valor: String::new(),
                        });
                    }
                    if ui.button("Ordenar…").clicked() {
                        self.dialogo = Some(Dialogo::Ordenar {
                            col: self.coluna_sel.unwrap_or(0),
                            crescente: true,
                        });
                    }
                    if ui.button("Calculadora…").clicked() {
                        self.dialogo = Some(Dialogo::Calculadora {
                            expressao: String::new(),
                            nome: self.planilha.nome_livre("Calculada"),
                        });
                    }
                });
                ui.menu_button("Estatística", |ui| {
                    for g in [
                        Grupo::Basica,
                        Grupo::Anova,
                        Grupo::NaoParametrica,
                        Grupo::Tabelas,
                        Grupo::Regressao,
                        Grupo::Poder,
                    ] {
                        ui.menu_button(g.nome(), |ui| {
                            for t in Tipo::TODOS.into_iter().filter(|t| t.grupo() == g) {
                                if ui.button(t.titulo()).clicked() {
                                    self.dialogo =
                                        Some(Dialogo::Analise(Pedido::novo(t, &self.planilha)));
                                }
                            }
                        });
                    }
                });
                ui.menu_button("Gráficos", |ui| {
                    for t in Tipo::TODOS
                        .into_iter()
                        .filter(|t| t.grupo() == Grupo::Graficos)
                    {
                        if ui.button(t.titulo()).clicked() {
                            self.dialogo = Some(Dialogo::Analise(Pedido::novo(t, &self.planilha)));
                        }
                    }
                });
                ui.menu_button("Qualidade", |ui| {
                    ui.weak("Abrem no UTSim Qualidade");
                    for f in Ferramenta::TODAS {
                        if ui.button(format!("{} ↗", f.nome())).clicked() {
                            let mut m = vec![false; self.planilha.colunas.len()];
                            if let Some(c) = self.coluna_sel.filter(|c| *c < m.len()) {
                                m[c] = true;
                            }
                            self.dialogo = Some(Dialogo::Qualidade {
                                ferramenta: f,
                                marcadas: m,
                            });
                        }
                    }
                });
                ui.menu_button("Relatórios", |ui| {
                    if ui
                        .add_enabled(
                            self.atual.is_some(),
                            egui::Button::new("Relatório desta análise (HTML e PDF)"),
                        )
                        .clicked()
                    {
                        self.relatorio_atual();
                    }
                    if ui.button("Relatório consolidado…").clicked() {
                        self.tela = Tela::Historico;
                        self.dialogo = Some(Dialogo::Consolidado {
                            titulo: "Relatório de análises".into(),
                        });
                    }
                });
            });
        });
    }

    fn navegacao(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(crate::TITULO);
            ui.separator();
            if ui
                .selectable_label(self.tela == Tela::Unidade, "Unidade")
                .clicked()
            {
                self.tela = Tela::Unidade;
            }
            ui.add_enabled_ui(self.sessao.unidade.is_some(), |ui| {
                let titulo_planilha = if self.alterada {
                    format!("Planilha: {} •", self.planilha.nome)
                } else {
                    format!("Planilha: {}", self.planilha.nome)
                };
                for (t, nome) in [
                    (Tela::Planilha, titulo_planilha),
                    (Tela::Resultado, "Resultado".to_string()),
                    (Tela::Historico, "Histórico".to_string()),
                ] {
                    if ui.selectable_label(self.tela == t, nome).clicked() {
                        self.tela = t;
                    }
                }
            });
        });
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        self.sincronizar();
        egui::Panel::top("menus").show(ui, |ui| {
            self.menus(ui);
            self.navegacao(ui);
        });
        egui::Panel::bottom("estado").show(ui, |ui| self.sessao.barra(ui));
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| match self.tela {
            Tela::Unidade => {
                if self.inicial.ui(ui, &mut self.sessao) {
                    self.recarregar_lista();
                    self.tela = Tela::Planilha;
                }
                if self.sessao.unidade.is_some() {
                    ui.add_space(16.0);
                    ui.separator();
                    crate::ui_planilha::lista(self, ui);
                }
            }
            Tela::Planilha => crate::ui_planilha::planilha(self, ui),
            Tela::Resultado => crate::ui_resultado::resultado(self, ui),
            Tela::Historico => crate::ui_resultado::historico(self, ui),
        });
        crate::ui_dialogos::dialogos(self, &ctx);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

/// Os tipos de análise de um grupo do menu (para os testes e o manual).
pub fn itens_do_menu(g: Grupo) -> Vec<Tipo> {
    Tipo::TODOS.into_iter().filter(|t| t.grupo() == g).collect()
}
