//! As análises dos menus: o que cada uma pede (campos do formulário), o pedido gravado no
//! histórico (com as colunas pelo nome, para rodar de novo mesmo se a ordem mudar) e a
//! execução sobre as contas que já existem:
//!
//! - as receitas puras de `utsim_lss_core::analises` (as mesmas do Seis Sigma);
//! - `utsim_stats` para o que as receitas não devolvem: comparações de Tukey, tabelas da
//!   ANOVA, coeficientes da regressão, matriz de correlação e os dados dos gráficos.
//!
//! Capacidade, cartas e MSA não estão aqui: abrem no UTSim Qualidade (decisão D3).

use serde::{Deserialize, Serialize};
use utsim_lss_core::analises::{self, Outcome, Recipe, Table};
use utsim_stats::correlation::CorrelationMatrix;
use utsim_stats::descriptive::{self, BinRule, PlottingPosition, QuantileMethod};
use utsim_stats::{anova2, hypothesis, power, regression};

use crate::planilha::{Planilha, Tipo as TipoColuna, fmt};

/// Rótulo do campo da coluna das replicações (comparar cenários).
pub const REPLICACAO: &str = "Replicação";

/// Nível de confiança dos intervalos e testes.
pub const NIVEL: f64 = analises::LEVEL;

/// Os grupos do menu Estatística.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grupo {
    Basica,
    Anova,
    NaoParametrica,
    Tabelas,
    Regressao,
    Poder,
    Simulacao,
    Graficos,
    /// O menu DOE (planejamento de experimentos).
    Doe,
}

impl Grupo {
    pub fn nome(self) -> &'static str {
        match self {
            Grupo::Basica => "Estatística básica",
            Grupo::Anova => "ANOVA",
            Grupo::NaoParametrica => "Não paramétricos",
            Grupo::Tabelas => "Tabelas",
            Grupo::Regressao => "Regressão e correlação",
            Grupo::Poder => "Poder e tamanho de amostra",
            Grupo::Simulacao => "Simulação",
            Grupo::Graficos => "Gráficos",
            Grupo::Doe => "DOE",
        }
    }
}

/// O tipo de análise (um item de menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Descritiva,
    Normalidade,
    TUma,
    TDuas,
    TPareado,
    Proporcao,
    DuasProporcoes,
    Variancias,
    Anova,
    AnovaDois,
    MannWhitney,
    Wilcoxon,
    KruskalWallis,
    Mood,
    Friedman,
    QuiQuadrado,
    Regressao,
    Correlacao,
    Poder,
    Histograma,
    Boxplot,
    ProbNormal,
    Dispersao,
    Equivalencia,
    Cenarios,
    Precisao,
    AjusteDistribuicao,
    Superficie,
    Desejabilidade,
}

/// O que um campo do formulário pede.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TipoCampo {
    /// Uma coluna (`numerica`: só colunas de números).
    Coluna {
        numerica: bool,
    },
    /// Várias colunas de números, ao menos `minimo`.
    Colunas {
        minimo: usize,
    },
    Numero {
        padrao: f64,
    },
    Opcao {
        opcoes: &'static [&'static str],
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Campo {
    pub rotulo: &'static str,
    pub tipo: TipoCampo,
}

const fn coluna(rotulo: &'static str) -> Campo {
    Campo {
        rotulo,
        tipo: TipoCampo::Coluna { numerica: true },
    }
}

const fn grupo(rotulo: &'static str) -> Campo {
    Campo {
        rotulo,
        tipo: TipoCampo::Coluna { numerica: false },
    }
}

const fn numero(rotulo: &'static str, padrao: f64) -> Campo {
    Campo {
        rotulo,
        tipo: TipoCampo::Numero { padrao },
    }
}

const fn colunas(rotulo: &'static str, minimo: usize) -> Campo {
    Campo {
        rotulo,
        tipo: TipoCampo::Colunas { minimo },
    }
}

