//! O pedido `planejar_experimento` de outro app (`--utsim-pedido`), sem janela: o plano
//! sai do orçamento, os fatores vêm ligados ao modelo, a rodada e o melhor ponto aplicado
//! e gravado vão na resposta; um pedido que não dá para atender é respondido com erro na
//! hora.

use utsim_estatistica_app::Dialogo;
use utsim_estatistica_app::analise::{self, Pedido as Analise, Proposta, Tipo, Valor};
use utsim_estatistica_app::app::App;
use utsim_estatistica_app::atender::plano_para;
use utsim_estatistica_app::doe::colunas_de_fator;
use utsim_troca::{Estado, Fator, Pedido, Resposta, acao};

const MODELO: &str = r#"// Fila M/M/c curta, para os testes.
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

fn fatores() -> Vec<Fator> {
    vec![
        Fator {
            nome: "Tempo".into(),
            campo: "maquina.process".into(),
            valor: "Exp(mean: {x})".into(),
            baixo: 0.5,
            alto: 0.9,
            ..Fator::default()
        },
        Fator {
            nome: "Servidores".into(),
            campo: "maquina.capacity".into(),
            baixo: 1.0,
            alto: 3.0,
            inteiro: true,
            ..Fator::default()
        },
    ]
}

#[test]
fn plano_pelo_orcamento() {
    // Dois fatores sem orçamento: o composto central de face centrada, seis centros.
    let c = plano_para(2, None, 1).unwrap();
    assert_eq!((c.plano, c.alfa, c.centros), (1, 1, 6));
    // Três fatores em 15 corridas: o composto ainda cabe, com um centro (8 + 6 + 1); em 14,
    // nem ele nem o Box-Behnken (12 + 3) cabem, e sobra a triagem.
    let c = plano_para(3, Some(15), 1).unwrap();
    assert_eq!((c.plano, c.centros), (1, 1));
    assert_eq!(plano_para(3, Some(14), 1).unwrap().plano, 0);
    assert!(c.gerar().unwrap().points.len() <= 15);
    // Seis fatores sem orçamento: a triagem.
    let c = plano_para(6, None, 1).unwrap();
    assert_eq!(c.plano, 0);
    // Pouco orçamento ou um fator só: erro.
    assert!(plano_para(3, Some(4), 1).is_err());
    assert!(plano_para(1, None, 1).is_err());
    // Dois fatores em 10 corridas: ainda o composto, com dois centros.
    let c = plano_para(2, Some(10), 1).unwrap();
    assert_eq!((c.plano, c.centros), (1, 2));
    // Orçamento zero vale como nenhum; fatores demais para qualquer plano dão erro.
    assert_eq!(plano_para(2, Some(0), 1).unwrap().centros, 6);
    assert!(plano_para(40, None, 1).is_err());
}

