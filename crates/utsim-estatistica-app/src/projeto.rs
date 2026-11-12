//! O projeto do UTSim Estatística mora na pasta de unidade (decisão D1), a mesma do
//! UTSim Qualidade e do UTSim Segurança do Trabalho:
//!
//! - planilhas em `estatistica/planilhas/<id>.json`, gravadas de uma vez
//!   (`utsim_pasta::write_replace`);
//! - histórico de análises no diário da unidade, coleção [`COLECAO`]: o pedido, a planilha
//!   com o hash do momento, o resumo e a conclusão. "Rodar de novo" relê a planilha e
//!   recalcula; o hash diz se os dados mudaram;
//! - relatórios em `relatorios/`.

use crate::texto::{fx, vx};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use utsim_posto::Unidade;

use crate::analise::{self, Pedido, Resultado};
use crate::planilha::Planilha;

/// A coleção do histórico no diário da unidade.
pub const COLECAO: &str = "estatistica_analises";
/// A pasta das planilhas dentro da unidade.
pub const PASTA: &str = "estatistica/planilhas";

/// Uma análise do histórico.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Registro {
    #[serde(default)]
    pub id: String,
    pub titulo: String,
    pub pedido: Pedido,
    pub planilha_id: String,
    pub planilha_nome: String,
    /// SHA-256 da planilha quando a análise foi feita.
    pub planilha_hash: String,
    /// Origem dos dados, como texto (`Importado de x.csv (SHA-256 ...)`).
    pub origem: String,
    pub autor: String,
    /// Data para mostrar (`09/11/2026`).
    pub data: String,
    /// Milissegundos desde 1970, para ordenar.
    #[serde(default)]
    pub instante_ms: i64,
    /// Os números principais e a conclusão.
    #[serde(default)]
    pub resumo: Vec<(String, f64)>,
    #[serde(default)]
    pub conclusao: String,
}

impl Default for Pedido {
    fn default() -> Self {
        Pedido {
            tipo: analise::Tipo::Descritiva,
            valores: Vec::new(),
        }
    }
}

fn agora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub fn pasta(u: &Unidade) -> PathBuf {
    u.raiz().join(PASTA)
}

fn caminho(u: &Unidade, id: &str) -> PathBuf {
    pasta(u).join(format!("{id}.json"))
}

/// Grava a planilha (um id novo se ainda não tem). Devolve o id.
pub fn gravar_planilha(u: &Unidade, p: &mut Planilha) -> Result<String, String> {
    if p.id.is_empty() {
        p.id = utsim_posto::pasta::novo_id();
    }
    let dir = pasta(u);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let texto = serde_json::to_string_pretty(p).map_err(|e| e.to_string())?;
    utsim_pasta::write_replace(&caminho(u, &p.id), texto.as_bytes()).map_err(|e| e.to_string())?;
    Ok(p.id.clone())
}

pub fn ler_planilha(u: &Unidade, id: &str) -> Result<Planilha, String> {
    ler_arquivo(&caminho(u, id))
}

fn ler_arquivo(c: &Path) -> Result<Planilha, String> {
    let t = utsim_pasta::read_text(c).map_err(|e| e.to_string())?;
    let mut p: Planilha = serde_json::from_str(&t).map_err(|e| format!("{}: {e}", c.display()))?;
    p.igualar();
    Ok(p)
}

/// As planilhas da unidade: id e nome, por nome.
pub fn planilhas(u: &Unidade) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = utsim_pasta::json_files(&pasta(u))
        .iter()
        .filter_map(|c| {
            let p = ler_arquivo(c).ok()?;
            Some((p.id, p.nome))
        })
        .collect();
    v.sort_by_key(|a| a.1.to_lowercase());
    v
}

/// Apaga o arquivo da planilha (o histórico continua citando o nome e o hash).
pub fn remover_planilha(u: &Unidade, id: &str) -> Result<(), String> {
    std::fs::remove_file(caminho(u, id)).map_err(|e| e.to_string())
}

/// Um registro novo a partir da análise feita agora.
pub fn registro(pedido: &Pedido, p: &Planilha, r: &Resultado, autor: &str, data: &str) -> Registro {
    Registro {
        id: String::new(),
        titulo: pedido.descricao(),
        pedido: pedido.clone(),
        planilha_id: p.id.clone(),
        planilha_nome: p.nome.clone(),
        planilha_hash: p.hash(),
        origem: p.origem.texto(),
        autor: autor.to_string(),
        data: data.to_string(),
        instante_ms: agora_ms(),
        resumo: r.valores.iter().take(12).cloned().collect(),
        conclusao: r.conclusao.clone(),
    }
}

/// Grava o registro no diário da unidade. Devolve o id.
pub fn registrar(u: &mut Unidade, reg: &Registro) -> Result<String, String> {
    u.gravar(COLECAO, &reg.id, reg).map_err(|e| e.to_string())
}

/// O histórico, do mais novo para o mais antigo.
pub fn historico(u: &Unidade) -> Vec<Registro> {
    let mut v: Vec<Registro> = u.estado().lista(COLECAO);
    v.sort_by(|a, b| b.instante_ms.cmp(&a.instante_ms).then(a.id.cmp(&b.id)));
    v
}

pub fn remover(u: &mut Unidade, id: &str) -> Result<(), String> {
    u.remover(COLECAO, id).map_err(|e| e.to_string())
}

/// O que "rodar de novo" achou.
pub struct Reexecucao {
    pub resultado: Resultado,
    pub planilha: Planilha,
    /// Os dados mudaram desde a análise (hash diferente).
    pub mudou: bool,
}

/// Relê a planilha do registro e recalcula.
pub fn rodar_de_novo(u: &Unidade, reg: &Registro) -> Result<Reexecucao, String> {
    let p = ler_planilha(u, &reg.planilha_id).map_err(|e| {
        fx(
            "projeto-a_planilha_nao_pode_ser",
            &[("planilha_nome", vx(&reg.planilha_nome)), ("e", vx(&e))],
        )
    })?;
    let resultado = analise::executar(&reg.pedido, &p)?;
    Ok(Reexecucao {
        mudou: p.hash() != reg.planilha_hash,
        resultado,
        planilha: p,
    })
}

/// Grava o HTML e o PDF de um documento em `relatorios/` da unidade. Devolve os caminhos.
pub fn gravar_relatorio(
    u: &Unidade,
    nome: &str,
    doc: &utsim_ferramentas::relatorios::Document,
    emitido: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let (html, pdf) = crate::relatorio::renderizar(doc, emitido);
    let base = crate::relatorio::nome_arquivo(nome);
    let h = u
        .gravar_relatorio(&format!("{base}.html"), html.as_bytes())
        .map_err(|e| e.to_string())?;
    let p = u
        .gravar_relatorio(&format!("{base}.pdf"), &pdf)
        .map_err(|e| e.to_string())?;
    Ok((h, p))
}