const fn opcao(rotulo: &'static str, opcoes: &'static [&'static str]) -> Campo {
    Campo {
        rotulo,
        tipo: TipoCampo::Opcao { opcoes },
    }
}

impl Tipo {
    pub const TODOS: [Tipo; 29] = [
        Tipo::Descritiva,
        Tipo::Normalidade,
        Tipo::TUma,
        Tipo::TDuas,
        Tipo::TPareado,
        Tipo::Proporcao,
        Tipo::DuasProporcoes,
        Tipo::Variancias,
        Tipo::Equivalencia,
        Tipo::Anova,
        Tipo::AnovaDois,
        Tipo::MannWhitney,
        Tipo::Wilcoxon,
        Tipo::KruskalWallis,
        Tipo::Mood,
        Tipo::Friedman,
        Tipo::QuiQuadrado,
        Tipo::Regressao,
        Tipo::Correlacao,
        Tipo::Poder,
        Tipo::Histograma,
        Tipo::Boxplot,
        Tipo::ProbNormal,
        Tipo::Dispersao,
        Tipo::Cenarios,
        Tipo::Precisao,
        Tipo::AjusteDistribuicao,
        Tipo::Superficie,
        Tipo::Desejabilidade,
    ];

    pub fn titulo(self) -> &'static str {
        match self {
            Tipo::Descritiva => "Estatística descritiva",
            Tipo::Normalidade => "Teste de normalidade (Anderson-Darling)",
            Tipo::TUma => "Teste t de uma amostra",
            Tipo::TDuas => "Teste t de duas amostras",
            Tipo::TPareado => "Teste t pareado",
            Tipo::Proporcao => "Teste de uma proporção",
            Tipo::DuasProporcoes => "Teste de duas proporções",
            Tipo::Variancias => "Igualdade de variâncias (Levene e Bartlett)",
            Tipo::Anova => "ANOVA de um fator com Tukey",
            Tipo::AnovaDois => "ANOVA de dois fatores",
            Tipo::MannWhitney => "Mann-Whitney",
            Tipo::Wilcoxon => "Wilcoxon pareado",
            Tipo::KruskalWallis => "Kruskal-Wallis",
            Tipo::Mood => "Mediana de Mood",
            Tipo::Friedman => "Friedman",
            Tipo::QuiQuadrado => "Qui-quadrado de independência",
            Tipo::Regressao => "Regressão linear",
            Tipo::Correlacao => "Correlação",
            Tipo::Poder => "Poder e tamanho de amostra",
            Tipo::Histograma => "Histograma",
            Tipo::Boxplot => "Boxplot",
            Tipo::ProbNormal => "Gráfico de probabilidade normal",
            Tipo::Dispersao => "Gráfico de dispersão",
            Tipo::Equivalencia => "Equivalência (TOST)",
            Tipo::Cenarios => "Comparar cenários",
            Tipo::Precisao => "Precisão e replicações necessárias",
            Tipo::AjusteDistribuicao => "Ajuste de distribuição",
            Tipo::Superficie => "Analisar superfície de resposta",
            Tipo::Desejabilidade => "Otimizar respostas (desejabilidade)",
        }
    }

    pub fn grupo(self) -> Grupo {
        match self {
            Tipo::Descritiva
            | Tipo::Normalidade
            | Tipo::TUma
            | Tipo::TDuas
            | Tipo::TPareado
            | Tipo::Proporcao
            | Tipo::DuasProporcoes
            | Tipo::Variancias
            | Tipo::Equivalencia => Grupo::Basica,
            Tipo::Anova | Tipo::AnovaDois => Grupo::Anova,
            Tipo::MannWhitney
            | Tipo::Wilcoxon
            | Tipo::KruskalWallis
            | Tipo::Mood
            | Tipo::Friedman => Grupo::NaoParametrica,
            Tipo::QuiQuadrado => Grupo::Tabelas,
            Tipo::Regressao | Tipo::Correlacao => Grupo::Regressao,
            Tipo::Poder => Grupo::Poder,
            Tipo::Cenarios | Tipo::Precisao | Tipo::AjusteDistribuicao => Grupo::Simulacao,
            Tipo::Histograma | Tipo::Boxplot | Tipo::ProbNormal | Tipo::Dispersao => {
                Grupo::Graficos
            }
            Tipo::Superficie | Tipo::Desejabilidade => Grupo::Doe,
        }
    }

    pub fn campos(self) -> Vec<Campo> {
        match self {
            Tipo::Descritiva => vec![colunas("Variáveis", 1)],
            Tipo::Normalidade | Tipo::Histograma | Tipo::ProbNormal => vec![coluna("Variável")],
            Tipo::TUma => vec![coluna("Amostra"), numero("Média de referência (μ₀)", 0.0)],
            Tipo::TDuas => vec![
                coluna("Amostra 1"),
                coluna("Amostra 2"),
                opcao("Variâncias", &["diferentes (Welch)", "iguais (combinada)"]),
            ],
            Tipo::TPareado | Tipo::Wilcoxon => vec![coluna("Antes"), coluna("Depois")],
            Tipo::MannWhitney => vec![coluna("Amostra 1"), coluna("Amostra 2")],
            Tipo::Proporcao => vec![
                numero("Eventos (x)", 10.0),
                numero("Tamanho da amostra (n)", 100.0),
                numero("Proporção de referência (p₀)", 0.5),
            ],
            Tipo::DuasProporcoes => vec![
                numero("Eventos da amostra 1 (x₁)", 10.0),
                numero("Tamanho da amostra 1 (n₁)", 100.0),
                numero("Eventos da amostra 2 (x₂)", 20.0),
                numero("Tamanho da amostra 2 (n₂)", 100.0),
            ],
            Tipo::Variancias | Tipo::Anova | Tipo::KruskalWallis | Tipo::Mood => {
                vec![coluna("Valores"), grupo("Grupos")]
            }
            Tipo::AnovaDois => vec![coluna("Resposta"), grupo("Fator A"), grupo("Fator B")],
            Tipo::Friedman => vec![coluna("Valores"), grupo("Tratamento"), grupo("Bloco")],
            Tipo::QuiQuadrado => vec![grupo("Variável das linhas"), grupo("Variável das colunas")],
            Tipo::Regressao => vec![coluna("Resposta (y)"), colunas("Preditores (x)", 1)],
            Tipo::Correlacao => vec![
                colunas("Variáveis", 2),
                opcao("Coeficiente", &["Pearson", "Spearman"]),
            ],
            Tipo::Poder => vec![
                opcao(
                    "Comparação",
                    &["uma média", "duas médias", "duas proporções"],
                ),
                numero("Diferença a detectar (ou p₁)", 1.0),
                numero("Desvio-padrão (ou p₂)", 1.0),
                numero("Poder desejado", 0.8),
                numero("Significância (α)", 0.05),
            ],
            Tipo::Boxplot => vec![colunas("Variáveis", 1)],
            Tipo::Dispersao => vec![coluna("X"), coluna("Y")],
            Tipo::Equivalencia => vec![
                coluna("Amostra 1"),
                coluna("Amostra 2"),
                opcao(
                    "Comparação",
                    &[
                        "duas amostras (Welch)",
                        "pareada (amostra 1 − amostra 2)",
                        "só a amostra 1 contra μ₀",
                    ],
                ),
                numero("Limite inferior da diferença", -1.0),
                numero("Limite superior da diferença", 1.0),
                numero("μ₀ (só para uma amostra)", 0.0),
                numero("Significância (α)", 0.05),
            ],
            Tipo::Cenarios => vec![coluna("Resposta"), grupo("Cenário"), coluna(REPLICACAO)],
            Tipo::Precisao => vec![
                colunas("Indicadores (uma linha por replicação)", 1),
                opcao(
                    "Meia-largura desejada",
                    &["relativa à média (%)", "absoluta"],
                ),
                numero("Valor da meia-largura", 5.0),
                numero("Confiança", NIVEL),
            ],
            Tipo::Superficie => vec![
                coluna("Resposta"),
                colunas("Fatores (codificados)", 1),
                opcao("Modelo", &crate::doe::MODELOS),
            ],
            Tipo::Desejabilidade => {
                let mut v = vec![
                    colunas("Fatores (codificados)", 1),
                    colunas("Respostas (uma ou duas)", 1),
                ];
                for (o, i, a, s) in [
                    (
                        "Objetivo da resposta 1",
                        "Limite inferior 1",
                        "Alvo 1 (só no objetivo alvo)",
                        "Limite superior 1",
                    ),
                    (
                        "Objetivo da resposta 2",
                        "Limite inferior 2",
                        "Alvo 2 (só no objetivo alvo)",
                        "Limite superior 2",
                    ),
                ] {
                    v.push(opcao(o, &crate::doe::OBJETIVOS));
                    v.push(numero(i, 0.0));
                    v.push(numero(a, 0.5));
                    v.push(numero(s, 1.0));
                }
                v
            }
            Tipo::AjusteDistribuicao => vec![
                coluna("Dados"),
                opcao(
                    "Critério",
                    &["AIC", "BIC", "Kolmogorov-Smirnov", "Anderson-Darling"],
                ),
            ],
        }
    }
}

/// O valor de um campo. As colunas vão pelo nome.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Valor {
    Coluna(Option<String>),
    Colunas(Vec<String>),
    Numero(f64),
    Opcao(usize),
}

/// Uma análise pedida: o tipo e os valores dos campos, na ordem de [`Tipo::campos`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pedido {
    pub tipo: Tipo,
    pub valores: Vec<Valor>,
}

