//! Importação de planilhas: CSV (o mesmo leitor do `utsim qualidade`, com `;` e vírgula
//! decimal ou `,` e ponto) e xlsx (decisão D8 de `docs/plano_estatistica.md`), os dois com
//! os leitores comuns de `utsim_quality::data`. No xlsx vale o valor guardado da última
//! conta de cada fórmula.
//!
//! A planilha importada leva a origem `Importado` com o nome do arquivo e o SHA-256 dos bytes.

use crate::texto::{fx, tx, vx};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::planilha::{Coluna, Origem, Planilha, inferir};

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Monta a planilha com um cabeçalho (ou nomes C1, C2...) e as linhas de texto; o tipo de
/// cada coluna é inferido.
pub fn de_linhas(nome: &str, cabecalho: Option<Vec<String>>, linhas: Vec<Vec<String>>) -> Planilha {
    let ncol = linhas
        .iter()
        .map(Vec::len)
        .chain(cabecalho.as_ref().map(Vec::len))
        .max()
        .unwrap_or(0);
    let mut p = Planilha {
        nome: nome.to_string(),
        ..Planilha::default()
    };
    for j in 0..ncol {
        let celulas: Vec<String> = linhas
            .iter()
            .map(|l| l.get(j).cloned().unwrap_or_default())
            .collect();
        let nome = cabecalho
            .as_ref()
            .and_then(|c| c.get(j))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("C{}", j + 1));
        let tipo = inferir(&celulas);
        p.acrescentar(Coluna::nova(&nome, tipo, celulas));
    }
    p.aparar();
    p
}

/// Lê um CSV (UTF-8 ou Latin-1). Uma primeira linha com texto é o cabeçalho.
pub fn csv(nome: &str, bytes: &[u8]) -> Planilha {
    let (texto, _) = utsim_quality::data::decode(bytes);
    let t = utsim_quality::data::parse(&texto);
    // As células ficam como estão: o leitor de números da planilha aceita a vírgula.
    de_linhas(nome, t.header, t.rows)
}

// --- xlsx -------------------------------------------------------------------------------

/// Os nomes das abas de um xlsx (o leitor comum de `utsim_quality::data::xlsx`).
pub fn abas_xlsx(bytes: &[u8]) -> Result<Vec<String>, String> {
    utsim_quality::data::xlsx::sheets(bytes)
}

/// Lê uma aba de um xlsx (`aba` `None`: a primeira) com o leitor comum da família. A
/// primeira linha é o cabeçalho quando tem algum texto.
pub fn xlsx(nome: &str, bytes: &[u8], aba: Option<&str>) -> Result<Planilha, String> {
    let nome_aba = match aba {
        Some(a) => a.to_string(),
        None => abas_xlsx(bytes)?
            .into_iter()
            .next()
            .ok_or(tx("importar-o_arquivo_nao_tem_abas"))?,
    };
    let mut t = utsim_quality::data::xlsx::read(bytes, Some(&nome_aba))?;
    // O leitor comum só reconhece números com ponto. Uma primeira linha só de números com
    // vírgula decimal ("12,5", guardados como texto) é dado, não cabeçalho.
    if let Some(c) = t.header.take_if(|c| {
        c.iter()
            .all(|x| x.trim().is_empty() || crate::planilha::numero(x).is_some())
    }) {
        t.rows.insert(0, c);
    }
    let titulo = format!("{nome} ({nome_aba})");
    let mut p = de_linhas(&titulo, t.header, t.rows);
    p.origem = Origem::Importado {
        arquivo: titulo,
        hash: sha256(bytes),
    };
    Ok(p)
}

/// Lê um arquivo pela extensão: `.xlsx` ou texto (CSV, TSV, TXT).
pub fn arquivo(caminho: &Path, aba: Option<&str>) -> Result<Planilha, String> {
    let bytes = std::fs::read(caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let nome = caminho
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "dados".into());
    let ext = caminho
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "xlsx" | "xlsm" => xlsx(&nome, &bytes, aba),
        "xls" => Err(tx("importar-o_formato_xls_antigo_nao").into()),
        _ => {
            let mut p = csv(&nome, &bytes);
            if p.colunas.is_empty() {
                return Err(fx(
                    "importar-nenhum_dado_encontrado",
                    &[("nome", vx(&nome))],
                ));
            }
            p.origem = Origem::Importado {
                arquivo: nome,
                hash: sha256(&bytes),
            };
            Ok(p)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_com_ponto_e_virgula() {
        let p = csv("a.csv", "maquina;tempo\nA;1,5\nB;2,5\n".as_bytes());
        assert_eq!(p.nomes(), vec!["maquina", "tempo"]);
        assert_eq!(p.valores(1), vec![1.5, 2.5]);
        assert_eq!(p.colunas[0].tipo, crate::planilha::Tipo::Texto);
    }

    #[test]
    fn xlsx_com_virgula_decimal_em_texto_nao_vira_cabecalho() {
        let mut wb = rust_xlsxwriter::Workbook::new();
        let s = wb.add_worksheet();
        for (i, v) in ["12,5", "13,0", "11,75"].iter().enumerate() {
            s.write_string(i as u32, 0, *v).unwrap();
        }
        let b = wb.save_to_buffer().unwrap();
        let p = xlsx("m.xlsx", &b, None).unwrap();
        assert_eq!(p.nomes(), vec!["C1"]);
        assert_eq!(p.valores(0), vec![12.5, 13.0, 11.75]);
        assert!(p.nome.ends_with("(Sheet1)"), "{}", p.nome);
    }

    #[test]
    fn csv_sem_cabecalho() {
        let p = csv("a.csv", b"1,2\n3,4\n");
        assert_eq!(p.nomes(), vec!["C1", "C2"]);
        assert_eq!(p.valores(1), vec![2.0, 4.0]);
    }
}
