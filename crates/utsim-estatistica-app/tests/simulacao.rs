//! E2 sem janela: replicações e experimento do UTSim como planilha "Simulado", comparar
//! cenários, precisão, TOST, e a proposta gravada no modelo com a trava e o desfazer.

use std::path::{Path, PathBuf};

use eframe::egui;
use utsim_estatistica_app::analise::{self, Pedido, Proposta, Tipo, Valor};
use utsim_estatistica_app::app::{App, Dialogo, Tela};
use utsim_estatistica_app::importar::{de_linhas, sha256};
use utsim_estatistica_app::modelo::ModeloAberto;
use utsim_estatistica_app::planilha::{Origem, Tipo as TipoColuna};
use utsim_estatistica_app::simulacao::{self, COL_CENARIO, COL_REPLICACAO};
use utsim_pasta::trava;

const MODELO: &str = r#"// Fila M/M/1 curta, para os testes.
Model(
    name: "fila curta",
    run: (stop_time: 400.0, warmup: 20.0, seed: 7, replications: 4),
    objects: [
        (name: "chegada", kind: Source(interarrival: Exp(mean: 1.0)), position: (0.0, 0.0, 0.0)),
        (name: "fila",    kind: Queue(),                                position: (3.0, 0.0, 0.0)),
        (name: "maquina", kind: Processor(process: Exp(mean: 0.8)),     position: (6.0, 0.0, 0.0)),
        (name: "saida",   kind: Sink,                                   position: (9.0, 0.0, 0.0)),
    ],
    connections: [("chegada", "fila"), ("fila", "maquina"), ("maquina", "saida")],
)
"#;

const EXPERIMENTO: &str = r#"Experiment(
    name: "Capacidade",
    model: "fila.ron",
    replications: 6,
    scenarios: [
        (name: "base"),
        (name: "rapida", set: { "maquina.process": "Exp(mean: 0.5)" }),
        (name: "duas", set: { "maquina.capacity": "2" }),
    ],
    measures: ["fila.content.mean", "saida.time_in_system.mean"],
)
"#;

fn unidade(dir: &Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    app.abrir_apps = false;
    assert!(app.sessao.criar(&dir.join("unidade"), "Laboratório", "Ana"));
    app
}

fn arquivos(dir: &Path) -> (PathBuf, PathBuf) {
    let m = dir.join("fila.ron");
    let e = dir.join("experimento.ron");
    std::fs::write(&m, MODELO).unwrap();
    std::fs::write(&e, EXPERIMENTO).unwrap();
    (m, e)
}

fn col(n: &str) -> Valor {
    Valor::Coluna(Some(n.into()))
}

#[test]
fn replicacoes_viram_planilha_simulada_e_precisao_propoe_replicacoes() {
    let dir = tempfile::tempdir().unwrap();
    let (m, _) = arquivos(dir.path());
    let mut app = unidade(dir.path());
    assert!(
        app.abrir_simulacao(&m, Some(6), simulacao::Leitura::Indicadores),
        "{}",
        app.sessao.mensagem
    );
    let p = app.planilha.clone();
    assert_eq!(app.tela, Tela::Planilha);
    assert!(!app.alterada, "a planilha simulada é gravada na unidade");
    let Origem::Simulado {
        modelo,
        detalhe,
        hash,
    } = &p.origem
    else {
        panic!("origem {:?}", p.origem);
    };
    assert_eq!(PathBuf::from(modelo), m);
    assert_eq!(hash, &sha256(MODELO.as_bytes()));
    assert!(detalhe.contains("6 replicações") && detalhe.contains("semente 7"));
    assert!(p.origem.texto().contains("SHA-256 do modelo"));
    let r = p.indice(COL_REPLICACAO).unwrap();
    let reps: Vec<f64> = p.valores(r);
    assert_eq!(reps, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    let f = p.indice("fila.content.mean").expect("indicador da fila");
    assert_eq!(p.colunas[f].tipo, TipoColuna::Numero);
    assert_eq!(p.valores(f).len(), 6);
    // O mesmo modelo, rodado de novo, dá os mesmos números (sementes fixas).
    let q = simulacao::replicacoes(&m, Some(6)).unwrap();
    assert_eq!(
        q.valores(q.indice("fila.content.mean").unwrap()),
        p.valores(f)
    );

    // Precisão: a coluna das replicações não entra como indicador.
    let mut ped = Pedido::novo(Tipo::Precisao, &p);
    assert_ne!(ped.colunas_usadas()[0], COL_REPLICACAO);
    ped.valores[0] = Valor::Colunas(vec!["fila.content.mean".into()]);
    ped.valores[2] = Valor::Numero(2.0); // 2% da média
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);
    let res = app.atual.as_ref().unwrap().resultado.clone();
    let n = res.valor("replicações necessárias").unwrap();
    let s = utsim_stats::summary(&p.valores(f), 0.95);
    assert_eq!(
        Some(n as usize),
        utsim_stats::precision::replications_needed(s.std_dev, 0.02 * s.mean.abs(), 0.95)
    );
    assert_eq!(res.proposta, Some(Proposta::Replicacoes(n as u32)));
    assert!(!res.graficos.is_empty());
}