impl Pedido {
    /// Um pedido com valores iniciais: as colunas de números na ordem, a primeira coluna de
    /// texto para os grupos, os números padrão.
    pub fn novo(tipo: Tipo, p: &Planilha) -> Pedido {
        let replicacao = p
            .indice(crate::simulacao::COL_REPLICACAO)
            .filter(|&i| p.colunas[i].tipo == TipoColuna::Numero)
            .map(|i| p.colunas[i].nome.clone());
        // A coluna das replicações de uma planilha simulada só vai no campo dela.
        let numericas: Vec<String> = p
            .colunas
            .iter()
            .filter(|c| c.tipo == TipoColuna::Numero && Some(&c.nome) != replicacao.as_ref())
            .map(|c| c.nome.clone())
            .collect();
        let textos: Vec<String> = p
            .colunas
            .iter()
            .filter(|c| c.tipo != TipoColuna::Numero)
            .map(|c| c.nome.clone())
            .collect();
        let (mut kn, mut kt) = (0usize, 0usize);
        let valores = tipo
            .campos()
            .iter()
            .map(|c| match c.tipo {
                TipoCampo::Coluna { numerica: true } if c.rotulo == REPLICACAO => {
                    Valor::Coluna(replicacao.clone().or_else(|| numericas.last().cloned()))
                }
                TipoCampo::Coluna { numerica: true } => {
                    let v = numericas.get(kn).cloned();
                    kn += 1;
                    Valor::Coluna(v)
                }
                TipoCampo::Coluna { numerica: false } => {
                    let v = textos.get(kt).or_else(|| numericas.last()).cloned();
                    kt += 1;
                    Valor::Coluna(v)
                }
                TipoCampo::Colunas { minimo } => {
                    let v: Vec<String> = numericas
                        .iter()
                        .skip(kn)
                        .take(minimo.max(1))
                        .cloned()
                        .collect();
                    kn += v.len();
                    Valor::Colunas(v)
                }
                TipoCampo::Numero { padrao } => Valor::Numero(padrao),
                TipoCampo::Opcao { .. } => Valor::Opcao(0),
            })
            .collect();
        Pedido { tipo, valores }
    }

    pub(crate) fn coluna(&self, k: usize) -> Option<&str> {
        match self.valores.get(k) {
            Some(Valor::Coluna(Some(c))) => Some(c),
            _ => None,
        }
    }

    pub(crate) fn lista(&self, k: usize) -> &[String] {
        match self.valores.get(k) {
            Some(Valor::Colunas(v)) => v,
            _ => &[],
        }
    }

    pub(crate) fn numero(&self, k: usize) -> f64 {
        match self.valores.get(k) {
            Some(Valor::Numero(v)) => *v,
            _ => f64::NAN,
        }
    }

    pub(crate) fn opcao(&self, k: usize) -> usize {
        match self.valores.get(k) {
            Some(Valor::Opcao(v)) => *v,
            _ => 0,
        }
    }

    /// As colunas usadas, para a descrição e o relatório.
    pub fn colunas_usadas(&self) -> Vec<String> {
        let mut v = Vec::new();
        for x in &self.valores {
            match x {
                Valor::Coluna(Some(c)) => v.push(c.clone()),
                Valor::Colunas(l) => v.extend(l.iter().cloned()),
                _ => {}
            }
        }
        v
    }

    /// "Teste t de duas amostras: A, B".
    pub fn descricao(&self) -> String {
        let c = self.colunas_usadas();
        if c.is_empty() {
            self.tipo.titulo().to_string()
        } else {
            format!("{}: {}", self.tipo.titulo(), c.join(", "))
        }
    }

    /// Confere o pedido contra a planilha: colunas existentes e do tipo certo.
    pub fn validar(&self, p: &Planilha) -> Result<(), String> {
        let campos = self.tipo.campos();
        if campos.len() != self.valores.len() {
            return Err("pedido incompleto".into());
        }
        for (c, v) in campos.iter().zip(&self.valores) {
            match (c.tipo, v) {
                (TipoCampo::Coluna { numerica }, Valor::Coluna(nome)) => {
                    let nome = nome
                        .as_deref()
                        .ok_or_else(|| format!("escolha a coluna de '{}'", c.rotulo))?;
                    let i = p
                        .indice(nome)
                        .ok_or_else(|| format!("a coluna '{nome}' não existe mais na planilha"))?;
                    if numerica && p.colunas[i].tipo != TipoColuna::Numero {
                        return Err(format!(
                            "'{}' pede uma coluna de números, e '{nome}' é de {}",
                            c.rotulo,
                            p.colunas[i].tipo.nome()
                        ));
                    }
                }
                (TipoCampo::Colunas { minimo }, Valor::Colunas(l)) => {
                    if l.len() < minimo {
                        return Err(format!("'{}' pede ao menos {minimo} coluna(s)", c.rotulo));
                    }
                    for nome in l {
                        let i = p.indice(nome).ok_or_else(|| {
                            format!("a coluna '{nome}' não existe mais na planilha")
                        })?;
                        if p.colunas[i].tipo != TipoColuna::Numero {
                            return Err(format!("'{nome}' não é uma coluna de números"));
                        }
                    }
                }
                (TipoCampo::Numero { .. }, Valor::Numero(x)) if x.is_finite() => {}
                (TipoCampo::Numero { .. }, Valor::Numero(_)) => {
                    return Err(format!("'{}' precisa de um número", c.rotulo));
                }
                (TipoCampo::Opcao { opcoes }, Valor::Opcao(k)) if *k < opcoes.len() => {}
                _ => return Err(format!("valor inválido em '{}'", c.rotulo)),
            }
        }
        Ok(())
    }
}

// --- resultado ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tabela {
    pub titulo: String,
    pub cabecalho: Vec<String>,
    pub linhas: Vec<Vec<String>>,
}

/// As cinco medidas de uma caixa e os valores atípicos.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Caixa {
    pub rotulo: String,
    pub n: usize,
    pub min: f64,
    pub q1: f64,
    pub mediana: f64,
    pub q3: f64,
    pub max: f64,
    pub bigode_inf: f64,
    pub bigode_sup: f64,
    pub atipicos: Vec<f64>,
}

/// Os dados de um gráfico, desenhados pela tela (egui_plot) e pelo relatório.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Grafico {
    Histograma {
        titulo: String,
        valores: Vec<f64>,
        bordas: Vec<f64>,
        contagens: Vec<usize>,
        /// Contagens esperadas por classe sob uma distribuição ajustada (vazio: nenhuma).
        #[serde(default)]
        esperadas: Vec<f64>,
    },
    Caixas {
        titulo: String,
        caixas: Vec<Caixa>,
    },
    /// Valor no eixo x e escore normal no eixo y; a reta é a da normal ajustada.
    ProbNormal {
        titulo: String,
        pontos: Vec<(f64, f64)>,
        media: f64,
        desvio: f64,
    },
    Dispersao {
        titulo: String,
        x: String,
        y: String,
        pontos: Vec<(f64, f64)>,
        /// `y = a + b·x` de mínimos quadrados.
        reta: Option<(f64, f64)>,
    },
    Linhas {
        titulo: String,
        barras: bool,
        rotulos: Vec<String>,
        series: Vec<(String, Vec<f64>)>,
        referencias: Vec<(String, f64)>,
    },
}

