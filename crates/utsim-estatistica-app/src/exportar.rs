//! Exportar a planilha em xlsx (`rust_xlsxwriter`, a mesma versão fixa das outras crates):
//! a aba "Dados" com o cabeçalho e as células (números como números, o resto como texto) e
//! a aba "Origem" com a origem dos dados, o hash e o momento da exportação.

use crate::texto::{fx, tx, vx};
use std::path::{Path, PathBuf};

use rust_xlsxwriter::{Format, Workbook};

use crate::planilha::{Planilha, Tipo, numero};

fn erro(e: rust_xlsxwriter::XlsxError) -> String {
    fx("exportar-nao_consegui_montar_o_xlsx", &[("e", vx(&e))])
}

/// Os bytes do xlsx da planilha. Linhas todas vazias no fim ficam de fora.
pub fn xlsx(p: &Planilha, emitido: &str) -> Result<Vec<u8>, String> {
    let mut q = p.clone();
    q.aparar();
    let mut wb = Workbook::new();
    let negrito = Format::new().set_bold();
    let dados = wb.add_worksheet();
    dados.set_name(tx("exportar-dados")).map_err(erro)?;
    for (j, c) in q.colunas.iter().enumerate() {
        let col = j as u16;
        dados
            .write_string_with_format(0, col, &c.nome, &negrito)
            .map_err(erro)?;
        for (i, t) in c.celulas.iter().enumerate() {
            let lin = i as u32 + 1;
            let t = t.trim();
            if t.is_empty() {
                continue;
            }
            match numero(t).filter(|_| c.tipo == Tipo::Numero) {
                Some(v) => dados.write_number(lin, col, v).map_err(erro)?,
                None => dados.write_string(lin, col, t).map_err(erro)?,
            };
        }
        dados.set_column_width(col, 14).map_err(erro)?;
    }
    let origem = wb.add_worksheet();
    origem.set_name(tx("exportar-origem")).map_err(erro)?;
    let linhas = [
        (tx("exportar-planilha"), q.nome.clone()),
        (tx("exportar-origem_dos_dados"), q.origem.texto()),
        (tx("exportar-sha_256_dos_dados"), q.hash()),
        (tx("exportar-exportada_em"), emitido.to_string()),
        (tx("exportar-programa"), crate::TITULO.to_string()),
    ];
    for (i, (k, v)) in linhas.iter().enumerate() {
        origem
            .write_string_with_format(i as u32, 0, *k, &negrito)
            .map_err(erro)?;
        origem.write_string(i as u32, 1, v).map_err(erro)?;
    }
    origem.set_column_width(0, 20).map_err(erro)?;
    origem.set_column_width(1, 80).map_err(erro)?;
    wb.save_to_buffer().map_err(erro)
}

/// Grava em `estatistica/exportados/<nome>.xlsx` da unidade. Devolve o caminho.
pub fn gravar(raiz: &Path, p: &Planilha, emitido: &str) -> Result<PathBuf, String> {
    let bytes = xlsx(p, emitido)?;
    let dir = raiz.join("estatistica").join("exportados");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let c = dir.join(format!("{}.xlsx", crate::relatorio::nome_arquivo(&p.nome)));
    utsim_pasta::write_replace(&c, &bytes).map_err(|e| e.to_string())?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planilha::Coluna;

    #[test]
    fn exporta_e_o_leitor_do_app_le_de_volta() {
        let mut p = Planilha::nova("medidas", 0);
        p.colunas = vec![
            Coluna::nova(
                "máquina",
                Tipo::Texto,
                vec!["M1".into(), "M2".into(), "".into()],
            ),
            Coluna::nova(
                "tempo",
                Tipo::Numero,
                vec!["1,5".into(), "2.25".into(), "".into()],
            ),
        ];
        let b = xlsx(&p, "2026-11-09").unwrap();
        assert_eq!(
            crate::importar::abas_xlsx(&b).unwrap(),
            vec!["Dados".to_string(), "Origem".into()]
        );
        let lida = crate::importar::xlsx("medidas", &b, Some("Dados")).unwrap();
        assert_eq!(lida.nomes(), vec!["máquina".to_string(), "tempo".into()]);
        assert_eq!(lida.colunas[1].tipo, Tipo::Numero);
        assert_eq!(lida.valores(1), vec![1.5, 2.25]);
        assert_eq!(lida.celula(1, 0), "M2");
    }
}
