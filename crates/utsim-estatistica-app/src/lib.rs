//! UTSim Estatística (`docs/plano_estatistica.md`, etapas E1 e E2): planilha com colunas tipadas,
//! importação de CSV e xlsx, análises estatísticas sobre as contas que já existem na
//! família (`utsim-stats`, `utsim-quality`, receitas de `utsim-lss-core`), gráficos,
//! histórico de análises na pasta de unidade e relatórios em HTML e PDF. Janela nativa
//! (eframe/egui). Capacidade, cartas e MSA abrem no UTSim Qualidade.
//!
//! E2: replicações e experimentos do UTSim como planilha de origem "Simulado"
//! (`simulacao`), comparar cenários, TOST, precisão e ajuste de distribuição
//! (`analise_simulacao`), e a proposta gravada no modelo com a trava e o desfazer
//! (`modelo`).
//!
//! E3: planos de experimento, superfície e desejabilidade (`doe`), a rodada do plano no
//! modelo e o pedido `planejar_experimento` de outro app (`atender`).
//!
//! Projeto Gêmeo Digital: a gravação do gêmeo e o painel local dele como planilha de
//! origem "Real", e o real contra o simulado do mesmo modelo (`gemeo`).
//!
//! Os módulos sem janela (`planilha`, `calculadora`, `importar`, `analise`, `relatorio`,
//! `projeto`, `qualidade`, `simulacao`, `modelo`, `gemeo`) são testados sem renderizador.

pub mod analise;
pub mod analise_simulacao;
pub mod app;
pub mod atender;
pub mod calculadora;
pub mod documento;
pub mod doe;
pub mod exportar;
pub mod gemeo;
pub mod grade;
pub mod importar;
pub mod johnson;
pub mod logistica;
pub mod modelo;
pub mod planilha;
pub mod projeto;
pub mod qualidade;
pub mod relatorio;
pub mod simulacao;
pub mod texto;
pub mod tolerancia;
pub mod ui_dialogos;
pub mod ui_modelo;
pub mod ui_planilha;
pub mod ui_resultado;

pub use app::{App, Dialogo, Tela};

pub const TITULO: &str = "UTSim Estatística";

/// O ícone do app (o mesmo do lançador), na janela e na abertura.
pub const ICONE: &[u8] = include_bytes!("../../../assets/icone/familia/estatistica_256.png");
/// A cor do app (capa dos relatórios e launcher).
pub const COR: &str = "#1FB5A3";
