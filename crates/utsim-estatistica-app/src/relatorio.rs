//! Relatórios das análises pelo gerador comum (`utsim_ferramentas::relatorios`), em HTML e
//! PDF: um por análise e um consolidado com as análises escolhidas, com capa, sumário,
//! origem dos dados, números, conclusão em destaque, tabelas e gráficos.

use utsim_ferramentas::relatorios::{
    Block, Chart, ChartKind, Cover, Document, Kpi, Template, Tone, html, pdf,
};

use crate::analise::{Caixa, Grafico, Proposta, Resultado, Tabela};
use crate::planilha::fmt;
use crate::projeto::Registro;

/// O ícone do app na capa do HTML.
pub const ICONE: &[u8] = include_bytes!("../../../assets/icone/familia/estatistica_256.png");

/// Uma análise com o resultado, pronta para o relatório.
pub struct Item<'a> {
    pub registro: &'a Registro,
    pub resultado: &'a Resultado,
}

fn capa(titulo: &str, subtitulo: &str, autor: &str, data: &str, origem: &str) -> Cover {
    Cover {
        app: crate::TITULO.into(),
        title: titulo.into(),
        subtitle: subtitulo.into(),
        author: autor.into(),
        date: data.into(),
        source: origem.into(),
        colour: crate::COR.into(),
        icon_png: ICONE.to_vec(),
    }
}

fn tabela(doc: &mut Document, t: &Tabela) {
    // O gerador usa o nome da tabela só no CSV: o título vai como parágrafo.
    if !t.titulo.is_empty() {
        doc.para(&t.titulo);
    }
    doc.blocks.push(Block::Table {
        name: t.titulo.clone(),
        header: t.cabecalho.clone(),
        rows: t.linhas.clone(),
        widths: Vec::new(),
    });
}

fn caixas_tabela(caixas: &[Caixa]) -> Tabela {
    Tabela {
        titulo: "Boxplot".into(),
        cabecalho: [
            "Variável",
            "n",
            "mín.",
            "bigode inf.",
            "Q1",
            "mediana",
            "Q3",
            "bigode sup.",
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
                    fmt(c.bigode_inf),
                    fmt(c.q1),
                    fmt(c.mediana),
                    fmt(c.q3),
                    fmt(c.bigode_sup),
                    fmt(c.max),
                    c.atipicos
                        .iter()
                        .map(|v| fmt(*v))
                        .collect::<Vec<_>>()
                        .join("; "),
                ]
            })
            .collect(),
    }
}

/// O gráfico no modelo do gerador comum.
fn grafico(doc: &mut Document, g: &Grafico) {
    match g {
        Grafico::Histograma {
            titulo,
            valores,
            bordas,
            contagens,
            esperadas,
        } => {
            doc.chart(Chart {
                title: titulo.clone(),
                series: vec![(String::new(), valores.clone())],
                kind: ChartKind::Histogram,
                ..Chart::default()
            });
            if !esperadas.is_empty() {
                // Observado e esperado (pela distribuição ajustada) em cada classe.
                doc.chart(Chart {
                    title: format!("{titulo}: observado e esperado por classe"),
                    bars: true,
                    labels: bordas
                        .windows(2)
                        .map(|w| format!("{} a {}", fmt(w[0]), fmt(w[1])))
                        .collect(),
                    series: vec![
                        (
                            "observado".into(),
                            contagens.iter().map(|&c| c as f64).collect(),
                        ),
                        ("esperado".into(), esperadas.clone()),
                    ],
                    kind: ChartKind::Bars,
                    ..Chart::default()
                });
            }
        }
        Grafico::Caixas { titulo, caixas } => {
            // O gerador não desenha caixas: medianas em barras e as medidas em tabela.
            doc.chart(Chart {
                title: format!("{titulo}: medianas"),
                bars: true,
                labels: caixas.iter().map(|c| c.rotulo.clone()).collect(),
                series: vec![("mediana".into(), caixas.iter().map(|c| c.mediana).collect())],
                kind: ChartKind::Bars,
                ..Chart::default()
            });
            let mut t = caixas_tabela(caixas);
            t.titulo = titulo.clone();
            tabela(doc, &t);
        }
        Grafico::ProbNormal { titulo, pontos, .. } => {
            let (x, z): (Vec<f64>, Vec<f64>) = pontos.iter().copied().unzip();
            doc.chart(Chart {
                title: format!("{titulo} (escore normal × valor)"),
                series: vec![("valor".into(), x), ("escore normal".into(), z)],
                kind: ChartKind::Scatter,
                ..Chart::default()
            });
        }
        Grafico::Dispersao {
            titulo,
            x,
            y,
            pontos,
            ..
        } => {
            let (xs, ys): (Vec<f64>, Vec<f64>) = pontos.iter().copied().unzip();
            doc.chart(Chart {
                title: titulo.clone(),
                series: vec![(x.clone(), xs), (y.clone(), ys)],
                kind: ChartKind::Scatter,
                ..Chart::default()
            });
        }
        Grafico::Linhas {
            titulo,
            barras,
            rotulos,
            series,
            referencias,
        } => {
            doc.chart(Chart {
                title: titulo.clone(),
                bars: *barras,
                labels: rotulos.clone(),
                series: series.clone(),
                hlines: referencias.clone(),
                kind: if *barras {
                    ChartKind::Bars
                } else {
                    ChartKind::Lines
                },
                ..Chart::default()
            });
        }
    }
}

