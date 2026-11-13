//! Relatórios das análises pelo gerador comum (`utsim_ferramentas::relatorios`), em HTML e
//! PDF: um por análise e um consolidado com as análises escolhidas, com capa, sumário,
//! origem dos dados, números, conclusão em destaque, tabelas e gráficos.

use crate::texto::{fx, tx, vx};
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
        titulo: tx("relatorio-boxplot").into(),
        cabecalho: [
            tx("relatorio-variavel"),
            "n",
            tx("relatorio-min"),
            tx("relatorio-bigode_inf"),
            tx("relatorio-q1"),
            tx("relatorio-mediana"),
            tx("relatorio-q3"),
            tx("relatorio-bigode_sup"),
            tx("relatorio-max"),
            tx("relatorio-atipicos"),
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
                    title: fx(
                        "relatorio-observado_e_esperado_por_classe",
                        &[("titulo", vx(&titulo))],
                    ),
                    bars: true,
                    labels: bordas
                        .windows(2)
                        .map(|w| {
                            fx(
                                "relatorio-a",
                                &[("w", vx(&fmt(w[0]))), ("w2", vx(&fmt(w[1])))],
                            )
                        })
                        .collect(),
                    series: vec![
                        (
                            tx("relatorio-observado").into(),
                            contagens.iter().map(|&c| c as f64).collect(),
                        ),
                        (tx("relatorio-esperado").into(), esperadas.clone()),
                    ],
                    kind: ChartKind::Bars,
                    ..Chart::default()
                });
            }
        }
        Grafico::Caixas { titulo, caixas } => {
            // O gerador não desenha caixas: medianas em barras e as medidas em tabela.
            doc.chart(Chart {
                title: fx("relatorio-medianas", &[("titulo", vx(&titulo))]),
                bars: true,
                labels: caixas.iter().map(|c| c.rotulo.clone()).collect(),
                series: vec![(
                    tx("relatorio-mediana").into(),
                    caixas.iter().map(|c| c.mediana).collect(),
                )],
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
                title: fx("relatorio-escore_normal_valor", &[("titulo", vx(&titulo))]),
                series: vec![
                    (tx("relatorio-valor_min").into(), x),
                    (tx("relatorio-escore_normal").into(), z),
                ],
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
        (
            tx("relatorio-analise").into(),
            reg.pedido.tipo.titulo().into(),
        ),
        (tx("relatorio-planilha").into(), reg.planilha_nome.clone()),
        (
            tx("relatorio-colunas").into(),
            reg.pedido.colunas_usadas().join(", "),
        ),
        (tx("relatorio-origem_dos_dados").into(), reg.origem.clone()),
        (
            tx("relatorio-sha_256_dos_dados").into(),
            reg.planilha_hash
                .get(..16)
                .unwrap_or(&reg.planilha_hash)
                .to_string(),
        ),
        (tx("relatorio-autor").into(), reg.autor.clone()),
        (tx("relatorio-data").into(), reg.data.clone()),
    ]);
    if !r.conclusao.is_empty() {
        let tom = if r.conclusao.contains(tx("relatorio-ha_evidencia"))
            || r.conclusao.contains("significativ")
        {
            Tone::Ok
        } else {
            Tone::Info
        };
        doc.callout(tom, tx("relatorio-conclusao"), &r.conclusao);
    }
    match &r.proposta {
        Some(Proposta::Dist { familia, ron }) => doc.callout(
            Tone::Info,
            tx("relatorio-proposta_para_o_modelo"),
            &fx(
                "relatorio-distribuicao_para_o_campo_do",
                &[("familia", vx(&familia)), ("ron", vx(&ron))],
            ),
        ),
        Some(Proposta::Replicacoes(n)) => doc.callout(
            Tone::Info,
            tx("relatorio-proposta_para_o_modelo"),
            &fx(
                "relatorio-run_replications_aplicada_so_quando",
                &[("n", vx(&n))],
            ),
        ),
        Some(Proposta::Valores(v)) => doc.callout(
            Tone::Info,
            tx("relatorio-proposta_para_o_modelo"),
            &fx(
                "relatorio-melhor_ponto_aplicado_so_quando",
                &[("lista", vx(&crate::modelo::lista_de_valores(v)))],
            ),
        ),
        None => doc,
    };
    let destaque: Vec<Kpi> = r
        .valores
        .iter()
        .filter(|(l, _)| {
            [
                "valor-p",
                "média",
                tx("relatorio-r2"),
                "n",
                tx("relatorio-f"),
                "t",
            ]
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
            name: tx("relatorio-valores").into(),
            header: vec![tx("relatorio-medida").into(), tx("relatorio-valor").into()],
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
        doc.callout(
            Tone::Warn,
            tx("relatorio-observacoes"),
            &r.avisos.join(". "),
        );
    }
}

/// O documento de uma análise.
pub fn documento(it: &Item, unidade: &str) -> Document {
    let reg = it.registro;
    let mut doc = Document::new(&reg.titulo, crate::TITULO);
    doc.cover = Some(capa(
        &reg.titulo,
        &fx(
            "relatorio-unidade",
            &[
                ("titulo", vx(&reg.pedido.tipo.titulo())),
                ("unidade", vx(&unidade)),
            ],
        ),
        &reg.autor,
        &reg.data,
        &fx(
            "relatorio-planilha-2",
            &[
                ("origem", vx(&reg.origem)),
                ("planilha_nome", vx(&reg.planilha_nome)),
            ],
        ),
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
        &fx(
            "relatorio-analise_s_unidade",
            &[("itens", vx(&itens.len())), ("unidade", vx(&unidade))],
        ),
        autor,
        data,
        &origens.join("; "),
    ));
    doc.toc = true;
    doc.heading(tx("relatorio-resumo"));
    doc.table(
        tx("relatorio-analises"),
        &[
            tx("relatorio-analise"),
            tx("relatorio-planilha"),
            tx("relatorio-conclusao"),
        ],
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
        footer: fx(
            "relatorio-relatorio_gerado_pelo_proprio_programa",
            &[("crate", vx(&crate::TITULO))],
        ),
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
