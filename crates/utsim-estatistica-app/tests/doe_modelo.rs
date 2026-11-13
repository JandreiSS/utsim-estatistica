//! D6 sem janela: o plano do DOE roda no modelo do UTSim (as mesmas sementes em todas as
//! corridas), a desejabilidade acha o melhor ponto e ele vai ao modelo como um passo de
//! desfazer, sob a trava.

use utsim_estatistica_app::analise::{self, Pedido, Proposta, Tipo, Valor};
use utsim_estatistica_app::app::App;
use utsim_estatistica_app::doe::{CampoModelo, Criar, Rodar, colunas_de_fator};
use utsim_estatistica_app::planilha::Origem;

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

#[test]
fn plano_roda_no_modelo_e_o_melhor_ponto_volta() {
    let dir = tempfile::tempdir().unwrap();
    let m = dir.path().join("fila.ron");
    std::fs::write(&m, MODELO).unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    assert!(app.sessao.criar(&dir.path().join("unidade"), "Lab", "Ana"));

    // Composto de face centrada: os níveis ficam dentro de [baixo, alto].
    let c = Criar {
        fatores: 2,
        centros: 2,
        alfa: 1,
        nomes: "Tempo, Servidores".into(),
        baixos: "0,5; 1".into(),
        altos: "0,9; 2".into(),
        ..Criar::default()
    };
    assert!(app.criar_doe(&c));
    assert_eq!(colunas_de_fator(&app.planilha), Some(vec![4, 5]));
    let corridas = app.planilha.numeros(4).iter().flatten().count();

    let mut r = Rodar::para(&app.planilha, Some(&m));
    assert_eq!(r.campos.len(), 2);
    r.replicacoes = 2;
    r.campos[0] = CampoModelo {
        chave: "maquina.process".into(),
        valor: "Exp(mean: {x})".into(),
        inteiro: false,
    };
    r.campos[1] = CampoModelo {
        chave: "maquina.capacity".into(),
        valor: "{x}".into(),
        inteiro: true,
    };
    // Sem o {x}, ou com o mesmo campo duas vezes, não roda.
    let mut sem = r.clone();
    sem.campos[0].valor = "Exp(mean: 1.0)".into();
    assert!(utsim_estatistica_app::doe::rodar_no_modelo(&app.planilha, &sem).is_err());
    let mut reps = r.clone();
    reps.campos[1].chave = "run.replications".into();
    assert!(utsim_estatistica_app::doe::rodar_no_modelo(&app.planilha, &reps).is_err());
    let mut dois = r.clone();
    dois.campos[1].chave = "maquina.process".into();
    assert!(utsim_estatistica_app::doe::rodar_no_modelo(&app.planilha, &dois).is_err());

    assert!(app.rodar_doe(&r));
    let p = app.planilha.clone();
    assert_eq!(p.numeros(4).iter().flatten().count(), corridas * 2);
    assert!(matches!(&p.origem, Origem::Simulado { hash, .. } if !hash.is_empty()));
    let fila = "fila.content.mean";
    assert!(p.indice(fila).is_some(), "{:?}", p.nomes());
    assert_eq!(
        p.colunas[5].campo_modelo.as_ref().map(|c| c.chave.as_str()),
        Some("maquina.capacity")
    );
    assert_eq!(p.colunas[4].niveis_doe, Some((0.5, 0.9)));
    // O fator inteiro guarda o que o modelo recebeu: 1,5 do centro foi a 2.
    let servidores: Vec<f64> = p.numeros(5).into_iter().flatten().collect();
    assert!(
        servidores.iter().all(|v| *v == 1.0 || *v == 2.0),
        "{servidores:?}"
    );
    // Rodar de novo a planilha rodada usa cada corrida uma vez.
    let r2 = Rodar::para(&p, Some(&m));
    assert_eq!(r2.campos[1].chave, "maquina.capacity");
    let q = utsim_estatistica_app::doe::rodar_no_modelo(
        &p,
        &Rodar {
            replicacoes: 2,
            ..r2
        },
    )
    .unwrap();
    assert_eq!(
        q.linhas(),
        corridas * 2,
        "as linhas vazias do fim e as replicações 2+ não viram corridas"
    );

    // A menor fila: dois servidores e o tempo mais curto.
    let mut ped = Pedido::novo(Tipo::Desejabilidade, &p);
    ped.valores = vec![
        Valor::Colunas(vec!["Tempo".into(), "Servidores".into()]),
        Valor::Colunas(vec![fila.into()]),
        Valor::Opcao(1),
        Valor::Numero(0.0),
        Valor::Numero(0.0),
        Valor::Numero(20.0),
        // Os campos da segunda resposta (não usada).
        Valor::Opcao(0),
        Valor::Numero(0.0),
        Valor::Numero(0.0),
        Valor::Numero(0.0),
    ];
    let res = analise::executar(&ped, &p).unwrap_or_else(|e| panic!("{e}"));
    let Some(Proposta::Valores(v)) = res.proposta.clone() else {
        panic!("sem proposta: {res:?}");
    };
    assert_eq!(v.len(), 2);
    assert_eq!(v[1], ("maquina.capacity".to_string(), "2".to_string()));
    let tempo: f64 = v[0]
        .1
        .trim_start_matches("Exp(mean: ")
        .trim_end_matches(')')
        .parse()
        .unwrap();
    assert!(tempo < 0.7, "{v:?}");

    // Ao modelo: um passo de desfazer, sob a trava; gravar escreve o arquivo.
    assert!(app.executar(&ped));
    assert!(app.abrir_modelo(&m));
    assert!(app.aplicar_proposta(None));
    let mo = app.modelo.as_ref().unwrap();
    assert!(mo.pendente());
    assert_eq!(mo.passos.len(), 1);
    assert!(app.desfazer_modelo());
    assert!(!app.modelo.as_ref().unwrap().pendente());
    assert!(app.aplicar_proposta(None));
    assert!(app.gravar_modelo());
    let texto = std::fs::read_to_string(&m).unwrap();
    assert!(texto.contains("capacity: 2"), "{texto}");
    app.fechar_modelo();
}
