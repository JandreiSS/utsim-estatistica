//! Regressão logística binária (E4 de `docs/plano_estatistica.md`): a probabilidade de um
//! evento em função de preditores numéricos ou de texto (`utsim_stats::logistic`).
//!
//! A resposta é uma coluna com exatamente dois valores; o evento é o maior deles (1 contra
//! 0, "sim" contra "não"). Um preditor de texto entra como indicadores: o primeiro nível em
//! ordem é a referência e cada outro nível ganha a sua variável 0/1.

use crate::texto::{fx, tx, vx};
use utsim_stats::logistic;

use crate::analise::{Grafico, NovaColuna, Pedido, Resultado, Tabela, p_texto};
use crate::planilha::{Planilha, Tipo as TipoColuna, fmt, numero};

/// Ordem dos valores: numérica quando os dois são números, de texto nos outros casos.
fn ordem(a: &str, b: &str) -> std::cmp::Ordering {
    match (numero(a), numero(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        _ => a.cmp(b),
    }
}

/// Os valores distintos e não vazios de uma coluna, em ordem.
fn niveis(p: &Planilha, col: usize) -> Vec<String> {
    let mut v: Vec<String> = (0..p.linhas())
        .map(|i| p.celula(i, col).trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    v.sort_by(|a, b| ordem(a, b));
    v.dedup();
    v
}

/// Um preditor como entra no modelo: os nomes e, por linha, os valores (`None`: falta).
struct Preditor {
    coluna: String,
    nomes: Vec<String>,
    linhas: Vec<Option<Vec<f64>>>,
    /// O nível de referência de um preditor de texto.
    referencia: Option<String>,
}

fn preditor(p: &Planilha, col: usize) -> Result<Preditor, String> {
    let nome = p.colunas[col].nome.clone();
    if p.colunas[col].tipo != TipoColuna::Texto {
        let nums = p.numeros(col);
        return Ok(Preditor {
            coluna: nome.clone(),
            nomes: vec![nome],
            linhas: nums.into_iter().map(|v| v.map(|x| vec![x])).collect(),
            referencia: None,
        });
    }
    let nv = niveis(p, col);
    if nv.len() < 2 {
        return Err(fx(
            "analise-logistica-preditor_sem_variacao",
            &[("nome", vx(&nome))],
        ));
    }
    let outros = &nv[1..];
    let linhas = (0..p.linhas())
        .map(|i| {
            let s = p.celula(i, col).trim();
            (!s.is_empty()).then(|| {
                outros
                    .iter()
                    .map(|n| if n == s { 1.0 } else { 0.0 })
                    .collect()
            })
        })
        .collect();
    Ok(Preditor {
        coluna: nome.clone(),
        nomes: outros.iter().map(|n| format!("{nome}: {n}")).collect(),
        linhas,
        referencia: Some(nv[0].clone()),
    })
}

pub(crate) fn logistica(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let ind = |n: &str| {
        p.indice(n)
            .ok_or_else(|| String::from(tx("analise-simulacao-a_coluna_nao_existe_mais")))
    };
    let y = ind(pe
        .coluna(0)
        .ok_or(tx("analise-simulacao-coluna_nao_escolhida"))?)?;
    let xs: Vec<usize> = pe
        .lista(1)
        .iter()
        .map(|n| ind(n))
        .collect::<Result<_, _>>()?;
    if xs.contains(&y) {
        return Err(tx("analise-a_resposta_nao_pode_ser").into());
    }
    let corte = pe.numero(2);
    if !(corte > 0.0 && corte < 1.0) {
        return Err(tx("analise-logistica-corte_entre_0_e_1").into());
    }
    let resposta = p.colunas[y].nome.clone();
    let nv = niveis(p, y);
    if nv.len() != 2 {
        return Err(fx(
            "analise-logistica-resposta_com_dois_valores",
            &[
                ("nome", vx(&resposta)),
                ("quantos", vx(&nv.len().to_string())),
            ],
        ));
    }
    let (nao_evento, evento) = (nv[0].clone(), nv[1].clone());
    let preds: Vec<Preditor> = xs
        .iter()
        .map(|&c| preditor(p, c))
        .collect::<Result<_, _>>()?;
    let nomes: Vec<String> = preds.iter().flat_map(|q| q.nomes.clone()).collect();
    // Só as linhas com a resposta e todos os preditores.
    let mut cols: Vec<Vec<f64>> = vec![Vec::new(); nomes.len()];
    let mut ev = Vec::new();
    let mut usadas = Vec::new();
    let mut fora = 0usize;
    for i in 0..p.linhas() {
        let s = p.celula(i, y).trim();
        if s.is_empty() {
            continue;
        }
        let vals: Option<Vec<f64>> = preds
            .iter()
            .map(|q| q.linhas.get(i).cloned().flatten())
            .collect::<Option<Vec<Vec<f64>>>>()
            .map(|v| v.concat());
        let Some(vals) = vals else {
            fora += 1;
            continue;
        };
        for (c, v) in cols.iter_mut().zip(vals) {
            c.push(v);
        }
        ev.push(s == evento);
        usadas.push(i);
    }
    let f = logistic::fit(&nomes, &cols, &ev, 0.95).map_err(|e| {
        if e.starts_with("separação") {
            String::from(tx("analise-logistica-separacao"))
        } else {
            e
        }
    })?;

    let mut r = Resultado::default();
    r.valores.push(("n".into(), f.n as f64));
    r.valores
        .push((tx("analise-logistica-eventos").into(), f.events as f64));
    r.valores
        .push((tx("analise-logistica-deviance").into(), f.deviance));
    r.valores.push((
        tx("analise-logistica-deviance_nula").into(),
        f.null_deviance,
    ));
    r.valores.push(("G".into(), f.g));
    r.valores
        .push((tx("analise-logistica-p_do_modelo").into(), f.g_p_value));
    r.valores
        .push((tx("analise-logistica-r2_mcfadden").into(), f.mcfadden_r2));
    r.valores.push(("AIC".into(), f.aic));
    if let Some(hl) = f.hosmer_lemeshow {
        r.valores
            .push((tx("analise-logistica-hosmer_lemeshow").into(), hl.chi2));
        r.valores
            .push((tx("analise-logistica-p_hosmer_lemeshow").into(), hl.p_value));
    }
    // Classificação pelo corte.
    let (mut vp, mut fp, mut vn, mut fneg) = (0usize, 0usize, 0usize, 0usize);
    for (&e, &q) in ev.iter().zip(&f.fitted) {
        match (e, q >= corte) {
            (true, true) => vp += 1,
            (false, true) => fp += 1,
            (false, false) => vn += 1,
            (true, false) => fneg += 1,
        }
    }
    let acerto = (vp + vn) as f64 / f.n as f64;
    r.valores
        .push((tx("analise-logistica-acerto").into(), 100.0 * acerto));

    r.tabelas.push(Tabela {
        titulo: tx("analise-logistica-coeficientes").into(),
        cabecalho: vec![
            tx("analise-logistica-termo").into(),
            tx("analise-logistica-coeficiente").into(),
            tx("analise-logistica-ep").into(),
            "z".into(),
            "p".into(),
            tx("analise-logistica-razao_de_chances").into(),
            tx("analise-logistica-ic95").into(),
        ],
        linhas: f
            .coefs
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let (or, ic) = match c.odds_ratio {
                    Some((o, lo, hi)) => (
                        fmt(o),
                        fx(
                            "analise-logistica-intervalo",
                            &[("lo", vx(&fmt(lo))), ("hi", vx(&fmt(hi)))],
                        ),
                    ),
                    None => (String::new(), String::new()),
                };
                vec![
                    if i == 0 {
                        tx("analise-logistica-constante").into()
                    } else {
                        c.name.clone()
                    },
                    fmt(c.estimate),
                    fmt(c.se),
                    fmt(c.z),
                    p_texto(c.p_value),
                    or,
                    ic,
                ]
            })
            .collect(),
    });
    let obs = |v: &str| fx("analise-logistica-observado", &[("valor", vx(&v))]);
    let prev = |v: &str| fx("analise-logistica-previsto", &[("valor", vx(&v))]);
    r.tabelas.push(Tabela {
        titulo: fx(
            "analise-logistica-classificacao",
            &[("corte", vx(&fmt(corte)))],
        ),
        cabecalho: vec![String::new(), prev(&evento), prev(&nao_evento)],
        linhas: vec![
            vec![obs(&evento), vp.to_string(), fneg.to_string()],
            vec![obs(&nao_evento), fp.to_string(), vn.to_string()],
        ],
    });

    // Probabilidade ajustada contra o primeiro preditor numérico.
    if let Some(j) = preds.iter().position(|q| q.referencia.is_none()) {
        let k: usize = preds[..j].iter().map(|q| q.nomes.len()).sum();
        let mut pontos: Vec<(f64, f64)> = cols[k].iter().copied().zip(f.fitted.clone()).collect();
        pontos.sort_by(|a, b| a.0.total_cmp(&b.0));
        r.graficos.push(Grafico::Dispersao {
            titulo: fx(
                "analise-logistica-probabilidade_ajustada",
                &[("evento", vx(&evento))],
            ),
            x: preds[j].nomes[0].clone(),
            y: fx("analise-logistica-p_evento", &[("evento", vx(&evento))]),
            pontos,
            reta: None,
        });
    }

    let mut prob = vec![None; p.linhas()];
    for (&i, &q) in usadas.iter().zip(&f.fitted) {
        prob[i] = Some(q);
    }
    r.colunas.push(NovaColuna {
        nome: fx("analise-logistica-coluna", &[("evento", vx(&evento))]),
        valores: prob,
    });
    r.conclusao = fx(
        "analise-logistica-conclusao",
        &[
            ("resposta", vx(&resposta)),
            ("evento", vx(&evento)),
            ("p", vx(&p_texto(f.g_p_value))),
            ("acerto", vx(&format!("{:.1}", 100.0 * acerto))),
        ],
    );
    for q in &preds {
        if let Some(rf) = &q.referencia {
            r.avisos.push(fx(
                "analise-logistica-referencia",
                &[("nome", vx(&q.coluna)), ("nivel", vx(&rf))],
            ));
        }
    }
    if fora > 0 {
        r.avisos.push(fx(
            "analise-logistica-linhas_fora",
            &[("n", vx(&fora.to_string()))],
        ));
    }
    let menor = f.events.min(f.n - f.events);
    if menor < 10 * nomes.len() {
        r.avisos.push(fx(
            "analise-logistica-poucos_eventos",
            &[
                ("menor", vx(&menor.to_string())),
                ("termos", vx(&nomes.len().to_string())),
            ],
        ));
    }
    if let Some(hl) = f.hosmer_lemeshow
        && hl.p_value < 0.05
    {
        r.avisos.push(fx(
            "analise-logistica-ajuste_ruim",
            &[("p", vx(&p_texto(hl.p_value)))],
        ));
    }
    Ok(r)
}
