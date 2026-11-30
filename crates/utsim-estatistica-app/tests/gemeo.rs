//! O Estatística ligado a um projeto Gêmeo Digital, sem rede e sem janela: a gravação de
//! exemplo (`examples/gemeo/gravacoes`) vira planilha de origem "Real" (KPIs por janela e
//! leituras), o real é comparado com o simulado do mesmo modelo, os dados reais seguem
//! para o UTSim Qualidade com a origem no pedido, e as janelas do painel entram ao vivo.
//! Tudo também sem projeto nenhum (o estudo em branco).

use std::path::{Path, PathBuf};

use utsim_estatistica_app::analise::{self, Pedido, Resultado, Tipo, Valor};
use utsim_estatistica_app::app::App;
use utsim_estatistica_app::gemeo::{
    self, Abrir, COL_FIM, COL_INICIO, COL_JANELA, COL_ORIGEM, Leitura, REAL, SIMULADO,
};
use utsim_estatistica_app::planilha::{Origem, Planilha, Tipo as TipoColuna};
use utsim_estatistica_app::qualidade::Ferramenta;
use utsim_estatistica_app::simulacao::COL_REPLICACAO;
use utsim_gemeo::config::Mapping;
use utsim_gemeo::panel::Report;
use utsim_gemeo::record::{SessionHeader, write_session};

/// A pasta do exemplo que vai com o app.
fn exemplo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("examples")
        .join("gemeo")
}

fn gravacoes() -> PathBuf {
    exemplo().join("gravacoes")
}

fn unidade(dir: &Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    app.abrir_apps = false;
    assert!(app.sessao.criar(&dir.join("unidade"), "Laboratório", "Ana"));
    app
}

fn media(p: &Planilha, coluna: &str) -> f64 {
    let xs = p.valores(p.indice(coluna).unwrap());
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// A linha de um indicador numa tabela do resultado.
fn linha<'a>(r: &'a Resultado, tabela: usize, indicador: &str) -> &'a [String] {
    r.tabelas[tabela]
        .linhas
        .iter()
        .find(|l| l[0] == indicador)
        .unwrap_or_else(|| panic!("{indicador} não está na tabela {tabela}"))
}

#[test]
fn a_gravacao_de_exemplo_vira_planilha_real_de_kpis_por_janela() {
    let p = gemeo::janelas(&gravacoes()).unwrap();
    assert_eq!(
        p.nomes(),
        [
            COL_JANELA,
            COL_INICIO,
            COL_FIM,
            "fila.wip",
            "maquina.quebra",
            "maquina.utilizacao",
            "maquina.vazao"
        ]
    );
    assert_eq!(p.linhas(), 16);
    assert!(p.colunas.iter().all(|c| c.tipo == TipoColuna::Numero));
    // A primeira janela começa depois do aquecimento e as janelas têm 200.
    assert_eq!(p.valores(p.indice(COL_JANELA).unwrap())[..2], [0.0, 1.0]);
    assert_eq!(p.valores(p.indice(COL_INICIO).unwrap())[0], 400.0);
    assert_eq!(p.valores(p.indice(COL_FIM).unwrap())[15], 3600.0);
    // A fábrica do exemplo tem a máquina mais lenta que o modelo (0,85 contra 0,6).
    let u = media(&p, "maquina.utilizacao");
    assert!((u - 0.85).abs() < 0.06, "{u}");
    assert!((media(&p, "maquina.vazao") - 200.0).abs() < 12.0);
    let Origem::Real {
        gravacao,
        modelo,
        hash,
        detalhe,
    } = &p.origem
    else {
        panic!("{:?}", p.origem)
    };
    assert!(gravacao.ends_with("sessao-20261026-080000"), "{gravacao}");
    assert_eq!(modelo, "linha.ron");
    assert_eq!(hash.len(), 64);
    assert!(detalhe.contains("16"), "{detalhe}");
    let texto = p.origem.texto();
    assert!(texto.contains(&hash[..12]) && texto.contains("sessao-20261026-080000"));
    // A pasta da sessão dá a mesma planilha, e a planilha vai e volta do arquivo.
    let de_novo = gemeo::janelas(Path::new(gravacao)).unwrap();
    assert_eq!(de_novo.hash(), p.hash());
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<Planilha>(&json).unwrap(), p);
    // Uma planilha "Real" gravada antes desta versão (só o detalhe) continua abrindo.
    let antiga: Planilha = serde_json::from_str(
        r#"{"nome":"x","origem":{"tipo":"real","detalhe":"turno A"},"colunas":[]}"#,
    )
    .unwrap();
    assert!(antiga.origem.texto().contains("turno A"));
}

