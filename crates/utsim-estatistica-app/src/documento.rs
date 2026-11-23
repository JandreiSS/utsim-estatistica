//! Começar sem pasta e salvar depois (`utsim_ui_tema::documento`).
//!
//! O app abre num estudo em branco: uma unidade-rascunho numa pasta interna do perfil
//! (`rascunhos/`), que funciona como qualquer unidade (planilhas, histórico, relatórios),
//! então dá para colar, importar e rodar análises sem ter criado pasta nenhuma. "Salvar"
//! copia o rascunho inteiro para a pasta escolhida, com o nome dado, e passa a trabalhar
//! nela; o rascunho é apagado. Criar uma unidade vazia no Início com trabalho no rascunho
//! faz o mesmo. Fechar, começar outro estudo ou abrir uma unidade com trabalho por salvar
//! passa pela [`Guarda`] ("Salvar / Não salvar / Cancelar").
//!
//! Numa unidade de verdade, a chave "Salvamento automático" (ligada por padrão, guardada por
//! unidade) grava a planilha aberta sozinha; desligada, só no Salvar (Ctrl+S), e a guarda
//! pergunta ao fechar com a planilha mudada.

use std::path::{Path, PathBuf};

use eframe::egui;
use serde::{Deserialize, Serialize};
use utsim_posto::Unidade;
use utsim_ui_tema::arquivos;
use utsim_ui_tema::documento::{self, Clique, Evento, Guarda, Pedido, Situacao};

use crate::app::{App, Tela};
use crate::texto::{fx, tx, vx};
use utsim_ui_tema::texto::tx as tema_tx;

/// O que espera a resposta de "Salvar / Não salvar / Cancelar".
#[derive(Clone, Debug, PartialEq)]
pub enum Depois {
    /// Começar um estudo em branco.
    Novo,
    /// Abrir a unidade desta pasta.
    Abrir(PathBuf),
}

/// A janela do "Salvar como": o nome do estudo e a pasta onde a dele será criada.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SalvarComo {
    pub nome: String,
    pub pasta: String,
}

impl SalvarComo {
    /// A pasta que o Salvar vai criar (`pasta/nome`, sem caracteres que o Windows recusa).
    pub fn destino(&self) -> Option<PathBuf> {
        let nome = self.nome.trim();
        if nome.is_empty() || self.pasta.trim().is_empty() {
            return None;
        }
        let limpo: String = nome
            .chars()
            .map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c })
            .collect();
        Some(PathBuf::from(self.pasta.trim().trim_matches('"')).join(limpo.trim()))
    }
}

/// As unidades com o salvamento automático desligado (o padrão é ligado), ao lado da
/// configuração do app.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Preferencias {
    #[serde(default)]
    sem_automatico: Vec<String>,
}

/// O estado do documento guardado no [`App`].
#[derive(Debug, Default)]
pub struct Documento {
    pub guarda: Guarda<Depois>,
    /// A pasta da unidade-rascunho criada por este app (vale enquanto for a aberta).
    pub rascunho: Option<PathBuf>,
    pub salvar_como: Option<SalvarComo>,
    /// A chave "Salvamento automático" da unidade aberta.
    pub automatico: bool,
    /// O título posto na janela por último.
    titulo: String,
    /// Quando a planilha mudou (tempo do egui), para gravar sozinha um pouco depois.
    mudou_em: Option<f64>,
}

/// Quanto esperar depois da última mudança para gravar sozinho (segundos).
const ESPERA: f64 = 1.0;

/// Copia uma pasta inteira, sem passar por cima do que já existe em `para`.
pub fn copiar_pasta(de: &Path, para: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(para)?;
    for e in std::fs::read_dir(de)? {
        let e = e?;
        let (o, d) = (e.path(), para.join(e.file_name()));
        if o.is_dir() {
            copiar_pasta(&o, &d)?;
        } else if !d.exists() {
            std::fs::copy(&o, &d)?;
        }
    }
    Ok(())
}

impl App {
    /// A pasta dos rascunhos: ao lado da configuração do app, ou na pasta temporária.
    fn pasta_rascunhos(&self) -> PathBuf {
        self.sessao
            .arquivo_config()
            .and_then(Path::parent)
            .map_or_else(
                || std::env::temp_dir().join("utsim-rascunhos"),
                |d| d.join("rascunhos"),
            )
    }

    fn arquivo_preferencias(&self) -> Option<PathBuf> {
        self.sessao
            .arquivo_config()
            .map(|c| c.with_file_name("estatistica-documento.json"))
    }

