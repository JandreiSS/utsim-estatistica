//! O fluxo do MVP sem janela: unidade, importação de CSV e xlsx, cada item dos menus,
//! histórico que roda de novo, relatórios por análise e consolidado, CSV para o Qualidade.

use std::path::Path;

use utsim_estatistica_app::analise::{self, Grupo, Pedido, Tipo, Valor};
use utsim_estatistica_app::app::{App, Tela, itens_do_menu};
use utsim_estatistica_app::planilha::Tipo as TipoColuna;
use utsim_estatistica_app::qualidade::Ferramenta;
use utsim_estatistica_app::{importar, projeto};

const CSV: &str = "maquina;turno;antes;depois;tempo;temperatura\n\
M1;manhã;10,2;9,9;31,0;20,1\n\
M1;tarde;10,6;10,1;32,4;21,0\n\
M1;manhã;9,8;9,6;30,2;19,7\n\
M1;tarde;10,4;10,0;31,9;20,8\n\
M2;manhã;11,1;10,6;34,8;22,9\n\
M2;tarde;11,4;10,9;35,1;23,4\n\
M2;manhã;10,9;10,7;34,0;22,4\n\
M2;tarde;11,6;11,0;36,2;23,9\n\
M3;manhã;12,0;11,4;37,5;24,6\n\
M3;tarde;12,3;11,9;38,1;25,3\n\
M3;manhã;11,8;11,5;36,9;24,2\n\
M3;tarde;12,5;12,1;38,8;25,8\n";

fn unidade(dir: &Path) -> App {
    let mut app = App::new(Some(dir.join("cfg.json")));
    app.abrir_apps = false;
    assert!(app.sessao.criar(&dir.join("unidade"), "Laboratório", "Ana"));
    app
}

fn importar_csv(app: &mut App, dir: &Path) {
    let c = dir.join("dados.csv");
    std::fs::write(&c, CSV).unwrap();
    assert!(app.importar(&c, None), "{}", app.sessao.mensagem);
    assert_eq!(app.tela, Tela::Planilha);
    assert!(!app.alterada);
}

