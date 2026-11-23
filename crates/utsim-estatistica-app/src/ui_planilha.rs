//! A planilha na tela, como uma planilha comum: uma grade de células sempre disponível
//! (mais linhas e colunas que os dados), clicar e digitar, Enter e Tab andam, Shift e o
//! arraste selecionam, colar do Excel preenche a área, copiar a seleção, cabeçalho com o
//! nome da variável editável (duplo clique), desfazer e refazer. O comportamento fica em
//! [`crate::grade`]; aqui só o desenho e as teclas. Também a lista das planilhas da unidade.

use crate::texto::{fx, tx, vx};
use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::{App, Dialogo};
use crate::grade::{Grade, Pos};
use crate::planilha::{Planilha, Tipo, data, fmt, numero};

const LARGURA: f32 = 104.0;
const ALTURA: f32 = 22.0;
const CABECALHO: f32 = 38.0;
const NUMEROS: f32 = 48.0;
const VERMELHO: Color32 = Color32::from_rgb(230, 90, 80);
const LARANJA: Color32 = Color32::from_rgb(230, 160, 40);

/// As planilhas gravadas na unidade.
pub fn lista(app: &mut App, ui: &mut egui::Ui) {
    ui.heading(tx("ui-planilha-planilhas_da_unidade"));
    if app.lista.is_empty() {
        ui.label(tx("ui-planilha-nenhuma_planilha_ainda_use_arquivo"));
    }
    let mut abrir = None;
    let mut apagar = None;
    egui::Grid::new("lista_planilhas")
        .striped(true)
        .num_columns(3)
        .show(ui, |ui| {
            for (id, nome) in &app.lista {
                ui.label(nome);
                if ui.button(tx("ui-planilha-abrir")).clicked() {
                    abrir = Some(id.clone());
                }
                if utsim_ui_tema::campos::botao_confirmado_com_aviso(
                    ui,
                    tx("ui-planilha-apagar_planilha"),
                    tx("ui-planilha-apagar_planilha_aviso"),
                    ("planilha", id),
                ) {
                    apagar = Some(id.clone());
                }
                ui.end_row();
            }
        });
    if let Some(id) = apagar {
        app.apagar_planilha(&id);
    }
    ui.horizontal(|ui| {
        if ui.button(tx("ui-planilha-nova_planilha")).clicked() {
            app.dialogo = Some(Dialogo::NovaPlanilha {
                nome: String::new(),
            });
        }
        if ui.button(tx("ui-planilha-importar_csv_ou_xlsx")).clicked() {
            app.dialogo = Some(Dialogo::Importar {
                caminho: String::new(),
                abas: Vec::new(),
                aba: 0,
            });
        }
    });
    if let Some(id) = abrir {
        app.pedir_abrir(&id);
    }
}

/// O nome de uma coluna na posição `c`, mesmo virtual.
fn nome_coluna(p: &Planilha, c: usize) -> String {
    p.colunas
        .get(c)
        .map_or_else(|| format!("C{}", c + 1), |x| x.nome.clone())
}

/// A célula não combina com o tipo da coluna.
fn invalida(tipo: Tipo, t: &str) -> bool {
    !t.trim().is_empty()
        && match tipo {
            Tipo::Numero => numero(t).is_none(),
            Tipo::Data => data(t).is_none(),
            Tipo::Texto => false,
        }
}

/// O que um ponto da grade (em coordenadas da tela) acerta.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Alvo {
    Celula(Pos),
    Coluna(usize),
    Linha(usize),
    Canto,
}

struct Geometria {
    /// O canto da grade inteira na tela.
    origem: Pos2,
    /// A parte visível, relativa à origem.
    visivel: Rect,
}

impl Geometria {
    fn celula(&self, p: Pos) -> Rect {
        Rect::from_min_size(
            self.origem
                + Vec2::new(
                    NUMEROS + p.col as f32 * LARGURA,
                    CABECALHO + p.lin as f32 * ALTURA,
                ),
            Vec2::new(LARGURA, ALTURA),
        )
    }

    fn cabecalho(&self, c: usize) -> Rect {
        Rect::from_min_size(
            self.origem + Vec2::new(NUMEROS + c as f32 * LARGURA, self.visivel.min.y),
            Vec2::new(LARGURA, CABECALHO),
        )
    }

