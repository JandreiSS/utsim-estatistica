//! Saídas da simulação como planilha (`docs/plano_estatistica.md`, seção 3.1, etapa E2).
//!
//! O app roda o modelo pela biblioteca (`utsim-model`), como o UTSim faria:
//!
//! - **replicações**: uma linha por replicação, a coluna `replicacao` e uma coluna por
//!   indicador do relatório (`objeto.medida.estatística`);
//! - **experimento**: o arquivo de experimento do UTSim (cenários com `set`), uma linha por
//!   cenário e replicação, com a coluna `cenario`, uma coluna por fator alterado e a
//!   coluna `replicacao`. Todos os cenários usam as mesmas sementes por replicação
//!   (números aleatórios comuns), então a comparação pode ser pareada.
//!
//! A origem fica "Simulado" com o caminho e o SHA-256 do arquivo do modelo.

use std::path::{Path, PathBuf};

use utsim_model::Model;
use utsim_model::experiment::Experiment;

use crate::importar::{de_linhas, sha256};
use crate::planilha::{Origem, Planilha};

/// Coluna com o número da replicação (1, 2, ...).
pub const COL_REPLICACAO: &str = "replicacao";
/// Coluna com o nome do cenário de um experimento.
pub const COL_CENARIO: &str = "cenario";
/// Valor de um fator num cenário que não o altera.
pub const BASE: &str = "base";

/// Número com todos os algarismos e vírgula decimal (o leitor da planilha aceita).
fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v}").replace('.', ",")
    } else {
        String::new()
    }
}

fn ler(caminho: &Path) -> Result<(String, String), String> {
    let bytes = std::fs::read(caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let hash = sha256(&bytes);
    let texto = String::from_utf8(bytes)
        .map_err(|_| format!("{}: o arquivo não está em UTF-8", caminho.display()))?;
    Ok((texto, hash))
}

/// O que um arquivo `.ron` é: modelo ou experimento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoArquivo {
    Modelo,
    Experimento,
}

/// Olha a primeira palavra antes do parêntese (`Model(` ou `Experiment(`).
pub fn tipo_arquivo(caminho: &Path) -> Result<TipoArquivo, String> {
    let (texto, _) = ler(caminho)?;
    let corpo: String = texto
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join(" ");
    if corpo.starts_with("Experiment") {
        Ok(TipoArquivo::Experimento)
    } else if corpo.starts_with("Model") {
        Ok(TipoArquivo::Modelo)
    } else {
        Err(format!(
            "{}: não é um modelo nem um experimento do UTSim",
            caminho.display()
        ))
    }
}

/// Roda as replicações do modelo (`reps` sobrescreve `run.replications`).
pub fn replicacoes(caminho: &Path, reps: Option<u32>) -> Result<Planilha, String> {
    let (texto, hash) = ler(caminho)?;
    let mut m = Model::parse_in(&texto, caminho.parent())
        .map_err(|e| format!("{}: {e}", caminho.display()))?;
    if let Some(r) = reps {
        m.run.replications = r.max(1);
    }
    let reports = m.run_replications().map_err(|e| e.to_string())?;
    let por = utsim_model::analysis::per_replication(&reports);
    let mut cabecalho = vec![COL_REPLICACAO.to_string()];
    cabecalho.extend(por.keys().cloned());
    let linhas: Vec<Vec<String>> = (0..reports.len())
        .map(|r| {
            let mut l = vec![(r + 1).to_string()];
            l.extend(por.values().map(|xs| num(xs[r])));
            l
        })
        .collect();
    let mut p = de_linhas(
        &format!("{} (replicações)", m.name),
        Some(cabecalho),
        linhas,
    );
    p.origem = Origem::Simulado {
        modelo: caminho.display().to_string(),
        detalhe: format!("{} replicações, semente {}", reports.len(), m.run.seed),
        hash,
    };
    Ok(p)
}

/// Roda o experimento (todos os cenários) e devolve a planilha longa.
pub fn experimento(caminho: &Path) -> Result<Planilha, String> {
    let (texto, _) = ler(caminho)?;
    let dir = caminho.parent().map(Path::to_path_buf).unwrap_or_default();
    let exp = Experiment::parse(&texto, dir).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let modelo: PathBuf = exp.model_path();
    let (texto_modelo, hash) = ler(&modelo)?;
    let semente = Model::parse_in(&texto_modelo, modelo.parent())
        .map(|m| m.run.seed)
        .map_err(|e| format!("{}: {e}", modelo.display()))?;
    let res = exp.run().map_err(|e| e.to_string())?;
    // Os fatores, na ordem em que aparecem nos cenários.
    let mut fatores: Vec<String> = Vec::new();
    for sc in &exp.scenarios {
        for k in sc.set.keys() {
            if !fatores.contains(k) {
                fatores.push(k.clone());
            }
        }
    }
    let metricas = res.metric_names();
    let mut cabecalho = vec![COL_CENARIO.to_string()];
    cabecalho.extend(fatores.iter().cloned());
    cabecalho.push(COL_REPLICACAO.into());
    cabecalho.extend(metricas.iter().cloned());
    let mut linhas = Vec::new();
    let mut reps = 0usize;
    for (sc, r) in exp.scenarios.iter().zip(&res.scenarios) {
        let n = r.per_replication.values().map(Vec::len).max().unwrap_or(0);
        reps = reps.max(n);
        for i in 0..n {
            let mut l = vec![sc.name.clone()];
            l.extend(
                fatores
                    .iter()
                    .map(|f| sc.set.get(f).cloned().unwrap_or_else(|| BASE.into())),
            );
            l.push((i + 1).to_string());
            l.extend(metricas.iter().map(|m| {
                r.per_replication
                    .get(m)
                    .and_then(|xs| xs.get(i))
                    .map_or(String::new(), |v| num(*v))
            }));
            linhas.push(l);
        }
    }
    let mut p = de_linhas(
        &format!("{} (experimento)", exp.name),
        Some(cabecalho),
        linhas,
    );
    p.origem = Origem::Simulado {
        modelo: modelo.display().to_string(),
        detalhe: format!(
            "experimento '{}' ({}), {} cenários, {reps} replicações, semente {semente}",
            exp.name,
            caminho.display(),
            exp.scenarios.len()
        ),
        hash,
    };
    Ok(p)
}

/// Roda o arquivo conforme o tipo: modelo (replicações) ou experimento.
pub fn abrir(caminho: &Path, reps: Option<u32>) -> Result<Planilha, String> {
    match tipo_arquivo(caminho)? {
        TipoArquivo::Modelo => replicacoes(caminho, reps),
        TipoArquivo::Experimento => experimento(caminho),
    }
}

/// O caminho do modelo de uma planilha simulada.
pub fn modelo_de(p: &Planilha) -> Option<PathBuf> {
    match &p.origem {
        Origem::Simulado { modelo, .. } if !modelo.is_empty() => Some(PathBuf::from(modelo)),
        _ => None,
    }
}