#[test]
fn experimento_vira_planilha_longa_e_compara_cenarios_pareados() {
    let dir = tempfile::tempdir().unwrap();
    let (m, e) = arquivos(dir.path());
    assert_eq!(
        simulacao::tipo_arquivo(&e).unwrap(),
        simulacao::TipoArquivo::Experimento
    );
    let mut app = unidade(dir.path());
    assert!(
        app.abrir_simulacao(&e, None, simulacao::Leitura::Indicadores),
        "{}",
        app.sessao.mensagem
    );
    let p = app.planilha.clone();
    assert_eq!(
        p.nomes()[..4],
        [
            COL_CENARIO.to_string(),
            "maquina.process".into(),
            "maquina.capacity".into(),
            COL_REPLICACAO.into()
        ]
    );
    assert_eq!(p.linhas(), 3 * 6 + 5, "18 linhas e 5 vazias para digitar");
    assert_eq!(p.celula(0, 1), simulacao::BASE);
    assert_eq!(p.celula(6, 1), "Exp(mean: 0.5)");
    let Origem::Simulado { modelo, hash, .. } = &p.origem else {
        panic!()
    };
    assert_eq!(PathBuf::from(modelo), m);
    assert_eq!(hash, &sha256(MODELO.as_bytes()));

    let mut ped = Pedido::novo(Tipo::Cenarios, &p);
    assert_eq!(ped.valores[1], col(COL_CENARIO));
    assert_eq!(ped.valores[2], col(COL_REPLICACAO));
    ped.valores[0] = col("saida.time_in_system.mean");
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);
    let r = app.atual.as_ref().unwrap().resultado.clone();
    assert_eq!(r.valor("cenários"), Some(3.0));
    assert_eq!(r.valor("replicações pareadas"), Some(6.0));
    assert_eq!(
        r.tabelas.len(),
        3,
        "resumo, diferença para a base e Bonferroni"
    );
    assert_eq!(r.tabelas[1].linhas.len(), 2);
    assert_eq!(r.tabelas[2].linhas.len(), 3);
    // Uma máquina mais rápida reduz o tempo no sistema de forma clara, mesmo em 6 replicações.
    assert!(r.conclusao.contains("rapida"), "{}", r.conclusao);
    // A diferença pareada é a mesma de utsim-model (números aleatórios comuns).
    let res = utsim_model::experiment::Experiment::load(&e)
        .unwrap()
        .run()
        .unwrap();
    let d = res
        .difference_to_first(1, "saida.time_in_system.mean")
        .unwrap();
    let mostrado = &r.tabelas[1].linhas[0][1];
    assert_eq!(mostrado, &utsim_estatistica_app::planilha::fmt(d.mean));

    // TOST sobre duas colunas da planilha simulada: cada cenário contra si mesmo é equivalente.
    let mut tost = Pedido::novo(Tipo::Equivalencia, &p);
    tost.valores[0] = col("saida.time_in_system.mean");
    tost.valores[1] = col("saida.time_in_system.mean");
    tost.valores[2] = Valor::Opcao(1);
    let r = analise::executar(&tost, &p);
    assert!(r.is_err(), "diferenças todas zero não têm variação");
    tost.valores[1] = col("fila.content.mean");
    tost.valores[2] = Valor::Opcao(0);
    tost.valores[3] = Valor::Numero(-1000.0);
    tost.valores[4] = Valor::Numero(1000.0);
    let r = analise::executar(&tost, &p).unwrap();
    assert!(r.conclusao.starts_with("equivalentes"), "{}", r.conclusao);
}

