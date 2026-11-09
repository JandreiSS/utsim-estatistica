//! As análises da E2 (`docs/plano_estatistica.md`): equivalência por TOST e as do menu
//! Simulação (comparar cenários, precisão e replicações, ajuste de distribuição).
//!
//! As contas são das crates que já existem: `utsim_stats::equivalence` (TOST),
//! `utsim_stats::hypothesis` e `utsim_stats::compare` (comparações pareadas sob números
//! aleatórios comuns), `utsim_stats::precision` e `utsim_fit::auto` (o mesmo ajuste
//! automático do UTSim). Precisão e ajuste devolvem uma [`Proposta`] que o usuário pode
//! gravar no modelo (com a trava).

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
    p.indice(pe.coluna(k).ok_or("coluna não escolhida")?)
        .ok_or_else(|| "a coluna não existe mais na planilha".into())
}

fn sim_nao(b: bool) -> String {
    if b { "sim" } else { "não" }.into()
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
        Err("a confiança precisa estar entre 0 e 1 (por exemplo 0,95)".into())
    }
}

// --- equivalência ------------------------------------------------------------------------

pub(crate) fn equivalencia(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let (a, b) = (indice(pe, p, 0)?, indice(pe, p, 1)?);
    let (na, nb) = (p.colunas[a].nome.clone(), p.colunas[b].nome.clone());
    let modo = pe.opcao(2);
    let (lo, hi, mu0, alpha) = (pe.numero(3), pe.numero(4), pe.numero(5), pe.numero(6));
    if lo >= hi {
        return Err("o limite inferior precisa ser menor que o superior".into());
    }
    if !(alpha > 0.0 && alpha < 0.5) {
        return Err("a significância precisa estar entre 0 e 0,5".into());
    }
    let (xa, xb) = (p.valores(a), p.valores(b));
    let (t, o_que) = match modo {
        0 => (
            equivalence::two_sample(&xa, &xb, false, lo, hi, alpha),
            format!("média de {na} − média de {nb}"),
        ),
        1 => {
            let (x, y) = pares(p, a, b);
            (
                equivalence::paired(&x, &y, lo, hi, alpha),
                format!("média de {na} − {nb} (pareada)"),
            )
        }
        _ => (
            equivalence::one_sample(&xa, mu0, lo, hi, alpha),
            format!("média de {na} − μ₀ ({})", fmt(mu0)),
        ),
    };
    let t = t.ok_or("são precisos ao menos 2 valores com variação em cada amostra")?;
    let conf = format!("{}%", fmt(100.0 * (1.0 - 2.0 * alpha)));
    let mut r = Resultado {
        valores: vec![
            ("diferença estimada".into(), t.test.estimate),
            ("erro-padrão".into(), t.test.se),
            ("graus de liberdade".into(), t.test.df),
            ("limite inferior".into(), lo),
            ("limite superior".into(), hi),
            ("t (lado inferior)".into(), t.t_low),
            ("p (lado inferior)".into(), t.p_low),
            ("t (lado superior)".into(), t.t_high),
            ("p (lado superior)".into(), t.p_high),
            ("p do TOST".into(), t.p_value),
            (format!("IC de {conf}: inferior"), t.ci.0),
            (format!("IC de {conf}: superior"), t.ci.1),
        ],
        ..Resultado::default()
    };
    r.conclusao = if t.equivalent {
        format!(
            "equivalentes: a {o_que} fica entre {} e {} (p = {}; o IC de {conf}, [{}; {}], cabe nos limites)",
            fmt(lo),
            fmt(hi),
            p_texto(t.p_value),
            fmt(t.ci.0),
            fmt(t.ci.1)
        )
    } else {
        format!(
            "não dá para afirmar equivalência: o IC de {conf} da {o_que}, [{}; {}], sai dos limites {} e {} (p = {})",
            fmt(t.ci.0),
            fmt(t.ci.1),
            fmt(lo),
            fmt(hi),
            p_texto(t.p_value)
        )
    };
    r.avisos.push(
        "Os limites vêm do processo (a menor diferença que importa), não dos dados. \
         Um teste t sem significância não prova igualdade; o TOST prova."
            .into(),
    );
    let grupos: Vec<(String, Vec<f64>)> = if modo == 2 {
        vec![(na, xa)]
    } else {
        vec![(na, xa), (nb, xb)]
    };
    if let Some(g) = caixas("Amostras", &grupos) {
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
        return Err("são precisos ao menos 2 cenários".into());
    }
    // Só as replicações presentes em todos os cenários entram no pareamento.
    let comuns: Vec<i64> = por[0]
        .keys()
        .copied()
        .filter(|r| por.iter().all(|m| m.contains_key(r)))
        .collect();
    if comuns.len() < 2 {
        return Err("são precisas ao menos 2 replicações presentes em todos os cenários".into());
    }
    let alinhados: Vec<Vec<f64>> = por
        .iter()
        .map(|m| comuns.iter().map(|r| m[r]).collect())
        .collect();
    let total: usize = por.iter().map(BTreeMap::len).sum();
    let fora = total - comuns.len() * nomes.len();

    let mut r = Resultado::default();
    r.valores.push(("cenários".into(), nomes.len() as f64));
    r.valores
        .push(("replicações pareadas".into(), comuns.len() as f64));
    let mut resumo = Tabela {
        titulo: format!("{resposta} por cenário (IC de 95%)"),
        cabecalho: cabecalho(&[
            "Cenário",
            "n",
            "média",
            "desvio",
            "meia-largura",
            "IC inferior",
            "IC superior",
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
        r.valores.push((format!("média de {nome}"), s.mean));
    }
    r.tabelas.push(resumo);

    let mut dif = Tabela {
        titulo: format!("Diferença para {} (pareada, IC de 95%)", nomes[0]),
        cabecalho: cabecalho(&[
            "Cenário",
            "diferença média",
            "IC inferior",
            "IC superior",
            "p",
            "difere",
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
                titulo: format!(
                    "Todos os pares (Bonferroni, {} comparações, {} de confiança em cada)",
                    b.comparisons,
                    fmt(b.level_each)
                ),
                cabecalho: cabecalho(&[
                    "Par",
                    "diferença",
                    "IC inferior",
                    "IC superior",
                    "p ajustado",
                    "difere",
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
        format!(
            "nenhum cenário difere de {} em {resposta} ao nível de 95%",
            nomes[0]
        )
    } else {
        format!(
            "diferem de {} em {resposta}: {}",
            nomes[0],
            diferem.join(", ")
        )
    };
    r.avisos.push(
        "A comparação é pareada por replicação: os cenários de um experimento do UTSim usam \
         as mesmas sementes em cada replicação (números aleatórios comuns)."
            .into(),
    );
    if fora > 0 {
        r.avisos.push(format!(
            "{fora} valor(es) sem par em todos os cenários ficaram de fora."
        ));
    }
    let grupos: Vec<(String, Vec<f64>)> = nomes.into_iter().zip(alinhados).collect();
    if let Some(g) = caixas(&format!("{resposta} por cenário"), &grupos) {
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
        return Err("a meia-largura desejada precisa ser maior que zero".into());
    }
    let target = if relativa {
        Target::Relative(alvo / 100.0)
    } else {
        Target::Absolute(alvo)
    };
    let conf = format!("{}%", fmt(100.0 * nivel));
    let mut t = Tabela {
        titulo: format!("Precisão com {conf} de confiança"),
        cabecalho: cabecalho(&[
            "Indicador",
            "replicações",
            "média",
            "meia-largura atual",
            "meia-largura desejada",
            "necessárias",
            "faltam",
        ]),
        linhas: Vec::new(),
    };
    let mut necessarias: Option<usize> = Some(0);
    let mut atuais = usize::MAX;
    let mut primeira = None;
    for nome in &nomes {
        let i = p
            .indice(nome)
            .ok_or_else(|| format!("a coluna '{nome}' não existe mais"))?;
        let xs = p.valores(i);
        if xs.len() < 2 {
            return Err(format!("'{nome}' precisa de ao menos 2 replicações"));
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
    r.valores.push(("replicações atuais".into(), atuais as f64));
    r.tabelas.push(t);
    let alvo_txt = if relativa {
        format!("{}% da média", fmt(alvo))
    } else {
        fmt(alvo)
    };
    match necessarias {
        Some(n) => {
            r.valores.push(("replicações necessárias".into(), n as f64));
            r.valores
                .push(("faltam".into(), n.saturating_sub(atuais) as f64));
            r.conclusao = if n <= atuais {
                format!(
                    "a precisão pedida ({alvo_txt}) já foi atingida com {atuais} replicações (bastariam {n})"
                )
            } else {
                format!(
                    "para meia-largura de {alvo_txt} com {conf} de confiança são precisas {n} replicações; faltam {}",
                    n - atuais
                )
            };
            r.proposta = Some(Proposta::Replicacoes(n.max(2) as u32));
        }
        None => {
            r.conclusao = format!(
                "não dá para estimar as replicações para {alvo_txt}: média zero, alvo muito pequeno ou mais de {} replicações",
                precision::MAX_REPLICATIONS
            );
        }
    }
    r.avisos.push(
        "A conta supõe que o desvio-padrão entre replicações fica como o de agora; rode as \
         replicações que faltam e confira de novo."
            .into(),
    );
    // A meia-largura esperada conforme o número de replicações (o primeiro indicador).
    if let Some((nome, pr)) = primeira {
        let fim = pr.needed.unwrap_or(atuais).max(atuais).saturating_mul(3) / 2;
        let fim = fim.clamp(4, 400);
        let passo = (fim / 60).max(1);
        let ns: Vec<usize> = (2..=fim).step_by(passo).collect();
        let s = pr.current.std_dev;
        r.graficos.push(Grafico::Linhas {
            titulo: format!("Meia-largura esperada de {nome} por número de replicações"),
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
        return Err("são precisos ao menos 5 valores para ajustar uma distribuição".into());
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
        titulo: format!(
            "Famílias candidatas (ordem pelo critério {})",
            criterion.label()
        ),
        cabecalho: cabecalho(&[
            "Posição",
            "Família",
            "Parâmetros",
            "AIC",
            "BIC",
            "p (KS)",
            "p (AD)",
            "Situação",
        ]),
        linhas: Vec::new(),
    };
    let p_de = |x: &Option<utsim_fit::gof::TestStat>| {
        x.as_ref().map_or("—".to_string(), |s| p_texto(s.p_value))
    };
    for (pos, &k) in af.order.iter().enumerate() {
        let c = &cands[k];
        let situacao = if let Some(e) = &c.fit_error {
            format!("não se aplica: {e}")
        } else if !c.rejected_by.is_empty() {
            format!("rejeitada por {}", c.rejected_by.join(", "))
        } else if af.chosen == Some(k) {
            "escolhida".into()
        } else {
            "aceita".into()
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
        titulo: "Por que esta distribuição".into(),
        cabecalho: cabecalho(&["Justificativa"]),
        linhas: af.justification.iter().map(|j| vec![j.clone()]).collect(),
    });
    r.conclusao = format!("{}: {ron}", af.family);
    r.avisos.push(af.support.description.clone());
    r.avisos.extend(af.warnings.iter().cloned());
    if af.empirical_fallback {
        r.avisos.push(
            "Nenhuma família foi aceita: a proposta é a distribuição empírica dos dados.".into(),
        );
    }
    if !ron.is_empty() {
        r.proposta = Some(Proposta::Dist {
            familia: af.family.clone(),
            ron,
        });
    }
    if let Some(mut g) = histograma(&format!("{nome} e a distribuição ajustada"), &xs) {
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