#[test]
fn cada_item_do_menu_roda_sobre_dados_importados() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    importar_csv(&mut app, dir.path());
    // A replicação de cada máquina, para comparar cenários (máquinas) pareados.
    app.planilha
        .acrescentar(utsim_estatistica_app::planilha::Coluna::nova(
            "replicacao",
            TipoColuna::Numero,
            (0..12).map(|i| (i % 4 + 1).to_string()).collect(),
        ));
    assert!(app.gravar_planilha());
    let p = app.planilha.clone();
    assert_eq!(p.colunas[0].tipo, TipoColuna::Texto);
    assert_eq!(p.colunas[2].tipo, TipoColuna::Numero);
    let col = |n: &str| Valor::Coluna(Some(n.into()));
    let lista = |v: &[&str]| Valor::Colunas(v.iter().map(|s| s.to_string()).collect());
    let mut feitos = 0;
    for g in [
        Grupo::Basica,
        Grupo::Anova,
        Grupo::NaoParametrica,
        Grupo::Tabelas,
        Grupo::Regressao,
        Grupo::Poder,
        Grupo::Simulacao,
        Grupo::Graficos,
        Grupo::Doe,
        Grupo::Gemeo,
    ] {
        for t in itens_do_menu(g) {
            let mut ped = Pedido::novo(t, &p);
            match t {
                Tipo::Anova | Tipo::Variancias | Tipo::KruskalWallis | Tipo::Mood => {
                    ped.valores = vec![col("tempo"), col("maquina")];
                }
                Tipo::AnovaDois => ped.valores = vec![col("tempo"), col("maquina"), col("turno")],
                Tipo::Friedman => ped.valores = vec![col("tempo"), col("turno"), col("maquina")],
                Tipo::QuiQuadrado => ped.valores = vec![col("maquina"), col("turno")],
                Tipo::TPareado | Tipo::Wilcoxon => ped.valores = vec![col("antes"), col("depois")],
                Tipo::Cenarios => {
                    assert_eq!(ped.valores[2], col("replicacao"));
                    ped.valores = vec![col("tempo"), col("maquina"), col("replicacao")];
                }
                Tipo::Regressao => {
                    ped.valores = vec![col("tempo"), lista(&["temperatura", "antes"])]
                }
                Tipo::Logistica => {
                    ped.valores[0] = col("turno");
                    ped.valores[1] = lista(&["antes"]);
                }
                Tipo::Superficie => {
                    ped.valores[0] = col("tempo");
                    ped.valores[1] = lista(&["temperatura"]);
                }
                Tipo::Desejabilidade => {
                    ped.valores[0] = lista(&["temperatura"]);
                    ped.valores[1] = lista(&["tempo"]);
                }
                _ => {}
            }
            if t == Tipo::RealSimulado {
                // Os dois lados na mesma planilha: 6 janelas reais e 2 replicações de 3.
                let mut q = p.clone();
                let texto = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
                q.colunas = vec![
                    utsim_estatistica_app::planilha::Coluna::nova(
                        "origem",
                        TipoColuna::Texto,
                        texto(&[
                            "real", "real", "real", "real", "real", "real", "simulado", "simulado",
                            "simulado", "simulado", "simulado", "simulado",
                        ]),
                    ),
                    utsim_estatistica_app::planilha::Coluna::nova(
                        "replicacao",
                        TipoColuna::Numero,
                        texto(&["", "", "", "", "", "", "1", "1", "1", "2", "2", "2"]),
                    ),
                    utsim_estatistica_app::planilha::Coluna::nova(
                        "vazao",
                        TipoColuna::Numero,
                        texto(&[
                            "31", "32", "35", "35.5", "37", "38", "30", "33", "36", "31", "34",
                            "39",
                        ]),
                    ),
                ];
                let ped = Pedido::novo(t, &q);
                assert_eq!(ped.valores[0], lista(&["vazao"]));
                assert_eq!(ped.valores[1], col("origem"));
                assert_eq!(ped.valores[2], col("replicacao"));
                let r = analise::executar(&ped, &q).unwrap_or_else(|e| panic!("{t:?}: {e}"));
                assert_eq!(r.tabelas.len(), 3);
                feitos += 1;
                continue;
            }
            if t == Tipo::Friedman {
                // Cada bloco precisa de um valor por tratamento: as médias por máquina e turno.
                let mut q = p.clone();
                q.colunas = vec![
                    utsim_estatistica_app::planilha::Coluna::nova(
                        "tempo",
                        TipoColuna::Numero,
                        ["31", "32", "35", "35.5", "37", "38"]
                            .map(String::from)
                            .to_vec(),
                    ),
                    utsim_estatistica_app::planilha::Coluna::nova(
                        "turno",
                        TipoColuna::Texto,
                        ["m", "t", "m", "t", "m", "t"].map(String::from).to_vec(),
                    ),
                    utsim_estatistica_app::planilha::Coluna::nova(
                        "maquina",
                        TipoColuna::Texto,
                        ["M1", "M1", "M2", "M2", "M3", "M3"]
                            .map(String::from)
                            .to_vec(),
                    ),
                ];
                let r = analise::executar(&ped, &q).unwrap_or_else(|e| panic!("{t:?}: {e}"));
                assert!(r.valor("valor-p").is_some());
                feitos += 1;
                continue;
            }
            assert!(app.executar(&ped), "{t:?}: {}", app.sessao.mensagem);
            let a = app.atual.as_ref().unwrap();
            assert!(
                !a.resultado.valores.is_empty() || !a.resultado.graficos.is_empty(),
                "{t:?} sem resultado"
            );
            feitos += 1;
        }
    }
    assert_eq!(feitos, Tipo::TODOS.len());
    let u = app.sessao.unidade.as_ref().unwrap();
    // O Friedman e o real contra o simulado rodaram fora do app, sobre outra planilha.
    assert_eq!(projeto::historico(u).len(), Tipo::TODOS.len() - 2);
}

