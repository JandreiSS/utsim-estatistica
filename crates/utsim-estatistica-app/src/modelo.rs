//! O que a análise devolve ao modelo (`docs/plano_estatistica.md`, seção 3.2): a `Dist`
//! ajustada num campo de distribuição de um nó e o número de replicações.
//!
//! - Os mesmos comandos dos outros apps (`utsim_edit`): `SetFieldSource` com
//!   `FieldSource::Dist` para a distribuição, `Set` em `run.replications`.
//! - Um escritor por modelo (`utsim_pasta::trava`): ao abrir, o app toma a trava ao lado do
//!   arquivo. Se outra pessoa ou outro app edita, o modelo fica só de leitura e o app diz
//!   quem edita.
//! - Cada aplicação é um passo de desfazer; nada vai ao disco até "Gravar", que grava o
//!   arquivo inteiro de uma vez e renova a trava. Fechar solta a trava.

use crate::texto::{fx, tx, vx};
use std::path::{Path, PathBuf};

use utsim_core::Dist;
use utsim_edit::{Command, Document, FieldSource};
use utsim_model::Model;
use utsim_pasta::trava::{self, Estado, RENOVAR_A_CADA_MS, agora_ms};

/// Nome do app na trava.
pub const APP: &str = "estatistica";

/// Hora do dia (UTC) de um instante em milissegundos, `HH:MM`.
fn hora(ms: u64) -> String {
    let s = ms / 1000 % 86_400;
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}

/// Um modelo do UTSim aberto para receber o que a análise decidiu.
pub struct ModeloAberto {
    arquivo: PathBuf,
    doc: Document,
    estado: Estado,
    pessoa: String,
    maquina: String,
    /// O modelo como está no disco (o último aberto ou gravado).
    gravado: Model,
    ultima_renovacao: Option<f64>,
    /// O que mudou, um item por passo aplicado (para a tela).
    pub passos: Vec<String>,
}

impl ModeloAberto {
    /// Abre o modelo e toma a trava (ou fica só de leitura, dizendo quem edita).
    pub fn abrir(arquivo: &Path, pessoa: &str) -> Result<ModeloAberto, String> {
        let doc = Document::open(arquivo).map_err(|e| format!("{}: {e}", arquivo.display()))?;
        let pessoa = if pessoa.trim().is_empty() {
            std::env::var("USERNAME")
                .or_else(|_| std::env::var("USER"))
                .unwrap_or_else(|_| "pessoa".into())
        } else {
            pessoa.trim().to_string()
        };
        let maquina = utsim_posto_ui::modelo::maquina();
        let estado = trava::travar(arquivo, APP, &pessoa, &maquina, agora_ms())
            .map_err(|e| e.to_string())?;
        let gravado = doc.model().clone();
        Ok(ModeloAberto {
            arquivo: arquivo.to_path_buf(),
            gravado,
            doc,
            estado,
            pessoa,
            maquina,
            ultima_renovacao: None,
            passos: Vec::new(),
        })
    }

    pub fn arquivo(&self) -> &Path {
        &self.arquivo
    }

    pub fn nome(&self) -> &str {
        &self.doc.model().name
    }

    /// Só com a trava nossa se aplica e grava.
    pub fn pode_editar(&self) -> bool {
        matches!(self.estado, Estado::Minha)
    }

    /// "Em edição por ..." quando outra pessoa ou outro app tem a trava.
    pub fn aviso_trava(&self) -> Option<String> {
        match &self.estado {
            Estado::DeOutro(t) => Some(fx(
                "modelo-em_edicao_por_no_desde",
                &[
                    ("pessoa", vx(&t.pessoa)),
                    ("app", vx(&t.app)),
                    ("desde_ms", vx(&hora(t.desde_ms))),
                ],
            )),
            Estado::Minha => None,
        }
    }

    /// Mudança aplicada e ainda não gravada (desfazer até o gravado não deixa pendência).
    pub fn pendente(&self) -> bool {
        self.doc.model() != &self.gravado
    }

    pub fn pode_desfazer(&self) -> bool {
        self.pode_editar() && self.doc.can_undo()
    }

    /// Os campos de distribuição do modelo (`objeto.campo`).
    pub fn campos(&self) -> Vec<String> {
        utsim_model::dados::dist_fields(self.doc.model())
    }

    /// A distribuição atual de um campo, em RON.
    pub fn dist_atual(&self, campo: &str) -> Option<String> {
        utsim_model::dados::get_dist(self.doc.model(), campo)
            .ok()
            .flatten()
            .and_then(|d| ron::ser::to_string(&d).ok())
    }

    pub fn replicacoes(&self) -> u32 {
        self.doc.model().run.replications
    }

    fn exigir_edicao(&self) -> Result<(), String> {
        if self.pode_editar() {
            Ok(())
        } else {
            Err(self
                .aviso_trava()
                .unwrap_or_else(|| tx("modelo-o_modelo_esta_so_para").into()))
        }
    }