#[test]
fn as_leituras_abrem_com_filtro_por_tag_ou_objeto() {
    let p = gemeo::observacoes(&gravacoes(), "").unwrap();
    assert_eq!(
        p.nomes(),
        [
            "t",
            "data_hora",
            "fonte",
            "tag",
            "objeto",
            "medida",
            "valor",
            "texto",
            "estado",
            "qualidade"
        ]
    );
    let todas = p.linhas();
    assert!(todas > 1000, "{todas}");
    let fila = gemeo::observacoes(&gravacoes(), "FILA").unwrap();
    let (tag, objeto, valor) = (
        fila.indice("tag").unwrap(),
        fila.indice("objeto").unwrap(),
        fila.indice("valor").unwrap(),
    );
    assert!(fila.linhas() > 100 && fila.linhas() < todas);
    for l in 0..fila.linhas() {
        assert_eq!(fila.celula(l, tag), "UTSim/linha/fila/Conteudo");
        assert_eq!(fila.celula(l, objeto), "fila");
    }
    assert_eq!(fila.colunas[valor].tipo, TipoColuna::Numero);
    assert_eq!(fila.valores(valor).len(), fila.linhas());
    assert_eq!(
        fila.colunas[fila.indice("data_hora").unwrap()].tipo,
        TipoColuna::Data
    );
    assert!(
        fila.celula(0, fila.indice("data_hora").unwrap())
            .starts_with("2026-10-26 08:")
    );
    // O estado da máquina vem como texto, com a classe que o gêmeo usou.
    let maquina = gemeo::observacoes(&gravacoes(), "maquina/Estado").unwrap();
    let (texto, estado) = (
        maquina.indice("texto").unwrap(),
        maquina.indice("estado").unwrap(),
    );
    let classes: std::collections::BTreeSet<&str> = (0..maquina.linhas())
        .map(|l| maquina.celula(l, estado))
        .collect();
    assert!(
        classes.contains("rodando") && classes.contains("parado"),
        "{classes:?}"
    );
    assert!(!maquina.celula(0, texto).is_empty());
    assert!(gemeo::observacoes(&gravacoes(), "não existe").is_err());
    // Um `.jsonl` solto abre as leituras, sem objeto; os KPIs pedem o `sessao.json`.
    let solto = gravacoes()
        .join("sessao-20261026-080000")
        .join("observacoes-20261026.jsonl");
    let s = gemeo::observacoes(&solto, "").unwrap();
    assert_eq!(s.linhas(), todas);
    assert_eq!(s.celula(0, s.indice("objeto").unwrap()), "");
    assert!(gemeo::janelas(&solto).is_err());
    assert!(gemeo::janelas(&exemplo().join("nada")).is_err());
}

