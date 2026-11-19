//! Transformação de Johnson (E4 de `docs/plano_estatistica.md`): leva dados não normais
//! à normal por uma das três famílias de Johnson, escolhida pelo Anderson-Darling
//! (`utsim_quality::johnson`).

use crate::texto::{fx, tx, vx};
use utsim_quality::johnson::{Family, johnson_fit};
use utsim_quality::normality::anderson_darling;

use crate::analise::{NovaColuna, Pedido, Resultado, Tabela, p_texto, prob_normal};
use crate::planilha::{Planilha, fmt};

/// Linhas da tabela de valores transformados, no máximo.
const LINHAS: usize = 1000;

pub(crate) fn johnson(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let i = p
        .indice(
            pe.coluna(0)
                .ok_or(tx("analise-simulacao-coluna_nao_escolhida"))?,
        )
        .ok_or(tx("analise-simulacao-a_coluna_nao_existe_mais"))?;
    let nome = p.colunas[i].nome.clone();
    let nums = p.numeros(i);
    let xs: Vec<f64> = nums
        .iter()
        .flatten()
        .copied()
        .filter(|x| x.is_finite())
        .collect();
    if xs.len() < 8 {
        return Err(tx("analise-johnson-ao_menos_8").into());
    }
    let f = johnson_fit(&xs, 0.05).map_err(|_| tx("analise-johnson-nenhuma_serve"))?;
    let antes = anderson_darling(&xs).map(|a| a.p_value);
    let ys = f
        .transform_all(&xs)
        .ok_or(tx("analise-johnson-nenhuma_serve"))?;
    let (familia, formula) = match f.family {
        Family::Su => ("SU", "y = γ + η·asinh((x − ε)/λ)"),
        Family::Sb => ("SB", "y = γ + η·ln((x − ε)/(λ + ε − x))"),
        Family::Sl => ("SL", "y = γ + η·ln(x − ε)"),
    };
    let mut r = Resultado::default();
    r.valores.push(("n".into(), xs.len() as f64));
    r.valores.push(("γ".into(), f.gamma));
    r.valores.push(("η".into(), f.eta));
    r.valores.push(("ε".into(), f.epsilon));
    if f.family != Family::Sl {
        r.valores.push(("λ".into(), f.lambda));
    }
    r.valores.push(("z".into(), f.z));
    if let Some(a) = antes {
        r.valores.push((tx("analise-johnson-p_antes").into(), a));
    }
    r.valores
        .push((tx("analise-johnson-p_depois").into(), f.p_value));
    r.conclusao = fx(
        "analise-johnson-conclusao",
        &[
            ("nome", vx(&nome)),
            ("familia", vx(&familia)),
            ("formula", vx(&formula)),
            ("p", vx(&p_texto(f.p_value))),
        ],
    );
    if f.p_value < 0.10 {
        r.avisos.push(fx(
            "analise-johnson-ainda_nao_normal",
            &[("p", vx(&p_texto(f.p_value)))],
        ));
    }
    let mut linhas: Vec<Vec<String>> = xs
        .iter()
        .zip(&ys)
        .take(LINHAS)
        .map(|(x, y)| vec![fmt(*x), fmt(*y)])
        .collect();
    if xs.len() > LINHAS {
        linhas.push(vec!["…".into(), "…".into()]);
    }
    r.tabelas.push(Tabela {
        titulo: fx(
            "analise-johnson-valores_transformados",
            &[("familia", vx(&familia))],
        ),
        cabecalho: vec![nome.clone(), tx("analise-johnson-transformado").into()],
        linhas,
    });
    r.colunas.push(NovaColuna {
        nome: fx("analise-johnson-coluna", &[("nome", vx(&nome))]),
        valores: nums
            .iter()
            .map(|v| v.filter(|x| x.is_finite()).and_then(|x| f.transform(x)))
            .collect(),
    });
    for (titulo, v) in [
        (fx("analise-johnson-antes_de", &[("nome", vx(&nome))]), &xs),
        (fx("analise-johnson-depois_de", &[("nome", vx(&nome))]), &ys),
    ] {
        if let Some(g) = prob_normal(&titulo, v) {
            r.graficos.push(g);
        }
    }
    Ok(r)
}
