//! Capacidade, cartas de controle e MSA abrem no UTSim Qualidade (decisão D3 e regra 2 da
//! integração da família: a ferramenta fica num lugar só). O Estatística grava as colunas
//! escolhidas num CSV e abre o Qualidade com o pedido `abrir_ferramenta` de `utsim-troca`.
//! Enquanto o Qualidade não lê o arquivo de pedido, vão os argumentos diretos equivalentes
//! (`--utsim-abrir=<csv> --utsim-ferramenta=<chave>`), e o Qualidade cria um estudo com a
//! ferramenta e os dados.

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
    Pareto,
}

impl Ferramenta {
    pub const TODAS: [Ferramenta; 4] = [
        Ferramenta::Capacidade,
        Ferramenta::Carta,
        Ferramenta::Msa,
        Ferramenta::Pareto,
    ];

    pub fn nome(self) -> &'static str {
        match self {
            Ferramenta::Capacidade => "Capacidade do processo",
            Ferramenta::Carta => "Cartas de controle",
            Ferramenta::Msa => "Análise do sistema de medição (MSA)",
            Ferramenta::Pareto => "Pareto",
        }
    }

    /// O nome da ferramenta no pedido entre apps (`docs/plano_integracao_familia.md`, 2.2).
    pub fn chave(self) -> &'static str {
        match self {
            Ferramenta::Capacidade => "capacidade",
            Ferramenta::Carta => "carta",
            Ferramenta::Msa => "msa",
            Ferramenta::Pareto => "pareto",
        }
    }

    /// Onde fica no Qualidade e que forma de dados a tela espera.
    pub fn onde(self) -> &'static str {
        match self {
            Ferramenta::Capacidade => {
                "Escolha uma coluna de medições, na ordem da coleta (vale a última coluna de \
                 números). Os limites LIE e LSE são preenchidos no Qualidade."
            }
            Ferramenta::Carta => {
                "Escolha uma coluna de medições, na ordem da coleta. Com mais colunas, a primeira \
                 de números marcada é a medição e a outra é o subgrupo (amostra, lote, hora): \
                 o tamanho do subgrupo sai das repetições seguidas dela."
            }
            Ferramenta::Msa => {
                "Escolha as colunas peça, operador e medida. O Qualidade as acha pelo nome do \
                 cabeçalho (peca ou peça, operador, medida, medicao ou valor)."
            }
            Ferramenta::Pareto => {
                "Escolha a coluna das categorias (defeito, posto) e, se quiser, uma coluna de \
                 números para somar no lugar de contar. Vai já contado: categoria;contagem, da \
                 maior para a menor."
            }
        }
    }
}

/// Os dados que a ferramenta espera: as colunas na ordem que o Qualidade lê ([`ordem`]),
/// ou o Pareto já contado.
pub fn dados(f: Ferramenta, p: &Planilha, cols: &[usize]) -> Result<String, String> {
    match f {
        Ferramenta::Pareto => pareto_csv(p, cols),
        _ => csv(p, &ordem(f, p, cols)),
    }
}

/// Na carta e na capacidade o Qualidade usa a última coluna de números como medição: a
/// primeira coluna de números marcada vai para o fim, e as outras ficam antes, na ordem.
pub fn ordem(f: Ferramenta, p: &Planilha, cols: &[usize]) -> Vec<usize> {
    let mut v = cols.to_vec();
    if matches!(f, Ferramenta::Carta | Ferramenta::Capacidade)
        && let Some(i) = v.iter().position(|&c| {
            p.colunas
                .get(c)
                .is_some_and(|x| x.tipo == crate::planilha::Tipo::Numero)
        })
    {
        let c = v.remove(i);
        v.push(c);
    }
    v
}

