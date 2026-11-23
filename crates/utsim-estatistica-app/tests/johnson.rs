//! Transformação de Johnson (E4), sem janela.

use utsim_estatistica_app::analise::{self, Pedido, Tipo, Valor};
use utsim_estatistica_app::planilha::{Coluna, Planilha, Tipo as TipoColuna};
use utsim_estatistica_app::texto::tx;

fn planilha(xs: &[f64]) -> Planilha {
    let mut p = Planilha::nova("j", 0);
    p.colunas = vec![Coluna::nova(
        "tempo",
        TipoColuna::Numero,
        xs.iter().map(|x| x.to_string()).collect(),
    )];
    p
}

fn pedido(p: &Planilha) -> Pedido {
    let mut ped = Pedido::novo(Tipo::Johnson, p);
    ped.valores = vec![Valor::Coluna(Some("tempo".into()))];
    ped
}

#[test]
fn dados_assimetricos_ficam_normais() {
    // Tempos exponenciais (os quantis teóricos de 80 valores): bem assimétricos.
    let n = 80;
    let xs: Vec<f64> = (1..=n)
        .map(|i| -(1.0 - (i as f64 - 0.5) / n as f64).ln())
        .collect();
    let p = planilha(&xs);
    let r = analise::executar(&pedido(&p), &p).unwrap();
    let antes = r.valor(tx("analise-johnson-p_antes")).unwrap();
    let depois = r.valor(tx("analise-johnson-p_depois")).unwrap();
    assert!(antes < 0.01, "{antes}");
    assert!(depois > 0.10, "{depois}");
    assert!(r.avisos.is_empty(), "{:?}", r.avisos);
    assert!(r.valor("γ").is_some() && r.valor("η").is_some() && r.valor("ε").is_some());
    assert_eq!(r.tabelas[0].linhas.len(), n);
    assert_eq!(r.graficos.len(), 2);
    // Os valores transformados podem ir para a planilha, um por linha.
    assert_eq!(r.colunas.len(), 1);
    assert_eq!(r.colunas[0].valores.len(), n);
    assert!(r.colunas[0].valores.iter().all(Option::is_some));
    assert!(r.colunas[0].nome.contains("tempo"));
    assert!(!r.conclusao.is_empty());
}

#[test]
fn poucos_valores_nao_rodam() {
    let p = planilha(&[1.0, 2.0, 3.0, 5.0, 8.0]);
    assert!(analise::executar(&pedido(&p), &p).is_err());
}
