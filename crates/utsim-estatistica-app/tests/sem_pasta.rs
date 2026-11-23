//! Começar sem pasta e salvar depois: o estudo em branco (rascunho), a guarda do "não
//! salvo", o Salvar com o histórico e as planilhas, e a chave do salvamento automático.

use std::path::Path;

use utsim_estatistica_app::analise::{Pedido, Tipo};
use utsim_estatistica_app::app::{App, Tela};
use utsim_estatistica_app::documento::Depois;
use utsim_estatistica_app::projeto;
use utsim_ui_tema::documento::Resposta;

const CSV: &str = "antes;depois\n10,2;9,9\n10,6;10,1\n9,8;9,6\n10,4;10,0\n11,1;10,6\n11,4;10,9\n";

fn app(dir: &Path, cfg: &str) -> App {
    let mut a = App::new(Some(dir.join(cfg)));
    a.abrir_apps = false;
    a
}

fn rascunhos(dir: &Path) -> usize {
    std::fs::read_dir(dir.join("rascunhos")).map_or(0, |d| d.count())
}

#[test]
fn abre_em_branco_analisa_e_salva_tudo_depois() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path(), "cfg.json");
    // Abre direto numa planilha, sem pasta nenhuma, e sem nada a perder.
    assert!(a.em_rascunho());
    assert_eq!(a.tela, Tela::Planilha);
    assert!(!a.nao_salvo());
    assert_eq!(rascunhos(dir.path()), 1);

    // Importa e analisa no rascunho.
    let c = dir.path().join("dados.csv");
    std::fs::write(&c, CSV).unwrap();
    assert!(a.importar(&c, None), "{}", a.sessao.mensagem);
    assert!(a.executar(&Pedido::novo(Tipo::TDuas, &a.planilha)));
    let id = a.atual.as_ref().unwrap().registro.id.clone();
    assert!(a.nao_salvo());

    // Novo estudo com trabalho por salvar: pergunta; Cancelar não perde nada.
    a.pedir_documento(Depois::Novo);
    assert!(a.doc.guarda.perguntando());
    a.responder_nao_salvo(Resposta::Cancelar);
    assert!(a.em_rascunho() && a.nao_salvo());
    assert_eq!(a.historico().len(), 1);

    // Salvar no rascunho abre o "Salvar como".
    a.salvar();
    assert!(a.doc.salvar_como.is_some());
    let destino = dir.path().join("estudos").join("Lote 7");
    assert!(a.salvar_em(&destino, " Lote 7 "), "{}", a.sessao.mensagem);
    assert!(!a.em_rascunho());
    assert!(!a.nao_salvo());
    assert_eq!(rascunhos(dir.path()), 0, "o rascunho foi para a pasta nova");
    let u = a.sessao.unidade.as_ref().unwrap();
    assert_eq!(u.raiz(), destino);
    assert_eq!(u.manifesto.nome, "Lote 7");
    // A planilha, a análise e o histórico foram juntos.
    assert_eq!(a.lista.len(), 1);
    assert_eq!(a.historico().len(), 1);
    assert!(a.atual.is_some());
    assert!(a.doc.automatico, "o salvamento automático nasce ligado");
    assert!(a.rodar_de_novo(&id), "{}", a.sessao.mensagem);

    // Uma pasta que já tem o estudo não é sobrescrita.
    assert!(!a.salvar_em(&destino, "Lote 7"));

    // Outra pessoa (outro app) abre o estudo salvo como qualquer unidade.
    let mut b = app(dir.path(), "cfg2.json");
    assert!(b.sessao.abrir(&destino, "Bruno"));
    assert_eq!(
        projeto::historico(b.sessao.unidade.as_ref().unwrap()).len(),
        1
    );
}

#[test]
fn nao_salvar_descarta_e_comeca_outro_em_branco() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path(), "cfg.json");
    a.planilha.definir(0, 0, "3,5");
    a.alterada = true;
    assert!(a.nao_salvo());
    let antes = a.sessao.unidade.as_ref().unwrap().raiz().to_path_buf();
    a.pedir_documento(Depois::Novo);
    a.responder_nao_salvo(Resposta::NaoSalvar);
    assert!(a.em_rascunho() && !a.nao_salvo());
    assert!(!antes.exists(), "o rascunho descartado sai do disco");
    assert_eq!(rascunhos(dir.path()), 1);
    // Sem trabalho, o rascunho some quando o app fecha.
    drop(a);
    assert_eq!(rascunhos(dir.path()), 0);
}

#[test]
fn salvamento_automatico_desligado_grava_so_no_salvar() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app(dir.path(), "cfg.json");
    a.planilha.definir(0, 0, "1");
    a.alterada = true;
    assert!(a.salvar_em(&dir.path().join("Estudo"), "Estudo"));
    assert!(a.doc.automatico);
    a.definir_automatico(false);
    assert!(!a.doc.automatico);
    a.planilha.definir(1, 0, "2");
    a.alterada = true;
    assert!(a.nao_salvo(), "desligado, a mudança espera o Salvar");
    a.salvar();
    assert!(!a.alterada && !a.nao_salvo());
    // A escolha fica guardada para esta pasta.
    let mut b = app(dir.path(), "cfg.json");
    b.pedir_documento(Depois::Abrir(dir.path().join("Estudo")));
    assert!(!b.em_rascunho());
    assert!(!b.doc.automatico);
}
