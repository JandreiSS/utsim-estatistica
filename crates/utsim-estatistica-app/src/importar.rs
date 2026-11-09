//! Importação de planilhas: CSV (o mesmo leitor do `utsim qualidade`, com `;` e vírgula
//! decimal ou `,` e ponto) e xlsx (decisão D8 de `docs/plano_estatistica.md`). O xlsx é um
//! zip de XML: lemos as cadeias compartilhadas e as células da aba escolhida, sem
//! fórmulas (o valor guardado da última conta é o que vale).
//!
//! A planilha importada leva a origem `Importado` com o nome do arquivo e o SHA-256 dos bytes.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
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

/// Uma marca de XML: nome, atributos, se fecha (`</x>`) ou se é vazia (`<x/>`).
#[derive(Debug)]
struct Marca {
    nome: String,
    atributos: Vec<(String, String)>,
    fecha: bool,
    vazia: bool,
}

impl Marca {
    fn atributo(&self, nome: &str) -> Option<&str> {
        self.atributos
            .iter()
            .find(|(k, _)| k == nome || k.rsplit(':').next() == Some(nome))
            .map(|(_, v)| v.as_str())
    }

    /// O nome sem o prefixo do espaço de nomes (`x:c` vira `c`).
    fn local(&self) -> &str {
        self.nome.rsplit(':').next().unwrap_or(&self.nome)
    }
}

#[derive(Debug)]
enum Parte {
    Marca(Marca),
    Texto(String),
}

fn desescapar(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        out.push_str(&resto[..i]);
        resto = &resto[i..];
        let Some(fim) = resto.find(';') else {
            out.push_str(resto);
            return out;
        };
        let ent = &resto[1..fim];
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                u32::from_str_radix(&ent[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                out.push(c);
                resto = &resto[fim + 1..];
            }
            None => {
                out.push('&');
                resto = &resto[1..];
            }
        }
    }
    out.push_str(resto);
    out
}

/// Divide o XML em marcas e textos (sem validar; comentários, declarações e CDATA à parte).
fn partes(xml: &str) -> Vec<Parte> {
    let mut v = Vec::new();
    let mut resto = xml;
    while !resto.is_empty() {
        if let Some(r) = resto.strip_prefix("<![CDATA[") {
            let fim = r.find("]]>").unwrap_or(r.len());
            v.push(Parte::Texto(r[..fim].to_string()));
            resto = r.get(fim + 3..).unwrap_or("");
        } else if resto.starts_with("<!--") {
            let fim = resto.find("-->").map_or(resto.len(), |i| i + 3);
            resto = &resto[fim..];
        } else if resto.starts_with("<?") || resto.starts_with("<!") {
            let fim = resto.find('>').map_or(resto.len(), |i| i + 1);
            resto = &resto[fim..];
        } else if let Some(r) = resto.strip_prefix('<') {
            let fim = r.find('>').unwrap_or(r.len());
            let dentro = &r[..fim];
            resto = r.get(fim + 1..).unwrap_or("");
            let fecha = dentro.starts_with('/');
            let vazia = dentro.ends_with('/');
            let dentro = dentro.trim_start_matches('/').trim_end_matches('/');
            let nome_fim = dentro
                .find(|c: char| c.is_whitespace())
                .unwrap_or(dentro.len());
            let nome = dentro[..nome_fim].to_string();
            let mut atributos = Vec::new();
            let mut a = &dentro[nome_fim..];
            while let Some(eq) = a.find('=') {
                let k = a[..eq].trim().to_string();
                let r = a[eq + 1..].trim_start();
                let Some(aspa) = r.chars().next().filter(|c| *c == '"' || *c == '\'') else {
                    break;
                };
                let r = &r[1..];
                let fim = r.find(aspa).unwrap_or(r.len());
                atributos.push((k, desescapar(&r[..fim])));
                a = r.get(fim + 1..).unwrap_or("");
            }
            v.push(Parte::Marca(Marca {
                nome,
                atributos,
                fecha,
                vazia,
            }));
        } else {
            let fim = resto.find('<').unwrap_or(resto.len());
            v.push(Parte::Texto(desescapar(&resto[..fim])));
            resto = &resto[fim..];
        }
    }
    v
}

/// Coluna (a partir de 0) e linha (a partir de 0) de uma referência `B12`.
fn referencia(r: &str) -> Option<(usize, usize)> {
    let letras: String = r.chars().take_while(char::is_ascii_alphabetic).collect();
    if letras.is_empty() {
        return None;
    }
    let col = letras.chars().fold(0usize, |a, c| {
        a * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)
    }) - 1;
    let linha: usize = r[letras.len()..].parse().ok()?;
    Some((col, linha.checked_sub(1)?))
}

