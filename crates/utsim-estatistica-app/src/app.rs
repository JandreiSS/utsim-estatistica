//! A janela: menus, telas (unidade, planilha, resultado, histórico) e as ações, que também
//! servem aos testes sem janela.

use crate::texto::{fx, tx, vx};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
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
    /// DOE > Rodar o plano no modelo.
    DoeRodar(crate::doe::Rodar),
    /// Gêmeo > Abrir gravação do gêmeo: a pasta e o que ler dela.
    Gemeo(crate::gemeo::Abrir),
    /// Gêmeo > Acompanhar o painel ao vivo: o endereço do painel nesta máquina.
    GemeoAoVivo {
        endereco: String,
    },
    /// Abrir outra planilha com mudanças não gravadas na aberta.
    TrocarPlanilha {
        id: String,
    },
    /// Os indicadores que o UTSim Qualidade devolveu.
    RespostaQualidade {
        titulo: String,
        resultado: crate::analise::Resultado,
    },
}

/// O painel do gêmeo acompanhado ao vivo: o app lê o relatório do painel desta máquina de
/// tempos em tempos e põe as janelas novas no fim da planilha.
pub struct AoVivo {
    pub endereco: String,
    /// A planilha (id) que recebe as janelas; vazio até a primeira leitura abrir uma.
    pub planilha: String,
    proxima: std::time::Instant,
    lendo: Option<Receiver<Result<utsim_gemeo::panel::Report, String>>>,
    falhas: u32,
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
    /// Uma gravação do gêmeo sendo lida em segundo plano: a pasta e o canal do resultado.
    pub lendo_gemeo: Option<(PathBuf, Receiver<Result<Planilha, String>>)>,
    /// O painel do gêmeo acompanhado ao vivo.
    pub ao_vivo: Option<AoVivo>,
    /// O pedido de outro app (`--utsim-pedido`), respondido ao fechar.
    pub recebido: Option<crate::atender::Recebido>,
    versao_lida: u64,
    /// O histórico lido do diário, guardado com a pasta e o total de operações: só é
    /// lido de novo quando o diário muda, e não a cada quadro.
    historico_lido: Option<(PathBuf, usize, Rc<Vec<Registro>>)>,
    /// A planilha (id) cujo apagar espera confirmação na tela inicial.
    pub apagar_pendente: Option<String>,
    /// A análise do histórico sendo renomeada (id e o nome digitado).
    pub renomeando: Option<(String, String)>,
    /// O estudo como documento: o rascunho, a guarda do "não salvo", a chave do salvamento
    /// automático e a janela de salvar ([`crate::documento`]).
    pub doc: crate::documento::Documento,
    /// O salvar que a pergunta do "não salvo" esperava terminou: fechar a janela.
    pub(crate) fechar_janela: bool,
}

/// O arquivo de configuração do app (`.../UTSim/estatistica.json`).
pub fn arquivo_config() -> Option<PathBuf> {
    utsim_posto_ui::sessao::arquivo_padrao().map(|p| p.with_file_name("estatistica.json"))
}

impl App {
    pub fn new(config: Option<PathBuf>) -> App {
        let sessao = Sessao::nova(config);
        sessao.usar_idioma_guardado();
        let mut app = App {
            sessao,
            tela: Tela::Unidade,
            inicial: TelaInicial::default(),
            planilha: Planilha::nova(tx("app-planilha_1"), 30),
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
            lendo_gemeo: None,
            ao_vivo: None,
            recebido: None,
            versao_lida: u64::MAX,
            historico_lido: None,
            apagar_pendente: None,
            renomeando: None,
            doc: Default::default(),
            fechar_janela: false,
        };
        // O app abre num estudo em branco: dá para colar, importar e analisar, e salvar
        // depois.
        app.comecar_rascunho();
        app
    }

