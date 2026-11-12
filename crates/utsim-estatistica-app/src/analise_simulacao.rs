//! As análises da E2 (`docs/plano_estatistica.md`): equivalência por TOST e as do menu
//! Simulação (comparar cenários, precisão e replicações, ajuste de distribuição).
//!
//! As contas são das crates que já existem: `utsim_stats::equivalence` (TOST),
//! `utsim_stats::hypothesis` e `utsim_stats::compare` (comparações pareadas sob números
//! aleatórios comuns), `utsim_stats::precision` e `utsim_fit::auto` (o mesmo ajuste
//! automático do UTSim). Precisão e ajuste devolvem uma [`Proposta`] que o usuário pode
//! gravar no modelo (com a trava).

use crate::texto::{fx, tx, vx};
use std::collections::BTreeMap;

use utsim_fit::auto::{AutoConfig, Criterion, auto_fit};
use utsim_stats::hypothesis::{self, Alternative};
use utsim_stats::precision::{self, Target};
use utsim_stats::{compare, equivalence, t_quantile};

use crate::analise::{
    Grafico, NIVEL, Pedido, Proposta, Resultado, Tabela, caixas, histograma, p_texto, pares,
};
use crate::planilha::{Planilha, fmt};

fn indice(pe: &Pedido, p: &Planilha, k: usize) -> Result<usize, String> {
    p.indice(
        pe.coluna(k)
            .ok_or(tx("analise-simulacao-coluna_nao_escolhida"))?,
    )
    .ok_or_else(|| tx("analise-simulacao-a_coluna_nao_existe_mais").into())
}

fn sim_nao(b: bool) -> String {
    if b {
        tx("analise-simulacao-sim")
    } else {
        tx("analise-simulacao-nao")
    }
    .into()
}

fn cabecalho(c: &[&str]) -> Vec<String> {
    c.iter().map(|s| s.to_string()).collect()
}

/// Um nível escrito como 0,95 ou 95.
fn nivel(x: f64) -> Result<f64, String> {
    let l = if x > 1.0 { x / 100.0 } else { x };
    if l > 0.0 && l < 1.0 {
        Ok(l)
    } else {
        Err(tx("analise-simulacao-a_confianca_precisa_estar_entre").into())
    }
}

// --- equivalência ------------------------------------------------------------------------

pub(crate) fn equivalencia(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let (a, b) = (indice(pe, p, 0)?, indice(pe, p, 1)?);
    let (na, nb) = (p.colunas[a].nome.clone(), p.colunas[b].nome.clone());
    let modo = pe.opcao(2);
    let (lo, hi, mu0, alpha) = (pe.numero(3), pe.numero(4), pe.numero(5), pe.numero(6));
    if lo >= hi {
        return Err(tx("analise-simulacao-o_limite_inferior_precisa_ser").into());
    }
    if !(alpha > 0.0 && alpha < 0.5) {
        return Err(tx("analise-simulacao-a_significancia_precisa_estar_entre").into());
    }
    let (xa, xb) = (p.valores(a), p.valores(b));
    let (t, o_que) = match modo {
        0 => (
            equivalence::two_sample(&xa, &xb, false, lo, hi, alpha),
            fx(
                "analise-simulacao-media_de_media_de",
                &[("na", vx(&na)), ("nb", vx(&nb))],
            ),
        ),
        1 => {
            let (x, y) = pares(p, a, b);
            (
                equivalence::paired(&x, &y, lo, hi, alpha),
                fx(
                    "analise-simulacao-media_de_pareada",
                    &[("na", vx(&na)), ("nb", vx(&nb))],
                ),
            )
        }
        _ => (
            equivalence::one_sample(&xa, mu0, lo, hi, alpha),
            fx(
                "analise-simulacao-media_de_0",
                &[("na", vx(&na)), ("mu0", vx(&fmt(mu0)))],
            ),
        ),
    };
    let t = t.ok_or(tx("analise-simulacao-sao_precisos_ao_menos_2"))?;
    let conf = format!("{}%", fmt(100.0 * (1.0 - 2.0 * alpha)));
    let mut r = Resultado {
        valores: vec![
            (
                tx("analise-simulacao-diferenca_estimada").into(),
                t.test.estimate,
            ),
            ("erro-padrão".into(), t.test.se),
            (tx("analise-simulacao-graus_de_liberdade").into(), t.test.df),
            (tx("analise-simulacao-limite_inferior").into(), lo),
            (tx("analise-simulacao-limite_superior").into(), hi),
            (tx("analise-simulacao-t_lado_inferior").into(), t.t_low),
            (tx("analise-simulacao-p_lado_inferior").into(), t.p_low),
            (tx("analise-simulacao-t_lado_superior").into(), t.t_high),
            (tx("analise-simulacao-p_lado_superior").into(), t.p_high),
            (tx("analise-simulacao-p_do_tost").into(), t.p_value),
            (
                fx("analise-simulacao-ic_de_inferior", &[("conf", vx(&conf))]),
                t.ci.0,
            ),
            (
                fx("analise-simulacao-ic_de_superior", &[("conf", vx(&conf))]),
                t.ci.1,
            ),
        ],
        ..Resultado::default()
    };
    r.conclusao = if t.equivalent {
        fx(
            "analise-simulacao-equivalentes_a_fica_entre_e",
            &[
                ("o_que", vx(&o_que)),
                ("lo", vx(&fmt(lo))),
                ("hi", vx(&fmt(hi))),
                ("p_value", vx(&p_texto(t.p_value))),
                ("conf", vx(&conf)),
                ("ci", vx(&fmt(t.ci.0))),
                ("ci2", vx(&fmt(t.ci.1))),
            ],
        )
    } else {
        fx(
            "analise-simulacao-nao_da_para_afirmar_equivalencia",
            &[
                ("conf", vx(&conf)),
                ("o_que", vx(&o_que)),
                ("ci", vx(&fmt(t.ci.0))),
                ("ci2", vx(&fmt(t.ci.1))),
                ("lo", vx(&fmt(lo))),
                ("hi", vx(&fmt(hi))),
                ("p_value", vx(&p_texto(t.p_value))),
            ],
        )
    };
    r.avisos
        .push(tx("analise-simulacao-os_limites_vem_do_processo").into());
    let grupos: Vec<(String, Vec<f64>)> = if modo == 2 {
        vec![(na, xa)]
    } else {
        vec![(na, xa), (nb, xb)]
    };
    if let Some(g) = caixas(tx("analise-simulacao-amostras"), &grupos) {
        r.graficos.push(g);
    }
    Ok(r)
}