    fn preferencias(&self) -> Preferencias {
        self.arquivo_preferencias()
            .and_then(|a| std::fs::read_to_string(a).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// A unidade aberta é o rascunho deste app (ainda não foi salva em lugar nenhum).
    pub fn em_rascunho(&self) -> bool {
        match (&self.doc.rascunho, &self.sessao.unidade) {
            (Some(r), Some(u)) => u.raiz() == r,
            _ => false,
        }
    }

    /// O nome do autor: o guardado, ou o usuário do sistema.
    pub(crate) fn autor_ou_usuario(&self) -> String {
        let a = self.sessao.config.autor.trim();
        if a.is_empty() {
            std::env::var("USERNAME")
                .or_else(|_| std::env::var("USER"))
                .unwrap_or_else(|_| "anonimo".into())
        } else {
            a.to_string()
        }
    }

    /// Começa um estudo em branco: uma unidade-rascunho nova, com uma planilha vazia na
    /// tela. O rascunho anterior, se ainda aberto, é descartado.
    pub fn comecar_rascunho(&mut self) -> bool {
        self.descartar_rascunho();
        let raiz = self
            .pasta_rascunhos()
            .join(format!("estatistica-{}", utsim_posto::pasta::novo_id()));
        let autor = self.autor_ou_usuario();
        match Unidade::criar(&raiz, tx("app-estudo_sem_nome"), &autor) {
            Ok(u) => {
                self.sessao.unidade = Some(u);
                self.sessao.mudou();
                self.doc.rascunho = Some(raiz);
                self.doc.automatico = false;
                self.doc.mudou_em = None;
                self.planilha = crate::planilha::Planilha::nova(tx("app-planilha_1"), 30);
                self.alterada = false;
                self.atual = None;
                self.marcadas.clear();
                self.coluna_sel = None;
                self.grade = crate::grade::Grade::default();
                self.tela = Tela::Planilha;
                self.recarregar_lista();
                true
            }
            Err(e) => {
                self.sessao.falhar(e.to_string());
                false
            }
        }
    }

    /// Apaga a pasta do rascunho deste app (o que estava nela foi salvo ou descartado).
    fn descartar_rascunho(&mut self) {
        if let Some(r) = self.doc.rascunho.take() {
            if self.sessao.unidade.as_ref().is_some_and(|u| u.raiz() == r) {
                self.sessao.fechar();
            }
            let _ = std::fs::remove_dir_all(&r);
        }
    }

    /// A planilha aberta tem alguma célula preenchida.
    fn planilha_tem_dados(&self) -> bool {
        self.planilha
            .colunas
            .iter()
            .any(|c| c.celulas.iter().any(|x| !x.trim().is_empty()))
    }

    /// Há trabalho que fechar agora perderia: no rascunho, qualquer planilha, análise ou
    /// dado digitado; numa unidade, a planilha mudada com o salvamento automático desligado.
    pub fn nao_salvo(&self) -> bool {
        if self.em_rascunho() {
            let gravado = self
                .sessao
                .unidade
                .as_ref()
                .is_some_and(|u| u.total_operacoes() > 0);
            return gravado
                || !self.lista.is_empty()
                || (self.alterada && self.planilha_tem_dados());
        }
        self.sessao.unidade.is_some() && self.alterada && !self.doc.automatico
    }

    /// Pede uma ação que tira o estudo de agora da tela: com trabalho por salvar, pergunta.
    pub fn pedir_documento(&mut self, acao: Depois) {
        if let Some(a) = self.doc.guarda.pedir(self.nao_salvo(), acao) {
            self.fazer(Pedido::Acao(a));
        }
    }

    /// Faz o que esperava a resposta do "não salvo" (ou o que não precisava perguntar).
    fn fazer(&mut self, p: Pedido<Depois>) {
        match p {
            Pedido::Fechar => {}
            Pedido::Acao(Depois::Novo) => {
                self.comecar_rascunho();
            }
            Pedido::Acao(Depois::Abrir(pasta)) => {
                self.descartar_rascunho();
                let autor = self.autor_ou_usuario();
                if self.sessao.abrir(&pasta, &autor) {
                    self.depois_de_abrir();
                }
            }
        }
    }

    /// Uma unidade de verdade acabou de abrir: a chave dela, a lista e a planilha em branco.
    pub(crate) fn depois_de_abrir(&mut self) {
        self.doc.automatico = self.sessao.unidade.as_ref().is_none_or(|u| {
            let chave = u.raiz().display().to_string();
            !self.preferencias().sem_automatico.contains(&chave)
        });
        self.planilha = crate::planilha::Planilha::nova(tx("app-planilha_1"), 30);
        self.alterada = false;
        self.atual = None;
        self.marcadas.clear();
        self.recarregar_lista();
        self.tela = Tela::Planilha;
    }

    /// Liga ou desliga o salvamento automático. No rascunho, ligar abre o Salvar (para pedir
    /// nome e pasta). A escolha fica guardada para esta unidade.
    pub fn definir_automatico(&mut self, ligado: bool) {
        if self.em_rascunho() {
            if ligado {
                self.salvar();
            }
            return;
        }
        let Some(chave) = self
            .sessao
            .unidade
            .as_ref()
            .map(|u| u.raiz().display().to_string())
        else {
            return;
        };
        self.doc.automatico = ligado;
        let mut p = self.preferencias();
        p.sem_automatico.retain(|c| *c != chave);
        if !ligado {
            p.sem_automatico.push(chave);
        }
        if let Some(a) = self.arquivo_preferencias()
            && let Ok(t) = serde_json::to_string_pretty(&p)
        {
            let _ = std::fs::write(a, t);
        }
        if ligado && self.alterada {
            self.gravar_planilha();
        }
    }

    /// Salvar (Ctrl+S): numa unidade, grava a planilha agora; no rascunho, pergunta o nome e
    /// a pasta.
    pub fn salvar(&mut self) {
        if self.em_rascunho() {
            self.salvar_como();
            return;
        }
        if self.sessao.unidade.is_none() {
            self.doc.guarda.cancelar();
            return;
        }
        let ok = !self.alterada || self.gravar_planilha();
        if ok {
            self.sessao.avisar(tema_tx("documento-salvo"));
            self.seguir_depois_de_salvar(None);
        } else {
            self.doc.guarda.cancelar();
        }
    }

    /// Salvar como (Ctrl+Shift+S): abre a janela do nome e da pasta.
    pub fn salvar_como(&mut self) {
        let pasta = self
            .sessao
            .unidade
            .as_ref()
            .filter(|_| !self.em_rascunho())
            .and_then(|u| u.raiz().parent().map(Path::to_path_buf))
            .or_else(arquivos::documentos)
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let nome = if self.em_rascunho() {
            String::new()
        } else {
            self.sessao
                .unidade
                .as_ref()
                .map(|u| u.manifesto.nome.clone())
                .unwrap_or_default()
        };
        self.doc.salvar_como = Some(SalvarComo { nome, pasta });
    }

    /// Salva o estudo de agora numa pasta nova (`destino`) com o nome dado e passa a
    /// trabalhar nela. Uma pasta que já tem unidade não é sobrescrita.
    pub fn salvar_em(&mut self, destino: &Path, nome: &str) -> bool {
        let nome = nome.trim();
        let Some(origem) = self.sessao.unidade.as_ref().map(|u| u.raiz().to_path_buf()) else {
            return false;
        };
        if nome.is_empty() {
            self.sessao.falhar(tx("app-de_um_nome_ao_estudo"));
            return false;
        }
        let ocupada = Unidade::eh_unidade(destino)
            || std::fs::read_dir(destino).is_ok_and(|mut d| d.next().is_some());
        if ocupada || destino == origem {
            self.sessao.falhar(fx(
                "app-pasta_ocupada",
                &[("pasta", vx(&destino.display()))],
            ));
            return false;
        }
        // A planilha da tela vai junto, gravada na unidade de agora antes da cópia.
        if (self.alterada && self.planilha_tem_dados()) && !self.gravar_planilha() {
            return false;
        }
        if let Err(e) = copiar_pasta(&origem, destino) {
            self.sessao.falhar(fx(
                "app-nao_salvou",
                &[("pasta", vx(&destino.display())), ("e", vx(&e))],
            ));
            return false;
        }
        let era_rascunho = self.em_rascunho();
        let autor = self.autor_ou_usuario();
        let (planilha, alterada, atual, tela) = (
            self.planilha.clone(),
            self.alterada,
            self.atual.take(),
            self.tela,
        );
        if era_rascunho {
            self.descartar_rascunho();
        }
        if !self.sessao.abrir(destino, &autor) {
            return false;
        }
        if let Some(u) = self.sessao.unidade.as_mut() {
            u.manifesto.nome = nome.to_string();
            if let Err(e) = u.gravar_manifesto() {
                self.sessao.falhar(e.to_string());
            }
        }
        self.depois_de_abrir();
        // O que estava na tela continua: a planilha (agora com o mesmo id na pasta nova) e o
        // resultado.
        self.planilha = planilha;
        self.alterada = alterada && !self.planilha_tem_dados();
        self.atual = atual;
        self.tela = if tela == Tela::Unidade {
            Tela::Planilha
        } else {
            tela
        };
        self.sessao
            .avisar(fx("app-salvo_em", &[("pasta", vx(&destino.display()))]));
        true
    }

    /// Depois de salvar: segue o que esperava (novo, abrir) ou fecha a janela.
    fn seguir_depois_de_salvar(&mut self, ctx: Option<&egui::Context>) {
        match self.doc.guarda.salvou() {
            Some(Pedido::Fechar) => {
                if let Some(c) = ctx {
                    self.doc.guarda.fechar_agora(c);
                } else {
                    self.fechar_janela = true;
                }
            }
            Some(p) => self.fazer(p),
            None => {}
        }
    }

    /// A resposta à pergunta "Salvar / Não salvar / Cancelar" (também para os testes).
    pub fn responder_nao_salvo(&mut self, r: documento::Resposta) {
        match self.doc.guarda.responder(r) {
            Some(Evento::Salvar) => self.salvar(),
            Some(Evento::Seguir(p)) => self.fazer(p),
            None => {}
        }
    }

    /// No Início, com o rascunho aberto, a tela inicial trabalha como se não houvesse
    /// unidade (abrir, criar, recentes). Uma unidade aberta ali com trabalho no rascunho
    /// passa pela guarda; uma unidade criada vazia recebe o rascunho (é o mesmo que salvar).
    pub(crate) fn antes_do_inicio(&mut self) -> Option<(Unidade, bool)> {
        if !self.em_rascunho() {
            return None;
        }
        let trabalho = self.nao_salvo();
        self.sessao.unidade.take().map(|u| (u, trabalho))
    }

    pub(crate) fn depois_do_inicio(&mut self, guardado: Option<(Unidade, bool)>) {
        let Some((rascunho, trabalho)) = guardado else {
            return;
        };
        let Some(nova) = self.sessao.unidade.take() else {
            self.sessao.unidade = Some(rascunho);
            return;
        };
        let destino = nova.raiz().to_path_buf();
        let nome = nova.manifesto.nome.clone();
        let vazia = nova.total_operacoes() == 0 && crate::projeto::planilhas(&nova).is_empty();
        drop(nova);
        self.sessao.unidade = Some(rascunho);
        if !trabalho {
            self.fazer(Pedido::Acao(Depois::Abrir(destino)));
        } else if vazia {
            // Criar unidade com trabalho no rascunho: o rascunho vai para ela.
            let r = self.doc.rascunho.clone().unwrap_or_default();
            match copiar_pasta(&r, &destino) {
                Ok(()) => {
                    let (planilha, atual) = (self.planilha.clone(), self.atual.take());
                    self.fazer(Pedido::Acao(Depois::Abrir(destino.clone())));
                    if let Some(u) = self.sessao.unidade.as_mut() {
                        u.manifesto.nome = nome;
                        let _ = u.gravar_manifesto();
                    }
                    self.planilha = planilha;
                    self.atual = atual;
                }
                Err(e) => self.sessao.falhar(fx(
                    "app-nao_salvou",
                    &[("pasta", vx(&destino.display())), ("e", vx(&e))],
                )),
            }
        } else {
            self.pedir_documento(Depois::Abrir(destino));
        }
    }

    /// Grava sozinho a planilha mudada, um pouco depois da última mudança, com a chave
    /// ligada numa unidade de verdade.
    fn gravar_automatico(&mut self, ctx: &egui::Context, fechando: bool) {
        if !self.alterada || !self.doc.automatico || self.em_rascunho() {
            self.doc.mudou_em = None;
            return;
        }
        if self.sessao.unidade.is_none() || self.grade.editando.is_some() && !fechando {
            return;
        }
        let agora = ctx.input(|i| i.time);
        let desde = *self.doc.mudou_em.get_or_insert(agora);
        if fechando || agora - desde >= ESPERA {
            self.doc.mudou_em = None;
            self.gravar_planilha();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(ESPERA));
        }
    }

    /// A barra do documento (canto de cima à esquerda) e os atalhos Ctrl+S e Ctrl+Shift+S.
    pub(crate) fn barra_documento(&mut self, ui: &mut egui::Ui) {
        let situacao = if self.em_rascunho() || self.nao_salvo() || self.alterada {
            Situacao::NaoSalvo
        } else {
            Situacao::Salvo
        };
        let ligado = !self.em_rascunho() && self.doc.automatico;
        let mut clique = None;
        ui.horizontal(|ui| {
            clique = documento::barra(ui, ligado, situacao);
            if let Some(u) = self.sessao.unidade.as_ref().filter(|_| !self.em_rascunho()) {
                ui.separator();
                ui.weak(&u.manifesto.nome)
                    .on_hover_text(u.raiz().display().to_string());
            }
        });
        let (s, ss) = ui.ctx().input_mut(|i| {
            let ss = i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::S,
            );
            (i.consume_key(egui::Modifiers::COMMAND, egui::Key::S), ss)
        });
        match clique {
            Some(Clique::Salvar) => self.salvar(),
            Some(Clique::SalvarComo) => self.salvar_como(),
            Some(Clique::Automatico(l)) => self.definir_automatico(l),
            None if ss => self.salvar_como(),
            None if s => self.salvar(),
            None => {}
        }
    }