fn ler_arquivo(z: &mut zip::ZipArchive<Cursor<&[u8]>>, nome: &str) -> Option<String> {
    let mut f = z.by_name(nome).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// O texto dentro das marcas `<t>` de um trecho (cadeia compartilhada ou em linha).
fn textos_t(ps: &[Parte]) -> String {
    let mut s = String::new();
    let mut dentro = false;
    for p in ps {
        match p {
            Parte::Marca(m) if m.local() == "t" && !m.vazia => dentro = !m.fecha,
            // As anotações fonéticas não fazem parte do texto.
            Parte::Texto(t) if dentro => s.push_str(t),
            _ => {}
        }
    }
    s
}

fn compartilhadas(xml: &str) -> Vec<String> {
    let ps = partes(xml);
    let mut v = Vec::new();
    let mut ini = None;
    for (i, p) in ps.iter().enumerate() {
        if let Parte::Marca(m) = p
            && m.local() == "si"
        {
            if m.vazia {
                v.push(String::new());
            } else if !m.fecha {
                ini = Some(i);
            } else if let Some(a) = ini.take() {
                // Ignora o texto fonético (`rPh`).
                let mut trecho = Vec::new();
                let mut fon = 0;
                for q in &ps[a..i] {
                    if let Parte::Marca(m) = q
                        && m.local() == "rPh"
                        && !m.vazia
                    {
                        fon += if m.fecha { -1 } else { 1 };
                        continue;
                    }
                    if fon == 0 {
                        trecho.push(q);
                    }
                }
                let trecho: Vec<Parte> = trecho
                    .into_iter()
                    .map(|q| match q {
                        Parte::Texto(t) => Parte::Texto(t.clone()),
                        Parte::Marca(m) => Parte::Marca(Marca {
                            nome: m.nome.clone(),
                            atributos: Vec::new(),
                            fecha: m.fecha,
                            vazia: m.vazia,
                        }),
                    })
                    .collect();
                v.push(textos_t(&trecho));
            }
        }
    }
    v
}

/// As abas do arquivo: nome e caminho do XML dentro do zip, na ordem do livro.
fn abas(z: &mut zip::ZipArchive<Cursor<&[u8]>>) -> Vec<(String, String)> {
    let livro = ler_arquivo(z, "xl/workbook.xml").unwrap_or_default();
    let rels = ler_arquivo(z, "xl/_rels/workbook.xml.rels").unwrap_or_default();
    let mut alvo: BTreeMap<String, String> = BTreeMap::new();
    for p in partes(&rels) {
        if let Parte::Marca(m) = p
            && m.local() == "Relationship"
            && let (Some(id), Some(t)) = (m.atributo("Id"), m.atributo("Target"))
        {
            let t = t.trim_start_matches('/');
            let t = if t.starts_with("xl/") {
                t.to_string()
            } else {
                format!("xl/{t}")
            };
            alvo.insert(id.to_string(), t);
        }
    }
    let mut v = Vec::new();
    for p in partes(&livro) {
        if let Parte::Marca(m) = p
            && m.local() == "sheet"
            && !m.fecha
        {
            let nome = m.atributo("name").unwrap_or("Planilha").to_string();
            let caminho = m
                .atributos
                .iter()
                .find(|(k, _)| k == "r:id" || k.ends_with(":id"))
                .and_then(|(_, id)| alvo.get(id).cloned())
                .unwrap_or_else(|| format!("xl/worksheets/sheet{}.xml", v.len() + 1));
            v.push((nome, caminho));
        }
    }
    if v.is_empty() && z.by_name("xl/worksheets/sheet1.xml").is_ok() {
        v.push(("Planilha1".into(), "xl/worksheets/sheet1.xml".into()));
    }
    v
}

/// Os nomes das abas de um xlsx.
pub fn abas_xlsx(bytes: &[u8]) -> Result<Vec<String>, String> {
    let mut z =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("xlsx inválido: {e}"))?;
    Ok(abas(&mut z).into_iter().map(|(n, _)| n).collect())
}

