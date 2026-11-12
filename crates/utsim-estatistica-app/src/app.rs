//! A janela: menus, telas (unidade, planilha, resultado, histórico) e as ações, que também
//! servem aos testes sem janela.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;
use utsim_posto_ui::{Marca, Saida, Sessao, TelaInicial};
use utsim_ui_tema::abertura::{Acao, Simbolo};
use utsim_ui_tema::arquivos;

use crate::analise::{self, Grupo, Pedido, Proposta, Resultado, Tipo};
use crate::modelo::ModeloAberto;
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
    /// O modelo aberto para receber o que a análise decidiu.
    Modelo,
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
    /// Rodar um modelo (replicações) ou um experimento do UTSim e abrir como planilha.
    Simulacao {
        caminho: String,
        replicacoes: String,
        /// Para um modelo: as medições de qualidade em vez dos indicadores.
        medicoes: bool,
    },
    /// Abrir um modelo para gravar a proposta (com a trava).
    AbrirModelo {
        caminho: String,
    },
    /// Escolher o campo de distribuição que recebe a `Dist` ajustada.
    AplicarDist {
        campo: usize,
    },
    /// DOE > Criar plano.
    DoeCriar(crate::doe::Criar),
    /// Os indicadores que o UTSim Qualidade devolveu.
    RespostaQualidade {
        titulo: String,
        resultado: crate::analise::Resultado,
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
    /// O cursor, a seleção, a edição e o desfazer da grade da planilha.
    pub grade: crate::grade::Grade,
    /// Abre outros programas da família (o UTSim Qualidade). Os testes desligam.
    pub abrir_apps: bool,
    /// Pedidos ao UTSim Qualidade à espera da resposta (gravada quando ele fecha).
    pub aguardando: Vec<utsim_troca::Pedido>,
    /// A última conferência das respostas.
    conferido: Option<std::time::Instant>,
    /// A pasta de pedidos já varrida (ao abrir a unidade, os pendentes voltam a esperar).
    varrido: Option<PathBuf>,
    /// O modelo do UTSim aberto (com a trava, ou só de leitura).
    pub modelo: Option<ModeloAberto>,
    /// Uma simulação rodando em segundo plano: o arquivo e o canal do resultado.
    pub simulando: Option<(PathBuf, Receiver<Result<Planilha, String>>)>,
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
            grade: crate::grade::Grade::default(),
            abrir_apps: true,
            aguardando: Vec::new(),
            conferido: None,
            varrido: None,
            modelo: None,
            simulando: None,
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
        self.grade = crate::grade::Grade::default();
        self.tela = Tela::Planilha;
        self.sessao
            .avisar(format!("Planilha '{nome}' criada (ainda não gravada)."));
    }

    /// Abre como planilha nova (ainda não gravada) o plano de um experimento.
    pub fn criar_doe(&mut self, c: &crate::doe::Criar) -> bool {
        match c.gerar() {
            Ok(d) => {
                let p = crate::doe::planilha(c, &d);
                let n = p.linhas();
                let resposta = p.colunas.last().map(|c| c.nome.clone()).unwrap_or_default();
                self.planilha = p;
                self.alterada = true;
                self.coluna_sel = None;
                self.grade = crate::grade::Grade::default();
                self.tela = Tela::Planilha;
                self.sessao.avisar(format!(
                    "Plano criado com {n} corridas, em ordem de execução (ainda não gravado). Rode cada linha, preencha a coluna {} e use o menu DOE (Analisar superfície de resposta ou Otimizar respostas).",
                    resposta
                ));
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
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
                self.grade = crate::grade::Grade::default();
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
                self.grade = crate::grade::Grade::default();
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

    /// `--utsim-abrir=<arquivo>` (convenção da família): carrega um CSV ou xlsx como
    /// planilha nova e abre nela. Sem unidade aberta, tenta a última unidade usada; se não
    /// houver, a planilha fica aberta sem gravar e a barra pede uma unidade.
    pub fn abrir_externo(&mut self, caminho: &Path) -> bool {
        if self.sessao.unidade.is_none() {
            let (ultima, autor) = (
                self.sessao.config.ultima_unidade.clone(),
                self.sessao.config.autor.clone(),
            );
            if !ultima.trim().is_empty() && Path::new(&ultima).is_dir() {
                self.sessao.abrir(Path::new(&ultima), &autor);
                self.recarregar_lista();
            }
        }
        if self.sessao.unidade.is_some() {
            return self.importar(caminho, None);
        }
        match crate::importar::arquivo(caminho, None) {
            Ok(mut p) => {
                p.adicionar_linhas(5);
                self.planilha = p;
                self.alterada = true;
                self.coluna_sel = None;
                self.grade = crate::grade::Grade::default();
                self.tela = Tela::Planilha;
                self.sessao.avisar(format!(
                    "{} aberto. Abra ou crie uma unidade (tela Início) para gravar e analisar.",
                    caminho.display()
                ));
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Grava a planilha aberta em `estatistica/exportados/<nome>.xlsx` da unidade.
    pub fn exportar_xlsx(&mut self) -> Option<PathBuf> {
        let Some(raiz) = self.sessao.unidade.as_ref().map(|u| u.raiz().to_path_buf()) else {
            self.sessao.falhar("Abra uma unidade para exportar.");
            return None;
        };
        let hoje = utsim_posto_ui::util::hoje();
        match crate::exportar::gravar(&raiz, &self.planilha, &hoje) {
            Ok(c) => {
                self.sessao
                    .avisar(format!("Planilha exportada em {}.", c.display()));
                self.gravados = vec![c.clone()];
                Some(c)
            }
            Err(e) => {
                self.sessao.falhar(e);
                None
            }
        }
    }

    // --- simulação ----------------------------------------------------------------------

    /// Mostra a planilha simulada e grava na unidade.
    fn receber_planilha(&mut self, caminho: &Path, r: Result<Planilha, String>) -> bool {
        match r {
            Ok(mut p) => {
                let (l, c) = (p.linhas(), p.colunas.len());
                p.adicionar_linhas(5);
                self.planilha = p;
                self.alterada = true;
                self.coluna_sel = None;
                self.grade = crate::grade::Grade::default();
                self.tela = Tela::Planilha;
                let ok = self.gravar_planilha();
                if ok {
                    self.sessao.avisar(format!(
                        "Simulação de {} aberta: {l} linhas e {c} colunas.",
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

    /// Roda o modelo (replicações) ou o experimento e abre a planilha (espera terminar).
    pub fn abrir_simulacao(
        &mut self,
        caminho: &Path,
        reps: Option<u32>,
        leitura: crate::simulacao::Leitura,
    ) -> bool {
        if self.sessao.unidade.is_none() {
            self.sessao.falhar("Abra uma unidade antes de simular.");
            return false;
        }
        let r = crate::simulacao::abrir(caminho, reps, leitura);
        self.receber_planilha(caminho, r)
    }

    /// Como [`App::abrir_simulacao`], num fio à parte (a janela segue respondendo).
    pub fn simular_em_fundo(
        &mut self,
        caminho: PathBuf,
        reps: Option<u32>,
        leitura: crate::simulacao::Leitura,
    ) {
        if self.simulando.is_some() {
            self.sessao.falhar("Já há uma simulação rodando.");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let c = caminho.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::simulacao::abrir(&c, reps, leitura));
        });
        self.sessao
            .avisar(format!("Simulando {}…", caminho.display()));
        self.simulando = Some((caminho, rx));
    }

    /// Confere as respostas dos pedidos ao Qualidade. Uma resposta concluída abre na
    /// janela "Resposta do UTSim Qualidade"; erro ou cancelamento vão para a barra. Com
    /// outra janela aberta, espera ela fechar (a resposta fica no disco). Lê uma resposta
    /// por vez e devolve quantas chegaram.
    pub fn conferir_respostas(&mut self) -> usize {
        if self.dialogo.is_some() {
            return 0;
        }
        let mut chegaram = 0;
        let pendentes = std::mem::take(&mut self.aguardando);
        for p in pendentes {
            if chegaram > 0 {
                self.aguardando.push(p);
                continue;
            }
            match utsim_troca::Resposta::ler(&p) {
                Ok(None) => self.aguardando.push(p),
                // Arquivo ainda chegando pela sincronização, pela metade ou preso: tenta de
                // novo na próxima vez.
                Err(
                    utsim_troca::Erro::Io(..)
                    | utsim_troca::Erro::Pasta(..)
                    | utsim_troca::Erro::Json(..),
                ) => self.aguardando.push(p),
                Ok(Some(r)) => {
                    chegaram += 1;
                    if let Err(e) = crate::qualidade::arquivar(&p) {
                        self.sessao
                            .falhar(format!("Resposta lida, mas não arquivada: {e}"));
                    }
                    let nome = p.ferramenta.clone().unwrap_or_else(|| "estudo".into());
                    match r.estado {
                        utsim_troca::Estado::Concluido => {
                            let resultado = crate::qualidade::resultado_da_resposta(&r);
                            self.sessao.avisar(format!(
                                "O UTSim Qualidade respondeu: {}.",
                                resultado.conclusao
                            ));
                            self.dialogo = Some(Dialogo::RespostaQualidade {
                                titulo: format!("Resposta do UTSim Qualidade ({nome})"),
                                resultado,
                            });
                        }
                        utsim_troca::Estado::Cancelado => self.sessao.avisar(
                            "O estudo foi fechado no UTSim Qualidade sem resultado (cancelado).",
                        ),
                        _ => self.sessao.falhar(format!(
                            "O UTSim Qualidade não concluiu o estudo: {}",
                            r.mensagem.as_deref().unwrap_or("sem mensagem")
                        )),
                    }
                }
                Err(e) => {
                    chegaram += 1;
                    let _ = crate::qualidade::arquivar(&p);
                    self.sessao.falhar(format!(
                        "A resposta do UTSim Qualidade não pôde ser lida: {e}"
                    ));
                }
            }
        }
        chegaram
    }

    /// Ao abrir uma unidade (ou trocar de autor), os pedidos da pasta do autor ainda sem
    /// resposta lida voltam a esperar: a resposta gravada com o Estatística fechado é lida
    /// agora.
    pub fn varrer_pedidos(&mut self) {
        let Some(raiz) = self.sessao.unidade.as_ref().map(|u| u.raiz().to_path_buf()) else {
            self.varrido = None;
            return;
        };
        let pasta = crate::qualidade::pasta_pedidos(&raiz, &self.autor());
        if self.varrido.as_ref() == Some(&pasta) {
            return;
        }
        for p in crate::qualidade::pendentes(&pasta) {
            if !self.aguardando.iter().any(|a| a.id == p.id) {
                self.aguardando.push(p);
            }
        }
        self.varrido = Some(pasta);
        self.conferido = None;
    }

    fn receber_respostas(&mut self, ctx: &egui::Context) {
        self.varrer_pedidos();
        if self.aguardando.is_empty() {
            return;
        }
        let agora = std::time::Instant::now();
        if self
            .conferido
            .is_none_or(|t| agora.duration_since(t) >= std::time::Duration::from_secs(2))
        {
            self.conferido = Some(agora);
            self.conferir_respostas();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
    }

    fn receber_simulacao(&mut self, ctx: &egui::Context) {
        let Some((caminho, rx)) = self.simulando.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(r) => {
                self.receber_planilha(&caminho, r);
            }
            Err(TryRecvError::Empty) => {
                self.simulando = Some((caminho, rx));
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            Err(TryRecvError::Disconnected) => {
                self.sessao.falhar("A simulação parou sem resultado.");
            }
        }
    }

    // --- modelo --------------------------------------------------------------------------

    /// O modelo de onde vieram os dados da planilha aberta, quando ela é simulada.
    pub fn modelo_sugerido(&self) -> Option<PathBuf> {
        crate::simulacao::modelo_de(&self.planilha)
    }

    /// Abre o modelo e toma a trava (ou fica só de leitura).
    pub fn abrir_modelo(&mut self, caminho: &Path) -> bool {
        self.modelo = None; // solta a trava do anterior
        match ModeloAberto::abrir(caminho, &self.autor()) {
            Ok(m) => {
                match m.aviso_trava() {
                    Some(a) => self.sessao.falhar(a),
                    None => self.sessao.avisar(format!(
                        "Modelo '{}' aberto para edição (trava tomada).",
                        m.nome()
                    )),
                }
                self.modelo = Some(m);
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Aplica a proposta do resultado mostrado ao modelo aberto (um passo de desfazer).
    /// `campo` é o campo de distribuição, para a `Dist` ajustada.
    pub fn aplicar_proposta(&mut self, campo: Option<&str>) -> bool {
        let Some(prop) = self
            .atual
            .as_ref()
            .and_then(|a| a.resultado.proposta.clone())
        else {
            self.sessao
                .falhar("Este resultado não propõe mudança no modelo.");
            return false;
        };
        let Some(m) = self.modelo.as_mut() else {
            self.sessao.falhar("Abra o modelo antes de aplicar.");
            return false;
        };
        let r = match (&prop, campo) {
            (Proposta::Dist { ron, .. }, Some(c)) => m.aplicar_dist(c, ron),
            (Proposta::Dist { .. }, None) => {
                Err("escolha o campo que recebe a distribuição".to_string())
            }
            (Proposta::Replicacoes(n), _) => m.aplicar_replicacoes(*n),
        };
        match r {
            Ok(()) => {
                self.sessao.avisar(
                    "Aplicado ao modelo, ainda não gravado: confira e grave na tela Modelo.",
                );
                self.tela = Tela::Modelo;
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    pub fn desfazer_modelo(&mut self) -> bool {
        let ok = self.modelo.as_mut().is_some_and(ModeloAberto::desfazer);
        if ok {
            self.sessao.avisar("Último passo desfeito.");
        }
        ok
    }

    pub fn gravar_modelo(&mut self) -> bool {
        let Some(m) = self.modelo.as_mut() else {
            return false;
        };
        match m.gravar() {
            Ok(()) => {
                let msg = format!("Modelo gravado em {}.", m.arquivo().display());
                self.sessao.avisar(msg);
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Fecha o modelo e solta a trava.
    pub fn fechar_modelo(&mut self) {
        if self.modelo.take().is_some() {
            self.sessao.avisar("Modelo fechado; a trava foi solta.");
        }
        if self.tela == Tela::Modelo {
            self.tela = Tela::Resultado;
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
        let texto = match crate::qualidade::dados(f, &self.planilha, cols) {
            Ok(t) => t,
            Err(e) => {
                self.sessao.falhar(e);
                return None;
            }
        };
        let nome = format!("{}_{}", f.chave(), self.planilha.nome);
        let ordem = crate::qualidade::ordem(f, &self.planilha, cols);
        let sub = match (f, ordem.as_slice()) {
            (Ferramenta::Carta, [rotulo, .., _]) => {
                crate::qualidade::subgrupo(&self.planilha, *rotulo)
            }
            _ => None,
        };
        match crate::qualidade::gravar_csv(&raiz, &nome, &texto) {
            Ok(c) => {
                let pasta = crate::qualidade::pasta_pedidos(&raiz, &self.autor());
                let aberto = crate::qualidade::pedido(f, &c, &raiz, sub).and_then(|mut p| {
                    let arquivo = p.gravar(&pasta).map_err(|e| e.to_string())?;
                    // Com a abertura desligada (testes), o pedido fica esperando do mesmo jeito.
                    if self.abrir_apps
                        && let Err(e) =
                            crate::qualidade::abrir(&utsim_troca::Pedido::argumentos(&arquivo))
                    {
                        // Sem o Qualidade aberto não vem resposta: o pedido não fica pendente.
                        let _ = std::fs::remove_file(&arquivo);
                        return Err(e);
                    }
                    self.aguardando.push(p);
                    Ok(())
                });
                let msg = match aberto {
                    Ok(()) => format!(
                        "CSV gravado em {}; o UTSim Qualidade foi aberto com o pedido de {}. \
                         Os indicadores voltam para cá quando você fechar o Qualidade (ou na \
                         próxima vez que abrir esta unidade).",
                        c.display(),
                        f.nome()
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
                if ui.button("Início (unidade)…").clicked() {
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
                    if ui.button("Exportar planilha em xlsx").clicked() {
                        self.exportar_xlsx();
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
                ui.menu_button("Simulação", |ui| {
                    if ui
                        .add_enabled(
                            self.simulando.is_none(),
                            egui::Button::new("Abrir replicações ou experimento do UTSim…"),
                        )
                        .clicked()
                    {
                        self.dialogo = Some(Dialogo::Simulacao {
                            caminho: String::new(),
                            replicacoes: String::new(),
                            medicoes: false,
                        });
                    }
                    ui.separator();
                    for t in itens_do_menu(Grupo::Simulacao) {
                        if ui.button(t.titulo()).clicked() {
                            self.dialogo = Some(Dialogo::Analise(Pedido::novo(t, &self.planilha)));
                        }
                    }
                    ui.separator();
                    if ui.button("Abrir modelo para gravar…").clicked() {
                        self.dialogo = Some(Dialogo::AbrirModelo {
                            caminho: self
                                .modelo_sugerido()
                                .map(|c| c.display().to_string())
                                .unwrap_or_default(),
                        });
                    }
                    if ui
                        .add_enabled(self.modelo.is_some(), egui::Button::new("Modelo aberto"))
                        .clicked()
                    {
                        self.tela = Tela::Modelo;
                    }
                });
                ui.menu_button("DOE", |ui| {
                    if ui.button("Criar plano…").clicked() {
                        self.dialogo = Some(Dialogo::DoeCriar(crate::doe::Criar::default()));
                    }
                    ui.separator();
                    for t in itens_do_menu(Grupo::Doe) {
                        if ui.button(t.titulo()).clicked() {
                            self.dialogo = Some(Dialogo::Analise(Pedido::novo(t, &self.planilha)));
                        }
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

    /// A barra lateral: o app, a unidade aberta e as telas em grupos. Sem unidade, só o
    /// Início fica ativo. As ações (abrir, analisar, simular) seguem nos menus do topo.
    fn navegacao(&mut self, ui: &mut egui::Ui) {
        use utsim_ui_tema::navegacao::{Barra, Grupo, Item};
        let sem = self.sessao.unidade.is_none();
        let motivo = "Abra uma unidade no Início.";
        let marca = |alterado: bool, t: String| if alterado { format!("{t} •") } else { t };
        let planilha = marca(self.alterada, format!("Planilha: {}", self.planilha.nome));
        let modelo = self
            .modelo
            .as_ref()
            .map(|m| marca(m.pendente(), format!("Modelo: {}", m.nome())));
        let mut grupos = vec![
            Grupo {
                titulo: None,
                itens: vec![Item::novo(Tela::Unidade, "Início")],
            },
            Grupo {
                titulo: Some("Dados"),
                itens: vec![
                    Item::novo(Tela::Planilha, planilha.as_str()).bloqueado_se(sem, motivo),
                ],
            },
            Grupo {
                titulo: Some("Análise"),
                itens: vec![
                    Item::novo(Tela::Resultado, "Resultado").bloqueado_se(sem, motivo),
                    Item::novo(Tela::Historico, "Histórico").bloqueado_se(sem, motivo),
                ],
            },
        ];
        if let Some(m) = &modelo {
            grupos.push(Grupo {
                titulo: Some("Modelo do UTSim"),
                itens: vec![Item::novo(Tela::Modelo, m.as_str()).bloqueado_se(sem, motivo)],
            });
        }
        let linhas = match &self.sessao.unidade {
            Some(_) => vec![self.nome_unidade(), format!("autor: {}", self.autor())],
            None => vec!["Nenhuma unidade aberta".to_string()],
        };
        Barra {
            nome: crate::TITULO,
            cor: MARCA.cor,
            icone: MARCA.icone,
            linhas: &linhas,
            grupos: &grupos,
        }
        .mostrar(ui, &mut self.tela);
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        self.sincronizar();
        self.receber_simulacao(ui.ctx());
        self.receber_respostas(ui.ctx());
        let agora = ui.ctx().input(|i| i.time);
        if let Some(m) = self.modelo.as_mut() {
            m.renovar_se_preciso(agora);
        }
        egui::Panel::left("navegacao")
            .default_size(utsim_ui_tema::navegacao::LARGURA)
            .resizable(false)
            .show(ui, |ui| self.navegacao(ui));
        egui::Panel::top("menus").show(ui, |ui| self.menus(ui));
        egui::Panel::bottom("estado").show(ui, |ui| self.sessao.barra(ui));
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| match self.tela {
            Tela::Unidade => self.abertura(ui),
            Tela::Planilha => crate::ui_planilha::planilha(self, ui),
            Tela::Resultado => crate::ui_resultado::resultado(self, ui),
            Tela::Historico => crate::ui_resultado::historico(self, ui),
            Tela::Modelo => crate::ui_modelo::modelo(self, ui),
        });
        crate::ui_dialogos::dialogos(self, &ctx);
    }
}

/// O nome, a cor e o ícone do app na abertura (os mesmos do lançador).
pub const MARCA: Marca = Marca {
    nome: crate::TITULO,
    subtitulo: "Análise estatística",
    cor: egui::Color32::from_rgb(0x1F, 0xB5, 0xA3),
    icone: Some(crate::ICONE),
    modelo: "Abra um arquivo .ron para gravar nele o que a análise decidiu.",
};

impl App {
    /// A abertura: a unidade, as ações do Estatística e as planilhas gravadas.
    fn abertura(&mut self, ui: &mut egui::Ui) {
        let simulando = self.simulando.is_some();
        let extras = [
            Acao::nova(
                "nova_planilha",
                Simbolo::Planilha,
                "Nova planilha",
                "Uma planilha vazia para digitar ou colar os dados.",
            ),
            Acao::nova(
                "importar",
                Simbolo::Importar,
                "Importar dados",
                "Traga um CSV ou uma planilha do Excel (.xlsx) do computador.",
            ),
            Acao::nova(
                "simular",
                Simbolo::Exemplo,
                "Rodar um modelo do UTSim",
                "Simule as replicações ou o experimento e analise os resultados.",
            )
            .bloqueada_se(simulando, "Já há uma simulação rodando."),
        ];
        let saida = {
            let lista = self.lista.clone();
            let mut abrir = None;
            let s = self
                .inicial
                .ui_com(ui, &mut self.sessao, &MARCA, &extras, |ui| {
                    if lista.is_empty() {
                        return;
                    }
                    ui.add_space(24.0);
                    ui.label(
                        egui::RichText::new("PLANILHAS DESTA UNIDADE")
                            .size(12.0)
                            .strong()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for (id, nome) in &lista {
                            if ui.button(nome).on_hover_text("Abrir a planilha").clicked() {
                                abrir = Some(id.clone());
                            }
                        }
                    });
                });
            if let Some(id) = abrir {
                self.abrir_planilha(&id);
                self.tela = Tela::Planilha;
            }
            s
        };
        match saida {
            Some(Saida::Aberta) => {
                self.recarregar_lista();
                self.tela = Tela::Planilha;
            }
            Some(Saida::Continuar) => self.tela = Tela::Planilha,
            Some(Saida::Modelo(p)) => {
                if self.abrir_modelo(&p) {
                    self.tela = Tela::Modelo;
                }
            }
            Some(Saida::Acao("nova_planilha")) => {
                self.dialogo = Some(Dialogo::NovaPlanilha {
                    nome: String::new(),
                });
            }
            Some(Saida::Acao("importar")) => {
                let inicio = self
                    .sessao
                    .unidade
                    .as_ref()
                    .map(|u| u.raiz().display().to_string())
                    .unwrap_or_default();
                if let Some(p) = arquivos::procurar(
                    arquivos::Tipo::Abrir,
                    "Escolha o arquivo de dados",
                    &[arquivos::PLANILHA],
                    &inicio,
                ) {
                    let xlsx = p.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("xlsx") || e.eq_ignore_ascii_case("xlsm")
                    });
                    if xlsx {
                        // A janela de importar mostra as abas para escolher.
                        self.dialogo = Some(Dialogo::Importar {
                            caminho: p.display().to_string(),
                            abas: Vec::new(),
                            aba: 0,
                        });
                    } else if self.importar(&p, None) {
                        self.tela = Tela::Planilha;
                    }
                }
            }
            Some(Saida::Acao("simular")) => {
                if let Some(p) = arquivos::procurar(
                    arquivos::Tipo::Abrir,
                    "Escolha o modelo ou o experimento do UTSim",
                    &[arquivos::RON],
                    "",
                ) {
                    self.dialogo = Some(Dialogo::Simulacao {
                        caminho: p.display().to_string(),
                        replicacoes: String::new(),
                        medicoes: false,
                    });
                }
            }
            Some(Saida::Acao(_)) | None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        utsim_ui_tema::maximizar_no_inicio(ui.ctx());
        self.draw(ui);
    }
}

/// Os tipos de análise de um grupo do menu (para os testes e o manual).
pub fn itens_do_menu(g: Grupo) -> Vec<Tipo> {
    Tipo::TODOS.into_iter().filter(|t| t.grupo() == g).collect()
}
