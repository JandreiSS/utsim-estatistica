//! Regressão logística binária (E4), sem janela.

use utsim_estatistica_app::analise::{self, Pedido, Tipo, Valor};
use utsim_estatistica_app::planilha::{Coluna, Planilha, Tipo as TipoColuna};
use utsim_estatistica_app::texto::tx;

const TEMPERATURAS: [i32; 23] = [
    53, 57, 58, 63, 66, 67, 67, 67, 68, 69, 70, 70, 70, 70, 72, 73, 75, 75, 76, 76, 78, 79, 81,
];
const DANO: [i32; 23] = [
    1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0,
];

fn planilha(colunas: Vec<Coluna>) -> Planilha {
    let mut p = Planilha::nova("l", 0);
    p.colunas = colunas;
    p.igualar();
    p
}

fn texto(nome: &str, v: impl IntoIterator<Item = String>) -> Coluna {
    Coluna::nova(nome, TipoColuna::Texto, v.into_iter().collect())
}

fn numero(nome: &str, v: impl IntoIterator<Item = String>) -> Coluna {
    Coluna::nova(nome, TipoColuna::Numero, v.into_iter().collect())
}

fn pedido(p: &Planilha, y: &str, xs: &[&str]) -> Pedido {
    let mut ped = Pedido::novo(Tipo::Logistica, p);
    ped.valores = vec![
        Valor::Coluna(Some(y.into())),
        Valor::Colunas(xs.iter().map(|s| s.to_string()).collect()),
        Valor::Numero(0.5),
    ];
    ped
}

#[test]
fn resposta_de_texto_da_o_ajuste_publicado() {
    // "sim" vem depois de "não": é o evento.
    let p = planilha(vec![
        numero("temperatura", TEMPERATURAS.iter().map(|t| t.to_string())),
        texto(
            "dano",
            DANO.iter()
                .map(|&d| if d == 1 { "sim" } else { "não" }.to_string()),
        ),
    ]);
    let r = analise::executar(&pedido(&p, "dano", &["temperatura"]), &p).unwrap();
    assert_eq!(r.valor("n"), Some(23.0));
    assert_eq!(r.valor(tx("analise-logistica-eventos")), Some(7.0));
    let dev = r.valor(tx("analise-logistica-deviance")).unwrap();
    assert!((dev - 20.315193).abs() < 1e-5, "{dev}");
    assert!(r.valor(tx("analise-logistica-p_do_modelo")).unwrap() < 0.01);
    let coef = &r.tabelas[0];
    assert_eq!(coef.linhas.len(), 2);
    assert_eq!(coef.linhas[1][0], "temperatura");
    // Classificação: 2×2, e o total bate com n.
    let c = &r.tabelas[1];
    let total: usize = c
        .linhas
        .iter()
        .flat_map(|l| l[1..].iter().map(|v| v.parse::<usize>().unwrap()))
        .sum();
    assert_eq!(total, 23);
    assert!(r.conclusao.contains("sim"), "{}", r.conclusao);
    assert_eq!(r.graficos.len(), 1);
    // As probabilidades ajustadas podem ir para a planilha: frias, dano provável.
    let prob = &r.colunas[0].valores;
    assert_eq!(prob.len(), 23);
    assert!(
        prob[0].unwrap() > 0.8 && prob[22].unwrap() < 0.1,
        "{prob:?}"
    );
    // Só 7 eventos para 1 termo: abaixo de 10 por termo, avisa.
    assert_eq!(r.avisos.len(), 1, "{:?}", r.avisos);
}

#[test]
fn preditor_de_texto_vira_indicador() {
    // Turno B com mais defeitos, independente da temperatura.
    let n = 60;
    let turno: Vec<String> = (0..n)
        .map(|i| if i % 2 == 0 { "A" } else { "B" }.into())
        .collect();
    let temp: Vec<String> = (0..n).map(|i| (60 + (i * 7) % 25).to_string()).collect();
    let defeito: Vec<String> = (0..n)
        .map(|i| {
            let b = i % 2 == 1;
            let d = if b { i % 5 != 0 } else { i % 4 == 0 };
            if d { "1" } else { "0" }.into()
        })
        .collect();
    let mut turno = turno;
    // Uma linha sem turno fica fora, e a coluna gravável tem um vazio nela.
    turno[3] = String::new();
    let p = planilha(vec![
        texto("turno", turno),
        numero("temperatura", temp),
        numero("defeito", defeito),
    ]);
    let r = analise::executar(&pedido(&p, "defeito", &["turno", "temperatura"]), &p).unwrap();
    assert_eq!(r.valor("n"), Some(59.0));
    assert_eq!(r.colunas[0].valores.len(), 60);
    assert!(r.colunas[0].valores[3].is_none());
    let nomes: Vec<&str> = r.tabelas[0].linhas.iter().map(|l| l[0].as_str()).collect();
    assert_eq!(nomes[1..], ["turno: B", "temperatura"]);
    // B com 80% de defeito contra 50% em A: razão de chances perto de 4.
    let or: f64 = r.tabelas[0].linhas[1][5].replace(',', ".").parse().unwrap();
    assert!(or > 2.5, "{or}");
    assert!(
        r.avisos
            .iter()
            .any(|a| a.contains("turno") && a.contains('A')),
        "{:?}",
        r.avisos
    );
}

#[test]
fn respostas_que_nao_servem_sao_recusadas() {
    let x: Vec<String> = (0..20).map(|i| i.to_string()).collect();
    // Três valores na resposta.
    let p = planilha(vec![
        numero("x", x.clone()),
        numero("y", (0..20).map(|i| (i % 3).to_string())),
    ]);
    assert!(analise::executar(&pedido(&p, "y", &["x"]), &p).is_err());
    // Separação completa.
    let p = planilha(vec![
        numero("x", x),
        numero("y", (0..20).map(|i| u8::from(i >= 10).to_string())),
    ]);
    let e = analise::executar(&pedido(&p, "y", &["x"]), &p).unwrap_err();
    assert_eq!(e, tx("analise-logistica-separacao"));
}