// --- comparar cenários -------------------------------------------------------------------

pub(crate) fn cenarios(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let (v, g, rep) = (indice(pe, p, 0)?, indice(pe, p, 1)?, indice(pe, p, 2)?);
    let resposta = p.colunas[v].nome.clone();
    let (vals, reps) = (p.numeros(v), p.numeros(rep));
    // Cenários na ordem em que aparecem; valor por replicação.
    let mut nomes: Vec<String> = Vec::new();
    let mut por: Vec<BTreeMap<i64, f64>> = Vec::new();
    for linha in 0..p.linhas() {
        let nome = p.celula(linha, g).trim().to_string();
        let (Some(x), Some(r)) = (vals[linha], reps[linha]) else {
            continue;
        };
        if nome.is_empty() {
            continue;
        }
        let k = match nomes.iter().position(|n| *n == nome) {
            Some(k) => k,
            None => {
                nomes.push(nome);
                por.push(BTreeMap::new());
                nomes.len() - 1
            }
        };
        por[k].insert(r.round() as i64, x);
    }
    if nomes.len() < 2 {
        return Err(tx("analise-simulacao-sao_precisos_ao_menos_2-2").into());
    }
    // Só as replicações presentes em todos os cenários entram no pareamento.
    let comuns: Vec<i64> = por[0]
        .keys()
        .copied()
        .filter(|r| por.iter().all(|m| m.contains_key(r)))
        .collect();
    if comuns.len() < 2 {
        return Err(tx("analise-simulacao-sao_precisas_ao_menos_2").into());
    }
    let alinhados: Vec<Vec<f64>> = por
        .iter()
        .map(|m| comuns.iter().map(|r| m[r]).collect())
        .collect();
    let total: usize = por.iter().map(BTreeMap::len).sum();
    let fora = total - comuns.len() * nomes.len();

    let mut r = Resultado::default();
    r.valores.push(("cenários".into(), nomes.len() as f64));
    r.valores.push((
        tx("analise-simulacao-replicacoes_pareadas").into(),
        comuns.len() as f64,
    ));
    let mut resumo = Tabela {
        titulo: fx(
            "analise-simulacao-por_cenario_ic_de_95",
            &[("resposta", vx(&resposta))],
        ),
        cabecalho: cabecalho(&[
            tx("analise-simulacao-cenario"),
            "n",
            tx("analise-simulacao-media"),
            tx("analise-simulacao-desvio"),
            tx("analise-simulacao-meia_largura"),
            tx("analise-simulacao-ic_inferior"),
            tx("analise-simulacao-ic_superior"),
        ]),
        linhas: Vec::new(),
    };
    for (nome, xs) in nomes.iter().zip(&alinhados) {
        let s = utsim_stats::summary(xs, NIVEL);
        resumo.linhas.push(vec![
            nome.clone(),
            s.n.to_string(),
            fmt(s.mean),
            fmt(s.std_dev),
            fmt(s.half_width),
            fmt(s.mean - s.half_width),
            fmt(s.mean + s.half_width),
        ]);
        r.valores.push((
            fx("analise-simulacao-media_de", &[("nome", vx(&nome))]),
            s.mean,
        ));
    }
    r.tabelas.push(resumo);

    let mut dif = Tabela {
        titulo: fx(
            "analise-simulacao-diferenca_para_pareada_ic_de",
            &[("nomes", vx(&nomes[0]))],
        ),
        cabecalho: cabecalho(&[
            tx("analise-simulacao-cenario"),
            tx("analise-simulacao-diferenca_media"),
            tx("analise-simulacao-ic_inferior"),
            tx("analise-simulacao-ic_superior"),
            "p",
            tx("analise-simulacao-difere"),
        ]),
        linhas: Vec::new(),
    };
    let mut diferem = Vec::new();
    for (k, nome) in nomes.iter().enumerate().skip(1) {
        let t = hypothesis::t_paired(
            &alinhados[k],
            &alinhados[0],
            0.0,
            NIVEL,
            Alternative::TwoSided,
        );
        let Some(t) = t else {
            dif.linhas.push(vec![
                nome.clone(),
                "—".into(),
                "—".into(),
                "—".into(),
                "—".into(),
                "—".into(),
            ]);
            continue;
        };
        let sig = t.ci.low > 0.0 || t.ci.high < 0.0;
        if sig {
            diferem.push(format!("{nome} ({})", fmt(t.estimate)));
        }
        dif.linhas.push(vec![
            nome.clone(),
            fmt(t.estimate),
            fmt(t.ci.low),
            fmt(t.ci.high),
            p_texto(t.p_value),
            sim_nao(sig),
        ]);
    }
    r.tabelas.push(dif);

    if nomes.len() >= 3 {
        let refs: Vec<&[f64]> = alinhados.iter().map(Vec::as_slice).collect();
        if let Some(b) = compare::bonferroni_paired(&refs, NIVEL) {
            let mut t = Tabela {
                titulo: fx(
                    "analise-simulacao-todos_os_pares_bonferroni_comparacoes",
                    &[
                        ("comparisons", vx(&b.comparisons)),
                        ("level_each", vx(&fmt(b.level_each))),
                    ],
                ),
                cabecalho: cabecalho(&[
                    tx("analise-simulacao-par"),
                    tx("analise-simulacao-diferenca"),
                    tx("analise-simulacao-ic_inferior"),
                    tx("analise-simulacao-ic_superior"),
                    tx("analise-simulacao-p_ajustado"),
                    tx("analise-simulacao-difere"),
                ]),
                linhas: Vec::new(),
            };
            for c in &b.pairs {
                t.linhas.push(vec![
                    format!("{} − {}", nomes[c.i], nomes[c.j]),
                    fmt(c.difference),
                    fmt(c.low()),
                    fmt(c.high()),
                    p_texto(c.p_value),
                    sim_nao(c.significant),
                ]);
            }
            r.tabelas.push(t);
        }
    }
    r.conclusao = if diferem.is_empty() {
        fx(
            "analise-simulacao-nenhum_cenario_difere_de_em",
            &[("nomes", vx(&nomes[0])), ("resposta", vx(&resposta))],
        )
    } else {
        fx(
            "analise-simulacao-diferem_de_em",
            &[
                ("nomes", vx(&nomes[0])),
                ("resposta", vx(&resposta)),
                ("diferem", vx(&diferem.join(", "))),
            ],
        )
    };
    r.avisos
        .push(tx("analise-simulacao-a_comparacao_e_pareada_por").into());
    if fora > 0 {
        r.avisos.push(fx(
            "analise-simulacao-valor_es_sem_par_em",
            &[("fora", vx(&fora))],
        ));
    }
    let grupos: Vec<(String, Vec<f64>)> = nomes.into_iter().zip(alinhados).collect();
    if let Some(g) = caixas(
        &fx(
            "analise-simulacao-por_cenario",
            &[("resposta", vx(&resposta))],
        ),
        &grupos,
    ) {
        r.graficos.push(g);
    }
    Ok(r)
}

