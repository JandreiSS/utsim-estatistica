//! A grade da planilha sem janela: clique, digitar, Enter, Tab, colar e desfazer chegam
//! como eventos do egui, quadro a quadro, como chegariam do teclado.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use utsim_estatistica_app::app::{App, Tela};
use utsim_estatistica_app::grade::Pos;
use utsim_estatistica_app::planilha::Planilha;

fn quadro(app: &mut App, ctx: &egui::Context, eventos: Vec<Event>) {
    let entrada = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
        events: eventos,
        ..RawInput::default()
    };
    let mut saida = ctx.run_ui(entrada, |ui| app.draw(ui));
    saida.textures_delta.clear();
}

fn tecla(key: Key, modifiers: Modifiers) -> Vec<Event> {
    vec![
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        },
        Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers,
        },
    ]
}

fn clicar(app: &mut App, ctx: &egui::Context, p: Pos2) {
    quadro(app, ctx, vec![Event::PointerMoved(p)]);
    quadro(
        app,
        ctx,
        vec![Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    quadro(
        app,
        ctx,
        vec![Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    quadro(app, ctx, Vec::new());
}

#[test]
fn digitar_andar_colar_e_desfazer() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut app = App::new(Some(dir.path().join("cfg.json")));
    app.abrir_apps = false;
    app.planilha = Planilha::nova("t", 0);
    app.tela = Tela::Planilha;
    quadro(&mut app, &ctx, Vec::new());
    quadro(&mut app, &ctx, Vec::new());

    // Um clique no meio da grade escolhe uma célula e dá o foco à grade.
    clicar(&mut app, &ctx, Pos2::new(400.0, 400.0));
    let c0 = app.grade.cursor;
    assert!(app.grade.editando.is_none());

    // Digitar começa a edição; Enter grava e desce.
    quadro(&mut app, &ctx, vec![Event::Text("12".into())]);
    assert_eq!(app.grade.editando.as_deref(), Some("12"));
    quadro(&mut app, &ctx, Vec::new());
    quadro(&mut app, &ctx, tecla(Key::Enter, Modifiers::NONE));
    quadro(&mut app, &ctx, Vec::new());
    assert_eq!(app.planilha.celula(c0.lin, c0.col), "12");
    assert_eq!(app.grade.cursor, Pos::new(c0.lin + 1, c0.col));
    assert!(app.planilha.linhas() > c0.lin, "a linha nasceu sozinha");

    // Tab grava e anda para a direita, e a grade continua com o teclado.
    quadro(&mut app, &ctx, vec![Event::Text("a".into())]);
    quadro(&mut app, &ctx, Vec::new());
    quadro(&mut app, &ctx, tecla(Key::Tab, Modifiers::NONE));
    quadro(&mut app, &ctx, Vec::new());
    assert_eq!(app.planilha.celula(c0.lin + 1, c0.col), "a");
    assert_eq!(app.grade.cursor, Pos::new(c0.lin + 1, c0.col + 1));
    quadro(&mut app, &ctx, vec![Event::Text("b".into())]);
    assert_eq!(
        app.grade.editando.as_deref(),
        Some("b"),
        "depois do Tab as teclas ainda chegam à grade"
    );
    quadro(&mut app, &ctx, Vec::new());
    // Shift+Enter grava e sobe.
    quadro(&mut app, &ctx, tecla(Key::Enter, Modifiers::SHIFT));
    quadro(&mut app, &ctx, Vec::new());
    assert_eq!(app.planilha.celula(c0.lin + 1, c0.col + 1), "b");
    assert_eq!(app.grade.cursor, Pos::new(c0.lin, c0.col + 1));

    // Colar do Excel preenche a área a partir do cursor.
    quadro(&mut app, &ctx, vec![Event::Paste("1\t2\n3\t4\n".into())]);
    quadro(&mut app, &ctx, Vec::new());
    let (l, c) = (c0.lin, c0.col + 1);
    assert_eq!(app.planilha.celula(l, c), "1");
    assert_eq!(app.planilha.celula(l + 1, c + 1), "4");

    // Ctrl+Z desfaz a colagem (o "b" volta).
    quadro(&mut app, &ctx, tecla(Key::Z, Modifiers::COMMAND));
    quadro(&mut app, &ctx, Vec::new());
    assert_eq!(app.planilha.celula(l + 1, c), "b");
    assert_eq!(app.planilha.celula(l, c), "");

    // Copiar a seleção manda o texto para a área de transferência.
    app.grade.ancora = Pos::new(c0.lin, c0.col);
    app.grade.cursor = Pos::new(c0.lin + 1, c0.col + 1);
    let mut saida = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
            events: vec![Event::Copy],
            ..RawInput::default()
        },
        |ui| app.draw(ui),
    );
    saida.textures_delta.clear();
    let copiado = saida.platform_output.commands.iter().find_map(|c| match c {
        egui::OutputCommand::CopyText(t) => Some(t.clone()),
        _ => None,
    });
    assert_eq!(copiado.as_deref(), Some("12\t\na\tb\n"));
}