    /// Uma vez por quadro, no fim: gravação automática, a guarda, a janela de salvar e o
    /// título da janela.
    pub(crate) fn quadro_documento(&mut self, ctx: &egui::Context) {
        let fechando = ctx.input(|i| i.viewport().close_requested());
        self.gravar_automatico(ctx, fechando);
        if fechando && self.em_rascunho() && !self.nao_salvo() {
            // Nada no rascunho: some junto com a janela.
            self.descartar_rascunho();
        }
        match self.doc.guarda.quadro(ctx, self.nao_salvo()) {
            Some(Evento::Salvar) => self.salvar(),
            Some(Evento::Seguir(Pedido::Fechar)) => self.descartar_rascunho(),
            Some(Evento::Seguir(p)) => self.fazer(p),
            None => {}
        }
        if std::mem::take(&mut self.fechar_janela) {
            self.descartar_rascunho();
            self.doc.guarda.fechar_agora(ctx);
        }
        if let Some(s) = self.doc.salvar_como.take() {
            self.janela_salvar(ctx, s);
        }
        let nome = self
            .sessao
            .unidade
            .as_ref()
            .filter(|_| !self.em_rascunho())
            .map(|u| u.manifesto.nome.clone());
        let titulo = documento::titulo_da_janela(crate::TITULO, nome.as_deref(), self.nao_salvo());
        if titulo != self.doc.titulo {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(titulo.clone()));
            self.doc.titulo = titulo;
        }
    }

    /// A janela "Salvar": o nome do estudo e a pasta onde a dele será criada.
    fn janela_salvar(&mut self, ctx: &egui::Context, mut s: SalvarComo) {
        let mut aberta = true;
        let mut salvar = false;
        egui::Window::new(tema_tx("documento-salvar_como"))
            .collapsible(false)
            .resizable(false)
            .open(&mut aberta)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("salvar_estudo")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label(tx("app-nome_do_estudo"));
                        ui.add(egui::TextEdit::singleline(&mut s.nome).desired_width(320.0));
                        ui.end_row();
                        ui.label(tx("app-pasta_do_estudo"));
                        arquivos::campo(
                            ui,
                            &mut s.pasta,
                            arquivos::Tipo::Pasta,
                            tx("app-pasta_do_estudo"),
                            &[],
                            320.0,
                        );
                        ui.end_row();
                    });
                let destino = s.destino();
                if let Some(d) = &destino {
                    ui.weak(fx("app-sera_criada", &[("pasta", vx(&d.display()))]));
                }
                ui.add_space(6.0);
                salvar = ui
                    .add_enabled(
                        destino.is_some(),
                        egui::Button::new(tema_tx("documento-salvar")),
                    )
                    .clicked()
                    || destino.is_some() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
        if salvar && let Some(d) = s.destino() {
            if self.salvar_em(&d, &s.nome) {
                self.seguir_depois_de_salvar(Some(ctx));
            } else {
                // Fica aberta para corrigir o nome ou a pasta.
                self.doc.salvar_como = Some(s);
            }
        } else if aberta && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.doc.salvar_como = Some(s);
        } else {
            self.doc.guarda.cancelar();
        }
    }

    /// Ao sair do app: um rascunho sem trabalho (ou descartado) não fica no disco.
    pub(crate) fn sair_documento(&mut self) {
        // Um rascunho que não é mais a unidade aberta ficou sem uso.
        if !self.em_rascunho() || !self.nao_salvo() {
            self.descartar_rascunho();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.sair_documento();
    }
}
