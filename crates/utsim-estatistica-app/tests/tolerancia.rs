//! Intervalo de tolerância (E4): normal com o fator exato e não paramétrico, sem janela.

use utsim_estatistica_app::analise::{self, Pedido, Tipo, Valor};
use utsim_estatistica_app::planilha::{Coluna, Planilha, Tipo as TipoColuna};
use utsim_estatistica_app::texto::tx;

fn planilha(xs: &[f64]) -> Planilha {
    let mut p = Planilha::nova("t", 0);
    p.colunas = vec![Coluna::nova(
        "diametro",
        TipoColuna::Numero,
        xs.iter().map(|x| x.to_string()).collect(),
    )];
    p
}

fn pedido(p: &Planilha, metodo: usize, lados: usize, cob: f64, conf: f64) -> Pedido {
    let mut ped = Pedido::novo(Tipo::Tolerancia, p);
    ped.valores = vec![
        Valor::Coluna(Some("diametro".into())),
        Valor::Opcao(metodo),
        Valor::Opcao(lados),
        Valor::Numero(cob),
        Valor::Numero(conf),
    ];
    ped
}

#[test]
fn intervalo_normal_usa_o_fator_exato() {
    let xs = [9.8, 10.2, 10.1, 9.9, 10.0, 10.3, 9.7, 10.0, 10.1, 9.9];
    let p = planilha(&xs);
    // 90% da população com 95% de confiança, dois lados: k = 2,8563 para n = 10.
    let r = analise::executar(&pedido(&p, 0, 0, 0.90, 95.0), &p).unwrap();
    let k = r.valor(tx("analise-tolerancia-fator_k")).unwrap();
    assert!((k - 2.8563).abs() < 5e-4, "{k}");
    let sd = r.valor("desvio-padrão").unwrap();
    let lo = r.valor(tx("analise-tolerancia-limite_inferior")).unwrap();
    let hi = r.valor(tx("analise-tolerancia-limite_superior")).unwrap();
    assert!((lo - (10.0 - k * sd)).abs() < 1e-9 && (hi - (10.0 + k * sd)).abs() < 1e-9);
    assert!(r.avisos.is_empty(), "{:?}", r.avisos);
    assert!(!r.conclusao.is_empty() && !r.graficos.is_empty());
    // Só o superior: sem limite inferior, e o superior mais perto da média.
    let s = analise::executar(&pedido(&p, 0, 2, 0.90, 0.95), &p).unwrap();
    assert!(s.valor(tx("analise-tolerancia-limite_inferior")).is_none());
    assert!(s.valor(tx("analise-tolerancia-limite_superior")).unwrap() < hi);
    // Níveis fora de (0, 1) não rodam.
    assert!(analise::executar(&pedido(&p, 0, 0, 0.0, 0.95), &p).is_err());
}

#[test]
fn intervalo_nao_parametrico_avisa_quando_faltam_valores() {
    let xs: Vec<f64> = (1..=46).map(f64::from).collect();
    let p = planilha(&xs);
    let r = analise::executar(&pedido(&p, 1, 0, 0.90, 0.95), &p).unwrap();
    assert_eq!(r.valor(tx("analise-tolerancia-limite_inferior")), Some(1.0));
    assert_eq!(
        r.valor(tx("analise-tolerancia-limite_superior")),
        Some(46.0)
    );
    assert!(r.avisos.is_empty());
    let p = planilha(&xs[..30]);
    let r = analise::executar(&pedido(&p, 1, 0, 0.90, 0.95), &p).unwrap();
    assert_eq!(r.avisos.len(), 1, "{:?}", r.avisos);
    assert!(r.avisos[0].contains("46"), "{}", r.avisos[0]);
}

#[test]
fn dados_que_nao_sao_normais_ganham_aviso() {
    // Exponenciais: muito assimétricos.
    let xs: Vec<f64> = (1..=40)
        .map(|i| -(1.0 - (i as f64 - 0.5) / 40.0).ln())
        .collect();
    let p = planilha(&xs);
    let r = analise::executar(&pedido(&p, 0, 0, 0.95, 0.95), &p).unwrap();
    assert_eq!(r.avisos.len(), 1, "{:?}", r.avisos);
}