    pub(crate) fn autor(&self) -> String {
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

    pub(crate) fn recarregar_lista(&mut self) {
        self.versao_lida = u64::MAX;
        self.sincronizar();
    }

    // --- planilhas -----------------------------------------------------------------------

    pub fn nova_planilha(&mut self, nome: &str) {
        let nome = if nome.trim().is_empty() {
            fx("app-planilha", &[("lista", vx(&(self.lista.len() + 1)))])
        } else {
            nome.trim().to_string()
        };
        self.planilha = Planilha::nova(&nome, 30);
        self.alterada = true;
        self.coluna_sel = None;
        self.grade = crate::grade::Grade::default();
        self.tela = Tela::Planilha;
        self.sessao.avisar(fx(
            "app-planilha_criada_ainda_nao_gravada",
            &[("nome", vx(&nome))],
        ));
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
                self.sessao.avisar(fx(
                    "app-plano_criado_com_corridas_em",
                    &[("n", vx(&n)), ("resposta", vx(&resposta))],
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
            self.sessao.falhar(tx("app-abra_uma_unidade_para_gravar"));
            return false;
        };
        let mut p = self.planilha.clone();
        p.aparar();
        match projeto::gravar_planilha(u, &mut p) {
            Ok(_) => {
                self.planilha.id = p.id;
                self.alterada = false;
                self.sessao.avisar(fx(
                    "app-planilha_gravada",
                    &[("nome", vx(&self.planilha.nome))],
                ));
                self.recarregar_lista();
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Abrir pelo usuário: com mudanças não gravadas, pergunta antes.
    pub fn pedir_abrir(&mut self, id: &str) {
        if self.alterada && self.planilha.id != id {
            self.dialogo = Some(Dialogo::TrocarPlanilha { id: id.to_string() });
            self.tela = Tela::Planilha;
        } else if self.planilha.id != id || self.planilha.id.is_empty() {
            self.abrir_planilha(id);
        } else {
            self.tela = Tela::Planilha;
        }
    }

    /// Apaga a planilha gravada. Se for a aberta, ela continua na tela como nova.
    pub fn apagar_planilha(&mut self, id: &str) {
        let Some(u) = self.sessao.unidade.as_ref() else {
            return;
        };
        let nome = self
            .lista
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, n)| n.clone())
            .unwrap_or_default();
        let r = projeto::remover_planilha(u, id);
        if self
            .sessao
            .resultado(r, &fx("app-planilha_apagada", &[("nome", vx(&nome))]))
            .is_some()
        {
            if self.planilha.id == id {
                self.planilha.id.clear();
                self.alterada = true;
            }
            self.recarregar_lista();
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
                self.sessao
                    .avisar(fx("app-planilha_aberta", &[("nome", vx(&p.nome))]));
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
                    self.sessao.avisar(fx(
                        "app-importadas_linhas_e_colunas_de",
                        &[
                            ("l", vx(&l)),
                            ("c", vx(&c)),
                            ("caminho", vx(&caminho.display())),
                        ],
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
        self.abrir_ultima_unidade();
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
                self.sessao.avisar(fx(
                    "app-aberto_abra_ou_crie_uma",
                    &[("caminho", vx(&caminho.display()))],
                ));
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Sem unidade aberta, abre a última usada, se ela ainda existe.
    pub(crate) fn abrir_ultima_unidade(&mut self) {
        // Um rascunho em branco dá lugar à última unidade; um com trabalho fica.
        if self.sessao.unidade.is_some() && !(self.em_rascunho() && !self.nao_salvo()) {
            return;
        }
        let (ultima, autor) = (
            self.sessao.config.ultima_unidade.clone(),
            self.sessao.config.autor.clone(),
        );
        if !ultima.trim().is_empty() && Path::new(&ultima).is_dir() {
            let rascunho = self.sessao.unidade.take();
            if self.sessao.abrir(Path::new(&ultima), &autor) {
                // O rascunho em branco não serve mais.
                drop(rascunho);
                if let Some(r) = self.doc.rascunho.take() {
                    let _ = std::fs::remove_dir_all(r);
                }
                self.depois_de_abrir();
            } else {
                self.sessao.unidade = rascunho;
            }
        }
    }

    /// Grava a planilha aberta em `estatistica/exportados/<nome>.xlsx` da unidade.
    pub fn exportar_xlsx(&mut self) -> Option<PathBuf> {
        let Some(raiz) = self.sessao.unidade.as_ref().map(|u| u.raiz().to_path_buf()) else {
            self.sessao.falhar(tx("app-abra_uma_unidade_para_exportar"));
            return None;
        };
        let hoje = utsim_posto_ui::util::hoje();
        match crate::exportar::gravar(&raiz, &self.planilha, &hoje) {
            Ok(c) => {
                self.sessao
                    .avisar(fx("app-planilha_exportada_em", &[("c", vx(&c.display()))]));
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
                    self.sessao.avisar(fx(
                        "app-simulacao_de_aberta_linhas_e",
                        &[
                            ("caminho", vx(&caminho.display())),
                            ("l", vx(&l)),
                            ("c", vx(&c)),
                        ],
                    ));
                    self.notar_rodada(l, caminho);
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
            self.sessao.falhar(tx("app-abra_uma_unidade_antes_de"));
            return false;
        }
        let r = crate::simulacao::abrir(caminho, reps, leitura);
        self.receber_planilha(caminho, r)
    }

    /// Roda o plano do DOE aberto no modelo e abre a planilha do resultado (espera terminar).
    pub fn rodar_doe(&mut self, r: &crate::doe::Rodar) -> bool {
        if self.sessao.unidade.is_none() {
            self.sessao.falhar(tx("app-abra_uma_unidade_antes_de"));
            return false;
        }
        let caminho = PathBuf::from(r.modelo.trim().trim_matches('"'));
        let res = crate::doe::rodar_no_modelo(&self.planilha, r);
        self.receber_planilha(&caminho, res)
    }

    /// Como [`App::rodar_doe`], num fio à parte (a janela segue respondendo).
    pub fn rodar_doe_em_fundo(&mut self, r: crate::doe::Rodar) {
        if self.sessao.unidade.is_none() {
            self.sessao.falhar(tx("app-abra_uma_unidade_antes_de"));
            return;
        }
        if self.simulando.is_some() {
            self.sessao.falhar(tx("app-ja_ha_uma_simulacao_rodando"));
            return;
        }
        // O resultado abre como planilha nova: o plano com mudanças fica gravado antes.
        if self.alterada && !self.gravar_planilha() {
            return;
        }
        let caminho = PathBuf::from(r.modelo.trim().trim_matches('"'));
        let p = self.planilha.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::doe::rodar_no_modelo(&p, &r));
        });
        self.sessao
            .avisar(fx("app-simulando", &[("caminho", vx(&caminho.display()))]));
        self.simulando = Some((caminho, rx));
    }

    /// Como [`App::abrir_simulacao`], num fio à parte (a janela segue respondendo).
    pub fn simular_em_fundo(
        &mut self,
        caminho: PathBuf,
        reps: Option<u32>,
        leitura: crate::simulacao::Leitura,
    ) {
        if self.simulando.is_some() {
            self.sessao.falhar(tx("app-ja_ha_uma_simulacao_rodando"));
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let c = caminho.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::simulacao::abrir(&c, reps, leitura));
        });
        self.sessao
            .avisar(fx("app-simulando", &[("caminho", vx(&caminho.display()))]));
        self.simulando = Some((caminho, rx));
    }

    // --- gêmeo digital -------------------------------------------------------------------

    /// Mostra a planilha que veio do gêmeo e grava no estudo. A planilha aberta, se tem
    /// mudanças, é gravada antes de sair da tela. Devolve as linhas e as colunas.
    fn mostrar_planilha_do_gemeo(&mut self, mut p: Planilha) -> Option<(usize, usize)> {
        if self.alterada && !self.gravar_planilha() {
            return None;
        }
        let tamanho = (p.linhas(), p.colunas.len());
        p.adicionar_linhas(5);
        self.planilha = p;
        self.alterada = true;
        self.coluna_sel = None;
        self.grade = crate::grade::Grade::default();
        self.tela = Tela::Planilha;
        self.gravar_planilha().then_some(tamanho)
    }

    fn receber_gravacao(&mut self, caminho: &Path, r: Result<Planilha, String>) -> bool {
        match r {
            Ok(p) => match self.mostrar_planilha_do_gemeo(p) {
                Some((l, c)) => {
                    self.sessao.avisar(fx(
                        "gemeo-gravacao_aberta",
                        &[
                            ("caminho", vx(&caminho.display())),
                            ("l", vx(&l)),
                            ("c", vx(&c)),
                        ],
                    ));
                    true
                }
                None => false,
            },
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Lê a gravação do gêmeo e abre a planilha de origem "Real" (espera terminar). Com
    /// erro, a planilha aberta fica como estava.
    pub fn abrir_gemeo(&mut self, a: &crate::gemeo::Abrir) -> bool {
        if self.sessao.unidade.is_none() {
            self.sessao.falhar(tx("app-abra_uma_unidade_no_inicio"));
            return false;
        }
        let caminho = PathBuf::from(a.gravacao.trim().trim_matches('"'));
        let r = crate::gemeo::abrir(a);
        self.receber_gravacao(&caminho, r)
    }

    /// Como [`App::abrir_gemeo`], num fio à parte (a janela segue respondendo).
    pub fn gemeo_em_fundo(&mut self, a: crate::gemeo::Abrir) {
        if self.sessao.unidade.is_none() {
            self.sessao.falhar(tx("app-abra_uma_unidade_no_inicio"));
            return;
        }
        if self.lendo_gemeo.is_some() {
            return;
        }
        let caminho = PathBuf::from(a.gravacao.trim().trim_matches('"'));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::gemeo::abrir(&a));
        });
        self.sessao
            .avisar(fx("gemeo-lendo", &[("caminho", vx(&caminho.display()))]));
        self.lendo_gemeo = Some((caminho, rx));
    }

    fn receber_gemeo(&mut self, ctx: &egui::Context) {
        let Some((caminho, rx)) = self.lendo_gemeo.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(r) => {
                self.receber_gravacao(&caminho, r);
            }
            Err(TryRecvError::Empty) => {
                self.lendo_gemeo = Some((caminho, rx));
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            Err(TryRecvError::Disconnected) => {
                self.sessao.falhar(tx("gemeo-a_leitura_parou"));
            }
        }
    }

    /// O relatório do painel do gêmeo chegou (ou o erro da leitura). Se a planilha aberta já
    /// é a deste painel, as janelas novas entram no fim dela; senão, abre uma planilha de
    /// origem "Real" com as janelas fechadas até agora. Nos dois casos a planilha é gravada.
    /// Devolve `false` quando nada foi lido (erro, ou painel ainda sem janela).
    pub fn receber_painel(
        &mut self,
        endereco: &str,
        r: Result<utsim_gemeo::panel::Report, String>,
    ) -> bool {
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                self.sessao.falhar(e);
                return false;
            }
        };
        let url = crate::gemeo::endereco_do_painel(endereco);
        if crate::gemeo::painel_de(&self.planilha) == Some(url.as_str()) {
            let n = crate::gemeo::acrescentar_janelas(&mut self.planilha, &r);
            if n > 0 {
                self.planilha.adicionar_linhas(5);
                self.alterada = true;
                if self.gravar_planilha() {
                    self.sessao
                        .avisar(fx("gemeo-ao_vivo_novas", &[("n", vx(&n))]));
                }
            }
            return true;
        }
        if self.sessao.unidade.is_none() {
            self.sessao.falhar(tx("app-abra_uma_unidade_no_inicio"));
            return false;
        }
        match crate::gemeo::do_painel(&r, endereco) {
            Ok(p) => match self.mostrar_planilha_do_gemeo(p) {
                Some((l, _)) => {
                    self.sessao.avisar(fx(
                        "gemeo-ao_vivo_ligado",
                        &[("endereco", vx(&url)), ("l", vx(&l))],
                    ));
                    true
                }
                None => false,
            },
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Começa a acompanhar o painel do gêmeo desta máquina: lê agora e depois a cada
    /// [`crate::gemeo::INTERVALO_AO_VIVO`], enquanto a planilha do painel estiver aberta.
    pub fn acompanhar_painel(&mut self, endereco: &str) {
        self.ao_vivo = Some(AoVivo {
            endereco: endereco.trim().to_string(),
            planilha: String::new(),
            proxima: std::time::Instant::now(),
            lendo: None,
            falhas: 0,
        });
    }

    pub fn parar_ao_vivo(&mut self) {
        if self.ao_vivo.take().is_some() {
            self.sessao.avisar(tx("gemeo-ao_vivo_desligado"));
        }
    }

    fn receber_ao_vivo(&mut self, ctx: &egui::Context) {
        let Some(mut v) = self.ao_vivo.take() else {
            return;
        };
        // O usuário abriu outra planilha: o acompanhamento acaba, sem mexer nela.
        if !v.planilha.is_empty() && self.planilha.id != v.planilha {
            self.sessao.avisar(tx("gemeo-ao_vivo_desligado"));
            return;
        }
        let agora = std::time::Instant::now();
        if let Some(rx) = v.lendo.take() {
            match rx.try_recv() {
                // Com uma célula em edição, a leitura espera o próximo quadro.
                Ok(r) if self.grade.editando.is_some() => {
                    let (tx, novo) = std::sync::mpsc::channel();
                    let _ = tx.send(r);
                    v.lendo = Some(novo);
                }
                Ok(Ok(r)) if r.janelas.is_empty() && v.planilha.is_empty() => {
                    // O gêmeo acabou de começar: espera a primeira janela fechar.
                    self.sessao.avisar(tx("gemeo-painel_sem_janelas"));
                    v.proxima = agora + crate::gemeo::INTERVALO_AO_VIVO;
                }
                Ok(r) => {
                    let erro = r.as_ref().err().cloned();
                    if self.receber_painel(&v.endereco, r) {
                        v.falhas = 0;
                        v.planilha = self.planilha.id.clone();
                    } else {
                        v.falhas += 1;
                        // Sem a primeira leitura, ou três falhas seguidas: para.
                        if v.planilha.is_empty() || v.falhas >= 3 {
                            if let Some(e) = erro {
                                self.sessao
                                    .falhar(fx("gemeo-ao_vivo_parou", &[("erro", vx(&e))]));
                            }
                            return;
                        }
                    }
                    v.proxima = agora + crate::gemeo::INTERVALO_AO_VIVO;
                }
                Err(TryRecvError::Empty) => v.lendo = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    v.proxima = agora + crate::gemeo::INTERVALO_AO_VIVO;
                }
            }
        } else if agora >= v.proxima {
            let (tx, rx) = std::sync::mpsc::channel();
            let endereco = v.endereco.clone();
            std::thread::spawn(move || {
                let _ = tx.send(crate::gemeo::ler_painel(&endereco));
            });
            v.lendo = Some(rx);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        self.ao_vivo = Some(v);
    }

    /// Abre a janela do UTSim Qualidade com a coluna dos dados reais já marcada: a coluna
    /// selecionada, se é de números, senão `valor` (leituras) ou o primeiro indicador.
    fn qualidade_dos_dados_reais(&mut self, f: Ferramenta) {
        let p = &self.planilha;
        let mut m = vec![false; p.colunas.len()];
        let numerica = |c: &usize| {
            p.colunas
                .get(*c)
                .is_some_and(|x| x.tipo == crate::planilha::Tipo::Numero)
        };
        let medida = self
            .coluna_sel
            .filter(numerica)
            .or_else(|| p.indice("valor").filter(numerica))
            .or_else(|| {
                crate::gemeo::indicadores(p)
                    .first()
                    .and_then(|n| p.indice(n))
            });
        if let Some(c) = medida {
            m[c] = true;
        }
        self.dialogo = Some(Dialogo::Qualidade {
            ferramenta: f,
            marcadas: m,
        });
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
                            .falhar(fx("app-resposta_lida_mas_nao_arquivada", &[("e", vx(&e))]));
                    }
                    let nome = p.ferramenta.clone().unwrap_or_else(|| "estudo".into());
                    match r.estado {
                        utsim_troca::Estado::Concluido => {
                            let resultado = crate::qualidade::resultado_da_resposta(&r);
                            self.sessao.avisar(fx(
                                "app-o_utsim_qualidade_respondeu",
                                &[("conclusao", vx(&resultado.conclusao))],
                            ));
                            self.dialogo = Some(Dialogo::RespostaQualidade {
                                titulo: fx(
                                    "app-resposta_do_utsim_qualidade",
                                    &[("nome", vx(&nome))],
                                ),
                                resultado,
                            });
                        }
                        utsim_troca::Estado::Cancelado => {
                            self.sessao.avisar(tx("app-o_estudo_foi_fechado_no"))
                        }
                        _ => self.sessao.falhar(fx(
                            "app-o_utsim_qualidade_nao_concluiu",
                            &[(
                                "mensagem",
                                vx(&r.mensagem.as_deref().unwrap_or("sem mensagem")),
                            )],
                        )),
                    }
                }
                Err(e) => {
                    chegaram += 1;
                    let _ = crate::qualidade::arquivar(&p);
                    self.sessao
                        .falhar(fx("app-a_resposta_do_utsim_qualidade", &[("e", vx(&e))]));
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
                self.sessao
                    .falhar(tx("app-a_simulacao_parou_sem_resultado"));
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
                    None => self.sessao.avisar(fx(
                        "app-modelo_aberto_para_edicao_trava",
                        &[("nome", vx(&m.nome()))],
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
                .falhar(tx("app-este_resultado_nao_propoe_mudanca"));
            return false;
        };
        let do_pedido = self
            .recebido
            .as_ref()
            .zip(self.modelo.as_ref())
            .is_some_and(|(r, m)| r.do_modelo(m.arquivo()));
        if do_pedido
            && self
                .recebido
                .as_ref()
                .is_some_and(|r| r.pedido.somente_leitura)
        {
            self.sessao.falhar(tx("atender-pedido_somente_leitura"));
            return false;
        }
        let Some(m) = self.modelo.as_mut() else {
            self.sessao.falhar(tx("app-abra_o_modelo_antes_de"));
            return false;
        };
        let r = match (&prop, campo) {
            (Proposta::Dist { ron, .. }, Some(c)) => m.aplicar_dist(c, ron),
            (Proposta::Dist { .. }, None) => Err(tx("app-escolha_o_campo_que_recebe").to_string()),
            (Proposta::Replicacoes(n), _) => m.aplicar_replicacoes(*n),
            (Proposta::Valores(v), _) => m.aplicar_valores(v),
        };
        if let (Ok(()), Proposta::Valores(v), true) = (&r, &prop, do_pedido)
            && let Some(rec) = self.recebido.as_mut()
        {
            rec.aplicado = Some(v.clone());
        }
        // Os dados vieram de outro modelo (uma cópia, por exemplo): aplica, mas avisa.
        let outro = matches!(prop, Proposta::Valores(_))
            && match (self.modelo_sugerido(), self.modelo.as_ref()) {
                (Some(o), Some(m)) => !mesmo_arquivo(&o, m.arquivo()),
                _ => false,
            };
        match r {
            Ok(()) if outro => {
                self.sessao.falhar(tx("app-aplicado_mas_os_dados_vieram"));
                self.tela = Tela::Modelo;
                true
            }
            Ok(()) => {
                self.sessao.avisar(tx("app-aplicado_ao_modelo_ainda_nao"));
                self.tela = Tela::Modelo;
                true
            }
            Err(e) => {
                self.sessao.falhar(e);
                false
            }
        }
    }

    /// Grava na planilha as colunas que o resultado mostrado oferece (um passo de desfazer).
    /// Só vale para a planilha de onde a análise saiu, sem mudanças desde então: as colunas
    /// estão alinhadas às linhas dela.
    pub fn gravar_colunas(&mut self) -> bool {
        let Some(a) = self.atual.as_ref() else {
            return false;
        };
        if a.resultado.colunas.is_empty() {
            return false;
        }
        // A análise rodou sobre a planilha aparada (sem as linhas vazias do fim), que tem os
        // mesmos índices de linha.
        let mut aparada = self.planilha.clone();
        aparada.aparar();
        if a.registro.planilha_hash != aparada.hash()
            || a.resultado
                .colunas
                .iter()
                .any(|c| c.valores.len() != aparada.linhas())
        {
            self.sessao.falhar(tx("app-planilha_mudou_desde_a_analise"));
            return false;
        }
        let antes = self.planilha.colunas.clone();
        let mut nomes = Vec::new();
        for c in &a.resultado.colunas {
            let cel = c
                .valores
                .iter()
                .map(|v| v.map(|x| format!("{x}")).unwrap_or_default())
                .collect();
            let i = self.planilha.acrescentar(crate::planilha::Coluna::nova(
                &c.nome,
                crate::planilha::Tipo::Numero,
                cel,
            ));
            nomes.push(self.planilha.colunas[i].nome.clone());
        }
        self.grade.registrar(antes);
        self.alterada = true;
        // A planilha mudou: o resultado continua o mesmo, mas não grava de novo.
        if let Some(a) = self.atual.as_mut() {
            a.resultado.colunas.clear();
        }
        self.sessao.avisar(fx(
            "app-colunas_gravadas",
            &[("nomes", vx(&nomes.join(", ")))],
        ));
        self.tela = Tela::Planilha;
        true
    }

    pub fn desfazer_modelo(&mut self) -> bool {
        let ok = self.modelo.as_mut().is_some_and(ModeloAberto::desfazer);
        // O melhor ponto desfeito não está mais no modelo; aplicado de novo, volta.
        if ok
            && let (Some(rec), Some(m)) = (self.recebido.as_mut(), self.modelo.as_ref())
            && rec.do_modelo(m.arquivo())
        {
            rec.aplicado = None;
        }
        if ok {
            self.sessao.avisar(tx("app-ultimo_passo_desfeito"));
        }
        ok
    }

    pub fn gravar_modelo(&mut self) -> bool {
        let Some(m) = self.modelo.as_mut() else {
            return false;
        };
        match m.gravar() {
            Ok(()) => {
                if let Some(rec) = self
                    .recebido
                    .as_mut()
                    .filter(|r| r.do_modelo(m.arquivo()) && !m.passos.is_empty())
                {
                    rec.gravado = m.passos.clone();
                }
                let msg = fx(
                    "app-modelo_gravado_em",
                    &[("arquivo", vx(&m.arquivo().display()))],
                );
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
            self.sessao.avisar(tx("app-modelo_fechado_a_trava_foi"));
        }
        if self.tela == Tela::Modelo {
            self.tela = Tela::Resultado;
        }
    }

    // --- análises ------------------------------------------------------------------------

    /// Roda a análise sobre a planilha aberta, grava no histórico e mostra o resultado.
    pub fn executar(&mut self, pedido: &Pedido) -> bool {
        if self.sessao.unidade.is_none() {
            self.sessao.falhar(tx("app-abra_uma_unidade_antes_de-2"));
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
        self.sessao.avisar(fx(
            "app-feita_e_guardada_no_historico",
            &[("titulo", vx(&pedido.tipo.titulo()))],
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
            self.sessao
                .falhar(tx("app-analise_nao_encontrada_no_historico"));
            return false;
        };
        match projeto::rodar_de_novo(u, &reg) {
            Ok(x) => {
                let aviso = x
                    .mudou
                    .then(|| tx("app-os_dados_da_planilha_mudaram").to_string());
                self.sessao
                    .avisar(fx("app-rodada_de_novo", &[("titulo", vx(&reg.titulo))]));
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

    /// O histórico da unidade, do mais novo para o mais antigo.
    pub fn historico(&mut self) -> Rc<Vec<Registro>> {
        let Some(u) = self.sessao.unidade.as_ref() else {
            return Rc::default();
        };
        let (raiz, total) = (u.raiz(), u.total_operacoes());
        match &self.historico_lido {
            Some((r, t, v)) if r == raiz && *t == total => v.clone(),
            _ => {
                let v = Rc::new(projeto::historico(u));
                self.historico_lido = Some((raiz.to_path_buf(), total, v.clone()));
                v
            }
        }
    }

    /// Quantas análises do histórico foram feitas sobre a planilha.
    pub fn dependentes(&mut self, planilha_id: &str) -> usize {
        self.historico()
            .iter()
            .filter(|r| r.planilha_id == planilha_id)
            .count()
    }

    /// Dá outro nome a uma análise do histórico.
    pub fn renomear_analise(&mut self, id: &str, titulo: &str) -> bool {
        let titulo = titulo.trim();
        if titulo.is_empty() {
            self.sessao.falhar(tx("app-nome_da_analise_vazio"));
            return false;
        }
        let Some(mut reg) = self.historico().iter().find(|r| r.id == id).cloned() else {
            self.sessao
                .falhar(tx("app-analise_nao_encontrada_no_historico"));
            return false;
        };
        let Some(u) = self.sessao.unidade.as_mut() else {
            return false;
        };
        if reg.titulo == titulo {
            return true;
        }
        reg.titulo = titulo.to_string();
        let r = projeto::registrar(u, &reg);
        let ok = self
            .sessao
            .resultado(r, &fx("app-analise_renomeada", &[("titulo", vx(&titulo))]))
            .is_some();
        if ok
            && let Some(a) = self.atual.as_mut()
            && a.registro.id == id
        {
            a.registro.titulo = reg.titulo;
        }
        ok
    }

    pub fn remover_do_historico(&mut self, id: &str) {
        if let Some(u) = self.sessao.unidade.as_mut() {
            let r = projeto::remover(u, id);
            self.sessao
                .resultado(r, tx("app-analise_tirada_do_historico"));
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
                .falhar(tx("app-marque_no_historico_as_analises"));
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
            tx("app-relatorio_de_analises").to_string()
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
                self.sessao.avisar(fx(
                    "app-relatorio_gravado_e",
                    &[("h", vx(&h.display())), ("p", vx(&p.display()))],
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
                let origem = self.planilha.origem.clone();
                let aberto =
                    crate::qualidade::pedido(f, &c, &raiz, sub, &origem).and_then(|mut p| {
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
                    Ok(()) => fx(
                        "app-csv_gravado_em_o_utsim",
                        &[("c", vx(&c.display())), ("nome", vx(&f.nome()))],
                    ),
                    Err(e) => fx(
                        "app-csv_gravado_em",
                        &[("c", vx(&c.display())), ("e", vx(&e))],
                    ),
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
            ui.menu_button(tx("app-arquivo"), |ui| {
                if ui.button(tx("app-novo_estudo")).clicked() {
                    self.pedir_documento(crate::documento::Depois::Novo);
                }
                if ui.button(tx("app-inicio_unidade")).clicked() {
                    self.tela = Tela::Unidade;
                }
                if ui.button(tx("app-salvar_ctrl_s")).clicked() {
                    self.salvar();
                }
                if ui.button(tx("app-salvar_como_ctrl_shift_s")).clicked() {
                    self.salvar_como();
                }
                ui.separator();
                ui.add_enabled_ui(aberta, |ui| {
                    if ui.button(tx("app-nova_planilha")).clicked() {
                        self.dialogo = Some(Dialogo::NovaPlanilha {
                            nome: String::new(),
                        });
                    }
                    if ui.button(tx("app-importar_csv_ou_xlsx")).clicked() {
                        self.dialogo = Some(Dialogo::Importar {
                            caminho: String::new(),
                            abas: Vec::new(),
                            aba: 0,
                        });
                    }
                    if ui.button(tx("app-gravar_planilha")).clicked() {
                        self.gravar_planilha();
                    }
                    if ui.button(tx("app-exportar_planilha_em_xlsx")).clicked() {
                        self.exportar_xlsx();
                    }
                    ui.menu_button(tx("app-abrir_planilha"), |ui| {
                        if self.lista.is_empty() {
                            ui.weak(tx("app-nenhuma_planilha_gravada"));
                        }
                        for (id, nome) in self.lista.clone() {
                            if ui.button(&nome).clicked() {
                                self.pedir_abrir(&id);
                            }
                        }
                    });
                });
                ui.separator();
                if ui.button(tx("app-sair")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.add_enabled_ui(aberta, |ui| {
                ui.menu_button(tx("app-dados"), |ui| {
                    let n = self.planilha.colunas.len();
                    if ui.button(tx("app-nova_coluna")).clicked() {
                        self.dialogo = Some(Dialogo::NovaColuna {
                            nome: self.planilha.nome_livre(&format!("C{}", n + 1)),
                        });
                    }
                    if ui.button(tx("app-acrescentar_10_linhas")).clicked() {
                        self.planilha.adicionar_linhas(10);
                    }
                    ui.separator();
                    if ui.button(tx("app-empilhar_colunas")).clicked() {
                        self.dialogo = Some(Dialogo::Empilhar {
                            marcadas: vec![false; n],
                            nome: tx("app-empilhado").into(),
                        });
                    }
                    if ui.button(tx("app-desempilhar")).clicked() {
                        self.dialogo = Some(Dialogo::Desempilhar {
                            valor: 0,
                            grupo: n.saturating_sub(1),
                        });
                    }
                    if ui.button(tx("app-codificar")).clicked() {
                        self.dialogo = Some(Dialogo::Codificar {
                            col: self.coluna_sel.unwrap_or(0),
                            codigos: String::new(),
                            nome: String::new(),
                        });
                    }
                    if ui.button(tx("app-subconjunto")).clicked() {
                        self.dialogo = Some(Dialogo::Subconjunto {
                            col: self.coluna_sel.unwrap_or(0),
                            op: Operador::Igual,
                            valor: String::new(),
                        });
                    }
                    if ui.button(tx("app-ordenar")).clicked() {
                        self.dialogo = Some(Dialogo::Ordenar {
                            col: self.coluna_sel.unwrap_or(0),
                            crescente: true,
                        });
                    }
                    if ui.button(tx("app-calculadora")).clicked() {
                        self.dialogo = Some(Dialogo::Calculadora {
                            expressao: String::new(),
                            nome: self.planilha.nome_livre(tx("app-calculada")),
                        });
                    }
                });
                ui.menu_button(tx("app-estatistica"), |ui| {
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
                ui.menu_button(tx("app-simulacao"), |ui| {
                    if ui
                        .add_enabled(
                            self.simulando.is_none(),
                            egui::Button::new(tx("app-abrir_replicacoes_ou_experimento_do")),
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
                    if ui.button(tx("app-abrir_modelo_para_gravar")).clicked() {
                        self.dialogo = Some(Dialogo::AbrirModelo {
                            caminho: self
                                .modelo_sugerido()
                                .map(|c| c.display().to_string())
                                .unwrap_or_default(),
                        });
                    }
                    if ui
                        .add_enabled(
                            self.modelo.is_some(),
                            egui::Button::new(tx("app-modelo_aberto")),
                        )
                        .clicked()
                    {
                        self.tela = Tela::Modelo;
                    }
                });
                ui.menu_button(tx("gemeo-menu"), |ui| {
                    if ui
                        .add_enabled(
                            self.lendo_gemeo.is_none(),
                            egui::Button::new(tx("gemeo-abrir_gravacao")),
                        )
                        .clicked()
                    {
                        self.dialogo = Some(Dialogo::Gemeo(crate::gemeo::Abrir::default()));
                    }
                    if self.ao_vivo.is_some() {
                        if ui.button(tx("gemeo-parar_ao_vivo")).clicked() {
                            self.parar_ao_vivo();
                        }
                    } else if ui.button(tx("gemeo-acompanhar_ao_vivo")).clicked() {
                        self.dialogo = Some(Dialogo::GemeoAoVivo {
                            endereco: crate::gemeo::painel_de(&self.planilha)
                                .unwrap_or(crate::gemeo::PAINEL_PADRAO)
                                .to_string(),
                        });
                    }
                    ui.separator();
                    for t in itens_do_menu(Grupo::Gemeo) {
                        if ui.button(t.titulo()).clicked() {
                            self.dialogo = Some(Dialogo::Analise(Pedido::novo(t, &self.planilha)));
                        }
                    }
                    ui.separator();
                    if ui
                        .button(format!("{} ↗", tx("gemeo-carta_dos_dados_reais")))
                        .clicked()
                    {
                        self.qualidade_dos_dados_reais(Ferramenta::Carta);
                    }
                    if ui
                        .button(format!("{} ↗", tx("gemeo-capacidade_dos_dados_reais")))
                        .clicked()
                    {
                        self.qualidade_dos_dados_reais(Ferramenta::Capacidade);
                    }
                });
                ui.menu_button(tx("app-doe"), |ui| {
                    if ui.button(tx("app-criar_plano")).clicked() {
                        self.dialogo = Some(Dialogo::DoeCriar(crate::doe::Criar::default()));
                    }
                    let plano = crate::doe::colunas_de_fator(&self.planilha).is_some();
                    if ui
                        .add_enabled(
                            plano && self.simulando.is_none(),
                            egui::Button::new(tx("app-rodar_o_plano_no_modelo")),
                        )
                        .clicked()
                    {
                        let modelo = self
                            .modelo_sugerido()
                            .or_else(|| self.modelo.as_ref().map(|m| m.arquivo().to_path_buf()));
                        self.dialogo = Some(Dialogo::DoeRodar(crate::doe::Rodar::para(
                            &self.planilha,
                            modelo.as_deref(),
                        )));
                    }
                    ui.separator();
                    for t in itens_do_menu(Grupo::Doe) {
                        if ui.button(t.titulo()).clicked() {
                            self.dialogo = Some(Dialogo::Analise(Pedido::novo(t, &self.planilha)));
                        }
                    }
                });
                ui.menu_button(tx("app-graficos"), |ui| {
                    for t in Tipo::TODOS
                        .into_iter()
                        .filter(|t| t.grupo() == Grupo::Graficos)
                    {
                        if ui.button(t.titulo()).clicked() {
                            self.dialogo = Some(Dialogo::Analise(Pedido::novo(t, &self.planilha)));
                        }
                    }
                });
                ui.menu_button(tx("app-qualidade"), |ui| {
                    ui.weak(tx("app-abrem_no_utsim_qualidade"));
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
                ui.menu_button(tx("app-relatorios"), |ui| {
                    if ui
                        .add_enabled(
                            self.atual.is_some(),
                            egui::Button::new(tx("app-relatorio_desta_analise_html_e")),
                        )
                        .clicked()
                    {
                        self.relatorio_atual();
                    }
                    if ui.button(tx("app-relatorio_consolidado")).clicked() {
                        self.tela = Tela::Historico;
                        self.dialogo = Some(Dialogo::Consolidado {
                            titulo: tx("app-relatorio_de_analises").into(),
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
        let motivo = tx("app-abra_uma_unidade_no_inicio");
        let marca = |alterado: bool, t: String| if alterado { format!("{t} •") } else { t };
        let planilha = marca(
            self.alterada,
            fx("app-planilha-2", &[("nome", vx(&self.planilha.nome))]),
        );
        let modelo = self
            .modelo
            .as_ref()
            .map(|m| marca(m.pendente(), fx("app-modelo", &[("nome", vx(&m.nome()))])));
        let mut grupos = vec![
            Grupo {
                titulo: None,
                itens: vec![Item::novo(Tela::Unidade, tx("app-inicio"))],
            },
            Grupo {
                titulo: Some(tx("app-dados")),
                itens: vec![
                    Item::novo(Tela::Planilha, planilha.as_str()).bloqueado_se(sem, motivo),
                ],
            },
            Grupo {
                titulo: Some(tx("app-analise")),
                itens: vec![
                    Item::novo(Tela::Resultado, tx("app-resultado")).bloqueado_se(sem, motivo),
                    Item::novo(Tela::Historico, tx("app-historico")).bloqueado_se(sem, motivo),
                ],
            },
        ];
        if let Some(m) = &modelo {
            grupos.push(Grupo {
                titulo: Some(tx("app-modelo_do_utsim")),
                itens: vec![Item::novo(Tela::Modelo, m.as_str()).bloqueado_se(sem, motivo)],
            });
        }
        let linhas = match &self.sessao.unidade {
            Some(_) => vec![
                self.nome_unidade(),
                fx("app-autor", &[("autor", vx(&self.autor()))]),
            ],
            None => vec![tx("app-nenhuma_unidade_aberta").to_string()],
        };
        Barra {
            nome: crate::TITULO,
            cor: COR_APP,
            icone: Some(crate::ICONE),
            linhas: &linhas,
            grupos: &grupos,
        }
        .mostrar_com_pe(ui, &mut self.tela, |ui| {
            self.sessao.seletor_de_idioma(ui);
        });
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.sessao.atualizar_se_preciso(ui.ctx());
        self.sincronizar();
        self.receber_simulacao(ui.ctx());
        self.receber_gemeo(ui.ctx());
        self.receber_ao_vivo(ui.ctx());
        self.receber_respostas(ui.ctx());
        let agora = ui.ctx().input(|i| i.time);
        if let Some(m) = self.modelo.as_mut() {
            m.renovar_se_preciso(agora);
        }
        egui::Panel::top("documento").show(ui, |ui| self.barra_documento(ui));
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
        self.quadro_documento(&ctx);
    }
}

/// A cor do app (a mesma do lançador).
pub const COR_APP: egui::Color32 = egui::Color32::from_rgb(0x1F, 0xB5, 0xA3);

/// O nome, a cor e o ícone do app na abertura (os mesmos do lançador), na língua de agora.
pub fn marca_do_app() -> Marca {
    Marca {
        nome: crate::TITULO,
        subtitulo: tx("app-analise_estatistica"),
        cor: COR_APP,
        icone: Some(crate::ICONE),
        modelo: tx("app-abra_um_arquivo_ron_para"),
    }
}

impl App {
    /// A abertura: a unidade, as ações do Estatística e as planilhas gravadas.
    fn abertura(&mut self, ui: &mut egui::Ui) {
        let simulando = self.simulando.is_some();
        let extras = [
            Acao::nova(
                "nova_planilha",
                Simbolo::Planilha,
                tx("app-nova_planilha-2"),
                tx("app-uma_planilha_vazia_para_digitar"),
            ),
            Acao::nova(
                "importar",
                Simbolo::Importar,
                tx("app-importar_dados"),
                tx("app-traga_um_csv_ou_uma"),
            ),
            Acao::nova(
                "simular",
                Simbolo::Exemplo,
                tx("app-rodar_um_modelo_do_utsim"),
                tx("app-simule_as_replicacoes_ou_o"),
            )
            .bloqueada_se(simulando, tx("app-ja_ha_uma_simulacao_rodando")),
        ];
        let saida = {
            let lista = self.lista.clone();
            // A planilha à espera de confirmação para apagar, e quantas análises dependem dela.
            let pendente = self.apagar_pendente.clone().map(|id| {
                let n = self.dependentes(&id);
                (id, n)
            });
            let mut abrir = None;
            let mut pedir = None;
            let mut apagar = None;
            let mut cancelar = false;
            // O rascunho sai da sessão enquanto a tela inicial desenha: ela mostra abrir,
            // criar e as recentes, e o que abrir ali passa pela guarda.
            let guardado = self.antes_do_inicio();
            let s = self
                .inicial
                .ui_com(ui, &mut self.sessao, &marca_do_app(), &extras, |ui| {
                    if lista.is_empty() {
                        return;
                    }
                    ui.add_space(24.0);
                    ui.label(
                        egui::RichText::new(tx("app-planilhas_desta_unidade"))
                            .size(12.0)
                            .strong()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for (id, nome) in &lista {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if ui
                                    .button(nome)
                                    .on_hover_text(tx("app-abrir_a_planilha"))
                                    .clicked()
                                {
                                    abrir = Some(id.clone());
                                }
                                if ui
                                    .button("×")
                                    .on_hover_text(tx("ui-planilha-apagar_planilha"))
                                    .clicked()
                                {
                                    pedir = Some(id.clone());
                                }
                            });
                        }
                    });
                    // A confirmação diz o que se perde: as análises feitas sobre ela não
                    // poderão ser rodadas de novo.
                    if let Some((id, n)) = &pendente {
                        let nome = lista
                            .iter()
                            .find(|(i, _)| i == id)
                            .map_or("", |(_, n)| n.as_str());
                        ui.add_space(6.0);
                        ui.group(|ui| {
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                fx(
                                    "app-apagar_planilha_pergunta",
                                    &[("nome", vx(&nome)), ("n", vx(n))],
                                ),
                            );
                            ui.horizontal(|ui| {
                                let sim = egui::RichText::new(tx("ui-planilha-apagar_planilha"))
                                    .color(ui.visuals().error_fg_color);
                                if ui.button(sim).clicked() {
                                    apagar = Some(id.clone());
                                }
                                if ui.button(tx("ui-dialogos-cancelar")).clicked() {
                                    cancelar = true;
                                }
                            });
                        });
                    }
                });
            self.depois_do_inicio(guardado);
            if let Some(id) = abrir {
                self.pedir_abrir(&id);
            }
            if let Some(id) = pedir {
                self.apagar_pendente = Some(id);
            }
            if cancelar {
                self.apagar_pendente = None;
            }
            if let Some(id) = apagar {
                self.apagar_pendente = None;
                self.apagar_planilha(&id);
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
                    tx("app-escolha_o_arquivo_de_dados"),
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
                    tx("app-escolha_o_modelo_ou_o"),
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
            // Os pedidos do modo sem pasta não vêm: a Estatística não o liga.
            Some(Saida::Acao(_) | Saida::PedirAbrir(_) | Saida::PedirNova) | None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        utsim_ui_tema::maximizar_no_inicio(ui.ctx());
        self.draw(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.sair_documento();
        if let Some(Err(e)) = self.responder_pedido() {
            eprintln!("resposta do pedido: {e}");
        }
    }
}

/// Os tipos de análise de um grupo do menu (para os testes e o manual).
pub fn itens_do_menu(g: Grupo) -> Vec<Tipo> {
    Tipo::TODOS.into_iter().filter(|t| t.grupo() == g).collect()
}

/// Os dois caminhos apontam para o mesmo arquivo (comparados já resolvidos, quando dá).
pub(crate) fn mesmo_arquivo(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}