/// Valores de uma exponencial de média 0,8 (quantis, sem sorteio).
fn exponencial(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            let u = (i as f64 + 0.5) / n as f64;
            format!("{}", -0.8 * (1.0 - u).ln()).replace('.', ",")
        })
        .collect()
}

#[test]
fn ajuste_gravado_no_no_com_trava_desfazer_e_replicacoes() {
    let dir = tempfile::tempdir().unwrap();
    let (m, _) = arquivos(dir.path());
    let mut app = unidade(dir.path());
    let linhas = exponencial(60).into_iter().map(|v| vec![v]).collect();
    app.planilha = de_linhas("tempos", Some(vec!["tempo".into()]), linhas);
    app.alterada = true;

    let ped = Pedido::novo(Tipo::AjusteDistribuicao, &app.planilha);
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);
    let r = app.atual.as_ref().unwrap().resultado.clone();
    let Some(Proposta::Dist { familia, ron }) = r.proposta.clone() else {
        panic!("sem proposta: {r:?}");
    };
    assert!(!familia.is_empty() && !ron.is_empty());
    assert!(r.tabelas[0].linhas.len() > 3, "as famílias candidatas");
    let analise::Grafico::Histograma { esperadas, .. } = &r.graficos[0] else {
        panic!()
    };
    assert!(!esperadas.is_empty(), "curva esperada do ajuste");
    let esperado: utsim_core::Dist = ron::from_str(&ron).unwrap();

    // Sem modelo aberto, aplicar falha e não muda nada.
    assert!(!app.aplicar_proposta(Some("maquina.process")));

    // Abrir toma a trava; outra pessoa só lê.
    assert!(app.abrir_modelo(&m), "{}", app.sessao.mensagem);
    assert!(trava::caminho(&m).exists());
    {
        let mut outro = ModeloAberto::abrir(&m, "Bruno").unwrap();
        assert!(!outro.pode_editar());
        let aviso = outro.aviso_trava().unwrap();
        assert!(
            aviso.contains("Ana") && aviso.contains("estatistica"),
            "{aviso}"
        );
        assert!(outro.aplicar_dist("maquina.process", &ron).is_err());
        assert!(outro.gravar().is_err());
    }
    assert!(
        trava::caminho(&m).exists(),
        "quem só lê não solta a trava alheia"
    );

    let antes = app
        .modelo
        .as_ref()
        .unwrap()
        .dist_atual("maquina.process")
        .unwrap();
    assert!(antes.starts_with("Exp"));
    assert!(
        app.modelo
            .as_ref()
            .unwrap()
            .campos()
            .contains(&"maquina.process".to_string())
    );
    assert!(
        app.aplicar_proposta(Some("maquina.process")),
        "{}",
        app.sessao.mensagem
    );
    assert_eq!(app.tela, Tela::Modelo);
    let mo = app.modelo.as_ref().unwrap();
    assert!(mo.pendente());
    let agora: utsim_core::Dist =
        ron::from_str(&mo.dist_atual("maquina.process").unwrap()).unwrap();
    assert_eq!(agora, esperado);
    assert_eq!(
        std::fs::read_to_string(&m).unwrap(),
        MODELO,
        "nada no disco antes de gravar"
    );

    // Desfazer volta a distribuição de antes.
    assert!(app.desfazer_modelo());
    assert_eq!(
        app.modelo
            .as_ref()
            .unwrap()
            .dist_atual("maquina.process")
            .unwrap(),
        antes
    );
    assert!(!app.modelo.as_ref().unwrap().pendente());
    assert!(!app.desfazer_modelo());

    // Aplicar de novo, mais as replicações, e gravar.
    assert!(app.aplicar_proposta(Some("maquina.process")));
    assert!(app.modelo.as_mut().unwrap().aplicar_replicacoes(25).is_ok());
    assert_eq!(app.modelo.as_ref().unwrap().passos.len(), 2);
    assert!(app.gravar_modelo(), "{}", app.sessao.mensagem);
    assert!(!app.modelo.as_ref().unwrap().pendente());
    let lido = utsim_model::Model::load(&m).unwrap();
    assert_eq!(lido.run.replications, 25);
    assert_eq!(
        utsim_model::dados::get_dist(&lido, "maquina.process").unwrap(),
        Some(esperado)
    );
    // O modelo gravado ainda roda.
    assert!(simulacao::replicacoes(&m, Some(2)).is_ok());

    app.fechar_modelo();
    assert!(app.modelo.is_none());
    assert!(!trava::caminho(&m).exists(), "fechar solta a trava");
    // Agora outra pessoa pode editar.
    let outro = ModeloAberto::abrir(&m, "Bruno").unwrap();
    assert!(outro.pode_editar());
}

