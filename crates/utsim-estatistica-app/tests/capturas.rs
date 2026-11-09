//! Imagens das telas do UTSim Estatística desenhadas sem janela (planilha e resultado da
//! ANOVA). Com `UTSIM_CAPTURAS=<pasta>` os PNG ficam lá para conferência.

use eframe::egui::{Context, vec2};
use utsim_estatistica_app::analise::{Pedido, Tipo};
use utsim_estatistica_app::app::{App, Tela};
use utsim_ui_tema::captura::Captura;

#[test]
fn planilha_e_resultado() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Laboratório", "Ana")
    );
    let csv = dir.path().join("tempos.csv");
    let mut t = String::from("maquina;tempo;temperatura\n");
    for i in 0..30 {
        let m = ["M1", "M2", "M3"][i % 3];
        let base = [31.0, 34.5, 37.8][i % 3];
        let ruido = ((i * 37 % 11) as f64 - 5.0) * 0.25;
        t.push_str(
            &format!(
                "{m};{:.2};{:.1}\n",
                base + ruido,
                20.0 + base * 0.1 + ruido * 0.3
            )
            .replace('.', ","),
        );
    }
    std::fs::write(&csv, t).unwrap();
    assert!(app.importar(&csv, None));
    let mut cap = Captura::new(Context::default(), vec2(1280.0, 820.0));
    app.tela = Tela::Planilha;
    let img = cap.imagem(3, |ui| app.draw(ui));
    let salvar = |img: &utsim_ui_tema::captura::Imagem, nome: &str| {
        let mut cores = std::collections::BTreeSet::new();
        for y in (0..img.height).step_by(9) {
            for x in (0..img.width).step_by(9) {
                cores.insert(img.pixel(x, y));
            }
        }
        assert!(cores.len() > 12, "{nome}: a tela quase não pintou nada");
        if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
            let d = std::path::PathBuf::from(d);
            std::fs::create_dir_all(&d).unwrap();
            img.salvar_png(&d.join(nome)).unwrap();
        }
    };
    salvar(&img, "estatistica_planilha.png");

    let ped = Pedido::novo(Tipo::Anova, &app.planilha);
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);
    let img = cap.imagem(3, |ui| app.draw(ui));
    salvar(&img, "estatistica_anova.png");

    let mut ped = Pedido::novo(Tipo::Regressao, &app.planilha);
    ped.valores = vec![
        utsim_estatistica_app::analise::Valor::Coluna(Some("temperatura".into())),
        utsim_estatistica_app::analise::Valor::Colunas(vec!["tempo".into()]),
    ];
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);
    let img = cap.imagem(3, |ui| app.draw(ui));
    salvar(&img, "estatistica_regressao.png");
}