/// Lê uma aba de um xlsx (`aba` `None`: a primeira). A primeira linha é o cabeçalho quando
/// tem algum texto.
pub fn xlsx(nome: &str, bytes: &[u8], aba: Option<&str>) -> Result<Planilha, String> {
    let mut z =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("xlsx inválido: {e}"))?;
    let lista = abas(&mut z);
    let (nome_aba, caminho) = match aba {
        Some(a) => lista
            .iter()
            .find(|(n, _)| n == a)
            .cloned()
            .ok_or_else(|| format!("a aba '{a}' não existe no arquivo"))?,
        None => lista.first().cloned().ok_or("o arquivo não tem abas")?,
    };
    let comp = ler_arquivo(&mut z, "xl/sharedStrings.xml")
        .map(|x| compartilhadas(&x))
        .unwrap_or_default();
    let xml = ler_arquivo(&mut z, &caminho).ok_or_else(|| format!("aba sem dados: {caminho}"))?;
    let mut grade: BTreeMap<(usize, usize), String> = BTreeMap::new();
    let ps = partes(&xml);
    let mut i = 0;
    let mut linha_atual = 0usize;
    let mut col_atual = 0usize;
    while i < ps.len() {
        if let Parte::Marca(m) = &ps[i] {
            if m.local() == "row" && !m.fecha {
                if let Some(r) = m.atributo("r").and_then(|r| r.parse::<usize>().ok()) {
                    linha_atual = r.saturating_sub(1);
                }
                col_atual = 0;
                if m.vazia {
                    linha_atual += 1;
                }
            } else if m.local() == "row" && m.fecha {
                linha_atual += 1;
            } else if m.local() == "c" && !m.fecha {
                let (c, l) = m
                    .atributo("r")
                    .and_then(referencia)
                    .unwrap_or((col_atual, linha_atual));
                col_atual = c + 1;
                let tipo = m.atributo("t").unwrap_or("n").to_string();
                if m.vazia {
                    i += 1;
                    continue;
                }
                // Junta até o fim da célula.
                let ini = i + 1;
                let mut fim = ini;
                while fim < ps.len() {
                    if let Parte::Marca(x) = &ps[fim]
                        && x.local() == "c"
                        && x.fecha
                    {
                        break;
                    }
                    fim += 1;
                }
                let trecho = &ps[ini..fim.min(ps.len())];
                let mut valor = String::new();
                let mut em_v = false;
                for p in trecho {
                    match p {
                        Parte::Marca(x) if x.local() == "v" && !x.vazia => em_v = !x.fecha,
                        Parte::Texto(t) if em_v => valor.push_str(t),
                        _ => {}
                    }
                }
                let texto = match tipo.as_str() {
                    "s" => valor
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|k| comp.get(k).cloned())
                        .unwrap_or_default(),
                    "inlineStr" => textos_t(trecho),
                    "b" => if valor.trim() == "1" {
                        "VERDADEIRO"
                    } else {
                        "FALSO"
                    }
                    .to_string(),
                    "e" => String::new(),
                    _ => valor.trim().to_string(),
                };
                if !texto.is_empty() {
                    grade.insert((l, c), texto);
                }
                i = fim;
            }
        }
        i += 1;
    }
    let nl = grade.keys().map(|(l, _)| l + 1).max().unwrap_or(0);
    let nc = grade.keys().map(|(_, c)| c + 1).max().unwrap_or(0);
    let mut linhas: Vec<Vec<String>> = (0..nl)
        .map(|l| {
            (0..nc)
                .map(|c| grade.get(&(l, c)).cloned().unwrap_or_default())
                .collect()
        })
        .collect();
    let cab = linhas.first().cloned().filter(|l| {
        l.iter()
            .any(|c| !c.trim().is_empty() && crate::planilha::numero(c).is_none())
    });
    if cab.is_some() {
        linhas.remove(0);
    }
    let mut p = de_linhas(&format!("{nome} ({nome_aba})"), cab, linhas);
    p.origem = Origem::Importado {
        arquivo: format!("{nome} ({nome_aba})"),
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
        "xls" => Err("o formato .xls antigo não é lido: salve como .xlsx ou .csv".into()),
        _ => {
            let mut p = csv(&nome, &bytes);
            if p.colunas.is_empty() {
                return Err(format!("{nome}: nenhum dado encontrado"));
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
    fn csv_sem_cabecalho() {
        let p = csv("a.csv", b"1,2\n3,4\n");
        assert_eq!(p.nomes(), vec!["C1", "C2"]);
        assert_eq!(p.valores(1), vec![2.0, 4.0]);
    }

    #[test]
    fn referencias_e_entidades() {
        assert_eq!(referencia("A1"), Some((0, 0)));
        assert_eq!(referencia("AB12"), Some((27, 11)));
        assert_eq!(desescapar("a &amp; b &lt;&#65;&#x42;"), "a & b <AB");
    }

    #[test]
    fn xml_de_celulas_em_linha() {
        let ps = partes(
            r#"<c r="A1" t="inlineStr"><is><t xml:space="preserve">olá &amp; até</t></is></c>"#,
        );
        assert_eq!(textos_t(&ps), "olá & até");
        let cs = compartilhadas(
            r#"<sst><si><t>a</t></si><si><r><t>b</t></r><r><t>c</t></r><rPh><t>x</t></rPh></si><si/></sst>"#,
        );
        assert_eq!(cs, vec!["a", "bc", ""]);
    }
}