// --- precisão ----------------------------------------------------------------------------

pub(crate) fn precisao(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let nomes = pe.lista(0).to_vec();
    let relativa = pe.opcao(1) == 0;
    let alvo = pe.numero(2);
    let nivel = nivel(pe.numero(3))?;
    if alvo <= 0.0 {
        return Err(tx("analise-simulacao-a_meia_largura_desejada_precisa").into());
    }
    let target = if relativa {
        Target::Relative(alvo / 100.0)
    } else {
        Target::Absolute(alvo)
    };
    let conf = format!("{}%", fmt(100.0 * nivel));
    let mut t = Tabela {
        titulo: fx(
            "analise-simulacao-precisao_com_de_confianca",
            &[("conf", vx(&conf))],
        ),
        cabecalho: cabecalho(&[
            tx("analise-simulacao-indicador"),
            tx("analise-simulacao-replicacoes"),
            tx("analise-simulacao-media"),
            tx("analise-simulacao-meia_largura_atual"),
            tx("analise-simulacao-meia_largura_desejada"),
            tx("analise-simulacao-necessarias"),
            tx("analise-simulacao-faltam"),
        ]),
        linhas: Vec::new(),
    };
    let mut necessarias: Option<usize> = Some(0);
    let mut atuais = usize::MAX;
    let mut primeira = None;
    for nome in &nomes {
        let i = p.indice(nome).ok_or_else(|| {
            fx(
                "analise-simulacao-a_coluna_nao_existe_mais-2",
                &[("nome", vx(&nome))],
            )
        })?;
        let xs = p.valores(i);
        if xs.len() < 2 {
            return Err(fx(
                "analise-simulacao-precisa_de_ao_menos_2",
                &[("nome", vx(&nome))],
            ));
        }
        let pr = precision::precision(&xs, target, nivel);
        atuais = atuais.min(pr.current.n);
        necessarias = match (necessarias, pr.needed) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
        t.linhas.push(vec![
            nome.clone(),
            pr.current.n.to_string(),
            fmt(pr.current.mean),
            fmt(pr.current.half_width),
            fmt(pr.target),
            pr.needed.map_or("—".into(), |n| n.to_string()),
            pr.more.map_or("—".into(), |n| n.to_string()),
        ]);
        if primeira.is_none() {
            primeira = Some((nome.clone(), pr));
        }
    }
    let mut r = Resultado::default();
    r.valores.push((
        tx("analise-simulacao-replicacoes_atuais").into(),
        atuais as f64,
    ));
    r.tabelas.push(t);
    let alvo_txt = if relativa {
        fx("analise-simulacao-da_media", &[("alvo", vx(&fmt(alvo)))])
    } else {
        fmt(alvo)
    };
    match necessarias {
        Some(n) => {
            r.valores.push((
                tx("analise-simulacao-replicacoes_necessarias").into(),
                n as f64,
            ));
            r.valores
                .push(("faltam".into(), n.saturating_sub(atuais) as f64));
            r.conclusao = if n <= atuais {
                fx(
                    "analise-simulacao-a_precisao_pedida_ja_foi",
                    &[
                        ("alvo_txt", vx(&alvo_txt)),
                        ("atuais", vx(&atuais)),
                        ("n", vx(&n)),
                    ],
                )
            } else {
                fx(
                    "analise-simulacao-para_meia_largura_de_com",
                    &[
                        ("alvo_txt", vx(&alvo_txt)),
                        ("conf", vx(&conf)),
                        ("n", vx(&n)),
                        ("atuais", vx(&(n - atuais))),
                    ],
                )
            };
            r.proposta = Some(Proposta::Replicacoes(n.max(2) as u32));
        }
        None => {
            r.conclusao = fx(
                "analise-simulacao-nao_da_para_estimar_as",
                &[
                    ("alvo_txt", vx(&alvo_txt)),
                    ("precision", vx(&precision::MAX_REPLICATIONS)),
                ],
            );
        }
    }
    r.avisos
        .push(tx("analise-simulacao-a_conta_supoe_que_o").into());
    // A meia-largura esperada conforme o número de replicações (o primeiro indicador).
    if let Some((nome, pr)) = primeira {
        let fim = pr.needed.unwrap_or(atuais).max(atuais).saturating_mul(3) / 2;
        let fim = fim.clamp(4, 400);
        let passo = (fim / 60).max(1);
        let ns: Vec<usize> = (2..=fim).step_by(passo).collect();
        let s = pr.current.std_dev;
        r.graficos.push(Grafico::Linhas {
            titulo: fx(
                "analise-simulacao-meia_largura_esperada_de_por",
                &[("nome", vx(&nome))],
            ),
            barras: false,
            rotulos: ns.iter().map(|n| n.to_string()).collect(),
            series: vec![(
                "meia-largura".into(),
                ns.iter()
                    .map(|&n| t_quantile(nivel, n - 1) * s / (n as f64).sqrt())
                    .collect(),
            )],
            referencias: vec![("desejada".into(), pr.target)],
        });
    }
    Ok(r)
}

