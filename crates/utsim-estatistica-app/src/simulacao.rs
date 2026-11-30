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
//! - **medições**: as características de qualidade medidas em cada peça (o campo
//!   `quality` dos nós), uma linha por medição, como o UTSim Qualidade as vê.
//!
//! A origem fica "Simulado" com o caminho e o SHA-256 do arquivo do modelo.

use crate::texto::{fx, vx};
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
pub(crate) fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v}").replace('.', ",")
    } else {
        String::new()
    }
}

pub(crate) fn ler(caminho: &Path) -> Result<(String, String), String> {
    let bytes = std::fs::read(caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let hash = sha256(&bytes);
    let texto = String::from_utf8(bytes).map_err(|_| {
        fx(
            "simulacao-o_arquivo_nao_esta_em",
            &[("caminho", vx(&caminho.display()))],
        )
    })?;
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
        Err(fx(
            "simulacao-nao_e_um_modelo_nem",
            &[("caminho", vx(&caminho.display()))],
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
        &fx("simulacao-replicacoes", &[("name", vx(&m.name))]),
        Some(cabecalho),
        linhas,
    );
    p.origem = Origem::Simulado {
        modelo: caminho.display().to_string(),
        detalhe: fx(
            "simulacao-replicacoes_semente",
            &[("reports", vx(&reports.len())), ("seed", vx(&m.run.seed))],
        ),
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
        &fx("simulacao-experimento", &[("name", vx(&exp.name))]),
        Some(cabecalho),
        linhas,
    );
    p.origem = Origem::Simulado {
        modelo: modelo.display().to_string(),
        detalhe: fx(
            "simulacao-experimento_cenarios_replicacoes_semente",
            &[
                ("name", vx(&exp.name)),
                ("caminho", vx(&caminho.display())),
                ("scenarios", vx(&exp.scenarios.len())),
                ("reps", vx(&reps)),
                ("semente", vx(&semente)),
            ],
        ),
        hash,
    };
    Ok(p)
}

/// As medições simuladas das características de qualidade dos nós (a mesma fonte do UTSim
/// Qualidade, `utsim_qualidade_core::simulado`): uma linha por medição, em formato longo
/// (replicação, item, objeto, característica, instante, valor).
pub fn medicoes(caminho: &Path, reps: Option<u32>) -> Result<Planilha, String> {
    let (texto, hash) = ler(caminho)?;
    let m = Model::parse_in(&texto, caminho.parent())
        .map_err(|e| format!("{}: {e}", caminho.display()))?;
    let r = utsim_qualidade_core::simulado::rodar(&m, reps).map_err(|e| e.to_string())?;
    if r.medicoes.is_empty() {
        return Err(fx(
            "simulacao-o_modelo_nao_mede_nenhuma",
            &[("caminho", vx(&caminho.display()))],
        ));
    }
    let cabecalho = [
        COL_REPLICACAO,
        "item",
        "objeto",
        "caracteristica",
        "instante",
        "valor",
    ]
    .map(String::from)
    .to_vec();
    let linhas = r
        .medicoes
        .iter()
        .map(|x| {
            vec![
                (x.replicacao + 1).to_string(),
                x.item.to_string(),
                x.objeto.clone(),
                x.caracteristica.clone(),
                num(x.instante),
                num(x.valor),
            ]
        })
        .collect();
    let mut p = de_linhas(
        &fx("simulacao-medicoes", &[("name", vx(&m.name))]),
        Some(cabecalho),
        linhas,
    );
    p.origem = Origem::Simulado {
        modelo: caminho.display().to_string(),
        detalhe: fx(
            "simulacao-medicoes_das_caracteristicas_replicacoes_semente",
            &[
                ("replicacoes", vx(&r.replicacoes.len())),
                ("seed", vx(&m.run.seed)),
            ],
        ),
        hash,
    };
    Ok(p)
}

/// O que ler de um modelo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leitura {
    /// Os indicadores do relatório, uma linha por replicação.
    #[default]
    Indicadores,
    /// As medições das características de qualidade, uma linha por medição.
    Medicoes,
}

/// Roda o arquivo conforme o tipo: modelo (indicadores por replicação ou medições) ou
/// experimento.
pub fn abrir(caminho: &Path, reps: Option<u32>, leitura: Leitura) -> Result<Planilha, String> {
    match (tipo_arquivo(caminho)?, leitura) {
        (TipoArquivo::Modelo, Leitura::Indicadores) => replicacoes(caminho, reps),
        (TipoArquivo::Modelo, Leitura::Medicoes) => medicoes(caminho, reps),
        (TipoArquivo::Experimento, _) => experimento(caminho),
    }
}

/// O caminho do modelo de uma planilha simulada.
pub fn modelo_de(p: &Planilha) -> Option<PathBuf> {
    match &p.origem {
        Origem::Simulado { modelo, .. } if !modelo.is_empty() => Some(PathBuf::from(modelo)),
        _ => None,
    }
}
