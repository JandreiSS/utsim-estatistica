//! Capacidade, cartas de controle e MSA abrem no UTSim Qualidade (decisão D3 e regra 2 da
//! integração da família: a ferramenta fica num lugar só). Enquanto o pedido entre apps
//! (`utsim-troca`) não existe, o Estatística grava a coluna escolhida num CSV que o
//! Qualidade lê e abre o Qualidade, se ele estiver instalado.

use std::path::{Path, PathBuf};

use crate::planilha::Planilha;

/// O produto do Qualidade no launcher.
pub const PRODUTO: &str = "qualidade";

/// As ferramentas do Qualidade que aparecem no menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ferramenta {
    Capacidade,
    Carta,
    Msa,
}

impl Ferramenta {
    pub const TODAS: [Ferramenta; 3] = [Ferramenta::Capacidade, Ferramenta::Carta, Ferramenta::Msa];

    pub fn nome(self) -> &'static str {
        match self {
            Ferramenta::Capacidade => "Capacidade do processo",
            Ferramenta::Carta => "Cartas de controle",
            Ferramenta::Msa => "Análise do sistema de medição (MSA)",
        }
    }

    /// O nome da ferramenta no pedido entre apps (`docs/plano_integracao_familia.md`, 2.2).
    pub fn chave(self) -> &'static str {
        match self {
            Ferramenta::Capacidade => "capacidade",
            Ferramenta::Carta => "carta",
            Ferramenta::Msa => "msa",
        }
    }

    /// Onde fica no Qualidade e que forma de dados a tela espera.
    pub fn onde(self) -> &'static str {
        match self {
            Ferramenta::Capacidade => {
                "A tela de capacidade com dados próprios ainda vai entrar na área Ferramentas do \
                 UTSim Qualidade. Hoje a aba CEP confere a estabilidade com o CSV (campo \"CSV do \
                 estudo\") e a capacidade simulada aparece em \"Simulação de qualidade\". Escolha \
                 uma coluna de medições, na ordem da coleta."
            }
            Ferramenta::Carta => {
                "No UTSim Qualidade, abra a aba CEP e cole o caminho do CSV no campo \"CSV do \
                 estudo\". Escolha uma coluna de medições, na ordem da coleta."
            }
            Ferramenta::Msa => {
                "A tela de MSA ainda vai entrar na área Ferramentas do UTSim Qualidade. O CSV já \
                 sai no formato que ela vai ler: escolha as colunas peça, operador e valor, \
                 nessa ordem."
            }
        }
    }
}

/// O programa do Qualidade: a versão ativa do launcher, senão ao lado deste programa.
pub fn localizar() -> Option<(PathBuf, PathBuf)> {
    use utsim_launcher_core::install::{Layout, launch_command};
    if let Some(raiz) = Layout::default_root()
        && let Ok((exe, _args, dir)) = launch_command(&Layout::new(raiz), PRODUTO)
    {
        return Some((exe, dir));
    }
    let eu = std::env::current_exe().ok()?;
    let dir = eu.parent()?.to_path_buf();
    let nome = if cfg!(windows) {
        "utsim-qualidade.exe"
    } else {
        "utsim-qualidade"
    };
    let exe = dir.join(nome);
    exe.is_file().then_some((exe, dir))
}

/// Abre o Qualidade (sem esperar).
pub fn abrir() -> Result<(), String> {
    let (exe, dir) = localizar().ok_or(
        "o UTSim Qualidade não está instalado neste computador: instale pelo launcher do UTSim",
    )?;
    std::process::Command::new(&exe)
        .current_dir(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui abrir {}: {e}", exe.display()))
}

/// O CSV das colunas para o Qualidade: `;` e vírgula decimal, cabeçalho com os nomes.
/// Com uma coluna só não há `;` para o leitor reconhecer a vírgula decimal: vai com ponto.
/// Linhas em que todas as colunas estão vazias ficam de fora.
pub fn csv(p: &Planilha, cols: &[usize]) -> Result<String, String> {
    if cols.is_empty() {
        return Err("escolha ao menos uma coluna".into());
    }
    let decimal = if cols.len() == 1 { "." } else { "," };
    let mut t = String::new();
    let cab: Vec<String> = cols
        .iter()
        .map(|&c| {
            p.colunas
                .get(c)
                .map(|x| x.nome.replace(';', ","))
                .ok_or("coluna inexistente")
        })
        .collect::<Result<_, _>>()?;
    t.push_str(&cab.join(";"));
    t.push('\n');
    for l in 0..p.linhas() {
        let cel: Vec<String> = cols
            .iter()
            .map(|&c| {
                let s = p.celula(l, c).trim();
                match crate::planilha::numero(s) {
                    Some(v) if p.colunas[c].tipo == crate::planilha::Tipo::Numero => {
                        format!("{v}").replace('.', decimal)
                    }
                    _ => s.replace(';', ","),
                }
            })
            .collect();
        if cel.iter().all(String::is_empty) {
            continue;
        }
        t.push_str(&cel.join(";"));
        t.push('\n');
    }
    Ok(t)
}

/// Grava o CSV em `estatistica/para_qualidade/` da unidade. Devolve o caminho.
pub fn gravar_csv(raiz: &Path, nome: &str, texto: &str) -> Result<PathBuf, String> {
    let dir = raiz.join("estatistica").join("para_qualidade");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let c = dir.join(format!("{}.csv", crate::relatorio::nome_arquivo(nome)));
    utsim_pasta::write_replace(&c, texto.as_bytes()).map_err(|e| e.to_string())?;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planilha::{Coluna, Tipo};

    #[test]
    fn csv_com_virgula_decimal() {
        let mut p = Planilha::nova("t", 0);
        p.colunas = vec![
            Coluna::nova(
                "peça",
                Tipo::Texto,
                vec!["P1".into(), "".into(), "P2".into()],
            ),
            Coluna::nova(
                "valor",
                Tipo::Numero,
                vec!["1.5".into(), "".into(), "2,25".into()],
            ),
        ];
        let t = csv(&p, &[0, 1]).unwrap();
        assert_eq!(t, "peça;valor\nP1;1,5\nP2;2,25\n");
        let lido = utsim_quality::data::parse(&t);
        assert!(lido.decimal_comma);
        assert_eq!(
            utsim_quality::data::number(&lido.rows[1][1], true),
            Some(2.25)
        );
    }
}
