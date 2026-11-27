//! O pedido `analisar` / `teste_t_pareado` do UTSim Ambiental (`--utsim-pedido`), sem janela:
//! o CSV pareado vira planilha, o teste aparece na tela e no histórico, e a resposta sai na
//! hora com `{ metrica, diferenca, de, ate, p_valor, n }` (contrato
//! `docs/troca_ambiental.md` do Ambiental). Outra ferramenta, coluna que falta ou arquivo
//! mudado depois do pedido recebem resposta de erro.

use std::path::{Path, PathBuf};

use utsim_estatistica_app::app::{App, Tela};
use utsim_stats::hypothesis::{Alternative, t_paired};
use utsim_troca::{Arquivo, Estado, Pedido, Resposta, acao};

const BASE: [f64; 10] = [
    120.4, 118.9, 121.7, 119.6, 122.3, 120.1, 119.2, 121.0, 120.8, 118.5,
];
const REDUCAO: [f64; 10] = [11.8, 12.9, 10.7, 12.2, 13.4, 11.1, 12.6, 11.9, 12.4, 13.0];

/// O CSV como o Ambiental grava: `;`, ponto decimal, uma linha por replicação.
fn csv(base: &[f64], cen: &[f64]) -> String {
    let mut s = String::from("replicacao;base;cenario;diferenca\n");
    for (r, (a, b)) in base.iter().zip(cen).enumerate() {
        s.push_str(&format!("{};{a};{b};{}\n", r + 1, b - a));
    }
    s
}

/// Grava o CSV e o pedido na pasta `troca/`, como `utsim_ambiental_core::troca::pedido_analise`.
fn pedido(dir: &Path, ferramenta: &str, colunas: &[&str]) -> (Pedido, PathBuf, PathBuf) {
    let troca = dir.join("troca");
    std::fs::create_dir_all(&troca).unwrap();
    let cen: Vec<f64> = BASE.iter().zip(REDUCAO).map(|(b, r)| b - r).collect();
    let arquivo = troca.join("Cenario_1_ambiental_co2e_kg.csv");
    std::fs::write(&arquivo, csv(&BASE, &cen)).unwrap();
    let mut p = Pedido::novo("ambiental 0.3.0", acao::ANALISAR);
    p.ferramenta = Some(ferramenta.into());
    p.entrada.arquivos = vec![Arquivo::de(arquivo.clone()).unwrap()];
    p.entrada.colunas = colunas.iter().map(|c| c.to_string()).collect();
    p.contexto.modelo = Some(dir.join("linha.ron"));
    p.somente_leitura = true;
    let caminho = p.gravar(&troca).unwrap();
    (p, caminho, arquivo)
}

fn app(dir: &Path) -> App {
    let mut a = App::new(Some(dir.join("cfg.json")));
    a.abrir_apps = false;
    a
}

#[test]
fn teste_t_pareado_responde_no_formato_combinado() {
    let dir = tempfile::tempdir().unwrap();
    let (p, caminho, _) = pedido(dir.path(), "teste_t_pareado", &["cenario", "base"]);
    let mut a = app(dir.path());
    assert!(a.atender_pedido(&caminho), "{}", a.sessao.mensagem);

    let r = Resposta::ler(&p).unwrap().expect("respondido na hora");
    assert_eq!(r.estado, Estado::Concluido, "{:?}", r.mensagem);
    assert_eq!(r.origem.app, "estatistica");
    let res = r.resultado.unwrap();
    assert_eq!(res.ferramenta, "teste_t_pareado");
    let d = &res.dados;
    assert_eq!(d["metrica"], "ambiental.co2e_kg");
    assert_eq!(d["n"], 10);

    // As mesmas contas de H₁: cenário − base < 0, e o intervalo bilateral de 95 %.
    let cen: Vec<f64> = BASE.iter().zip(REDUCAO).map(|(b, r)| b - r).collect();
    let um = t_paired(&cen, &BASE, 0.0, 0.95, Alternative::Less).unwrap();
    let dois = t_paired(&cen, &BASE, 0.0, 0.95, Alternative::TwoSided).unwrap();
    let f = |k: &str| d[k].as_f64().unwrap();
    let media = -REDUCAO.iter().sum::<f64>() / 10.0;
    assert!((f("diferenca") - media).abs() < 1e-9, "{d}");
    assert!((f("p_valor") - um.p_value).abs() < 1e-12);
    assert!(f("p_valor") < 1e-6, "a redução é clara");
    assert!((f("de") - dois.ci.low).abs() < 1e-9 && (f("ate") - dois.ci.high).abs() < 1e-9);
    assert!(f("de") < f("diferenca") && f("diferenca") < f("ate") && f("ate") < 0.0);

    // O teste fica na tela e no histórico, com os dados numa planilha.
    assert_eq!(a.tela, Tela::Resultado);
    assert_eq!(a.historico().len(), 1);
    assert_eq!(a.planilha.indice("cenario"), Some(2));
    // Responder de novo (ao fechar) não grava outra vez.
    assert!(a.responder_pedido().is_none());
}

#[test]
fn pedidos_que_nao_servem_recebem_erro() {
    // Outra ferramenta.
    let dir = tempfile::tempdir().unwrap();
    let (p, caminho, _) = pedido(dir.path(), "anova", &["cenario", "base"]);
    let mut a = app(dir.path());
    assert!(!a.atender_pedido(&caminho));
    let r = Resposta::ler(&p).unwrap().unwrap();
    assert_eq!(r.estado, Estado::Erro);
    assert!(r.mensagem.unwrap().contains("anova"));

    // Uma coluna que não está no CSV.
    let dir = tempfile::tempdir().unwrap();
    let (p, caminho, _) = pedido(dir.path(), "teste_t_pareado", &["cenario", "outra"]);
    assert!(!app(dir.path()).atender_pedido(&caminho));
    let r = Resposta::ler(&p).unwrap().unwrap();
    assert_eq!(r.estado, Estado::Erro);
    assert!(r.mensagem.unwrap().contains("outra"));

    // O CSV mudou depois do pedido: o hash não confere.
    let dir = tempfile::tempdir().unwrap();
    let (p, caminho, arquivo) = pedido(dir.path(), "teste_t_pareado", &["cenario", "base"]);
    std::fs::write(&arquivo, csv(&BASE, &BASE)).unwrap();
    assert!(!app(dir.path()).atender_pedido(&caminho));
    assert_eq!(Resposta::ler(&p).unwrap().unwrap().estado, Estado::Erro);
}