impl Grafico {
    pub fn titulo(&self) -> &str {
        match self {
            Grafico::Histograma { titulo, .. }
            | Grafico::Caixas { titulo, .. }
            | Grafico::ProbNormal { titulo, .. }
            | Grafico::Dispersao { titulo, .. }
            | Grafico::Linhas { titulo, .. } => titulo,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Resultado {
    /// Números com rótulo, na ordem.
    pub valores: Vec<(String, f64)>,
    pub conclusao: String,
    pub avisos: Vec<String>,
    pub tabelas: Vec<Tabela>,
    pub graficos: Vec<Grafico>,
    /// O que a análise propõe gravar no modelo (ajuste de distribuição, precisão).
    #[serde(default)]
    pub proposta: Option<Proposta>,
}

/// Uma mudança no modelo proposta por uma análise; só vai ao modelo quando o usuário
/// aplica (com a trava).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proposta {
    /// A distribuição escolhida, em uma linha de RON, para um campo de distribuição.
    Dist { familia: String, ron: String },
    /// O total de replicações que atinge a precisão pedida (`run.replications`).
    Replicacoes(u32),
}

impl Resultado {
    pub fn valor(&self, rotulo: &str) -> Option<f64> {
        self.valores
            .iter()
            .find(|(l, _)| l == rotulo)
            .map(|(_, v)| *v)
    }

    fn de(o: Outcome) -> Resultado {
        let mut r = Resultado {
            valores: o.lines,
            conclusao: o.verdict,
            avisos: o.notes,
            ..Resultado::default()
        };
        for p in o.plots {
            r.graficos.push(Grafico::Linhas {
                titulo: p.title,
                barras: p.bars,
                rotulos: p.labels,
                series: p.series,
                referencias: Vec::new(),
            });
        }
        r
    }
}

// --- execução ----------------------------------------------------------------------------

fn indice(p: &Planilha, nome: &str) -> Result<usize, String> {
    p.indice(nome)
        .ok_or_else(|| format!("a coluna '{nome}' não existe"))
}

/// Os valores de `valor` separados pelos rótulos de `grupo` (rótulos em ordem, vazios fora),
/// como nas receitas.
pub fn agrupar(p: &Planilha, valor: usize, grupo: usize) -> (Vec<String>, Vec<Vec<f64>>) {
    let rot: Vec<String> = (0..p.linhas())
        .map(|l| p.celula(l, grupo).trim().to_string())
        .collect();
    let mut chaves: Vec<String> = rot.iter().filter(|s| !s.is_empty()).cloned().collect();
    chaves.sort();
    chaves.dedup();
    let mut g = vec![Vec::new(); chaves.len()];
    for (x, r) in p.numeros(valor).into_iter().zip(&rot) {
        if let (Some(x), Some(i)) = (x, chaves.iter().position(|k| k == r)) {
            g[i].push(x);
        }
    }
    (chaves, g)
}

/// Pares de números de duas colunas (linhas em que as duas têm número).
pub(crate) fn pares(p: &Planilha, a: usize, b: usize) -> (Vec<f64>, Vec<f64>) {
    p.numeros(a)
        .into_iter()
        .zip(p.numeros(b))
        .filter_map(|(x, y)| Some((x?, y?)))
        .unzip()
}

pub fn caixa(rotulo: &str, xs: &[f64]) -> Option<Caixa> {
    let b = descriptive::boxplot(xs, QuantileMethod::default())?;
    Some(Caixa {
        rotulo: rotulo.to_string(),
        n: xs.len(),
        min: b.min,
        q1: b.q1,
        mediana: b.median,
        q3: b.q3,
        max: b.max,
        bigode_inf: b.lower_whisker,
        bigode_sup: b.upper_whisker,
        atipicos: b.outliers,
    })
}

pub(crate) fn histograma(titulo: &str, xs: &[f64]) -> Option<Grafico> {
    let h = descriptive::histogram(xs, BinRule::Sturges)?;
    Some(Grafico::Histograma {
        titulo: titulo.to_string(),
        valores: xs.to_vec(),
        bordas: h.edges,
        contagens: h.counts,
        esperadas: Vec::new(),
    })
}

fn prob_normal(titulo: &str, xs: &[f64]) -> Option<Grafico> {
    let pp = descriptive::normal_probability_plot(xs, PlottingPosition::default())?;
    Some(Grafico::ProbNormal {
        titulo: titulo.to_string(),
        pontos: pp.points.iter().map(|q| (q.value, q.z)).collect(),
        media: pp.mean,
        desvio: pp.sd,
    })
}

/// `(a, b)` da reta de mínimos quadrados `y = a + b·x`.
pub fn reta(x: &[f64], y: &[f64]) -> Option<(f64, f64)> {
    let n = x.len().min(y.len());
    if n < 2 {
        return None;
    }
    let (mx, my) = (
        x[..n].iter().sum::<f64>() / n as f64,
        y[..n].iter().sum::<f64>() / n as f64,
    );
    let sxx: f64 = x[..n].iter().map(|v| (v - mx).powi(2)).sum();
    if sxx <= 0.0 {
        return None;
    }
    let sxy: f64 = x[..n]
        .iter()
        .zip(&y[..n])
        .map(|(a, b)| (a - mx) * (b - my))
        .sum();
    let b = sxy / sxx;
    Some((my - b * mx, b))
}

fn dispersao(titulo: &str, nx: &str, ny: &str, x: &[f64], y: &[f64]) -> Grafico {
    Grafico::Dispersao {
        titulo: titulo.to_string(),
        x: nx.to_string(),
        y: ny.to_string(),
        pontos: x.iter().copied().zip(y.iter().copied()).collect(),
        reta: reta(x, y),
    }
}

pub(crate) fn caixas(titulo: &str, grupos: &[(String, Vec<f64>)]) -> Option<Grafico> {
    let v: Vec<Caixa> = grupos.iter().filter_map(|(r, x)| caixa(r, x)).collect();
    (!v.is_empty()).then(|| Grafico::Caixas {
        titulo: titulo.to_string(),
        caixas: v,
    })
}

pub(crate) fn p_texto(p: f64) -> String {
    if p < 0.0001 {
        "< 0,0001".into()
    } else {
        fmt(p)
    }
}

/// Roda a análise sobre a planilha.
pub fn executar(pedido: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    pedido.validar(p)?;
    let tabela = Table::parse(&p.texto_tabela());
    let col = |k: usize| -> Result<usize, String> {
        indice(p, pedido.coluna(k).ok_or("coluna não escolhida")?)
    };
    let receita =
        |r: Recipe| -> Result<Resultado, String> { analises::run(&r, &tabela).map(Resultado::de) };
    let mut g: Vec<Grafico> = Vec::new();
    let mut r = match pedido.tipo {
        Tipo::Descritiva => {
            let nomes = pedido.lista(0);
            let mut t = Tabela {
                titulo: "Resumo".into(),
                cabecalho: [
                    "Variável",
                    "n",
                    "ausentes",
                    "média",
                    "desvio",
                    "mín.",
                    "Q1",
                    "mediana",
                    "Q3",
                    "máx.",
                ]
                .map(String::from)
                .to_vec(),
                linhas: Vec::new(),
            };
            let mut primeiro = None;
            for nome in nomes {
                let i = indice(p, nome)?;
                let xs = p.valores(i);
                let d = descriptive::describe(&xs, NIVEL, QuantileMethod::default())
                    .ok_or_else(|| format!("'{nome}' não tem valores"))?;
                let ausentes = p.numeros(i).iter().filter(|v| v.is_none()).count();
                t.linhas.push(vec![
                    nome.clone(),
                    d.n.to_string(),
                    ausentes.to_string(),
                    fmt(d.mean),
                    fmt(d.sd),
                    fmt(d.min),
                    fmt(d.q1),
                    fmt(d.median),
                    fmt(d.q3),
                    fmt(d.max),
                ]);
                if primeiro.is_none() {
                    primeiro = Some(receita(Recipe::Descriptive { col: i })?);
                }
            }
            let mut r = primeiro.unwrap_or_default();
            if nomes.len() > 1 {
                r.conclusao = format!("estatística descritiva de {} variáveis", nomes.len());
            }
            r.tabelas.push(t);
            let grupos: Vec<(String, Vec<f64>)> = nomes
                .iter()
                .map(|n| (n.clone(), p.valores(p.indice(n).unwrap_or(0))))
                .collect();
            if let Some((n, xs)) = grupos.first() {
                g.extend(histograma(&format!("Histograma de {n}"), xs));
            }
            g.extend(caixas("Boxplot", &grupos));
            if let Some((n, xs)) = grupos.first() {
                g.extend(prob_normal(&format!("Probabilidade normal de {n}"), xs));
            }
            r
        }
        Tipo::Normalidade => {
            let i = col(0)?;
            let r = receita(Recipe::Normality { col: i })?;
            g.extend(prob_normal(
                &format!("Probabilidade normal de {}", p.colunas[i].nome),
                &p.valores(i),
            ));
            r
        }
        Tipo::TUma => {
            let i = col(0)?;
            let r = receita(Recipe::TOne {
                col: i,
                mu0: pedido.numero(1),
            })?;
            g.extend(caixas(
                "Boxplot",
                &[(p.colunas[i].nome.clone(), p.valores(i))],
            ));
            r
        }
        Tipo::TDuas | Tipo::MannWhitney => {
            let (a, b) = (col(0)?, col(1)?);
            let r = if pedido.tipo == Tipo::TDuas {
                receita(Recipe::TTwo {
                    a,
                    b,
                    pooled: pedido.opcao(2) == 1,
                })?
            } else {
                receita(Recipe::MannWhitney { a, b })?
            };
            g.extend(caixas(
                "Boxplot das amostras",
                &[
                    (p.colunas[a].nome.clone(), p.valores(a)),
                    (p.colunas[b].nome.clone(), p.valores(b)),
                ],
            ));
            r
        }
        Tipo::TPareado | Tipo::Wilcoxon => {
            let (a, b) = (col(0)?, col(1)?);
            let r = if pedido.tipo == Tipo::TPareado {
                receita(Recipe::TPaired { a, b })?
            } else {
                receita(Recipe::Wilcoxon { a, b })?
            };
            let (x, y) = pares(p, a, b);
            let d: Vec<f64> = y.iter().zip(&x).map(|(v, u)| v - u).collect();
            g.extend(histograma("Histograma das diferenças (depois − antes)", &d));
            r
        }
        Tipo::Proporcao => {
            let (x, n) = (pedido.numero(0), pedido.numero(1));
            if x < 0.0 || n < 1.0 || x > n || x.fract() != 0.0 || n.fract() != 0.0 {
                return Err("x e n são contagens inteiras, com 0 ≤ x ≤ n".into());
            }
            receita(Recipe::Proportion {
                x: x as u64,
                n: n as u64,
                p0: pedido.numero(2),
            })?
        }
        Tipo::DuasProporcoes => {
            let v: Vec<f64> = (0..4).map(|k| pedido.numero(k)).collect();
            if v.iter().any(|x| *x < 0.0 || x.fract() != 0.0) || v[0] > v[1] || v[2] > v[3] {
                return Err("as contagens são inteiras, com x ≤ n em cada amostra".into());
            }
            receita(Recipe::TwoProportions {
                x1: v[0] as u64,
                n1: v[1] as u64,
                x2: v[2] as u64,
                n2: v[3] as u64,
            })?
        }
        Tipo::Variancias | Tipo::KruskalWallis | Tipo::Mood | Tipo::Anova => {
            let (c, gr) = (col(0)?, col(1)?);
            let mut r = match pedido.tipo {
                Tipo::Variancias => receita(Recipe::Variances { col: c, group: gr })?,
                Tipo::KruskalWallis => receita(Recipe::KruskalWallis { col: c, group: gr })?,
                Tipo::Mood => receita(Recipe::MoodMedian { col: c, group: gr })?,
                _ => receita(Recipe::Anova { col: c, group: gr })?,
            };
            let (chaves, grupos) = agrupar(p, c, gr);
            if pedido.tipo == Tipo::Anova {
                anova_tabelas(&mut r, &chaves, &grupos)?;
            }
            let pares: Vec<(String, Vec<f64>)> = chaves.into_iter().zip(grupos).collect();
            g.extend(caixas(
                &format!("{} por {}", p.colunas[c].nome, p.colunas[gr].nome),
                &pares,
            ));
            r
        }
        Tipo::AnovaDois => {
            let (v, a, b) = (col(0)?, col(1)?, col(2)?);
            let mut r = receita(Recipe::TwoWayAnova { value: v, a, b })?;
            let obs: Vec<(String, String, f64)> = (0..p.linhas())
                .filter_map(|l| {
                    let x = p.numeros(v)[l]?;
                    let (ra, rb) = (p.celula(l, a).trim(), p.celula(l, b).trim());
                    (!ra.is_empty() && !rb.is_empty()).then(|| (ra.to_string(), rb.to_string(), x))
                })
                .collect();
            if let Ok(t) = anova2::two_way(&obs) {
                let (na, nb) = (p.colunas[a].nome.clone(), p.colunas[b].nome.clone());
                let fonte = |s: &str| match s {
                    "A" => na.clone(),
                    "B" => nb.clone(),
                    "A×B" => format!("{na} × {nb}"),
                    "erro" => "Erro".into(),
                    "total" => "Total".into(),
                    x => x.to_string(),
                };
                r.tabelas.push(Tabela {
                    titulo: "Análise de variância".into(),
                    cabecalho: ["Fonte", "GL", "SQ", "QM", "F", "valor-p"]
                        .map(String::from)
                        .to_vec(),
                    linhas: t
                        .lines
                        .iter()
                        .map(|l| {
                            vec![
                                fonte(l.source),
                                fmt(l.df),
                                fmt(l.ss),
                                fmt(l.ms),
                                l.f.map(fmt).unwrap_or_default(),
                                l.p_value.map(p_texto).unwrap_or_default(),
                            ]
                        })
                        .collect(),
                });
            }
            r
        }
        Tipo::Friedman => receita(Recipe::Friedman {
            value: col(0)?,
            treatment: col(1)?,
            block: col(2)?,
        })?,
        Tipo::QuiQuadrado => {
            let (a, b) = (col(0)?, col(1)?);
            let mut r = receita(Recipe::ChiSquare { a, b })?;
            r.tabelas.extend(contingencia(p, a, b));
            r
        }
        Tipo::Regressao => {
            let y = col(0)?;
            let xs: Vec<usize> = pedido
                .lista(1)
                .iter()
                .map(|n| indice(p, n))
                .collect::<Result<_, _>>()?;
            if xs.contains(&y) {
                return Err("a resposta não pode ser também um preditor".into());
            }
            let mut r = receita(Recipe::Regression {
                response: y,
                predictors: xs.clone(),
            })?;
            regressao_extra(&mut r, &mut g, p, y, &xs)?;
            r
        }
        Tipo::Correlacao => correlacao(p, pedido.lista(0), pedido.opcao(1) == 1, &mut g)?,
        Tipo::Poder => {
            let kind = pedido.opcao(0) as u8;
            let (a, b, alvo, alfa) = (
                pedido.numero(1),
                pedido.numero(2),
                pedido.numero(3),
                pedido.numero(4),
            );
            if !(alvo > 0.0 && alvo < 1.0) || !(alfa > 0.0 && alfa < 1.0) {
                return Err("o poder e a significância ficam entre 0 e 1".into());
            }
            let r = receita(Recipe::SampleSize {
                kind,
                a,
                b,
                target: alvo,
                alpha: alfa,
            })?;
            let d = match kind {
                0 => power::Design::OneMean { delta: a, sd: b },
                1 => power::Design::TwoMeans { delta: a, sd: b },
                _ => power::Design::TwoProportions { p1: a, p2: b },
            };
            if let Some(n) = r.valor("n") {
                let fim = ((n * 2.0).ceil() as usize).max(10);
                let passo = (fim / 40).max(1);
                let ns: Vec<usize> = (2..=fim).step_by(passo).collect();
                g.push(Grafico::Linhas {
                    titulo: "Curva de poder".into(),
                    barras: false,
                    rotulos: ns.iter().map(|n| n.to_string()).collect(),
                    series: vec![(
                        "poder".into(),
                        ns.iter()
                            .map(|&k| power::power(d, k, alfa).unwrap_or(f64::NAN))
                            .collect(),
                    )],
                    referencias: vec![("poder desejado".into(), alvo)],
                });
            }
            r
        }
        Tipo::Histograma => {
            let i = col(0)?;
            let xs = p.valores(i);
            let mut r = resumo_curto(&xs)?;
            g.extend(histograma(
                &format!("Histograma de {}", p.colunas[i].nome),
                &xs,
            ));
            r.conclusao = format!("histograma de {} valores", xs.len());
            r
        }
        Tipo::Boxplot => {
            let grupos: Vec<(String, Vec<f64>)> = pedido
                .lista(0)
                .iter()
                .map(|n| Ok((n.clone(), p.valores(indice(p, n)?))))
                .collect::<Result<_, String>>()?;
            let gr = caixas("Boxplot", &grupos).ok_or("sem valores para o boxplot")?;
            let mut r = Resultado {
                conclusao: format!("boxplot de {} variável(is)", grupos.len()),
                ..Resultado::default()
            };
            if let Grafico::Caixas { caixas, .. } = &gr {
                r.tabelas.push(tabela_caixas(caixas));
                let at: usize = caixas.iter().map(|c| c.atipicos.len()).sum();
                if at > 0 {
                    r.avisos
                        .push(format!("{at} valor(es) atípico(s) além de 1,5 IQR"));
                }
            }
            g.push(gr);
            r
        }
        Tipo::ProbNormal => {
            let i = col(0)?;
            let xs = p.valores(i);
            let mut r = resumo_curto(&xs)?;
            let gr = prob_normal(
                &format!("Probabilidade normal de {}", p.colunas[i].nome),
                &xs,
            )
            .ok_or("são precisos ao menos 3 valores com variação")?;
            if let Grafico::ProbNormal { pontos, .. } = &gr {
                let (x, z): (Vec<f64>, Vec<f64>) = pontos.iter().copied().unzip();
                r.valores.push((
                    "correlação do gráfico".into(),
                    utsim_stats::correlation::pearson(&x, &z),
                ));
            }
            r.conclusao = "pontos perto da reta indicam dados próximos da normal".into();
            g.push(gr);
            r
        }
        Tipo::Equivalencia => crate::analise_simulacao::equivalencia(pedido, p)?,
        Tipo::Cenarios => crate::analise_simulacao::cenarios(pedido, p)?,
        Tipo::Precisao => crate::analise_simulacao::precisao(pedido, p)?,
        Tipo::AjusteDistribuicao => crate::analise_simulacao::ajuste(pedido, p)?,
        Tipo::Superficie => crate::doe::superficie(pedido, p)?,
        Tipo::Desejabilidade => crate::doe::desejabilidade(pedido, p)?,
        Tipo::Dispersao => {
            let (a, b) = (col(0)?, col(1)?);
            let (x, y) = pares(p, a, b);
            if x.len() < 2 {
                return Err("são precisos ao menos 2 pares de valores".into());
            }
            let rr = utsim_stats::correlation::pearson(&x, &y);
            let mut r = Resultado::default();
            r.valores.push(("n".into(), x.len() as f64));
            r.valores.push(("correlação de Pearson".into(), rr));
            if let Some((a0, b0)) = reta(&x, &y) {
                r.valores.push(("intercepto".into(), a0));
                r.valores.push(("inclinação".into(), b0));
            }
            r.conclusao = format!("correlação de Pearson {}", fmt(rr));
            g.push(dispersao(
                &format!("{} × {}", p.colunas[b].nome, p.colunas[a].nome),
                &p.colunas[a].nome,
                &p.colunas[b].nome,
                &x,
                &y,
            ));
            r
        }
    };
    r.graficos.extend(g);
    Ok(r)
}

fn resumo_curto(xs: &[f64]) -> Result<Resultado, String> {
    let d = descriptive::describe(xs, NIVEL, QuantileMethod::default()).ok_or("sem valores")?;
    Ok(Resultado {
        valores: vec![
            ("n".into(), d.n as f64),
            ("média".into(), d.mean),
            ("desvio-padrão".into(), d.sd),
            ("mediana".into(), d.median),
        ],
        ..Resultado::default()
    })
}

pub(crate) fn tabela_caixas(caixas: &[Caixa]) -> Tabela {
    Tabela {
        titulo: "Medidas das caixas".into(),
        cabecalho: [
            "Variável",
            "n",
            "mín.",
            "Q1",
            "mediana",
            "Q3",
            "máx.",
            "atípicos",
        ]
        .map(String::from)
        .to_vec(),
        linhas: caixas
            .iter()
            .map(|c| {
                vec![
                    c.rotulo.clone(),
                    c.n.to_string(),
                    fmt(c.min),
                    fmt(c.q1),
                    fmt(c.mediana),
                    fmt(c.q3),
                    fmt(c.max),
                    c.atipicos.len().to_string(),
                ]
            })
            .collect(),
    }
}

/// A tabela da ANOVA de um fator e as comparações de Tukey.
fn anova_tabelas(r: &mut Resultado, chaves: &[String], grupos: &[Vec<f64>]) -> Result<(), String> {
    let refs: Vec<&[f64]> = grupos.iter().map(Vec::as_slice).collect();
    let a = hypothesis::one_way_anova(&refs, NIVEL).ok_or("são precisos 2 grupos com dados")?;
    let an = &a.anova;
    r.tabelas.push(Tabela {
        titulo: "Análise de variância".into(),
        cabecalho: ["Fonte", "GL", "SQ", "QM", "F", "valor-p"]
            .map(String::from)
            .to_vec(),
        linhas: vec![
            vec![
                "Fator".into(),
                an.df_between.to_string(),
                fmt(an.ss_between),
                fmt(an.ms_between),
                fmt(an.f),
                p_texto(an.p_value),
            ],
            vec![
                "Erro".into(),
                an.df_within.to_string(),
                fmt(an.ss_within),
                fmt(an.ms_within),
                String::new(),
                String::new(),
            ],
            vec![
                "Total".into(),
                (an.df_between + an.df_within).to_string(),
                fmt(an.ss_between + an.ss_within),
                String::new(),
                String::new(),
                String::new(),
            ],
        ],
    });
    r.tabelas.push(Tabela {
        titulo: "Médias por grupo".into(),
        cabecalho: ["Grupo", "n", "média"].map(String::from).to_vec(),
        linhas: chaves
            .iter()
            .zip(an.sizes.iter().zip(&an.means))
            .map(|(k, (n, m))| vec![k.clone(), n.to_string(), fmt(*m)])
            .collect(),
    });
    let nome = |i: usize| chaves.get(i).cloned().unwrap_or_default();
    r.tabelas.push(Tabela {
        titulo: format!(
            "Comparações de Tukey ({} % simultâneo)",
            fmt(100.0 * a.tukey.level)
        ),
        cabecalho: [
            "Par",
            "diferença",
            "IC inferior",
            "IC superior",
            "valor-p ajustado",
            "difere?",
        ]
        .map(String::from)
        .to_vec(),
        linhas: a
            .tukey
            .pairs
            .iter()
            .map(|c| {
                vec![
                    format!("{} − {}", nome(c.i), nome(c.j)),
                    fmt(c.difference),
                    fmt(c.low()),
                    fmt(c.high()),
                    p_texto(c.p_value),
                    if c.significant { "sim" } else { "não" }.into(),
                ]
            })
            .collect(),
    });
    let difs = a.tukey.pairs.iter().filter(|c| c.significant).count();
    r.valores
        .push(("pares diferentes (Tukey)".into(), difs as f64));
    Ok(())
}

/// Tabela de contingência observada e esperada.
fn contingencia(p: &Planilha, a: usize, b: usize) -> Vec<Tabela> {
    let ra: Vec<String> = (0..p.linhas())
        .map(|l| p.celula(l, a).trim().to_string())
        .collect();
    let rb: Vec<String> = (0..p.linhas())
        .map(|l| p.celula(l, b).trim().to_string())
        .collect();
    let chaves = |v: &[String]| {
        let mut k: Vec<String> = v.iter().filter(|s| !s.is_empty()).cloned().collect();
        k.sort();
        k.dedup();
        k
    };
    let (ka, kb) = (chaves(&ra), chaves(&rb));
    let mut obs = vec![vec![0.0; kb.len()]; ka.len()];
    for (x, y) in ra.iter().zip(&rb) {
        if let (Some(i), Some(j)) = (
            ka.iter().position(|k| k == x),
            kb.iter().position(|k| k == y),
        ) {
            obs[i][j] += 1.0;
        }
    }
    let Some(c) = hypothesis::chi_square_independence(&obs) else {
        return Vec::new();
    };
    let mut cab = vec![format!("{} \\ {}", p.colunas[a].nome, p.colunas[b].nome)];
    cab.extend(kb.iter().cloned());
    cab.push("Total".into());
    let linhas: Vec<Vec<String>> = ka
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let mut l = vec![k.clone()];
            for j in 0..kb.len() {
                l.push(format!(
                    "{} ({})",
                    fmt(c.observed[i][j]),
                    fmt(c.expected[i][j])
                ));
            }
            l.push(fmt(c.row_totals[i]));
            l
        })
        .chain(std::iter::once({
            let mut l = vec!["Total".to_string()];
            l.extend(c.col_totals.iter().map(|v| fmt(*v)));
            l.push(fmt(c.total));
            l
        }))
        .collect();
    vec![Tabela {
        titulo: "Contagens observadas (esperadas)".into(),
        cabecalho: cab,
        linhas,
    }]
}