#[test]
fn historico_roda_de_novo_e_avisa_quando_os_dados_mudam() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    importar_csv(&mut app, dir.path());
    let ped = Pedido::novo(Tipo::TDuas, &app.planilha);
    assert_eq!(ped.colunas_usadas(), vec!["antes", "depois"]);
    assert!(app.executar(&ped));
    let id = app.atual.as_ref().unwrap().registro.id.clone();
    let p1 = app
        .atual
        .as_ref()
        .unwrap()
        .resultado
        .valor("valor-p")
        .unwrap();

    // A mesma planilha: mesmo número, sem aviso.
    assert!(app.rodar_de_novo(&id));
    let a = app.atual.as_ref().unwrap();
    assert_eq!(a.resultado.valor("valor-p").unwrap(), p1);
    assert!(a.aviso.is_none());

    // Muda um dado, grava e roda de novo: avisa.
    app.planilha.definir(0, 2, "20");
    app.alterada = true;
    assert!(app.gravar_planilha());
    assert!(app.rodar_de_novo(&id));
    let a = app.atual.as_ref().unwrap();
    assert!(a.aviso.is_some());
    assert_ne!(a.resultado.valor("valor-p").unwrap(), p1);

    // Outra pessoa abre a mesma unidade e vê o histórico.
    let mut outra = App::new(Some(dir.path().join("cfg2.json")));
    outra.abrir_apps = false;
    assert!(outra.sessao.abrir(&dir.path().join("unidade"), "Bruno"));
    outra.sincronizar();
    assert_eq!(outra.lista.len(), 1);
    assert_eq!(
        projeto::historico(outra.sessao.unidade.as_ref().unwrap()).len(),
        1
    );
    assert!(outra.rodar_de_novo(&id));
}

#[test]
fn renomear_analise_e_contar_as_que_dependem_da_planilha() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    importar_csv(&mut app, dir.path());
    let planilha = app.planilha.id.clone();
    assert_eq!(app.dependentes(&planilha), 0);
    assert!(app.executar(&Pedido::novo(Tipo::TDuas, &app.planilha)));
    assert!(app.executar(&Pedido::novo(Tipo::Descritiva, &app.planilha)));
    // O histórico guardado acompanha o diário: as duas análises novas aparecem.
    assert_eq!(app.dependentes(&planilha), 2);
    assert_eq!(app.dependentes("outra"), 0);

    let id = app.atual.as_ref().unwrap().registro.id.clone();
    assert!(app.renomear_analise(&id, "  Diâmetros do lote 7 "));
    let h = app.historico();
    let r = h.iter().find(|r| r.id == id).unwrap();
    assert_eq!(r.titulo, "Diâmetros do lote 7");
    assert_eq!(h.len(), 2);
    assert_eq!(
        app.atual.as_ref().unwrap().registro.titulo,
        "Diâmetros do lote 7"
    );
    // Nome vazio é recusado, e o nome fica.
    assert!(!app.renomear_analise(&id, "  "));
    let h = projeto::historico(app.sessao.unidade.as_ref().unwrap());
    assert!(
        h.iter()
            .any(|r| r.id == id && r.titulo == "Diâmetros do lote 7")
    );
    // Renomeada, ainda roda de novo.
    assert!(app.rodar_de_novo(&id));
}

#[test]
fn relatorios_por_analise_e_consolidado() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    importar_csv(&mut app, dir.path());
    for t in [Tipo::Descritiva, Tipo::Anova, Tipo::Regressao] {
        let mut ped = Pedido::novo(t, &app.planilha);
        if t == Tipo::Anova {
            ped.valores = vec![
                Valor::Coluna(Some("tempo".into())),
                Valor::Coluna(Some("maquina".into())),
            ];
        }
        assert!(app.executar(&ped), "{}", app.sessao.mensagem);
        let id = app.atual.as_ref().unwrap().registro.id.clone();
        app.marcadas.insert(id);
    }
    let (h, p) = app.relatorio_atual().expect("relatório da análise");
    let html = std::fs::read_to_string(&h).unwrap();
    assert!(html.contains("UTSim Estatística"));
    assert!(html.contains("Coeficientes"));
    assert!(std::fs::read(&p).unwrap().starts_with(b"%PDF"));

    let (h, p) = app
        .relatorio_consolidado("Estudo do tempo de ciclo")
        .expect("consolidado");
    let html = std::fs::read_to_string(&h).unwrap();
    for t in [
        "Estudo do tempo de ciclo",
        "Comparações de Tukey",
        "Coeficientes",
        "Resumo",
    ] {
        assert!(html.contains(t), "falta {t}");
    }
    assert!(!html.contains("Seis Sigma"));
    let pdf = std::fs::read(&p).unwrap();
    assert!(pdf.starts_with(b"%PDF") && pdf.len() > 4000);
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(&p, d.join("estatistica_consolidado.pdf")).unwrap();
        std::fs::copy(&h, d.join("estatistica_consolidado.html")).unwrap();
    }
}