    fn numero(&self, l: usize) -> Rect {
        Rect::from_min_size(
            self.origem + Vec2::new(self.visivel.min.x, CABECALHO + l as f32 * ALTURA),
            Vec2::new(NUMEROS, ALTURA),
        )
    }

    fn alvo(&self, p: Pos2, nl: usize, nc: usize) -> Alvo {
        let v = p - self.origem;
        let no_cab = v.y - self.visivel.min.y < CABECALHO;
        let nos_num = v.x - self.visivel.min.x < NUMEROS;
        let col = (((v.x - NUMEROS) / LARGURA).floor().max(0.0) as usize).min(nc - 1);
        let lin = (((v.y - CABECALHO) / ALTURA).floor().max(0.0) as usize).min(nl - 1);
        match (no_cab, nos_num) {
            (true, true) => Alvo::Canto,
            (true, false) => Alvo::Coluna(col),
            (false, true) => Alvo::Linha(lin),
            (false, false) => Alvo::Celula(Pos::new(lin, col)),
        }
    }
}

/// O que a grade pede ao app depois do quadro (mudanças que precisam do app inteiro).
enum Pedido {
    Ordenar(usize, bool),
    Copiar(String),
}

pub fn planilha(app: &mut App, ui: &mut egui::Ui) {
    if app.sessao.unidade.is_none() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(LARANJA, tx("ui-planilha-nenhuma_unidade_aberta_abra_ou"));
            if ui.button(tx("ui-planilha-ir_para_unidade")).clicked() {
                app.tela = crate::app::Tela::Unidade;
            }
        });
    }
    barra(app, ui);
    ui.separator();
    let altura_rodape = 26.0;
    let mut tamanho = ui.available_size();
    tamanho.y = (tamanho.y - altura_rodape).max(120.0);
    ui.allocate_ui(tamanho, |ui| grade(app, ui));
    rodape(app, ui);
    // Os menus do app (Dados, Gráficos) usam a coluna do cursor.
    let c = app.grade.cursor.col;
    app.coluna_sel = (c < app.planilha.colunas.len()).then_some(c);
}

fn barra(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label(tx("ui-planilha-nome"));
        if ui
            .add(egui::TextEdit::singleline(&mut app.planilha.nome).desired_width(220.0))
            .changed()
        {
            app.alterada = true;
        }
        if ui.button(tx("ui-planilha-gravar")).clicked() {
            app.gravar_planilha();
        }
        if ui
            .add_enabled(
                app.grade.pode_desfazer(),
                egui::Button::new(tx("ui-planilha-desfazer")),
            )
            .on_hover_text(tx("ui-planilha-ctrl_z"))
            .clicked()
            && app.grade.desfazer(&mut app.planilha)
        {
            app.alterada = true;
        }
        if ui
            .add_enabled(
                app.grade.pode_refazer(),
                egui::Button::new(tx("ui-planilha-refazer")),
            )
            .on_hover_text(tx("ui-planilha-ctrl_y"))
            .clicked()
            && app.grade.refazer(&mut app.planilha)
        {
            app.alterada = true;
        }
        ui.weak(fx(
            "ui-planilha-origem",
            &[("texto", vx(&app.planilha.origem.texto()))],
        ));
    });
}