#[test]
fn real_contra_simulado_acha_a_maquina_mais_lenta() {
    let modelo = gemeo::modelo_da_gravacao(&gravacoes()).expect("o modelo fica ao lado");
    assert!(modelo.ends_with("linha.ron") && modelo.is_file());

    let p = gemeo::real_e_simulado(&gravacoes(), None, None).unwrap();
    assert_eq!(
        p.nomes()[..3],
        [
            COL_ORIGEM.to_string(),
            COL_REPLICACAO.into(),
            COL_JANELA.into()
        ]
    );
    // 16 janelas reais e 20 replicações de 20 janelas simuladas.
    assert_eq!(p.linhas(), 16 + 20 * 20);
    let origem = p.indice(COL_ORIGEM).unwrap();
    assert_eq!(p.celula(0, origem), REAL);
    assert_eq!(p.celula(16, origem), SIMULADO);
    assert_eq!(p.celula(0, p.indice(COL_REPLICACAO).unwrap()), "");
    assert!(matches!(&p.origem, Origem::Real { modelo, .. } if modelo.ends_with("linha.ron")));
    assert!(!p.origem.texto().contains("mudou"), "{}", p.origem.texto());

    // O formulário já vem com os indicadores, a origem e a replicação.
    let pedido = Pedido::novo(Tipo::RealSimulado, &p);
    assert_eq!(
        pedido.valores[..3],
        [
            Valor::Colunas(vec![
                "fila.wip".into(),
                "maquina.quebra".into(),
                "maquina.utilizacao".into(),
                "maquina.vazao".into()
            ]),
            Valor::Coluna(Some(COL_ORIGEM.into())),
            Valor::Coluna(Some(COL_REPLICACAO.into())),
        ]
    );
    let r = analise::executar(&pedido, &p).unwrap();
    assert_eq!(r.tabelas.len(), 3, "médias, distribuições e precisão");
    // A utilização real (0,85) está acima da simulada (0,6): difere na média e na
    // distribuição, e o modelo erra para menos.
    let u = linha(&r, 0, "maquina.utilizacao");
    assert_eq!(u[1], "16");
    assert_eq!(u.last().unwrap(), "sim");
    assert_eq!(linha(&r, 1, "maquina.utilizacao").last().unwrap(), "sim");
    assert!(linha(&r, 2, "maquina.utilizacao")[3].starts_with('-'));
    // A vazão segue as chegadas nas duas: não difere.
    assert_eq!(linha(&r, 0, "maquina.vazao").last().unwrap(), "não");
    // A máquina não quebra em nenhum dos lados: nada a estimar, nada a diferir.
    assert_eq!(linha(&r, 0, "maquina.quebra").last().unwrap(), "não");
    assert!(
        r.conclusao.contains("maquina.utilizacao"),
        "{}",
        r.conclusao
    );
    assert!(r.conclusao.contains("fila.wip"), "{}", r.conclusao);
    assert!(!r.conclusao.contains("maquina.vazao"), "{}", r.conclusao);
    assert!(!r.graficos.is_empty());
    assert!(r.avisos.len() >= 2);

    // Outro número de replicações, e o modelo dado à mão.
    let menor = gemeo::real_e_simulado(&gravacoes(), Some(&modelo), Some(5)).unwrap();
    assert_eq!(menor.linhas(), 16 + 5 * 20);
    // Pedido sem os dois lados: a planilha só de janelas reais não serve.
    let so_real = gemeo::janelas(&gravacoes()).unwrap();
    let mut ruim = Pedido::novo(Tipo::RealSimulado, &so_real);
    ruim.valores[1] = Valor::Coluna(Some(COL_JANELA.into()));
    assert!(analise::executar(&ruim, &so_real).is_err());
}

/// Grava num diretório temporário uma sessão em que a fábrica é o próprio modelo.
fn sessao_igual_ao_modelo(dir: &Path) -> PathBuf {
    let config = std::fs::read_to_string(exemplo().join("linha.gemeo.ron")).unwrap();
    let texto = std::fs::read_to_string(exemplo().join("linha.ron")).unwrap();
    let mapa = Mapping::parse(&config).unwrap();
    // A fábrica: o mesmo modelo, sem aquecimento e com outra semente.
    let fabrica = utsim_model::Model::parse(
        &texto
            .replace("warmup: 400.0", "warmup: 0.0")
            .replace("stop_time: 4400.0", "stop_time: 1000000.0")
            .replace("seed: 4", "seed: 77"),
    )
    .unwrap();
    let linhas = utsim_gemeo::synthetic::record(&fabrica, &mapa, 3, 8400.0, 4.0, 0).unwrap();
    std::fs::copy(exemplo().join("linha.ron"), dir.join("linha.ron")).unwrap();
    let cabecalho = SessionHeader {
        formato: 1,
        inicio_ms: 0,
        config,
        modelo: "linha.ron".into(),
        // De propósito, o hash de outro texto: o modelo "mudou desde a gravação".
        hash_modelo: utsim_gemeo::model_hash("outro modelo"),
        anonimizado: true,
        retencao_dias: 30,
    };
    write_session(
        &dir.join("gravacoes"),
        "sessao-19700101-000000",
        &cabecalho,
        "19700101",
        &linhas,
    )
    .unwrap()
}