#[test]
fn xlsx_escrito_por_outro_programa_e_lido() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("medidas.xlsx");
    let mut wb = rust_xlsxwriter::Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Capa").unwrap();
    ws.write_string(0, 0, "nada aqui").unwrap();
    let ws = wb.add_worksheet();
    ws.set_name("Medidas").unwrap();
    ws.write_string(0, 0, "lote").unwrap();
    ws.write_string(0, 1, "diâmetro & folga").unwrap();
    ws.write_string(0, 2, "ok").unwrap();
    for i in 0..10u32 {
        ws.write_string(i + 1, 0, format!("L{}", i % 3)).unwrap();
        ws.write_number(i + 1, 1, 10.0 + 0.1 * f64::from(i))
            .unwrap();
        ws.write_boolean(i + 1, 2, i % 2 == 0).unwrap();
    }
    // Uma linha com buraco no meio.
    ws.write_number(12, 1, 99.5).unwrap();
    wb.save(&c).unwrap();

    let bytes = std::fs::read(&c).unwrap();
    assert_eq!(
        importar::abas_xlsx(&bytes).unwrap(),
        vec!["Capa", "Medidas"]
    );
    let p = importar::xlsx("medidas.xlsx", &bytes, Some("Medidas")).unwrap();
    assert_eq!(p.nomes(), vec!["lote", "diâmetro & folga", "ok"]);
    assert_eq!(p.colunas[1].tipo, TipoColuna::Numero);
    let v = p.valores(1);
    assert_eq!(v.len(), 11);
    assert!((v[3] - 10.3).abs() < 1e-12);
    assert_eq!(v[10], 99.5);
    // A linha toda vazia no meio da aba sai (leitor comum de xlsx).
    assert_eq!(p.linhas(), 11);
    assert_eq!(p.celula(10, 1), "99.5");
    assert_eq!(p.celula(0, 2), "VERDADEIRO");
    assert!(p.origem.texto().contains("Medidas"));
    assert!(importar::xlsx("m", &bytes, Some("Não existe")).is_err());

    let mut app = unidade(dir.path());
    assert!(app.importar(&c, Some("Medidas")), "{}", app.sessao.mensagem);
    assert!(app.executar(&Pedido::novo(Tipo::Descritiva, &app.planilha)));
}

#[test]
fn operacoes_de_dados_e_csv_para_o_qualidade() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    importar_csv(&mut app, dir.path());
    let antes = app.planilha.indice("antes").unwrap();
    let depois = app.planilha.indice("depois").unwrap();
    let (v, r) = app.planilha.empilhar(&[antes, depois], "medida").unwrap();
    assert_eq!(app.planilha.valores(v).len(), 24);
    let i = app.planilha.calcular("medida * 2", "dobro").unwrap();
    assert_eq!(app.planilha.valores(i).len(), 24);
    // Agora uma ANOVA da medida empilhada pelo rótulo.
    let ped = Pedido {
        tipo: Tipo::Anova,
        valores: vec![
            Valor::Coluna(Some("medida".into())),
            Valor::Coluna(Some(app.planilha.colunas[r].nome.clone())),
        ],
    };
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);

    let tempo = app.planilha.indice("tempo").unwrap();
    let c = app
        .enviar_qualidade(Ferramenta::Carta, &[tempo])
        .expect("CSV gravado");
    assert!(c.starts_with(dir.path().join("unidade").join("estatistica")));
    let t = std::fs::read_to_string(&c).unwrap();
    assert!(t.starts_with("tempo\n31\n32.4\n"), "{t}");
    let lido = utsim_quality::data::parse(&t);
    assert_eq!(lido.rows.len(), 12);
    assert_eq!(
        utsim_quality::data::number(&lido.rows[1][0], lido.decimal_comma),
        Some(32.4)
    );
}

