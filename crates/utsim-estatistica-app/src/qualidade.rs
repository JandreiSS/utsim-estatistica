//! Capacidade, cartas de controle e MSA abrem no UTSim Qualidade (decisão D3 e regra 2 da
//! integração da família: a ferramenta fica num lugar só). O Estatística grava as colunas
//! escolhidas num CSV, grava o pedido `abrir_ferramenta` de `utsim-troca` em
//! `estatistica/pedidos/<autor>/` da unidade e abre o Qualidade com
//! `--utsim-pedido=<arquivo>`. O Qualidade cria um estudo com a ferramenta e os dados e, ao
//! fechar, grava a resposta ao lado do pedido. O Estatística a lê e mostra os indicadores
//! ([`resultado_da_resposta`]), mesmo que tenha sido fechado antes: ao abrir a unidade, os
//! pedidos da pasta do autor voltam a esperar ([`pendentes`]). Lido, o par pedido e
//! resposta vai para `lidos/` ([`arquivar`]).

use crate::texto::{fx, tx, vx};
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
            Ferramenta::Capacidade => tx("qualidade-capacidade_do_processo"),
            Ferramenta::Carta => tx("qualidade-cartas_de_controle"),
            Ferramenta::Msa => tx("qualidade-analise_do_sistema_de_medicao"),
            Ferramenta::Pareto => tx("qualidade-pareto"),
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
            Ferramenta::Capacidade => tx("qualidade-escolha_uma_coluna_de_medicoes"),
            Ferramenta::Carta => tx("qualidade-escolha_uma_coluna_de_medicoes-2"),
            Ferramenta::Msa => tx("qualidade-escolha_as_colunas_peca_operador"),
            Ferramenta::Pareto => tx("qualidade-escolha_a_coluna_das_categorias"),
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
    let &cat = cols
        .first()
        .ok_or(tx("qualidade-escolha_a_coluna_das_categorias-2"))?;
    if cat >= p.colunas.len() {
        return Err(tx("qualidade-coluna_inexistente").into());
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
        return Err(tx("qualidade-a_coluna_das_categorias_esta").into());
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

/// A origem dos dados como vai no pedido (`utsim_troca::origem`): o Qualidade mostra junto
/// do estudo se são medições da fábrica ou saída de simulação.
pub fn origem_do_pedido(o: &crate::planilha::Origem) -> &'static str {
    use crate::planilha::Origem;
    match o {
        Origem::Manual => utsim_troca::origem::MANUAL,
        Origem::Importado { .. } => utsim_troca::origem::IMPORTADO,
        Origem::Simulado { .. } => utsim_troca::origem::SIMULADO,
        Origem::Real { .. } => utsim_troca::origem::REAL,
    }
}

/// O pedido `abrir_ferramenta` com o CSV gravado, a origem dos dados e, na carta, o tamanho
/// do subgrupo.
pub fn pedido(
    f: Ferramenta,
    csv: &Path,
    unidade: &Path,
    subgrupo: Option<usize>,
    origem: &crate::planilha::Origem,
) -> Result<utsim_troca::Pedido, String> {
    let de = format!("estatistica {}", env!("CARGO_PKG_VERSION"));
    let mut p = utsim_troca::Pedido::abrir_ferramenta(&de, f.chave(), &[csv.to_path_buf()])
        .map_err(|e| e.to_string())?;
    p.contexto.unidade = Some(unidade.to_path_buf());
    p.entrada.subgrupo = subgrupo;
    p.entrada.origem = Some(origem_do_pedido(origem).to_string());
    p.entrada.origem_detalhe = Some(origem.texto());
    Ok(p)
}

/// A pasta dos pedidos de um autor na unidade (cada pessoa lê só as respostas dela).
/// O nome é o do autor simplificado mais o começo do SHA-256 do nome exato, para "Ana
/// Lima" e "Ana-Lima" não dividirem a pasta.
pub fn pasta_pedidos(raiz: &Path, autor: &str) -> PathBuf {
    let autor = autor.trim();
    let a = if autor.is_empty() {
        "sem_autor".to_string()
    } else {
        let h = crate::importar::sha256(autor.as_bytes());
        format!("{}_{}", crate::relatorio::nome_arquivo(autor), &h[..8])
    };
    raiz.join("estatistica").join("pedidos").join(a)
}

/// Os pedidos ainda sem resposta lida numa pasta de pedidos (os de `lidos/` ficam de
/// fora). Arquivos que não são pedidos válidos são ignorados.
pub fn pendentes(pasta: &Path) -> Vec<utsim_troca::Pedido> {
    let Ok(ler) = std::fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut v: Vec<(PathBuf, utsim_troca::Pedido)> = ler
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|c| {
            c.is_file()
                && c.file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with(utsim_troca::SUFIXO_PEDIDO))
        })
        .filter_map(|c| utsim_troca::Pedido::ler(&c).ok().map(|p| (c, p)))
        .filter_map(|(c, mut p)| {
            // A resposta é procurada nesta pasta, não no caminho gravado: a unidade pode
            // estar aberta noutro computador, noutra letra de disco.
            let nome = p.resposta.as_deref()?.file_name()?.to_owned();
            p.resposta = Some(pasta.join(nome));
            Some((c, p))
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v.into_iter().map(|(_, p)| p).collect()
}

/// Move a resposta e o pedido para `lidos/`, na pasta do pedido, para não ler de novo. A
/// resposta vai primeiro: se o pedido não puder ser movido, ele fica sem resposta e não é
/// lido duas vezes.
pub fn arquivar(p: &utsim_troca::Pedido) -> Result<(), String> {
    let Some(resposta) = p.resposta.as_deref() else {
        return Ok(());
    };
    let Some(pasta) = resposta.parent() else {
        return Ok(());
    };
    let lidos = pasta.join("lidos");
    std::fs::create_dir_all(&lidos).map_err(|e| format!("{}: {e}", lidos.display()))?;
    for c in [resposta.to_path_buf(), pasta.join(p.nome_arquivo())] {
        if let Some(n) = c.file_name()
            && c.is_file()
        {
            std::fs::rename(&c, lidos.join(n)).map_err(|e| format!("{}: {e}", c.display()))?;
        }
    }
    Ok(())
}

fn texto_json(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        serde_json::Value::Number(n) => n
            .as_f64()
            .map(crate::planilha::fmt)
            .unwrap_or_else(|| n.to_string()),
        outro => outro.to_string(),
    }
}