/// A linha de baixo: a célula ativa, o tamanho da seleção e as contas dela.
fn rodape(app: &App, ui: &mut egui::Ui) {
    let g = &app.grade;
    let p = &app.planilha;
    let a = g.selecao();
    let mut xs = Vec::new();
    let mut invalidas = 0usize;
    // As contas da seleção custam a cada quadro: só até um tamanho razoável.
    if a.celulas() <= MAX_CONTAS {
        for c in a.col0..=a.col1.min(p.colunas.len().saturating_sub(1)) {
            if c >= p.colunas.len() {
                break;
            }
            for l in a.lin0..=a.lin1.min(p.linhas().saturating_sub(1)) {
                if let Some(v) = numero(p.celula(l, c)) {
                    xs.push(v);
                }
            }
        }
    }
    if let Some(col) = p.colunas.get(g.cursor.col) {
        invalidas = col.celulas.iter().filter(|t| invalida(col.tipo, t)).count();
    }
    ui.horizontal(|ui| {
        ui.weak(fx(
            "ui-planilha-linha",
            &[
                ("col", vx(&nome_coluna(p, g.cursor.col))),
                ("lin", vx(&(g.cursor.lin + 1))),
            ],
        ));
        if a.celulas() > 1 {
            ui.weak(fx(
                "ui-planilha-selecao",
                &[
                    ("lin0", vx(&(a.lin1 - a.lin0 + 1))),
                    ("col0", vx(&(a.col1 - a.col0 + 1))),
                ],
            ));
        }
        if !xs.is_empty() {
            let soma: f64 = xs.iter().sum();
            ui.weak(fx(
                "ui-planilha-n_soma_media",
                &[
                    ("xs", vx(&xs.len())),
                    ("soma", vx(&fmt(soma))),
                    ("xs2", vx(&(fmt(soma / xs.len() as f64)))),
                ],
            ));
        }
        if invalidas > 0 {
            ui.colored_label(
                VERMELHO,
                fx(
                    "ui-planilha-celula_s_desta_coluna_em",
                    &[("invalidas", vx(&invalidas))],
                ),
            );
        }
    });
}

/// Células da seleção somadas no rodapé, no máximo.
const MAX_CONTAS: usize = 200_000;

/// Teclas que a grade e as caixas de edição tratam (o egui não as usa para trocar o foco).
const FILTRO: egui::EventFilter = egui::EventFilter {
    tab: true,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

fn grade(app: &mut App, ui: &mut egui::Ui) {
    let (nl, nc) = Grade::tamanho(&app.planilha);
    let total = Vec2::new(
        NUMEROS + nc as f32 * LARGURA,
        CABECALHO + nl as f32 * ALTURA,
    );
    let mut pedidos: Vec<Pedido> = Vec::new();
    egui::ScrollArea::both()
        .id_salt("grade")
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, visivel| {
            let (rect, resp) = ui.allocate_exact_size(total, Sense::click_and_drag());
            let geo = Geometria {
                origem: rect.min,
                visivel,
            };
            entrada(app, ui, &resp, &geo, nl, nc, &mut pedidos);
            desenhar(app, ui, &geo, nl, nc);
            editor(app, ui, &resp, &geo);
            if app.grade.rolar {
                app.grade.rolar = false;
                let r = geo.celula(app.grade.cursor);
                // Deixa a célula fora do cabeçalho e dos números das linhas.
                ui.scroll_to_rect(
                    r.expand2(Vec2::new(NUMEROS, CABECALHO))
                        .translate(Vec2::new(0.0, 0.0)),
                    None,
                );
            }
        });
    for p in pedidos {
        match p {
            Pedido::Ordenar(c, crescente) => {
                if c < app.planilha.colunas.len() {
                    app.grade.antes_de_mudar(&app.planilha);
                    app.planilha.ordenar(c, crescente);
                    app.alterada = true;
                }
            }
            Pedido::Copiar(t) => ui.ctx().copy_text(t),
        }
    }
}