#[test]
fn telas_e_dialogos_da_simulacao_sem_janela() {
    let dir = tempfile::tempdir().unwrap();
    let (m, e) = arquivos(dir.path());
    let ctx = egui::Context::default();
    let mut app = unidade(dir.path());
    let quadros = |app: &mut App, n: usize| {
        for _ in 0..n {
            let mut s = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
            s.textures_delta.clear();
        }
    };
    app.tela = Tela::Modelo;
    quadros(&mut app, 2);
    // A simulação em segundo plano chega pela tela.
    app.simular_em_fundo(e.clone(), None, simulacao::Leitura::Indicadores);
    for _ in 0..600 {
        quadros(&mut app, 1);
        if app.simulando.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(app.simulando.is_none(), "a simulação não terminou");
    assert!(
        app.planilha.indice(COL_CENARIO).is_some(),
        "{}",
        app.sessao.mensagem
    );
    assert!(app.abrir_modelo(&m));
    let ped = Pedido::novo(Tipo::Precisao, &app.planilha);
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);
    quadros(&mut app, 3);
    for d in [
        Dialogo::Simulacao {
            caminho: m.display().to_string(),
            replicacoes: "3".into(),
            medicoes: true,
        },
        Dialogo::Simulacao {
            caminho: e.display().to_string(),
            replicacoes: String::new(),
            medicoes: false,
        },
        Dialogo::AbrirModelo {
            caminho: m.display().to_string(),
        },
        Dialogo::AplicarDist { campo: 0 },
        Dialogo::Analise(Pedido::novo(Tipo::Cenarios, &app.planilha)),
        Dialogo::Analise(Pedido::novo(Tipo::Equivalencia, &app.planilha)),
        Dialogo::Analise(Pedido::novo(Tipo::AjusteDistribuicao, &app.planilha)),
    ] {
        app.dialogo = Some(d.clone());
        quadros(&mut app, 2);
        assert!(app.dialogo.is_some(), "o diálogo {d:?} fechou sozinho");
    }
    app.dialogo = None;
    assert!(app.aplicar_proposta(None));
    quadros(&mut app, 2);
    assert_eq!(app.tela, Tela::Modelo);
    app.fechar_modelo();
    quadros(&mut app, 2);
}

#[test]
fn medicoes_de_qualidade_e_exportacao_xlsx() {
    let dir = tempfile::tempdir().unwrap();
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/inspecao_e_retrabalho.ron");
    let m = dir.path().join("inspecao.ron");
    std::fs::copy(&ex, &m).unwrap();
    let mut app = unidade(dir.path());
    assert!(
        app.abrir_simulacao(&m, Some(2), simulacao::Leitura::Medicoes),
        "{}",
        app.sessao.mensagem
    );
    let p = app.planilha.clone();
    assert_eq!(
        p.nomes(),
        [
            "replicacao",
            "item",
            "objeto",
            "caracteristica",
            "instante",
            "valor"
        ]
        .map(String::from)
        .to_vec()
    );
    let v = p.valores(p.indice("valor").unwrap());
    assert!(v.len() > 50, "{} medições", v.len());
    let media = v.iter().sum::<f64>() / v.len() as f64;
    assert!((media - 25.0).abs() < 0.05, "diâmetro médio {media}");
    assert!(matches!(p.origem, Origem::Simulado { .. }));
    // Um modelo sem características diz por quê.
    let (fila, _) = arquivos(dir.path());
    assert!(
        simulacao::medicoes(&fila, Some(1))
            .unwrap_err()
            .contains("quality")
    );

    let c = app.exportar_xlsx().expect("exportado");
    assert!(c.starts_with(dir.path().join("unidade")));
    let lida = utsim_estatistica_app::importar::arquivo(&c, Some("Dados")).unwrap();
    assert_eq!(lida.nomes(), p.nomes());
    assert_eq!(lida.valores(lida.indice("valor").unwrap()), v);
}