/// O tamanho do subgrupo pela coluna de rótulos: repetições seguidas do mesmo valor, todas
/// do mesmo tamanho (a última pode ser menor). `None` sem repetição ou com tamanhos
/// diferentes.
pub fn subgrupo(p: &Planilha, rotulo: usize) -> Option<usize> {
    let mut grupos: Vec<usize> = Vec::new();
    let mut anterior: Option<&str> = None;
    for l in 0..p.linhas() {
        let r = p.celula(l, rotulo).trim();
        if r.is_empty() {
            continue;
        }
        match grupos.last_mut() {
            Some(n) if anterior == Some(r) => *n += 1,
            _ => grupos.push(1),
        }
        anterior = Some(r);
    }
    let (&n, resto) = grupos.split_first()?;
    let ok = n >= 2
        && resto
            .iter()
            .enumerate()
            .all(|(i, &m)| m == n || (i + 1 == resto.len() && m < n));
    ok.then_some(n)
}

/// As categorias da primeira coluna escolhida com a contagem (ou a soma da segunda
/// coluna, quando ela é de números), da maior para a menor.
pub fn pareto(p: &Planilha, cols: &[usize]) -> Result<Vec<(String, f64)>, String> {
    let &cat = cols.first().ok_or("escolha a coluna das categorias")?;
    if cat >= p.colunas.len() {
        return Err("coluna inexistente".into());
    }
    let peso = cols
        .get(1)
        .copied()
        .filter(|&c| c < p.colunas.len() && p.colunas[c].tipo == crate::planilha::Tipo::Numero);
    let mut v: Vec<(String, f64)> = Vec::new();
    for l in 0..p.linhas() {
        let nome = p.celula(l, cat).trim();
        if nome.is_empty() {
            continue;
        }
        let x = match peso {
            Some(c) => match crate::planilha::numero(p.celula(l, c)) {
                Some(x) => x,
                None => continue,
            },
            None => 1.0,
        };
        match v.iter_mut().find(|(n, _)| n == nome) {
            Some((_, s)) => *s += x,
            None => v.push((nome.to_string(), x)),
        }
    }
    if v.is_empty() {
        return Err("a coluna das categorias está vazia".into());
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(v)
}

/// O CSV do Pareto: `categoria;contagem`, com vírgula decimal.
pub fn pareto_csv(p: &Planilha, cols: &[usize]) -> Result<String, String> {
    let mut t = String::from("categoria;contagem\n");
    for (n, x) in pareto(p, cols)? {
        t.push_str(&format!(
            "{};{}\n",
            n.replace(';', ","),
            format!("{x}").replace('.', ",")
        ));
    }
    Ok(t)
}

/// O programa do Qualidade: a versão ativa do launcher, senão ao lado deste programa ou no
/// `PATH`.
pub fn localizar() -> Option<(PathBuf, PathBuf)> {
    use utsim_launcher_core::install::{Layout, launch_command};
    if let Some(raiz) = Layout::default_root()
        && let Ok((exe, _args, dir)) = launch_command(&Layout::new(raiz), PRODUTO)
    {
        return Some((exe, dir));
    }
    let exe = utsim_troca::localizar_programa("utsim-qualidade")?;
    let dir = exe.parent()?.to_path_buf();
    Some((exe, dir))
}

/// O pedido `abrir_ferramenta` com o CSV gravado e, na carta, o tamanho do subgrupo.
pub fn pedido(
    f: Ferramenta,
    csv: &Path,
    unidade: &Path,
    subgrupo: Option<usize>,
) -> Result<utsim_troca::Pedido, String> {
    let de = format!("estatistica {}", env!("CARGO_PKG_VERSION"));
    let mut p = utsim_troca::Pedido::abrir_ferramenta(&de, f.chave(), &[csv.to_path_buf()])
        .map_err(|e| e.to_string())?;
    p.contexto.unidade = Some(unidade.to_path_buf());
    p.entrada.subgrupo = subgrupo;
    Ok(p)
}

/// Abre o Qualidade com os argumentos dados (sem esperar).
pub fn abrir(args: &[String]) -> Result<(), String> {
    let (exe, dir) = localizar().ok_or(
        "o UTSim Qualidade não está instalado neste computador: instale pelo launcher do UTSim",
    )?;
    std::process::Command::new(&exe)
        .args(args)
        .current_dir(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não consegui abrir {}: {e}", exe.display()))
}

/// O CSV das colunas para o Qualidade: `;` e vírgula decimal, cabeçalho com os nomes.
/// Com uma coluna só não há `;` para o leitor reconhecer a vírgula decimal: vai com ponto,
/// e a vírgula dos textos vira espaço (senão o leitor a toma por separador). Linhas em que todas as colunas estão vazias ficam de fora.
pub fn csv(p: &Planilha, cols: &[usize]) -> Result<String, String> {
    if cols.is_empty() {
        return Err("escolha ao menos uma coluna".into());
    }
    let uma = cols.len() == 1;
    let decimal = if uma { "." } else { "," };
    let texto = |s: &str| {
        let s = s.replace(';', ",");
        if uma { s.replace(',', " ") } else { s }
    };
    let mut t = String::new();
    let cab: Vec<String> = cols
        .iter()
        .map(|&c| {
            p.colunas
                .get(c)
                .map(|x| texto(&x.nome))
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
                    _ => texto(s),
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
    fn pareto_conta_ou_soma_e_ordena() {
        let mut p = Planilha::nova("t", 0);
        p.colunas = vec![
            Coluna::nova(
                "defeito",
                Tipo::Texto,
                [
                    "risco", "rebarba", "risco", "", "trinca", "risco", "rebarba",
                ]
                .map(String::from)
                .to_vec(),
            ),
            Coluna::nova(
                "custo",
                Tipo::Numero,
                ["1", "10", "1", "5", "2,5", "1", "10"]
                    .map(String::from)
                    .to_vec(),
            ),
        ];
        assert_eq!(
            pareto_csv(&p, &[0]).unwrap(),
            "categoria;contagem\nrisco;3\nrebarba;2\ntrinca;1\n"
        );
        assert_eq!(
            dados(Ferramenta::Pareto, &p, &[0, 1]).unwrap(),
            "categoria;contagem\nrebarba;20\nrisco;3\ntrinca;2,5\n"
        );
        assert!(pareto(&p, &[]).is_err());
    }

    #[test]
    fn carta_poe_a_medicao_no_fim_e_acha_o_subgrupo() {
        let mut p = Planilha::nova("t", 0);
        let lote = ["1", "1", "1", "2", "2", "2", "3", "3"]
            .map(String::from)
            .to_vec();
        let medida = ["10", "11", "12", "10", "9", "10", "11", "12"]
            .map(String::from)
            .to_vec();
        p.colunas = vec![
            Coluna::nova("medida", Tipo::Numero, medida),
            Coluna::nova("lote", Tipo::Numero, lote),
            Coluna::nova("nota, obs", Tipo::Texto, vec!["a,b".into()]),
        ];
        assert_eq!(ordem(Ferramenta::Carta, &p, &[0, 1]), vec![1, 0]);
        assert_eq!(ordem(Ferramenta::Pareto, &p, &[0, 1]), vec![0, 1]);
        assert_eq!(subgrupo(&p, 1), Some(3));
        assert_eq!(subgrupo(&p, 0), None);
        let t = dados(Ferramenta::Carta, &p, &[0, 1]).unwrap();
        assert!(t.starts_with("lote;medida\n1;10\n"), "{t}");
        // Uma coluna: a vírgula do texto não vira separador.
        let t = csv(&p, &[2]).unwrap();
        let lido = utsim_quality::data::parse(&t);
        assert_eq!(lido.header, Some(vec!["nota  obs".to_string()]));
        assert_eq!(lido.rows[0], vec!["a b".to_string()]);
    }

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