fn regressao_extra(
    r: &mut Resultado,
    g: &mut Vec<Grafico>,
    p: &Planilha,
    y: usize,
    xs: &[usize],
) -> Result<(), String> {
    let mut yv = Vec::new();
    let mut xv: Vec<Vec<f64>> = vec![Vec::new(); xs.len()];
    let ny = p.numeros(y);
    let nx: Vec<Vec<Option<f64>>> = xs.iter().map(|&c| p.numeros(c)).collect();
    for l in 0..p.linhas() {
        let Some(v) = ny[l] else { continue };
        let Some(lin) = nx.iter().map(|c| c[l]).collect::<Option<Vec<f64>>>() else {
            continue;
        };
        yv.push(v);
        for (c, x) in xv.iter_mut().zip(lin) {
            c.push(x);
        }
    }
    let nomes: Vec<String> = xs.iter().map(|&c| p.colunas[c].nome.clone()).collect();
    let f = regression::fit(&nomes, &xv, &yv, NIVEL)?;
    r.tabelas.push(Tabela {
        titulo: "Coeficientes".into(),
        cabecalho: [
            "Termo",
            "coeficiente",
            "erro padrão",
            "t",
            "valor-p",
            "IC inferior",
            "IC superior",
            "VIF",
        ]
        .map(String::from)
        .to_vec(),
        linhas: f
            .coefs
            .iter()
            .map(|c| {
                vec![
                    c.name.clone(),
                    fmt(c.estimate),
                    fmt(c.se),
                    fmt(c.t),
                    p_texto(c.p_value),
                    fmt(c.ci.0),
                    fmt(c.ci.1),
                    c.vif.map(fmt).unwrap_or_default(),
                ]
            })
            .collect(),
    });
    r.tabelas.push(Tabela {
        titulo: "Análise de variância da regressão".into(),
        cabecalho: ["Fonte", "GL", "F", "valor-p"].map(String::from).to_vec(),
        linhas: vec![
            vec![
                "Regressão".into(),
                fmt(f.df_model),
                fmt(f.f),
                p_texto(f.f_p_value),
            ],
            vec!["Erro".into(), fmt(f.df_error), String::new(), String::new()],
        ],
    });
    if xs.len() == 1 {
        g.push(dispersao(
            &format!("{} × {}", p.colunas[y].nome, nomes[0]),
            &nomes[0],
            &p.colunas[y].nome,
            &xv[0],
            &yv,
        ));
    }
    g.push(dispersao(
        "Resíduos × ajustados",
        "ajustado",
        "resíduo",
        &f.fitted,
        &f.residuals,
    ));
    g.extend(prob_normal(
        "Probabilidade normal dos resíduos",
        &f.residuals,
    ));
    Ok(())
}

