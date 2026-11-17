//! Intervalo de tolerância (E4 de `docs/plano_estatistica.md`): os limites que guardam uma
//! proporção da população com uma confiança dada. Normal (`x̄ ± k·s`, fatores exatos) ou
//! não paramétrico (estatísticas de ordem), contas de `utsim_stats::tolerance`.

use crate::texto::{fx, tx, vx};
use utsim_stats::tolerance::{self, Sides};

use crate::analise::{Pedido, Resultado, histograma, p_texto};
use crate::planilha::{Planilha, fmt};

/// Um nível escrito como 0,95 ou 95.
fn nivel(x: f64) -> Result<f64, String> {
    let l = if x > 1.0 { x / 100.0 } else { x };
    if l > 0.0 && l < 1.0 {
        Ok(l)
    } else {
        Err(tx("analise-tolerancia-niveis_entre_0_e_1").into())
    }
}

fn pct(x: f64) -> String {
    format!("{}%", fmt(100.0 * x))
}

pub(crate) fn tolerancia(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let i = p
        .indice(
            pe.coluna(0)
                .ok_or(tx("analise-simulacao-coluna_nao_escolhida"))?,
        )
        .ok_or(tx("analise-simulacao-a_coluna_nao_existe_mais"))?;
    let nome = p.colunas[i].nome.clone();
    let nao_parametrico = pe.opcao(1) == 1;
    let lados = match pe.opcao(2) {
        1 => Sides::Lower,
        2 => Sides::Upper,
        _ => Sides::Two,
    };
    let (cob, conf) = (nivel(pe.numero(3))?, nivel(pe.numero(4))?);
    let xs: Vec<f64> = p.valores(i).into_iter().filter(|x| x.is_finite()).collect();
    if xs.len() < 2 {
        return Err(tx("analise-simulacao-sao_precisos_ao_menos_2").into());
    }
    let mut r = Resultado::default();
    let (lo, hi);
    if nao_parametrico {
        let t = tolerance::nonparametric(&xs, cob, conf, lados)
            .ok_or(tx("analise-simulacao-sao_precisos_ao_menos_2"))?;
        (lo, hi) = (t.lower, t.upper);
        r.valores.push(("n".into(), t.n as f64));
        if let Some(k) = t.lower_rank {
            r.valores
                .push((tx("analise-tolerancia-posto_inferior").into(), k as f64));
        }
        if let Some(k) = t.upper_rank {
            r.valores
                .push((tx("analise-tolerancia-posto_superior").into(), k as f64));
        }
        r.valores.push((
            tx("analise-tolerancia-confianca_atingida").into(),
            t.achieved,
        ));
        if !t.enough {
            let min = tolerance::min_n_nonparametric(cob, conf, lados).unwrap_or(0);
            r.avisos.push(fx(
                "analise-tolerancia-poucos_valores",
                &[
                    ("n", vx(&t.n)),
                    ("min", vx(&min)),
                    ("conf", vx(&pct(t.achieved))),
                ],
            ));
        }
    } else {
        let t = tolerance::normal(&xs, cob, conf, lados)
            .ok_or(tx("analise-simulacao-sao_precisos_ao_menos_2"))?;
        (lo, hi) = (t.lower, t.upper);
        r.valores.push(("n".into(), t.n as f64));
        r.valores.push(("média".into(), t.mean));
        r.valores.push(("desvio-padrão".into(), t.sd));
        r.valores
            .push((tx("analise-tolerancia-fator_k").into(), t.k));
        if let Some(ad) = utsim_quality::normality::anderson_darling(&xs)
            && ad.p_value < 0.05
        {
            r.avisos.push(fx(
                "analise-tolerancia-dados_nao_normais",
                &[("p", vx(&p_texto(ad.p_value)))],
            ));
        }
    }
    if let Some(v) = lo {
        r.valores
            .push((tx("analise-tolerancia-limite_inferior").into(), v));
    }
    if let Some(v) = hi {
        r.valores
            .push((tx("analise-tolerancia-limite_superior").into(), v));
    }
    let args = |chave: &str| {
        fx(
            chave,
            &[
                ("conf", vx(&pct(conf))),
                ("cob", vx(&pct(cob))),
                ("nome", vx(&nome)),
                ("lo", vx(&lo.map(fmt).unwrap_or_default())),
                ("hi", vx(&hi.map(fmt).unwrap_or_default())),
            ],
        )
    };
    r.conclusao = match lados {
        Sides::Two => args("analise-tolerancia-conclusao_dois_lados"),
        Sides::Lower => args("analise-tolerancia-conclusao_inferior"),
        Sides::Upper => args("analise-tolerancia-conclusao_superior"),
    };
    if let Some(g) = histograma(
        &fx("analise-tolerancia-histograma_de", &[("nome", vx(&nome))]),
        &xs,
    ) {
        r.graficos.push(g);
    }
    Ok(r)
}
