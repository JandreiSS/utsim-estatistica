//! Telas do UTSim Estatística sem janela: contexto egui sem renderizador, cada tela e cada
//! diálogo desenhados alguns quadros.

use eframe::egui;
use utsim_estatistica_app::analise::{Pedido, Tipo};
use utsim_estatistica_app::app::{App, Dialogo, Tela};
use utsim_estatistica_app::planilha::Operador;
use utsim_estatistica_app::qualidade::Ferramenta;

fn quadros(app: &mut App, ctx: &egui::Context, n: usize) {
    for _ in 0..n {
        let mut saida = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
        saida.textures_delta.clear();
    }
}

#[test]
fn todas_as_telas_e_dialogos() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    quadros(&mut app, &ctx, 2);
    assert!(app.sessao.criar(&dir.path().join("unidade"), "Lab", "Ana"));
    quadros(&mut app, &ctx, 2);

    let csv = dir.path().join("d.csv");
    std::fs::write(
        &csv,
        "g;x;y\nA;1;2,1\nA;2;3,9\nB;3;6,2\nB;4;8,1\nC;5;9,8\nC;6;12,2\n",
    )
    .unwrap();
    assert!(app.importar(&csv, None));
    app.tela = Tela::Planilha;
    quadros(&mut app, &ctx, 2);

    let p = app.planilha.clone();
    let dialogos = vec![
        Dialogo::Analise(Pedido::novo(Tipo::Anova, &p)),
        Dialogo::Analise(Pedido::novo(Tipo::Regressao, &p)),
        Dialogo::Analise(Pedido::novo(Tipo::Poder, &p)),
        Dialogo::NovaPlanilha { nome: "x".into() },
        Dialogo::Importar {
            caminho: csv.display().to_string(),
            abas: Vec::new(),
            aba: 0,
        },
        Dialogo::Renomear {
            col: 0,
            nome: "grupo".into(),
        },
        Dialogo::NovaColuna {
            nome: "nova".into(),
        },
        Dialogo::Empilhar {
            marcadas: vec![false, true, true],
            nome: "e".into(),
        },
        Dialogo::Desempilhar { valor: 1, grupo: 0 },
        Dialogo::Codificar {
            col: 0,
            codigos: "A = a".into(),
            nome: String::new(),
        },
        Dialogo::Subconjunto {
            col: 1,
            op: Operador::Maior,
            valor: "2".into(),
        },
        Dialogo::Ordenar {
            col: 1,
            crescente: false,
        },
        Dialogo::Calculadora {
            expressao: "x + y".into(),
            nome: "s".into(),
        },
        Dialogo::Qualidade {
            ferramenta: Ferramenta::Carta,
            marcadas: vec![false, true, false],
        },
        Dialogo::Consolidado { titulo: "t".into() },
    ];
    for d in dialogos {
        app.dialogo = Some(d.clone());
        quadros(&mut app, &ctx, 2);
        assert!(app.dialogo.is_some(), "o diálogo {d:?} fechou sozinho");
    }
    app.dialogo = None;

    for t in [
        Tipo::Anova,
        Tipo::Descritiva,
        Tipo::Regressao,
        Tipo::Poder,
        Tipo::Boxplot,
    ] {
        let mut ped = Pedido::novo(t, &app.planilha);
        if t == Tipo::Regressao {
            ped.valores[0] = utsim_estatistica_app::analise::Valor::Coluna(Some("y".into()));
            ped.valores[1] = utsim_estatistica_app::analise::Valor::Colunas(vec!["x".into()]);
        }
        assert!(app.executar(&ped), "{t:?}: {}", app.sessao.mensagem);
        quadros(&mut app, &ctx, 3);
    }
    app.tela = Tela::Historico;
    quadros(&mut app, &ctx, 2);
    app.tela = Tela::Unidade;
    quadros(&mut app, &ctx, 2);
}