fn correlacao(
    p: &Planilha,
    nomes: &[String],
    spearman: bool,
    g: &mut Vec<Grafico>,
) -> Result<Resultado, String> {
    let idx: Vec<usize> = nomes
        .iter()
        .map(|n| indice(p, n))
        .collect::<Result<_, _>>()?;
    // Só as linhas com número em todas as colunas escolhidas.
    let cols: Vec<Vec<Option<f64>>> = idx.iter().map(|&c| p.numeros(c)).collect();
    let mut series: Vec<(String, Vec<f64>)> =
        nomes.iter().map(|n| (n.clone(), Vec::new())).collect();
    for l in 0..p.linhas() {
        if let Some(lin) = cols.iter().map(|c| c[l]).collect::<Option<Vec<f64>>>() {
            for (s, v) in series.iter_mut().zip(lin) {
                s.1.push(v);
            }
        }
    }
    let n = series.first().map_or(0, |s| s.1.len());
    if n < 3 {
        return Err("são precisas ao menos 3 linhas completas".into());
    }
    let m = CorrelationMatrix::build(&series);
    let (coef, pv) = if spearman {
        (&m.spearman, &m.p_spearman)
    } else {
        (&m.pearson, &m.p_pearson)
    };
    let nome_coef = if spearman { "Spearman" } else { "Pearson" };
    let mut cab = vec![String::new()];
    cab.extend(nomes.iter().cloned());
    let tab = |titulo: &str, mat: &Vec<Vec<f64>>, pval: bool| Tabela {
        titulo: titulo.to_string(),
        cabecalho: cab.clone(),
        linhas: nomes
            .iter()
            .enumerate()
            .map(|(i, nm)| {
                let mut l = vec![nm.clone()];
                for (j, &v) in mat[i].iter().enumerate() {
                    l.push(if i == j {
                        "—".into()
                    } else if pval {
                        p_texto(v)
                    } else {
                        fmt(v)
                    });
                }
                l
            })
            .collect(),
    };
    let mut r = Resultado::default();
    r.valores.push(("n (linhas completas)".into(), n as f64));
    r.tabelas
        .push(tab(&format!("Correlação de {nome_coef}"), coef, false));
    r.tabelas.push(tab("Valores-p", pv, true));
    let forte = m.strongest();
    if let Some(f) = forte.first() {
        let (c, pp) = if spearman {
            (f.spearman, f.p_spearman)
        } else {
            (f.pearson, f.p_pearson)
        };
        r.valores
            .push((format!("{nome_coef} de {} e {}", f.a, f.b), c));
        r.valores.push(("valor-p".into(), pp));
        r.conclusao = format!(
            "par mais correlacionado: {} e {} ({} {}, valor-p {}){}",
            f.a,
            f.b,
            nome_coef,
            fmt(c),
            p_texto(pp),
            if pp < 1.0 - NIVEL {
                ": correlação significativa a 5 %"
            } else {
                ": sem evidência de correlação a 5 %"
            }
        );
        let ia = nomes.iter().position(|x| *x == f.a).unwrap_or(0);
        let ib = nomes.iter().position(|x| *x == f.b).unwrap_or(1);
        g.push(dispersao(
            &format!("{} × {}", f.b, f.a),
            &f.a,
            &f.b,
            &series[ia].1,
            &series[ib].1,
        ));
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planilha::Coluna;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn dados() -> Planilha {
        let mut p = Planilha::nova("teste", 0);
        p.colunas = vec![
            Coluna::nova(
                "A",
                TipoColuna::Numero,
                s(&["10,1", "9,8", "10,4", "10,0", "9,7", "10,2"]),
            ),
            Coluna::nova(
                "B",
                TipoColuna::Numero,
                s(&["11,0", "10,9", "11,4", "11,2", "10,8", "11,1"]),
            ),
            Coluna::nova(
                "maq",
                TipoColuna::Texto,
                s(&["M1", "M1", "M2", "M2", "M3", "M3"]),
            ),
        ];
        p
    }

    #[test]
    fn todos_os_tipos_tem_campos_e_pedido_inicial() {
        let p = dados();
        for t in Tipo::TODOS {
            let ped = Pedido::novo(t, &p);
            assert_eq!(ped.valores.len(), t.campos().len(), "{t:?}");
            assert!(!t.titulo().is_empty());
        }
    }

    #[test]
    fn anova_traz_tukey_e_tabela() {
        let p = dados();
        let ped = Pedido::novo(Tipo::Anova, &p);
        assert_eq!(ped.colunas_usadas(), vec!["A", "maq"]);
        let r = executar(&ped, &p).unwrap();
        assert!(r.valor("valor-p").is_some());
        assert!(
            r.tabelas
                .iter()
                .any(|t| t.titulo.starts_with("Comparações de Tukey"))
        );
        assert_eq!(
            r.tabelas
                .iter()
                .find(|t| t.titulo.starts_with("Comparações"))
                .unwrap()
                .linhas
                .len(),
            3
        );
        assert!(matches!(r.graficos[0], Grafico::Caixas { .. }));
    }

    #[test]
    fn coluna_de_texto_recusada_onde_pede_numero() {
        let p = dados();
        let mut ped = Pedido::novo(Tipo::TUma, &p);
        ped.valores[0] = Valor::Coluna(Some("maq".into()));
        assert!(executar(&ped, &p).unwrap_err().contains("números"));
        ped.valores[0] = Valor::Coluna(Some("sumiu".into()));
        assert!(executar(&ped, &p).unwrap_err().contains("não existe"));
    }

    #[test]
    fn t_duas_amostras_acha_a_diferenca() {
        let p = dados();
        let r = executar(&Pedido::novo(Tipo::TDuas, &p), &p).unwrap();
        assert!(r.valor("valor-p").unwrap() < 0.001);
        assert!(r.conclusao.contains("há evidência"));
    }

    #[test]
    fn regressao_e_correlacao() {
        let mut p = dados();
        p.colunas[1].celulas = s(&["20,3", "19,5", "20,9", "20,1", "19,4", "20,5"]);
        let mut ped = Pedido::novo(Tipo::Regressao, &p);
        ped.valores = vec![
            Valor::Coluna(Some("B".into())),
            Valor::Colunas(vec!["A".into()]),
        ];
        let r = executar(&ped, &p).unwrap();
        assert!(r.valor("R²").unwrap() > 0.9);
        assert!(r.tabelas.iter().any(|t| t.titulo == "Coeficientes"));
        assert!(
            r.graficos
                .iter()
                .any(|g| matches!(g, Grafico::Dispersao { .. }))
        );
        let c = executar(&Pedido::novo(Tipo::Correlacao, &p), &p).unwrap();
        assert!(c.conclusao.contains("significativa"));
    }

    #[test]
    fn graficos_basicos() {
        let p = dados();
        for t in [
            Tipo::Histograma,
            Tipo::Boxplot,
            Tipo::ProbNormal,
            Tipo::Dispersao,
            Tipo::Descritiva,
        ] {
            let r = executar(&Pedido::novo(t, &p), &p).unwrap();
            assert!(!r.graficos.is_empty(), "{t:?}");
        }
    }

    #[test]
    fn poder_tem_curva() {
        let p = dados();
        let r = executar(&Pedido::novo(Tipo::Poder, &p), &p).unwrap();
        assert!(r.valor("n").unwrap() >= 2.0);
        assert!(matches!(r.graficos[0], Grafico::Linhas { .. }));
    }

    #[test]
    fn qui_quadrado_com_contagens() {
        let mut p = Planilha::nova("t", 0);
        let a: Vec<String> = (0..40)
            .map(|i| if i < 20 { "X" } else { "Y" }.to_string())
            .collect();
        let b: Vec<String> = (0..40)
            .map(|i| if i % 4 == 0 || i < 15 { "bom" } else { "ruim" }.to_string())
            .collect();
        p.colunas = vec![
            Coluna::nova("linha", TipoColuna::Texto, a),
            Coluna::nova("estado", TipoColuna::Texto, b),
        ];
        let r = executar(&Pedido::novo(Tipo::QuiQuadrado, &p), &p).unwrap();
        assert!(r.valor("valor-p").is_some());
        assert_eq!(r.tabelas[0].linhas.len(), 3);
    }
}