    /// Grava a `Dist` (uma linha de RON) no campo, como um passo de desfazer.
    pub fn aplicar_dist(&mut self, campo: &str, dist_ron: &str) -> Result<(), String> {
        self.exigir_edicao()?;
        let dist: Dist = ron::from_str(dist_ron.trim()).map_err(|e| {
            fx(
                "modelo-distribuicao_invalida",
                &[("dist_ron", vx(&dist_ron)), ("e", vx(&e))],
            )
        })?;
        let antes = self
            .dist_atual(campo)
            .unwrap_or_else(|| tx("modelo-vazio").into());
        self.doc.apply(Command::SetFieldSource {
            field: campo.to_string(),
            source: FieldSource::Dist(dist),
        })?;
        self.passos
            .push(format!("{campo}: {antes} → {}", dist_ron.trim()));
        Ok(())
    }

    /// Muda `run.replications`, como um passo de desfazer.
    pub fn aplicar_replicacoes(&mut self, n: u32) -> Result<(), String> {
        self.exigir_edicao()?;
        if n == 0 {
            return Err(tx("modelo-o_numero_de_replicacoes_precisa").into());
        }
        let antes = self.replicacoes();
        self.doc.apply(Command::Set {
            key: "run.replications".into(),
            value: n.to_string(),
        })?;
        self.passos.push(fx(
            "modelo-run_replications",
            &[("antes", vx(&antes)), ("n", vx(&n))],
        ));
        Ok(())
    }

    /// Muda vários campos de uma vez (o melhor ponto do DOE), como um só passo de desfazer.
    pub fn aplicar_valores(&mut self, valores: &[(String, String)]) -> Result<(), String> {
        self.exigir_edicao()?;
        if valores.is_empty() {
            return Err(tx("modelo-nada_para_aplicar").into());
        }
        self.doc.apply(Command::Batch(
            valores
                .iter()
                .map(|(k, v)| Command::Set {
                    key: k.clone(),
                    value: v.clone(),
                })
                .collect(),
        ))?;
        self.passos.push(lista_de_valores(valores));
        Ok(())
    }

    /// Desfaz o último passo.
    pub fn desfazer(&mut self) -> bool {
        if !self.pode_editar() || !self.doc.undo() {
            return false;
        }
        self.passos.pop();
        true
    }

    /// Grava o modelo inteiro de uma vez e renova a trava.
    pub fn gravar(&mut self) -> Result<(), String> {
        self.exigir_edicao()?;
        utsim_pasta::write_replace(&self.arquivo, self.doc.to_text().as_bytes())
            .map_err(|e| e.to_string())?;
        self.gravado = self.doc.model().clone();
        self.renovar_agora();
        Ok(())
    }

    /// Tenta tomar a trava de novo (quem editava pode ter fechado). Com sucesso e sem
    /// mudança local, relê o arquivo.
    pub fn tentar_editar(&mut self) -> bool {
        match trava::travar(&self.arquivo, APP, &self.pessoa, &self.maquina, agora_ms()) {
            Ok(Estado::Minha) => {
                self.estado = Estado::Minha;
                if !self.pendente()
                    && let Ok(d) = Document::open(&self.arquivo)
                {
                    self.gravado = d.model().clone();
                    self.doc = d;
                    self.passos.clear();
                }
                true
            }
            Ok(e) => {
                self.estado = e;
                false
            }
            Err(_) => false,
        }
    }

    /// Renova a trava a cada [`RENOVAR_A_CADA_MS`] (relógio do quadro, em segundos).
    pub fn renovar_se_preciso(&mut self, agora_s: f64) {
        if !self.pode_editar() {
            return;
        }
        match self.ultima_renovacao {
            Some(antes) if agora_s - antes < RENOVAR_A_CADA_MS as f64 / 1000.0 => {}
            _ => {
                self.ultima_renovacao = Some(agora_s);
                self.renovar_agora();
            }
        }
    }

    fn renovar_agora(&mut self) {
        if let Ok(e) = trava::renovar(&self.arquivo, APP, &self.pessoa, &self.maquina, agora_ms()) {
            self.estado = e;
        }
    }
}

/// `chave = valor; ...`, para a tela e o relatório.
pub fn lista_de_valores(valores: &[(String, String)]) -> String {
    valores
        .iter()
        .map(|(k, v)| fx("doe-fator_igual", &[("n", vx(&k)), ("v", vx(&v))]))
        .collect::<Vec<_>>()
        .join("; ")
}

impl Drop for ModeloAberto {
    /// Fechar solta a trava (a de outra pessoa fica como está).
    fn drop(&mut self) {
        if self.pode_editar() {
            let _ = trava::soltar(&self.arquivo, APP, &self.pessoa, &self.maquina);
        }
    }
}