#[test]
fn fabrica_igual_ao_modelo_nao_difere_e_modelo_mudado_avisa() {
    let dir = tempfile::tempdir().unwrap();
    let sessao = sessao_igual_ao_modelo(dir.path());
    let p = gemeo::real_e_simulado(&sessao, None, None).unwrap();
    assert_eq!(p.linhas(), 40 + 20 * 20);
    assert!(p.origem.texto().contains("mudou"), "{}", p.origem.texto());
    let r = analise::executar(&Pedido::novo(Tipo::RealSimulado, &p), &p).unwrap();
    for indicador in ["fila.wip", "maquina.utilizacao", "maquina.vazao"] {
        assert_eq!(
            linha(&r, 0, indicador).last().unwrap(),
            "não",
            "{indicador}: {:?}",
            linha(&r, 0, indicador)
        );
    }
    assert!(r.conclusao.contains("40"), "{}", r.conclusao);
    // A análise fica no histórico e roda de novo como qualquer outra.
    let mut app = unidade(dir.path());
    assert!(app.abrir_gemeo(&Abrir {
        gravacao: sessao.display().to_string(),
        leitura: Leitura::RealSimulado,
        replicacoes: "6".into(),
        ..Abrir::default()
    }));
    assert_eq!(app.planilha.linhas().min(40 + 6 * 20), 40 + 6 * 20);
    let pedido = Pedido::novo(Tipo::RealSimulado, &app.planilha);
    assert!(app.executar(&pedido), "{}", app.sessao.mensagem);
    assert_eq!(app.historico().len(), 1);
}

#[test]
fn sem_projeto_nenhum_a_gravacao_abre_no_estudo_em_branco() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    assert!(app.em_rascunho());
    let a = Abrir {
        gravacao: format!(" \"{}\" ", gravacoes().display()),
        ..Abrir::default()
    };
    assert!(app.abrir_gemeo(&a), "{}", app.sessao.mensagem);
    assert!(matches!(app.planilha.origem, Origem::Real { .. }));
    assert!(app.em_rascunho() && app.nao_salvo());
    assert!(
        !app.planilha.id.is_empty(),
        "a planilha foi gravada no rascunho"
    );
    // Estatística comum sobre os dados reais, como em qualquer planilha.
    let mut d = Pedido::novo(Tipo::Descritiva, &app.planilha);
    d.valores[0] = Valor::Colunas(vec!["maquina.utilizacao".into()]);
    assert!(app.executar(&d), "{}", app.sessao.mensagem);
    // Pasta errada: mensagem, e a planilha aberta continua.
    let antes = app.planilha.clone();
    assert!(!app.abrir_gemeo(&Abrir {
        gravacao: dir.path().join("nada").display().to_string(),
        ..Abrir::default()
    }));
    assert_eq!(app.planilha, antes);
}

#[test]
fn os_dados_reais_vao_ao_qualidade_com_a_origem_no_pedido() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    assert!(app.abrir_gemeo(&Abrir {
        gravacao: gravacoes().display().to_string(),
        ..Abrir::default()
    }));
    let vazao = app.planilha.indice("maquina.vazao").unwrap();
    let csv = app
        .enviar_qualidade(Ferramenta::Carta, &[vazao])
        .expect("CSV gravado");
    let t = std::fs::read_to_string(&csv).unwrap();
    assert!(t.starts_with("maquina.vazao\n"), "{t}");
    assert_eq!(t.lines().count(), 17);
    let pasta = utsim_estatistica_app::qualidade::pasta_pedidos(
        app.sessao.unidade.as_ref().unwrap().raiz(),
        "Ana",
    );
    let arquivo = std::fs::read_dir(&pasta)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|c| c.to_string_lossy().ends_with(utsim_troca::SUFIXO_PEDIDO))
        .expect("pedido gravado");
    let pedido = utsim_troca::Pedido::ler(&arquivo).unwrap();
    pedido.conferir_entrada().unwrap();
    assert_eq!(pedido.ferramenta.as_deref(), Some("carta"));
    assert_eq!(
        pedido.entrada.origem.as_deref(),
        Some(utsim_troca::origem::REAL)
    );
    let detalhe = pedido.entrada.origem_detalhe.unwrap();
    assert!(detalhe.contains("sessao-20261026-080000"), "{detalhe}");
    // Uma planilha digitada vai como "manual".
    app.nova_planilha("mão");
    app.planilha.definir(0, 0, "1");
    app.planilha.definir(1, 0, "2");
    app.enviar_qualidade(Ferramenta::Capacidade, &[0]).unwrap();
    let manual = std::fs::read_dir(&pasta)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|c| c.to_string_lossy().ends_with(utsim_troca::SUFIXO_PEDIDO))
        .map(|c| utsim_troca::Pedido::ler(&c).unwrap())
        .find(|p| p.ferramenta.as_deref() == Some("capacidade"))
        .unwrap();
    assert_eq!(
        manual.entrada.origem.as_deref(),
        Some(utsim_troca::origem::MANUAL)
    );
}