fn lista_de_textos(v: Option<&serde_json::Value>) -> Vec<String> {
    match v {
        Some(serde_json::Value::Array(a)) => a
            .iter()
            .map(|x| match x {
                // Um achado em objeto: o texto, a descrição ou o título, se houver.
                serde_json::Value::Object(o) => ["texto", "descricao", "titulo", "mensagem"]
                    .iter()
                    .find_map(|k| o.get(*k).map(texto_json))
                    .unwrap_or_else(|| x.to_string()),
                _ => texto_json(x),
            })
            .filter(|s| !s.trim().is_empty())
            .collect(),
        Some(serde_json::Value::String(s)) if !s.trim().is_empty() => vec![s.clone()],
        _ => Vec::new(),
    }
}

/// O que o Qualidade respondeu, como um resultado do Estatística: uma tabela de
/// indicadores por aplicação (`dados.aplicacoes[]`: título, indicadores com nome, valor e
/// nota, achados, avisos, conclusão). Campos que faltam ficam de fora.
pub fn resultado_da_resposta(r: &utsim_troca::Resposta) -> crate::analise::Resultado {
    use crate::analise::{Resultado, Tabela};
    let mut out = Resultado::default();
    let aplicacoes = r
        .resultado
        .as_ref()
        .and_then(|x| x.dados.get("aplicacoes"))
        .and_then(|a| a.as_array())
        .cloned()
        .unwrap_or_default();
    let mut conclusoes = Vec::new();
    for a in &aplicacoes {
        let titulo = a.get("titulo").map(texto_json).unwrap_or_default();
        let mut t = Tabela {
            titulo: if titulo.is_empty() {
                tx("qualidade-indicadores").into()
            } else {
                titulo.clone()
            },
            cabecalho: vec![
                tx("qualidade-indicador").into(),
                "valor".into(),
                "nota".into(),
            ],
            linhas: Vec::new(),
        };
        for i in a
            .get("indicadores")
            .and_then(|x| x.as_array())
            .into_iter()
            .flatten()
        {
            let nome = i.get("nome").map(texto_json).unwrap_or_default();
            let valor = i.get("valor");
            if let Some(v) = valor.and_then(|v| v.as_f64()) {
                let rotulo = if aplicacoes.len() > 1 && !titulo.is_empty() {
                    format!("{titulo}: {nome}")
                } else {
                    nome.clone()
                };
                out.valores.push((rotulo, v));
            }
            t.linhas.push(vec![
                nome,
                valor.map(texto_json).unwrap_or_default(),
                i.get("nota").map(texto_json).unwrap_or_default(),
            ]);
        }
        if !t.linhas.is_empty() {
            out.tabelas.push(t);
        }
        let achados = lista_de_textos(a.get("achados"));
        if !achados.is_empty() {
            let sufixo = if titulo.is_empty() {
                String::new()
            } else {
                format!(" ({titulo})")
            };
            out.tabelas.push(Tabela {
                titulo: fx("qualidade-achados", &[("sufixo", vx(&sufixo))]),
                cabecalho: vec![tx("qualidade-achado").into()],
                linhas: achados.into_iter().map(|x| vec![x]).collect(),
            });
        }
        out.avisos.extend(lista_de_textos(a.get("avisos")));
        let c = a.get("conclusao").map(texto_json).unwrap_or_default();
        if !c.trim().is_empty() {
            conclusoes.push(c);
        }
    }
    out.conclusao = if conclusoes.is_empty() {
        tx("qualidade-o_utsim_qualidade_concluiu_o").into()
    } else {
        conclusoes.join("; ")
    };
    out
}

/// Abre o Qualidade com os argumentos dados (sem esperar).
pub fn abrir(args: &[String]) -> Result<(), String> {
    let (exe, dir) = localizar().ok_or(tx("qualidade-o_utsim_qualidade_nao_esta"))?;
    std::process::Command::new(&exe)
        .args(args)
        .current_dir(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| {
            fx(
                "qualidade-nao_consegui_abrir",
                &[("exe", vx(&exe.display())), ("e", vx(&e))],
            )
        })
}

/// O CSV das colunas para o Qualidade: `;` e vírgula decimal, cabeçalho com os nomes.
/// Com uma coluna só não há `;` para o leitor reconhecer a vírgula decimal: vai com ponto,
/// e a vírgula dos textos vira espaço (senão o leitor a toma por separador). Linhas em que todas as colunas estão vazias ficam de fora.
pub fn csv(p: &Planilha, cols: &[usize]) -> Result<String, String> {
    if cols.is_empty() {
        return Err(tx("qualidade-escolha_ao_menos_uma_coluna").into());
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
                .ok_or(tx("qualidade-coluna_inexistente"))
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