// --- ajuste de distribuição --------------------------------------------------------------

pub(crate) fn ajuste(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let i = indice(pe, p, 0)?;
    let nome = p.colunas[i].nome.clone();
    let xs = p.valores(i);
    if xs.len() < 5 {
        return Err(tx("analise-simulacao-sao_precisos_ao_menos_5").into());
    }
    let criterion = match pe.opcao(1) {
        0 => Criterion::Aic,
        1 => Criterion::Bic,
        2 => Criterion::Ks,
        _ => Criterion::Ad,
    };
    let cfg = AutoConfig {
        criterion,
        ..AutoConfig::default()
    };
    let af = auto_fit(&nome, &xs, &cfg)?;
    let cands = &af.report.ranking.candidates;
    let mut t = Tabela {
        titulo: fx(
            "analise-simulacao-familias_candidatas_ordem_pelo_criterio",
            &[("label", vx(&criterion.label()))],
        ),
        cabecalho: cabecalho(&[
            tx("analise-simulacao-posicao"),
            tx("analise-simulacao-familia"),
            tx("analise-simulacao-parametros"),
            tx("analise-simulacao-aic"),
            tx("analise-simulacao-bic"),
            tx("analise-simulacao-p_ks"),
            tx("analise-simulacao-p_ad"),
            tx("analise-simulacao-situacao"),
        ]),
        linhas: Vec::new(),
    };
    let p_de = |x: &Option<utsim_fit::gof::TestStat>| {
        x.as_ref().map_or("—".to_string(), |s| p_texto(s.p_value))
    };
    for (pos, &k) in af.order.iter().enumerate() {
        let c = &cands[k];
        let situacao = if let Some(e) = &c.fit_error {
            fx("analise-simulacao-nao_se_aplica", &[("e", vx(&e))])
        } else if !c.rejected_by.is_empty() {
            fx(
                "analise-simulacao-rejeitada_por",
                &[("rejected_by", vx(&c.rejected_by.join(", ")))],
            )
        } else if af.chosen == Some(k) {
            tx("analise-simulacao-escolhida").into()
        } else {
            tx("analise-simulacao-aceita").into()
        };
        t.linhas.push(vec![
            (pos + 1).to_string(),
            c.family.clone(),
            c.params
                .iter()
                .map(|(n, v)| format!("{n} = {}", fmt(*v)))
                .collect::<Vec<_>>()
                .join("; "),
            fmt(c.aic),
            fmt(c.bic),
            p_de(&c.gof.ks),
            p_de(&c.gof.anderson_darling),
            situacao,
        ]);
    }
    let ron = af.ron();
    let mut r = Resultado::default();
    r.valores.push(("n".into(), xs.len() as f64));
    r.valores.push(("mínimo".into(), af.support.min));
    r.valores.push(("máximo".into(), af.support.max));
    r.tabelas.push(t);
    r.tabelas.push(Tabela {
        titulo: tx("analise-simulacao-por_que_esta_distribuicao").into(),
        cabecalho: cabecalho(&[tx("analise-simulacao-justificativa")]),
        linhas: af.justification.iter().map(|j| vec![j.clone()]).collect(),
    });
    r.conclusao = format!("{}: {ron}", af.family);
    r.avisos.push(af.support.description.clone());
    r.avisos.extend(af.warnings.iter().cloned());
    if af.empirical_fallback {
        r.avisos
            .push(tx("analise-simulacao-nenhuma_familia_foi_aceita_a").into());
    }
    if !ron.is_empty() {
        r.proposta = Some(Proposta::Dist {
            familia: af.family.clone(),
            ron,
        });
    }
    if let Some(mut g) = histograma(
        &fx(
            "analise-simulacao-e_a_distribuicao_ajustada",
            &[("nome", vx(&nome))],
        ),
        &xs,
    ) {
        let fitted = af
            .chosen
            .and_then(|k| cands[k].fitted.as_ref())
            .map(|f| &f.model);
        if let (
            Some(m),
            Grafico::Histograma {
                bordas, esperadas, ..
            },
        ) = (fitted, &mut g)
        {
            let n = xs.len() as f64;
            *esperadas = bordas
                .windows(2)
                .map(|w| n * (m.cdf(w[1]) - m.cdf(w[0])).max(0.0))
                .collect();
        }
        r.graficos.push(g);
    }
    Ok(r)
}