fn painel(janelas: usize, com_wip: bool) -> String {
    let linhas: Vec<String> = (0..janelas)
        .map(|i| {
            let extra = if com_wip && i >= 2 {
                format!(r#","fila.wip":{}"#, 1.5 + i as f64)
            } else {
                String::new()
            };
            format!(
                r#"{{"index":{i},"start":{},"end":{},"values":{{"maquina.vazao":{}{extra}}}}}"#,
                400 + 200 * i,
                600 + 200 * i,
                190 + i
            )
        })
        .collect();
    format!(
        r#"{{"modelo":"linha","modo":"sombra","tempo":{},"janela":200.0,"janelas":[{}],
            "kpis":{{"maquina.vazao":{{"simulado_media":200.0,"simulado_dp":14.0,"n_simulado":400}}}},
            "alertas":[]}}"#,
        400 + 200 * janelas,
        linhas.join(",")
    )
}

#[test]
fn as_janelas_do_painel_entram_ao_vivo_no_fim_da_planilha() {
    assert_eq!(
        gemeo::endereco_do_painel("http://127.0.0.1:8080/"),
        "http://127.0.0.1:8080/api/gemeo"
    );
    assert_eq!(
        gemeo::endereco_do_painel("http://127.0.0.1:8080/api/gemeo"),
        "http://127.0.0.1:8080/api/gemeo"
    );
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    let endereco = "http://127.0.0.1:8080";
    // O painel ainda sem janela fechada: nada abre.
    assert!(!app.receber_painel(
        endereco,
        Report::parse(&painel(0, false)).map_err(|e| e.to_string())
    ));
    // A primeira leitura abre a planilha Real com as duas janelas.
    assert!(app.receber_painel(endereco, Ok(Report::parse(&painel(2, false)).unwrap())));
    assert_eq!(
        gemeo::painel_de(&app.planilha),
        Some("http://127.0.0.1:8080/api/gemeo")
    );
    let vazao = |app: &App| {
        app.planilha
            .valores(app.planilha.indice("maquina.vazao").unwrap())
    };
    assert_eq!(vazao(&app), [190.0, 191.0]);
    let id = app.planilha.id.clone();
    assert!(!id.is_empty());
    // A mesma leitura de novo não repete linha; duas janelas novas entram no fim, com o
    // KPI que apareceu depois numa coluna nova.
    assert!(app.receber_painel(endereco, Ok(Report::parse(&painel(2, false)).unwrap())));
    assert_eq!(vazao(&app).len(), 2);
    assert!(app.receber_painel(endereco, Ok(Report::parse(&painel(4, true)).unwrap())));
    assert_eq!(app.planilha.id, id, "a mesma planilha cresce");
    assert_eq!(vazao(&app), [190.0, 191.0, 192.0, 193.0]);
    let wip = app.planilha.indice("fila.wip").unwrap();
    assert_eq!(app.planilha.celula(1, wip), "");
    assert_eq!(app.planilha.valores(wip), [3.5, 4.5]);
    assert_eq!(
        app.planilha.valores(app.planilha.indice(COL_FIM).unwrap())[3],
        1200.0
    );
    // O que foi lido fica gravado na unidade.
    let gravada =
        utsim_estatistica_app::projeto::ler_planilha(app.sessao.unidade.as_ref().unwrap(), &id)
            .unwrap();
    assert_eq!(
        gravada
            .valores(gravada.indice("maquina.vazao").unwrap())
            .len(),
        4
    );
    // Um erro do painel não apaga nada.
    assert!(!app.receber_painel(endereco, Err("sem resposta".into())));
    assert_eq!(vazao(&app).len(), 4);
    // Só o painel desta máquina é lido.
    assert!(gemeo::ler_painel("http://192.168.0.10:8080").is_err());
}
