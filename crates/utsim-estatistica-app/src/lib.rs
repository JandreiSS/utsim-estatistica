//! UTSim Estatística (`docs/plano_estatistica.md`, etapa E1): planilha com colunas tipadas,
//! importação de CSV e xlsx, análises estatísticas sobre as contas que já existem na
//! família (`utsim-stats`, `utsim-quality`, receitas de `utsim-lss-core`), gráficos,
//! histórico de análises na pasta de unidade e relatórios em HTML e PDF. Janela nativa
//! (eframe/egui). Capacidade, cartas e MSA abrem no UTSim Qualidade.
//!
//! Os módulos sem janela (`planilha`, `calculadora`, `importar`, `analise`, `relatorio`,
//! `projeto`, `qualidade`) são testados sem renderizador.

pub mod analise;
pub mod app;
pub mod calculadora;
pub mod importar;
pub mod planilha;
pub mod projeto;
pub mod qualidade;
pub mod relatorio;
pub mod ui_dialogos;
pub mod ui_planilha;
pub mod ui_resultado;

pub use app::{App, Dialogo, Tela};

pub const TITULO: &str = "UTSim Estatística";
/// A cor do app (capa dos relatórios e launcher).
pub const COR: &str = "#1FB5A3";