/// Mouse e teclado da grade.
fn entrada(
    app: &mut App,
    ui: &mut egui::Ui,
    resp: &egui::Response,
    geo: &Geometria,
    nl: usize,
    nc: usize,
    pedidos: &mut Vec<Pedido>,
) {
    let shift = ui.input(|i| i.modifiers.shift);
    let ultima_linha = app.planilha.linhas().max(1) - 1;
    let ultima_coluna = app.planilha.colunas.len().max(1) - 1;
    // Mouse.
    if let Some(p) = resp.interact_pointer_pos() {
        // O arrasto começa onde o botão desceu, não onde passou do limiar de movimento.
        let p = if resp.drag_started() {
            ui.input(|i| i.pointer.press_origin()).unwrap_or(p)
        } else {
            p
        };
        let alvo = geo.alvo(p, nl, nc);
        if resp.drag_started() || resp.clicked() || resp.secondary_clicked() {
            confirmar_cabecalho(app);
            if app.grade.editando.is_some() && app.grade.confirmar(&mut app.planilha, 0, 0) {
                app.alterada = true;
            }
            resp.request_focus();
            let sel = app.grade.selecao();
            match alvo {
                Alvo::Celula(pos) => {
                    // O botão direito dentro da seleção mantém a seleção.
                    if !(resp.secondary_clicked() && sel.contem(pos)) {
                        app.grade.ir(pos, shift);
                        app.grade.rolar = false;
                    }
                }
                Alvo::Coluna(c) => {
                    app.grade.ir(Pos::new(0, c), shift);
                    app.grade.cursor = Pos::new(ultima_linha, c);
                    if !shift {
                        app.grade.ancora = Pos::new(0, c);
                    }
                    app.grade.rolar = false;
                }
                Alvo::Linha(l) => {
                    app.grade.ir(Pos::new(l, 0), shift);
                    app.grade.cursor = Pos::new(l, ultima_coluna);
                    if !shift {
                        app.grade.ancora = Pos::new(l, 0);
                    }
                    app.grade.rolar = false;
                }
                Alvo::Canto => {
                    app.grade.ancora = Pos::new(0, 0);
                    app.grade.cursor = Pos::new(ultima_linha, ultima_coluna);
                }
            }
        } else if resp.dragged()
            && let Alvo::Celula(pos) = alvo
        {
            app.grade.cursor = pos;
        }
        if resp.double_clicked() {
            match alvo {
                Alvo::Celula(_) => app.grade.comecar_edicao(&app.planilha, None),
                Alvo::Coluna(c) => {
                    app.grade.cabecalho = Some((c, nome_coluna(&app.planilha, c)));
                }
                _ => {}
            }
        }
    }
    let mut agiu = false;
    resp.context_menu(|ui| agiu = menu_contexto(app, ui, pedidos));
    if agiu && app.grade.cabecalho.is_none() {
        resp.request_focus();
    }
    // O texto do "Colar" do menu chega depois, talvez antes de a grade ter o foco de volta.
    if app.grade.colar_pendente {
        let texto = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Paste(t) => Some(t.clone()),
                _ => None,
            })
        });
        if let Some(t) = texto {
            app.grade.colar_pendente = false;
            if app.grade.colar(&mut app.planilha, &t).is_some() {
                app.alterada = true;
            }
            return;
        }
    }

    // Teclado: só com a grade em foco e sem editar.
    if !resp.has_focus() || app.grade.editando.is_some() || app.grade.cabecalho.is_some() {
        return;
    }
    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, FILTRO));
    let eventos = ui.input(|i| i.events.clone());
    let g = &mut app.grade;
    let p = &mut app.planilha;
    let mut mudou = false;
    for e in eventos {
        // Começou a digitar: o resto do texto deste quadro vai para a célula, e as teclas
        // (Enter, Tab) ficam para a caixa de edição.
        if let Some(ed) = g.editando.as_mut() {
            match e {
                egui::Event::Text(t) => {
                    ed.push_str(&t);
                    continue;
                }
                _ => break,
            }
        }
        match e {
            egui::Event::Text(t) if !t.chars().all(char::is_control) => {
                g.comecar_edicao(p, Some(t));
            }
            egui::Event::Copy => pedidos.push(Pedido::Copiar(g.copiar(p))),
            egui::Event::Cut => {
                let t = g.copiar(p);
                mudou |= g.apagar(p);
                pedidos.push(Pedido::Copiar(t));
            }
            egui::Event::Paste(t) => mudou |= g.colar(p, &t).is_some(),
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let s = modifiers.shift;
                match key {
                    Key::ArrowUp => g.andar(p, -1, 0, s),
                    Key::ArrowDown => g.andar(p, 1, 0, s),
                    Key::ArrowLeft => g.andar(p, 0, -1, s),
                    Key::ArrowRight => g.andar(p, 0, 1, s),
                    Key::Enter => g.andar(p, if s { -1 } else { 1 }, 0, false),
                    Key::Tab => g.andar(p, 0, if s { -1 } else { 1 }, false),
                    Key::PageDown => g.andar(p, 20, 0, s),
                    Key::PageUp => g.andar(p, -20, 0, s),
                    Key::Home => g.ir(
                        Pos::new(if modifiers.command { 0 } else { g.cursor.lin }, 0),
                        s,
                    ),
                    Key::F2 => g.comecar_edicao(p, None),
                    Key::Escape => g.ancora = g.cursor,
                    Key::Delete => mudou |= g.apagar(p),
                    Key::Backspace => g.comecar_edicao(p, Some(String::new())),
                    Key::Z if modifiers.command && s => mudou |= g.refazer(p),
                    Key::Z if modifiers.command => mudou |= g.desfazer(p),
                    Key::Y if modifiers.command => mudou |= g.refazer(p),
                    Key::A if modifiers.command => {
                        g.ancora = Pos::new(0, 0);
                        g.cursor = Pos::new(ultima_linha, ultima_coluna);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if mudou {
        app.alterada = true;
    }
}

/// Devolve se um item foi escolhido (a grade pega o foco de volta).
fn menu_contexto(app: &mut App, ui: &mut egui::Ui, pedidos: &mut Vec<Pedido>) -> bool {
    let col = app.grade.cursor.col;
    let existe = col < app.planilha.colunas.len();
    let mut mudou = false;
    let mut agiu = false;
    if ui.button(tx("ui-planilha-copiar_ctrl_c")).clicked() {
        pedidos.push(Pedido::Copiar(app.grade.copiar(&app.planilha)));
        agiu = true;
        ui.close();
    }
    if ui.button(tx("ui-planilha-recortar_ctrl_x")).clicked() {
        pedidos.push(Pedido::Copiar(app.grade.copiar(&app.planilha)));
        mudou |= app.grade.apagar(&mut app.planilha);
        agiu = true;
        ui.close();
    }
    if ui.button(tx("ui-planilha-colar_ctrl_v")).clicked() {
        app.grade.colar_pendente = true;
        agiu = true;
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        ui.close();
    }
    if ui.button(tx("ui-planilha-apagar_delete")).clicked() {
        mudou |= app.grade.apagar(&mut app.planilha);
        agiu = true;
        ui.close();
    }
    ui.separator();
    if ui.button(tx("ui-planilha-inserir_linha_acima")).clicked() {
        let lin = app.grade.selecao().lin0;
        mudou |= app.grade.inserir_linha(&mut app.planilha, lin);
        agiu = true;
        ui.close();
    }
    if ui
        .button(tx("ui-planilha-remover_linhas_da_selecao"))
        .clicked()
    {
        mudou |= app.grade.remover_linhas(&mut app.planilha);
        agiu = true;
        ui.close();
    }
    if ui
        .button(tx("ui-planilha-inserir_coluna_a_esquerda"))
        .clicked()
    {
        let c = app.grade.selecao().col0;
        mudou |= app.grade.inserir_coluna(&mut app.planilha, c);
        agiu = true;
        ui.close();
    }
    if ui
        .button(tx("ui-planilha-remover_colunas_da_selecao"))
        .clicked()
    {
        mudou |= app.grade.remover_colunas(&mut app.planilha);
        agiu = true;
        ui.close();
    }
    ui.separator();
    if ui.button(tx("ui-planilha-renomear_coluna")).clicked() {
        app.grade.cabecalho = Some((col, nome_coluna(&app.planilha, col)));
        ui.close();
    }
    ui.add_enabled_ui(existe, |ui| {
        ui.menu_button(tx("ui-planilha-tipo_da_coluna"), |ui| {
            if ui
                .button(tx("ui-planilha-automatico_pelos_valores"))
                .clicked()
            {
                app.grade.tipo_automatico(&mut app.planilha, col);
                mudou = true;
                ui.close();
            }
            for t in Tipo::TODOS {
                if ui.button(t.nome()).clicked() {
                    app.grade.fixar_tipo(&mut app.planilha, col, t);
                    mudou = true;
                    ui.close();
                }
            }
        });
        if ui.button(tx("ui-planilha-ordenar_crescente")).clicked() {
            pedidos.push(Pedido::Ordenar(col, true));
            agiu = true;
            ui.close();
        }
        if ui.button(tx("ui-planilha-ordenar_decrescente")).clicked() {
            pedidos.push(Pedido::Ordenar(col, false));
            agiu = true;
            ui.close();
        }
    });
    if mudou {
        app.alterada = true;
    }
    agiu || mudou
}

fn confirmar_cabecalho(app: &mut App) {
    if let Some((c, nome)) = app.grade.cabecalho.take() {
        let antes = app.planilha.colunas.len();
        let nome_antes = app.planilha.colunas.get(c).map(|x| x.nome.clone());
        match app.grade.renomear(&mut app.planilha, c, &nome) {
            Ok(()) => {
                let depois = app.planilha.colunas.get(c).map(|x| x.nome.clone());
                if app.planilha.colunas.len() != antes || depois != nome_antes {
                    app.alterada = true;
                }
            }
            Err(e) => app.sessao.falhar(e),
        }
    }
}

fn desenhar(app: &App, ui: &egui::Ui, geo: &Geometria, nl: usize, nc: usize) {
    let p = &app.planilha;
    let g = &app.grade;
    let v = ui.visuals();
    let pintor = ui.painter_at(Rect::from_min_size(
        geo.origem + geo.visivel.min.to_vec2(),
        geo.visivel.size(),
    ));
    let linha = Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color);
    let fundo_cab = v.faint_bg_color;
    let realce = v.selection.bg_fill.gamma_multiply(0.35);
    let destaque = v.selection.stroke.color;
    let texto = v.text_color();
    let fraco = v.weak_text_color();
    let fonte = FontId::proportional(13.0);
    let pequena = FontId::proportional(10.5);

    let l0 = (((geo.visivel.min.y - CABECALHO) / ALTURA).floor().max(0.0)) as usize;
    let l1 = (((geo.visivel.max.y - CABECALHO) / ALTURA).ceil().max(0.0) as usize).min(nl);
    let c0 = (((geo.visivel.min.x - NUMEROS) / LARGURA).floor().max(0.0)) as usize;
    let c1 = (((geo.visivel.max.x - NUMEROS) / LARGURA).ceil().max(0.0) as usize).min(nc);
    let sel = g.selecao();
    // Células.
    for l in l0..l1 {
        for c in c0..c1 {
            let pos = Pos::new(l, c);
            let r = geo.celula(pos);
            if sel.contem(pos) && sel.celulas() > 1 {
                pintor.rect_filled(r, 0.0, realce);
            }
            pintor.rect_stroke(r, 0.0, linha, egui::StrokeKind::Inside);
            let t = p.celula(l, c);
            if t.is_empty() {
                continue;
            }
            let tipo = p.colunas.get(c).map_or(Tipo::Texto, |x| x.tipo);
            let cor = if invalida(tipo, t) { VERMELHO } else { texto };
            let (ancora, x) = if tipo == Tipo::Numero && numero(t).is_some() {
                (Align2::RIGHT_CENTER, r.right() - 5.0)
            } else {
                (Align2::LEFT_CENTER, r.left() + 5.0)
            };
            let pc = pintor.with_clip_rect(r.shrink(1.0).intersect(pintor.clip_rect()));
            pc.text(Pos2::new(x, r.center().y), ancora, t, fonte.clone(), cor);
        }
    }
    // O cursor.
    let rc = geo.celula(g.cursor);
    pintor.rect_stroke(
        rc,
        0.0,
        Stroke::new(2.0, destaque),
        egui::StrokeKind::Inside,
    );
    // Números das linhas (fixos à esquerda).
    for l in l0..l1 {
        let r = geo.numero(l);
        let na_sel = (sel.lin0..=sel.lin1).contains(&l);
        pintor.rect_filled(r, 0.0, if na_sel { realce } else { fundo_cab });
        pintor.rect_stroke(r, 0.0, linha, egui::StrokeKind::Inside);
        let cor = if l < p.linhas() { texto } else { fraco };
        pintor.text(
            r.center(),
            Align2::CENTER_CENTER,
            (l + 1).to_string(),
            pequena.clone(),
            cor,
        );
    }
    // Cabeçalho (fixo em cima): nome da variável e tipo.
    for c in c0..c1 {
        let r = geo.cabecalho(c);
        let na_sel = (sel.col0..=sel.col1).contains(&c);
        pintor.rect_filled(r, 0.0, if na_sel { realce } else { fundo_cab });
        pintor.rect_stroke(r, 0.0, linha, egui::StrokeKind::Inside);
        let pc = pintor.with_clip_rect(r.shrink(1.0).intersect(pintor.clip_rect()));
        match p.colunas.get(c) {
            Some(col) => {
                pc.text(
                    Pos2::new(r.center().x, r.top() + 12.0),
                    Align2::CENTER_CENTER,
                    &col.nome,
                    FontId::proportional(13.0),
                    texto,
                );
                let tipo = if col.tipo_fixo {
                    fx("ui-planilha-fixo", &[("nome", vx(&col.tipo.nome()))])
                } else {
                    col.tipo.nome().to_string()
                };
                pc.text(
                    Pos2::new(r.center().x, r.bottom() - 9.0),
                    Align2::CENTER_CENTER,
                    tipo,
                    pequena.clone(),
                    fraco,
                );
            }
            None => {
                pc.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("C{}", c + 1),
                    FontId::proportional(12.0),
                    fraco,
                );
            }
        }
    }
    // Canto.
    let canto = Rect::from_min_size(
        geo.origem + geo.visivel.min.to_vec2(),
        Vec2::new(NUMEROS, CABECALHO),
    );
    pintor.rect_filled(canto, 0.0, fundo_cab);
    pintor.rect_stroke(canto, 0.0, linha, egui::StrokeKind::Inside);
}

/// A caixa de texto sobre a célula ou o cabeçalho em edição.
fn editor(app: &mut App, ui: &mut egui::Ui, grade: &egui::Response, geo: &Geometria) {
    // Nome da coluna no cabeçalho.
    if let Some((c, mut nome)) = app.grade.cabecalho.take() {
        let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let r = geo.cabecalho(c).shrink(2.0);
        let id = egui::Id::new(("grade_cabecalho", c));
        let te = ui.put(
            r,
            egui::TextEdit::singleline(&mut nome)
                .id(id)
                .event_filter(FILTRO)
                .horizontal_align(egui::Align::Center),
        );
        if !te.has_focus() && !te.lost_focus() {
            te.request_focus();
        }
        if esc {
            grade.request_focus();
            return;
        }
        app.grade.cabecalho = Some((c, nome));
        if enter || te.lost_focus() {
            confirmar_cabecalho(app);
            grade.request_focus();
        }
        return;
    }
    // Conteúdo da célula.
    let Some(mut t) = app.grade.editando.take() else {
        return;
    };
    let teclas = ui.input_mut(|i| {
        let mut k = None;
        // Com Shift antes: consume_key sem modificador também aceita o Shift a mais.
        for (m, key, dl, dc) in [
            (egui::Modifiers::SHIFT, Key::Enter, -1isize, 0isize),
            (egui::Modifiers::NONE, Key::Enter, 1, 0),
            (egui::Modifiers::SHIFT, Key::Tab, 0, -1),
            (egui::Modifiers::NONE, Key::Tab, 0, 1),
        ] {
            if k.is_none() && i.consume_key(m, key) {
                k = Some((dl, dc));
            }
        }
        (k, i.consume_key(egui::Modifiers::NONE, Key::Escape))
    });
    let r = geo.celula(app.grade.cursor);
    let id = egui::Id::new("grade_editor");
    let te = ui.put(
        r.shrink(1.0),
        egui::TextEdit::singleline(&mut t)
            .id(id)
            .event_filter(FILTRO)
            .frame(egui::Frame::NONE)
            .margin(Vec2::new(4.0, 2.0)),
    );
    if !te.has_focus() && !te.lost_focus() {
        te.request_focus();
    }
    if te.gained_focus() {
        // Cursor no fim do texto (digitar por cima começa com a primeira letra).
        if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), id) {
            let fim = egui::text::CCursor::new(t.chars().count());
            s.cursor
                .set_char_range(Some(egui::text::CCursorRange::one(fim)));
            s.store(ui.ctx(), id);
        }
    }
    if teclas.1 {
        app.grade.cancelar();
        grade.request_focus();
        return;
    }
    app.grade.editando = Some(t);
    let andar = match teclas.0 {
        Some(d) => Some(d),
        None if te.lost_focus() => Some((0, 0)),
        None => None,
    };
    if let Some((dl, dc)) = andar {
        if app.grade.confirmar(&mut app.planilha, dl, dc) {
            app.alterada = true;
        }
        if teclas.0.is_some() {
            grade.request_focus();
        }
    }
}