/// Os blocos de uma análise (sem capa).
fn secao(doc: &mut Document, it: &Item) {
    let reg = it.registro;
    let r = it.resultado;
    doc.heading(&reg.titulo);
    doc.kv(vec![
        ("Análise".into(), reg.pedido.tipo.titulo().into()),
        ("Planilha".into(), reg.planilha_nome.clone()),
        ("Colunas".into(), reg.pedido.colunas_usadas().join(", ")),
        ("Origem dos dados".into(), reg.origem.clone()),
        (
            "SHA-256 dos dados".into(),
            reg.planilha_hash
                .get(..16)
                .unwrap_or(&reg.planilha_hash)
                .to_string(),
        ),
        ("Autor".into(), reg.autor.clone()),
        ("Data".into(), reg.data.clone()),
    ]);
    if !r.conclusao.is_empty() {
        let tom = if r.conclusao.contains("há evidência") || r.conclusao.contains("significativ")
        {
            Tone::Ok
        } else {
            Tone::Info
        };
        doc.callout(tom, "Conclusão", &r.conclusao);
    }
    match &r.proposta {
        Some(Proposta::Dist { familia, ron }) => doc.callout(
            Tone::Info,
            "Proposta para o modelo",
            &format!(
                "Distribuição {familia} para o campo do nó: {ron}. Só vai ao modelo quando \
                 aplicada e gravada no UTSim Estatística (com a trava do modelo)."
            ),
        ),
        Some(Proposta::Replicacoes(n)) => doc.callout(
            Tone::Info,
            "Proposta para o modelo",
            &format!("run.replications = {n} (aplicada só quando confirmada, com a trava)."),
        ),
        None => doc,
    };
    let destaque: Vec<Kpi> = r
        .valores
        .iter()
        .filter(|(l, _)| {
            ["valor-p", "média", "R²", "n", "F", "t"]
                .iter()
                .any(|k| l == k)
        })
        .take(4)
        .map(|(l, v)| Kpi {
            label: l.clone(),
            value: fmt(*v),
            note: String::new(),
        })
        .collect();
    if !destaque.is_empty() {
        doc.kpis(destaque);
    }
    if !r.valores.is_empty() {
        doc.blocks.push(Block::Table {
            name: "Valores".into(),
            header: vec!["Medida".into(), "Valor".into()],
            rows: r
                .valores
                .iter()
                .map(|(l, v)| vec![l.clone(), fmt(*v)])
                .collect(),
            widths: vec![2.0, 1.0],
        });
    }
    for t in &r.tabelas {
        tabela(doc, t);
    }
    for g in &r.graficos {
        grafico(doc, g);
    }
    if !r.avisos.is_empty() {
        doc.callout(Tone::Warn, "Observações", &r.avisos.join(". "));
    }
}

/// O documento de uma análise.
pub fn documento(it: &Item, unidade: &str) -> Document {
    let reg = it.registro;
    let mut doc = Document::new(&reg.titulo, crate::TITULO);
    doc.cover = Some(capa(
        &reg.titulo,
        &format!("{} · unidade {unidade}", reg.pedido.tipo.titulo()),
        &reg.autor,
        &reg.data,
        &format!("{} · planilha {}", reg.origem, reg.planilha_nome),
    ));
    secao(&mut doc, it);
    doc
}

/// O consolidado: capa, sumário e uma seção por análise.
pub fn consolidado(
    itens: &[Item],
    titulo: &str,
    unidade: &str,
    autor: &str,
    data: &str,
) -> Document {
    let mut doc = Document::new(titulo, crate::TITULO);
    let origens: Vec<String> = {
        let mut v: Vec<String> = itens.iter().map(|i| i.registro.origem.clone()).collect();
        v.sort();
        v.dedup();
        v
    };
    doc.cover = Some(capa(
        titulo,
        &format!("{} análise(s) · unidade {unidade}", itens.len()),
        autor,
        data,
        &origens.join("; "),
    ));
    doc.toc = true;
    doc.heading("Resumo");
    doc.table(
        "Análises",
        &["Análise", "Planilha", "Conclusão"],
        itens
            .iter()
            .map(|i| {
                vec![
                    i.registro.titulo.clone(),
                    i.registro.planilha_nome.clone(),
                    i.resultado.conclusao.clone(),
                ]
            })
            .collect(),
        &[2.0, 1.2, 3.0],
    );
    for (k, it) in itens.iter().enumerate() {
        if k > 0 {
            doc.blocks.push(Block::PageBreak);
        }
        secao(&mut doc, it);
    }
    doc
}

pub fn modelo() -> Template {
    // Sem empresa, o gerador escreveria o nome de outro app no cabeçalho.
    Template {
        company: crate::TITULO.into(),
        colour: crate::COR.into(),
        footer: format!("{} · relatório gerado pelo próprio programa", crate::TITULO),
        ..Template::default()
    }
}

/// HTML e PDF de um documento.
pub fn renderizar(doc: &Document, emitido: &str) -> (String, Vec<u8>) {
    let t = modelo();
    (
        html::render(doc, &t, emitido),
        pdf::render(doc, &t, emitido),
    )
}

/// Um nome de arquivo seguro a partir de um título.
pub fn nome_arquivo(titulo: &str) -> String {
    let s: String = titulo
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let s = s
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let s: String = s.chars().take(60).collect();
    if s.is_empty() { "analise".into() } else { s }
}
