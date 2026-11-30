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

/// Colar do Excel com cabeçalho dá nome às colunas; abrir outra planilha com mudanças não
/// gravadas pergunta antes; apagar uma planilha pede confirmação.
#[test]
fn colar_cabecalho_trocar_e_apagar() {
    use utsim_estatistica_app::app::Dialogo;
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Laboratório", "Ana")
    );
    app.nova_planilha("Diâmetros");
    let texto = "Máquina\tDiâmetro (mm)\r\nA\t10,02\r\nB\t9,98\r\nA\t10,05\r\n";
    assert!(app.grade.colar(&mut app.planilha, texto).is_some());
    assert_eq!(app.planilha.colunas[1].nome, "Diâmetro (mm)");
    assert!(app.gravar_planilha());
    let primeira = app.planilha.id.clone();
    app.nova_planilha("Outra");
    app.planilha.definir(0, 0, "1");
    app.pedir_abrir(&primeira);
    assert_eq!(
        app.dialogo,
        Some(Dialogo::TrocarPlanilha {
            id: primeira.clone()
        })
    );
    let ctx = Context::default();
    let mut cap = Captura::new(ctx.clone(), vec2(1280.0, 620.0));
    let mut fotos = vec![(
        "estatistica_trocar_planilha",
        cap.imagem(3, |ui| app.draw(ui)),
    )];
    app.dialogo = None;
    app.abrir_planilha(&primeira);
    fotos.push((
        "estatistica_cabecalho_colado",
        cap.imagem(3, |ui| app.draw(ui)),
    ));
    app.tela = Tela::Unidade;
    ctx.data_mut(|d| {
        d.insert_temp(
            eframe::egui::Id::new(("utsim_botao_confirmado", ("planilha", &primeira))),
            true,
        )
    });
    fotos.push((
        "estatistica_apagar_planilha",
        cap.imagem(3, |ui| app.draw(ui)),
    ));
    app.apagar_planilha(&primeira);
    assert!(app.lista.iter().all(|(i, _)| i != &primeira));
    assert!(app.planilha.id.is_empty() && app.alterada);
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        for (nome, img) in &fotos {
            img.salvar_png(&d.join(format!("{nome}.png"))).unwrap();
        }
    }
}

/// O projeto Gêmeo Digital: a janela de abrir a gravação, a planilha "real e simulado" do
/// exemplo e o resultado da comparação.
#[test]
fn gemeo_janela_planilha_e_resultado() {
    use utsim_estatistica_app::app::Dialogo;
    use utsim_estatistica_app::gemeo::{Abrir, Leitura};
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    assert!(
        app.sessao
            .criar(&dir.path().join("unidade"), "Linha 1", "Ana")
    );
    let gravacoes = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("examples")
        .join("gemeo")
        .join("gravacoes");
    let abrir = Abrir {
        gravacao: gravacoes.display().to_string(),
        leitura: Leitura::RealSimulado,
        ..Abrir::default()
    };
    let mut cap = Captura::new(Context::default(), vec2(1280.0, 820.0));
    app.tela = Tela::Planilha;
    app.dialogo = Some(Dialogo::Gemeo(abrir.clone()));
    let mut fotos = vec![("estatistica_gemeo_abrir", cap.imagem(12, |ui| app.draw(ui)))];
    app.dialogo = None;
    assert!(app.abrir_gemeo(&abrir), "{}", app.sessao.mensagem);
    fotos.push((
        "estatistica_gemeo_planilha",
        cap.imagem(3, |ui| app.draw(ui)),
    ));
    let ped = Pedido::novo(Tipo::RealSimulado, &app.planilha);
    app.dialogo = Some(Dialogo::Analise(ped.clone()));
    fotos.push((
        "estatistica_gemeo_formulario",
        cap.imagem(3, |ui| app.draw(ui)),
    ));
    app.dialogo = None;
    assert!(app.executar(&ped), "{}", app.sessao.mensagem);
    fotos.push((
        "estatistica_gemeo_resultado",
        cap.imagem(3, |ui| app.draw(ui)),
    ));
    app.dialogo = Some(Dialogo::GemeoAoVivo {
        endereco: utsim_estatistica_app::gemeo::PAINEL_PADRAO.into(),
    });
    fotos.push((
        "estatistica_gemeo_ao_vivo",
        cap.imagem(3, |ui| app.draw(ui)),
    ));
    for (nome, img) in &fotos {
        let mut cores = std::collections::BTreeSet::new();
        for y in (0..img.height).step_by(9) {
            for x in (0..img.width).step_by(9) {
                cores.insert(img.pixel(x, y));
            }
        }
        assert!(cores.len() > 12, "{nome}: a tela quase não pintou nada");
    }
    if let Some(d) = std::env::var_os("UTSIM_CAPTURAS") {
        let d = std::path::PathBuf::from(d);
        std::fs::create_dir_all(&d).unwrap();
        for (nome, img) in &fotos {
            img.salvar_png(&d.join(format!("{nome}.png"))).unwrap();
        }
    }
}