#[test]
fn pedido_de_plano_vai_ao_modelo_e_volta_na_resposta() {
    let dir = tempfile::tempdir().unwrap();
    let m = dir.path().join("fila.ron");
    std::fs::write(&m, MODELO).unwrap();
    let unidade = dir.path().join("unidade");
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    assert!(app.sessao.criar(&unidade, "Lab", "Ana"));

    let mut ped = Pedido::planejar_experimento(
        "utsim 0.5.0",
        &m,
        fatores(),
        vec!["fila.content.mean".into(), "nao.existe".into()],
    );
    ped.entrada.corridas = Some(13);
    ped.entrada.replicacoes = Some(2);
    ped.contexto.unidade = Some(unidade.clone());
    let c = ped.gravar(&dir.path().join("pedidos")).unwrap();

    assert!(app.atender_pedido(&c), "{}", app.sessao.mensagem);
    // Composto de face centrada com 4 + 4 + 5 corridas, já gravado na unidade.
    assert_eq!(app.planilha.linhas(), 13);
    assert!(!app.planilha.id.is_empty());
    let fs = colunas_de_fator(&app.planilha).unwrap();
    assert_eq!(app.planilha.colunas[fs[0]].nome, "Tempo");
    assert_eq!(app.planilha.colunas[fs[1]].niveis_doe, Some((1.0, 3.0)));
    let Some(Dialogo::DoeRodar(r)) = app.dialogo.clone() else {
        panic!("sem o diálogo da rodada: {:?}", app.dialogo);
    };
    assert_eq!(r.replicacoes, 2);
    assert_eq!(r.campos[0].valor, "Exp(mean: {x})");
    assert!(r.campos[1].inteiro);
    app.dialogo = None;

    assert!(app.rodar_doe(&r));
    let rec = app.recebido.as_ref().unwrap();
    assert_eq!(rec.rodada.as_ref().map(|r| r.linhas), Some(26));
    // A resposta pedida que o modelo não tem vai para a barra.
    assert!(app.sessao.mensagem.contains("nao.existe"));

    let p = app.planilha.clone();
    let mut a = Analise::novo(Tipo::Desejabilidade, &p);
    a.valores = vec![
        Valor::Colunas(vec!["Tempo".into(), "Servidores".into()]),
        Valor::Colunas(vec!["fila.content.mean".into()]),
        Valor::Opcao(1),
        Valor::Numero(0.0),
        Valor::Numero(0.0),
        Valor::Numero(20.0),
        Valor::Opcao(0),
        Valor::Numero(0.0),
        Valor::Numero(0.0),
        Valor::Numero(0.0),
    ];
    let res = analise::executar(&a, &p).unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(res.proposta, Some(Proposta::Valores(_))));
    assert!(app.executar(&a));
    assert!(app.abrir_modelo(&m));
    assert!(app.aplicar_proposta(None));
    assert!(app.gravar_modelo());
    app.fechar_modelo();

    let caminho = app.responder_pedido().unwrap().unwrap();
    assert!(app.responder_pedido().is_none(), "responde uma vez só");
    let resp = Resposta::ler(&ped).unwrap().unwrap();
    assert_eq!(resp.estado, Estado::Concluido);
    assert_eq!(ped.resposta.as_deref(), Some(caminho.as_path()));
    let d = &resp.resultado.unwrap().dados;
    assert_eq!(d["plano"]["corridas"], 13);
    assert_eq!(d["plano"]["tipo"], "composto_central_face");
    assert_eq!(d["plano"]["fatores"][1]["campo"], "maquina.capacity");
    assert_eq!(d["rodada"]["linhas"], 26);
    assert_eq!(d["melhor_ponto"][1]["campo"], "maquina.capacity");
    assert_eq!(d["gravado_no_modelo"].as_array().map(Vec::len), Some(1));
}

#[test]
fn pedido_que_nao_da_para_atender_responde_erro_na_hora() {
    let dir = tempfile::tempdir().unwrap();
    let m = dir.path().join("fila.ron");
    std::fs::write(&m, MODELO).unwrap();
    let unidade = dir.path().join("unidade");
    assert!(App::new(None).sessao.criar(&unidade, "Lab", "Ana"));
    let casos: Vec<Pedido> = vec![
        // Outra ação.
        Pedido::novo("utsim", acao::ANALISAR),
        // Orçamento pequeno demais.
        {
            let mut p = Pedido::planejar_experimento("utsim", &m, fatores(), vec![]);
            p.entrada.corridas = Some(3);
            p
        },
        // Modelo que não existe.
        Pedido::planejar_experimento("utsim", dir.path().join("x.ron"), fatores(), vec![]),
        // Níveis trocados.
        {
            let mut f = fatores();
            f[0].baixo = 2.0;
            Pedido::planejar_experimento("utsim", &m, f, vec![])
        },
        // Inteiro sem centro inteiro (1 a 2).
        {
            let mut f = fatores();
            f[1].alto = 2.0;
            Pedido::planejar_experimento("utsim", &m, f, vec![])
        },
        // O mesmo campo em dois fatores.
        {
            let mut f = fatores();
            f[1].campo = "maquina.process".into();
            f[1].inteiro = false;
            Pedido::planejar_experimento("utsim", &m, f, vec![])
        },
        // Um nome de coluna do plano como fator.
        {
            let mut f = fatores();
            f[0].nome = "Ponto".into();
            Pedido::planejar_experimento("utsim", &m, f, vec![])
        },
    ];
    for (i, mut ped) in casos.into_iter().enumerate() {
        let mut app = App::new(Some(dir.path().join("cfg.json")));
        app.abrir_apps = false;
        ped.contexto.unidade = Some(unidade.clone());
        let c = ped.gravar(&dir.path().join(format!("p{i}"))).unwrap();
        assert!(!app.atender_pedido(&c), "caso {i}");
        let r = Resposta::ler(&ped).unwrap().expect("respondido na hora");
        assert_eq!(r.estado, Estado::Erro, "caso {i}");
        assert!(r.mensagem.is_some_and(|m| !m.is_empty()), "caso {i}");
        assert!(app.responder_pedido().is_none(), "caso {i}");
    }
}
