//! A interface nas cinco línguas: cada tela e cada formulário de análise desenham em cada uma,
//! os textos mudam de fato, toda chave pedida existe nos arquivos, a marca decimal segue a
//! língua e a língua escolhida fica na configuração. Um binário de teste próprio, porque a
//! língua vale para o programa todo.

use eframe::egui;
use utsim_estatistica_app::analise::{Pedido, Tipo};
use utsim_estatistica_app::app::{App, Dialogo, Tela};
use utsim_estatistica_app::gemeo::{Abrir, Leitura};
use utsim_estatistica_app::planilha::fmt;
use utsim_estatistica_app::texto::{TEXTOS, tx};
use utsim_idiomas::Idioma;

fn quadros(app: &mut App, ctx: &egui::Context, n: usize) {
    for _ in 0..n {
        let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
        saida.textures_delta.clear();
    }
}

#[test]
fn todas_as_telas_nas_cinco_linguas() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut nomes = Vec::new();
    for i in Idioma::TODOS {
        utsim_idiomas::definir(i);
        let mut app = App::new(Some(dir.path().join("cfg").join("es.json")));
        app.abrir_apps = false;
        quadros(&mut app, &ctx, 2);
        assert!(
            app.sessao
                .criar(&dir.path().join(format!("u_{}", i.codigo())), "Lab", "Ana")
        );
        let csv = dir.path().join("d.csv");
        std::fs::write(
            &csv,
            "g;x;y\nA;1;2,1\nA;2;3,9\nB;3;6,2\nB;4;8,1\nC;5;9,8\nC;6;12,2\n",
        )
        .unwrap();
        assert!(app.importar(&csv, None));
        for t in [
            Tela::Planilha,
            Tela::Resultado,
            Tela::Historico,
            Tela::Modelo,
            Tela::Unidade,
        ] {
            app.tela = t;
            quadros(&mut app, &ctx, 2);
        }
        // Os formulários de todas as análises (rótulos e opções vêm das chaves).
        let p = app.planilha.clone();
        for t in Tipo::TODOS {
            app.dialogo = Some(Dialogo::Analise(Pedido::novo(t, &p)));
            quadros(&mut app, &ctx, 1);
        }
        // O projeto Gêmeo Digital: as janelas, a gravação de exemplo como planilha "Real"
        // (KPIs, leituras, real e simulado), a comparação, os erros e o painel ao vivo.
        let exemplo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("examples")
            .join("gemeo")
            .join("gravacoes");
        let mut abrir = Abrir {
            gravacao: exemplo.display().to_string(),
            ..Abrir::default()
        };
        for leitura in [Leitura::Janelas, Leitura::Leituras, Leitura::RealSimulado] {
            abrir.leitura = leitura;
            app.dialogo = Some(Dialogo::Gemeo(abrir.clone()));
            quadros(&mut app, &ctx, 1);
            assert!(app.abrir_gemeo(&abrir), "{}", app.sessao.mensagem);
            assert!(!app.planilha.origem.texto().is_empty());
            quadros(&mut app, &ctx, 1);
        }
        let real_simulado = app.planilha.clone();
        let comparar = Pedido::novo(Tipo::RealSimulado, &real_simulado);
        app.dialogo = Some(Dialogo::Analise(comparar.clone()));
        quadros(&mut app, &ctx, 1);
        app.dialogo = None;
        assert!(app.executar(&comparar), "{}", app.sessao.mensagem);
        app.tela = Tela::Resultado;
        quadros(&mut app, &ctx, 2);
        abrir.gravacao = dir.path().join("sem_gravacao").display().to_string();
        app.dialogo = Some(Dialogo::Gemeo(abrir.clone()));
        quadros(&mut app, &ctx, 1);
        assert!(!app.abrir_gemeo(&abrir));
        std::fs::create_dir_all(dir.path().join("sem_gravacao")).unwrap();
        assert!(!app.abrir_gemeo(&abrir));
        for e in [
            utsim_gemeo::Error::NoMapping,
            utsim_gemeo::Error::Mapping("x".into()),
            utsim_gemeo::Error::UnknownObject("x".into()),
            utsim_gemeo::Error::WindowTooLong {
                window: 1.5,
                origin: 0.0,
                stop: 1.0,
            },
            utsim_gemeo::Error::ExternalDecisions,
            utsim_gemeo::Error::Panel("x".into()),
            utsim_gemeo::Error::Line {
                file: "f".into(),
                line: 2,
                message: "x".into(),
            },
        ] {
            assert!(!utsim_estatistica_app::gemeo::erro(&e).is_empty());
        }
        app.dialogo = Some(Dialogo::GemeoAoVivo {
            endereco: utsim_estatistica_app::gemeo::PAINEL_PADRAO.into(),
        });
        quadros(&mut app, &ctx, 1);
        app.dialogo = None;
        let painel = |n: usize| {
            let janelas: Vec<String> = (0..n)
                .map(|i| {
                    format!(
                        r#"{{"index":{i},"start":{},"end":{},"values":{{"m.vazao":{}}}}}"#,
                        200 * i,
                        200 * i + 200,
                        190 + i
                    )
                })
                .collect();
            utsim_gemeo::panel::Report::parse(&format!(
                r#"{{"modelo":"linha","janela":200.0,"janelas":[{}],"kpis":{{}}}}"#,
                janelas.join(",")
            ))
            .unwrap()
        };
        assert!(!app.receber_painel("http://127.0.0.1:8080", Ok(painel(0))));
        assert!(app.receber_painel("http://127.0.0.1:8080", Ok(painel(1))));
        assert!(app.receber_painel("http://127.0.0.1:8080", Ok(painel(2))));
        assert!(app.receber_painel("http://127.0.0.1:8080", Ok(painel(4))));
        assert!(!app.planilha.origem.texto().is_empty());
        app.acompanhar_painel("http://127.0.0.1:8080");
        app.parar_ao_vivo();
        app.tela = Tela::Planilha;
        quadros(&mut app, &ctx, 2);
        app.dialogo = None;
        nomes.push(tx("analise-estatistica_descritiva"));
    }
    nomes.dedup();
    assert_eq!(nomes.len(), Idioma::TODOS.len(), "{nomes:?}");
    assert!(TEXTOS.faltas().is_empty(), "{:?}", TEXTOS.faltas());

    // A marca decimal segue a língua.
    utsim_idiomas::definir(Idioma::En);
    assert_eq!(fmt(1.5), "1.5");
    utsim_idiomas::definir(Idioma::Fr);
    assert_eq!(fmt(1.5), "1,5");

    // A língua guardada volta ao abrir.
    let cfg = dir.path().join("cfg").join("es.json");
    let mut c = utsim_posto_ui::Config::ler(&cfg);
    c.idioma = Some("it".into());
    c.gravar(&cfg).unwrap();
    utsim_idiomas::definir(Idioma::PtBr);
    let _app = App::new(Some(cfg));
    assert_eq!(utsim_idiomas::atual(), Idioma::It);
    utsim_idiomas::definir(Idioma::PtBr);
}