#[test]
fn pedido_ao_qualidade_e_a_resposta_voltam() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = unidade(dir.path());
    importar_csv(&mut app, dir.path());
    let tempo = app.planilha.indice("tempo").unwrap();
    app.enviar_qualidade(Ferramenta::Capacidade, &[tempo])
        .expect("CSV gravado");
    // O pedido fica gravado na pasta da autora, esperando a resposta.
    let pasta = utsim_estatistica_app::qualidade::pasta_pedidos(
        app.sessao.unidade.as_ref().unwrap().raiz(),
        "Ana",
    );
    assert!(
        pasta.starts_with(
            dir.path()
                .join("unidade")
                .join("estatistica")
                .join("pedidos")
        )
    );
    assert_ne!(
        utsim_estatistica_app::qualidade::pasta_pedidos(dir.path(), "Ana Lima"),
        utsim_estatistica_app::qualidade::pasta_pedidos(dir.path(), "Ana-Lima"),
    );
    let arquivo = std::fs::read_dir(&pasta)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|c| c.to_string_lossy().ends_with(utsim_troca::SUFIXO_PEDIDO))
        .expect("pedido gravado");
    let pedido = utsim_troca::Pedido::ler(&arquivo).unwrap();
    pedido.conferir_entrada().unwrap();
    assert_eq!(pedido.acao, utsim_troca::acao::ABRIR_FERRAMENTA);
    assert_eq!(app.aguardando.len(), 1);
    // Sem resposta ainda: continua esperando.
    assert_eq!(app.conferir_respostas(), 0);
    assert_eq!(app.aguardando.len(), 1);
    // O Estatística fecha antes do Qualidade: ao reabrir a unidade, o pedido volta a esperar.
    drop(app);
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    assert!(app.sessao.abrir(&dir.path().join("unidade"), "Ana"));
    app.varrer_pedidos();
    assert_eq!(app.aguardando.len(), 1);
    app.varrer_pedidos();
    assert_eq!(app.aguardando.len(), 1, "varrer de novo não duplica");
    let mut r = utsim_troca::Resposta::nova(
        &pedido,
        utsim_troca::Estado::Concluido,
        utsim_troca::Origem::default(),
    );
    r.resultado = Some(utsim_troca::Resultado {
        ferramenta: "capacidade".into(),
        formato: 1,
        dados: serde_json::json!({
            "estudo": "e1",
            "id": "a1",
            "aplicacoes": [{
                "titulo": "Capacidade de tempo",
                "ferramenta": "capacidade",
                "indicadores": [
                    {"nome": "Cpk", "valor": 1.12, "nota": "abaixo de 1,33"},
                    {"nome": "Ppk", "valor": 1.05, "nota": null}
                ],
                "achados": ["processo descentrado"],
                "avisos": ["poucos dados"],
                "conclusao": "processo capaz por pouco"
            }]
        }),
    });
    r.gravar(pedido.resposta.as_ref().unwrap()).unwrap();
    assert_eq!(app.conferir_respostas(), 1);
    assert!(app.aguardando.is_empty());
    // Lidos, pedido e resposta vão para lidos/ e não voltam numa nova abertura.
    assert!(!arquivo.exists());
    assert!(
        pasta
            .join("lidos")
            .join(arquivo.file_name().unwrap())
            .is_file()
    );
    assert!(utsim_estatistica_app::qualidade::pendentes(&pasta).is_empty());
    match &app.dialogo {
        Some(utsim_estatistica_app::app::Dialogo::RespostaQualidade { resultado, .. }) => {
            assert_eq!(resultado.conclusao, "processo capaz por pouco");
            assert_eq!(resultado.valor("Cpk"), Some(1.12));
            assert_eq!(resultado.tabelas[0].linhas.len(), 2);
            assert_eq!(resultado.tabelas[1].linhas[0][0], "processo descentrado");
            assert_eq!(resultado.avisos, vec!["poucos dados".to_string()]);
        }
        outro => panic!("esperava a resposta do Qualidade, veio {outro:?}"),
    }
}

#[test]
fn utsim_abrir_carrega_o_arquivo_numa_planilha_nova() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("dados.csv");
    std::fs::write(&c, CSV).unwrap();
    // Sem unidade nenhuma: a planilha entra no estudo em branco (o rascunho), para salvar
    // depois.
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    assert!(app.abrir_externo(&c), "{}", app.sessao.mensagem);
    assert_eq!(app.tela, Tela::Planilha);
    assert!(app.em_rascunho() && app.nao_salvo());
    assert_eq!(app.planilha.indice("tempo"), Some(4));
    // Com uma unidade usada antes: abre a última unidade e grava a planilha nela.
    let mut a = unidade(dir.path());
    drop(a.sessao.unidade.take());
    let mut b = App::new(Some(dir.path().join("cfg.json")));
    assert!(b.abrir_externo(&c), "{}", b.sessao.mensagem);
    assert!(b.sessao.unidade.is_some());
    assert!(!b.alterada, "gravada na unidade");
    assert_eq!(b.lista.len(), 1);
    assert!(!a.abrir_externo(&dir.path().join("nao_existe.csv")));
}
