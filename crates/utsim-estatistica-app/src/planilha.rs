//! A planilha: colunas tipadas (número, texto, data) com o mesmo número de linhas, e as
//! operações de dados (empilhar, desempilhar, codificar, subconjunto, ordenar e calculadora).
//! Tudo puro, sem janela: as telas só chamam estas funções.
//!
//! Uma célula guarda o texto digitado ou importado. O tipo da coluna diz como lê-lo: numa
//! coluna de números, `1,5` e `1.5` valem 1,5, e uma célula vazia é um valor ausente.

use crate::texto::{fx, tx, vx};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::calculadora;

/// O tipo de uma coluna.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tipo {
    #[default]
    #[serde(rename = "numero")]
    Numero,
    #[serde(rename = "texto")]
    Texto,
    #[serde(rename = "data")]
    Data,
}

impl Tipo {
    pub const TODOS: [Tipo; 3] = [Tipo::Numero, Tipo::Texto, Tipo::Data];

    pub fn nome(self) -> &'static str {
        match self {
            Tipo::Numero => tx("planilha-numero"),
            Tipo::Texto => tx("planilha-texto"),
            Tipo::Data => tx("planilha-data"),
        }
    }
}

/// De onde vieram os dados (regra da família: a origem fica sempre visível).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo")]
pub enum Origem {
    #[default]
    #[serde(rename = "manual")]
    Manual,
    /// Importada de um arquivo, com o SHA-256 dos bytes.
    #[serde(rename = "importado")]
    Importado { arquivo: String, hash: String },
    /// Saída de uma simulação: o caminho do modelo, o que foi rodado (replicações,
    /// experimento, semente) e o SHA-256 do arquivo do modelo (vazio nas planilhas
    /// gravadas antes da E2).
    #[serde(rename = "simulado")]
    Simulado {
        modelo: String,
        detalhe: String,
        #[serde(default)]
        hash: String,
    },
    /// Medição da fábrica. Vinda do gêmeo digital, guarda a pasta da gravação (ou o
    /// endereço do painel local), o modelo do gêmeo e o SHA-256 dos arquivos de leituras;
    /// os três ficam vazios numa planilha gravada antes disso.
    #[serde(rename = "real")]
    Real {
        detalhe: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        gravacao: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        modelo: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        hash: String,
    },
}

impl Origem {
    pub fn texto(&self) -> String {
        match self {
            Origem::Manual => tx("planilha-manual").into(),
            Origem::Importado { arquivo, hash } => fx(
                "planilha-importado_de_sha_256",
                &[("arquivo", vx(&arquivo)), ("hash", vx(&curto(hash)))],
            ),
            Origem::Simulado {
                modelo,
                detalhe,
                hash,
            } if !hash.is_empty() => fx(
                "planilha-simulado_sha_256_do_modelo",
                &[
                    ("modelo", vx(&modelo)),
                    ("detalhe", vx(&detalhe)),
                    ("hash", vx(&curto(hash))),
                ],
            ),
            Origem::Simulado {
                modelo, detalhe, ..
            } => fx(
                "planilha-simulado",
                &[("modelo", vx(&modelo)), ("detalhe", vx(&detalhe))],
            ),
            Origem::Real {
                detalhe, gravacao, ..
            } if gravacao.is_empty() => fx("planilha-real", &[("detalhe", vx(&detalhe))]),
            // O painel do gêmeo não tem arquivo para dar hash.
            Origem::Real {
                detalhe,
                gravacao,
                hash,
                ..
            } if hash.is_empty() => fx(
                "gemeo-origem_painel",
                &[("gravacao", vx(&gravacao)), ("detalhe", vx(&detalhe))],
            ),
            Origem::Real {
                detalhe,
                gravacao,
                hash,
                ..
            } => fx(
                "gemeo-origem",
                &[
                    ("gravacao", vx(&gravacao)),
                    ("detalhe", vx(&detalhe)),
                    ("hash", vx(&curto(hash))),
                ],
            ),
        }
    }
}

fn curto(h: &str) -> &str {
    h.get(..12).unwrap_or(h)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Coluna {
    pub nome: String,
    pub tipo: Tipo,
    pub celulas: Vec<String>,
    /// O tipo foi escolhido à mão: a grade não o deduz de novo dos valores.
    #[serde(default)]
    pub tipo_fixo: bool,
    /// Os níveis no processo (baixo, alto) de um fator criado pelo DOE, o que vale −1 e +1:
    /// as análises do DOE codificam a coluna antes de ajustar o modelo. Ficam na própria
    /// coluna para acompanhá-la ao renomear, remover, desfazer e copiar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub niveis_doe: Option<(f64, f64)>,
    /// O campo do modelo do UTSim que este fator muda, depois de "DOE > Rodar o plano no
    /// modelo": o melhor ponto volta ao modelo por ele.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campo_modelo: Option<CampoModelo>,
}

/// O campo do modelo que um fator do DOE muda: a chave (`objeto.campo` ou `run.campo`, as
/// mesmas dos cenários do UTSim) e o valor em RON com `{x}` no lugar do nível; `inteiro`
/// arredonda o nível (campos como `capacity`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CampoModelo {
    pub chave: String,
    pub valor: String,
    #[serde(default)]
    pub inteiro: bool,
}

impl Coluna {
    pub fn nova(nome: &str, tipo: Tipo, celulas: Vec<String>) -> Coluna {
        Coluna {
            nome: nome.to_string(),
            tipo,
            celulas,
            tipo_fixo: false,
            niveis_doe: None,
            campo_modelo: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Planilha {
    #[serde(default)]
    pub id: String,
    pub nome: String,
    #[serde(default)]
    pub origem: Origem,
    pub colunas: Vec<Coluna>,
}

/// Lê um número escrito com vírgula ou ponto decimal (`1,5`, `1.5`, `1.234,5`, `1,234.5`).
/// Com as duas marcas, a última é a decimal. Uma marca só é sempre decimal: é a forma que o
/// próprio app grava; o milhar digitado pelo usuário vira número em [`entrada`]. Vazio ou
/// texto: `None`.
pub fn numero(texto: &str) -> Option<f64> {
    let t = texto.trim().trim_matches('"').replace(' ', "");
    if t.is_empty() {
        return None;
    }
    let t = match (t.rfind(','), t.rfind('.')) {
        (Some(v), Some(p)) if v > p => t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t.replace(',', ""),
        (Some(_), None) => t.replace(',', "."),
        _ => t,
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// O texto que o usuário digitou ou colou numa célula, com o separador de milhar da língua
/// tirado: em português `1.234` é mil duzentos e trinta e quatro e fica `1234`; em inglês
/// `1,234` e `1,234.5` ficam `1234` e `1234.5`. O resto (`1,5`, `0.25`, texto) fica como
/// veio, porque [`numero`] lê com uma marca só como decimal.
pub fn entrada(texto: &str) -> String {
    let t = texto.trim();
    let milhar = utsim_idiomas::atual().separador_decimal() == '.';
    let (marca, decimal) = if milhar { (',', '.') } else { ('.', ',') };
    let (inteiro, fracao) = match t.split_once(decimal) {
        Some((i, f)) if milhar && !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) => {
            (i, Some(f))
        }
        Some(_) => return t.to_string(),
        None => (t, None),
    };
    let sem_sinal = inteiro.strip_prefix(['-', '+']).unwrap_or(inteiro);
    let mut grupos = sem_sinal.split(marca);
    let primeiro = grupos.next().unwrap_or_default();
    let agrupado = sem_sinal.contains(marca)
        && (1..=3).contains(&primeiro.len())
        && !primeiro.starts_with('0')
        && primeiro.bytes().all(|b| b.is_ascii_digit())
        && grupos.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
    if !agrupado {
        return t.to_string();
    }
    let mut s = inteiro.replace(marca, "");
    if let Some(f) = fracao {
        s.push('.');
        s.push_str(f);
    }
    s
}

/// Uma data `aaaa-mm-dd` ou `dd/mm/aaaa`, como número de dias para ordenar.
pub fn data(texto: &str) -> Option<i64> {
    let t = texto.trim();
    let (a, m, d) = if let Some((a, r)) = t.split_once('-') {
        let (m, d) = r.split_once('-')?;
        (a, m, d.get(..2).unwrap_or(d))
    } else {
        let mut p = t.split('/');
        let d = p.next()?;
        let m = p.next()?;
        let a = p.next()?;
        (a.get(..4).unwrap_or(a), m, d)
    };
    let (a, m, d): (i64, i64, i64) = (a.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1000..=9999).contains(&a) {
        return None;
    }
    Some(a * 372 + (m - 1) * 31 + d - 1)
}

/// O tipo que melhor descreve as células: número se todas as não vazias forem números,
/// data se todas forem datas, senão texto. Coluna vazia: número.
pub fn inferir(celulas: &[String]) -> Tipo {
    let cheias: Vec<&String> = celulas.iter().filter(|c| !c.trim().is_empty()).collect();
    if cheias.iter().all(|c| numero(c).is_some()) {
        Tipo::Numero
    } else if cheias.iter().all(|c| data(c).is_some()) {
        Tipo::Data
    } else {
        Tipo::Texto
    }
}

/// Um número para mostrar: até 6 algarismos significativos, com a marca decimal da língua.
pub fn fmt(v: f64) -> String {
    if v.is_nan() {
        return "—".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "∞".into() } else { "-∞".into() };
    }
    if v == v.trunc() && v.abs() < 1e12 {
        return format!("{v:.0}");
    }
    let a = v.abs();
    let s = if !(1e-4..1e9).contains(&a) {
        format!("{v:.4e}")
    } else {
        let casas = (5 - a.log10().floor() as i32).clamp(0, 9) as usize;
        let s = format!("{v:.casas$}");
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    // A marca decimal da língua (vírgula em todas menos no inglês).
    utsim_idiomas::marca_decimal(&s)
}

/// Operador de uma condição do subconjunto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operador {
    Igual,
    Diferente,
    Menor,
    MenorIgual,
    Maior,
    MaiorIgual,
    Contem,
}

impl Operador {
    pub const TODOS: [Operador; 7] = [
        Operador::Igual,
        Operador::Diferente,
        Operador::Menor,
        Operador::MenorIgual,
        Operador::Maior,
        Operador::MaiorIgual,
        Operador::Contem,
    ];

    pub fn simbolo(self) -> &'static str {
        match self {
            Operador::Igual => "=",
            Operador::Diferente => "≠",
            Operador::Menor => "<",
            Operador::MenorIgual => "≤",
            Operador::Maior => ">",
            Operador::MaiorIgual => "≥",
            Operador::Contem => tx("planilha-contem"),
        }
    }
}

impl Planilha {
    /// Uma planilha vazia com três colunas numéricas (C1 a C3) e `linhas` linhas.
    pub fn nova(nome: &str, linhas: usize) -> Planilha {
        Planilha {
            id: String::new(),
            nome: nome.to_string(),
            origem: Origem::Manual,
            colunas: (1..=3)
                .map(|i| {
                    Coluna::nova(
                        &format!("C{}", i),
                        Tipo::Numero,
                        vec![String::new(); linhas],
                    )
                })
                .collect(),
        }
    }

    pub fn linhas(&self) -> usize {
        self.colunas
            .iter()
            .map(|c| c.celulas.len())
            .max()
            .unwrap_or(0)
    }

    /// Deixa todas as colunas com o mesmo número de linhas.
    pub fn igualar(&mut self) {
        let n = self.linhas();
        for c in &mut self.colunas {
            c.celulas.resize(n, String::new());
        }
    }

    pub fn indice(&self, nome: &str) -> Option<usize> {
        self.colunas.iter().position(|c| c.nome == nome)
    }

    pub fn nomes(&self) -> Vec<String> {
        self.colunas.iter().map(|c| c.nome.clone()).collect()
    }

    /// Um nome de coluna ainda livre a partir de `base`.
    pub fn nome_livre(&self, base: &str) -> String {
        let base = if base.trim().is_empty() {
            "C"
        } else {
            base.trim()
        };
        if self.indice(base).is_none() {
            return base.to_string();
        }
        (2..)
            .map(|i| format!("{base} {i}"))
            .find(|n| self.indice(n).is_none())
            .expect("nome")
    }

    pub fn celula(&self, linha: usize, col: usize) -> &str {
        self.colunas
            .get(col)
            .and_then(|c| c.celulas.get(linha))
            .map_or("", String::as_str)
    }

    /// Grava uma célula, acrescentando linhas se preciso.
    pub fn definir(&mut self, linha: usize, col: usize, texto: &str) {
        if col >= self.colunas.len() {
            return;
        }
        if linha >= self.linhas() {
            for c in &mut self.colunas {
                c.celulas.resize(linha + 1, String::new());
            }
        }
        self.colunas[col].celulas[linha] = texto.to_string();
    }

    /// Os valores de uma coluna lidos pelo tipo dela (`None`: ausente ou inválido).
    pub fn numeros(&self, col: usize) -> Vec<Option<f64>> {
        let Some(c) = self.colunas.get(col) else {
            return Vec::new();
        };
        let mut v: Vec<Option<f64>> = match c.tipo {
            Tipo::Numero => c.celulas.iter().map(|s| numero(s)).collect(),
            Tipo::Data => c
                .celulas
                .iter()
                .map(|s| data(s).map(|d| d as f64))
                .collect(),
            Tipo::Texto => c.celulas.iter().map(|_| None).collect(),
        };
        v.resize(self.linhas(), None);
        v
    }

    /// Só os números presentes de uma coluna.
    pub fn valores(&self, col: usize) -> Vec<f64> {
        self.numeros(col).into_iter().flatten().collect()
    }

    /// Células não vazias que não combinam com o tipo da coluna (linhas, a partir de 0).
    pub fn invalidas(&self, col: usize) -> Vec<usize> {
        let Some(c) = self.colunas.get(col) else {
            return Vec::new();
        };
        c.celulas
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                !s.trim().is_empty()
                    && match c.tipo {
                        Tipo::Numero => numero(s).is_none(),
                        Tipo::Data => data(s).is_none(),
                        Tipo::Texto => false,
                    }
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn inserir_coluna(&mut self, nome: &str, tipo: Tipo) -> usize {
        let nome = self.nome_livre(nome);
        let n = self.linhas();
        self.colunas
            .push(Coluna::nova(&nome, tipo, vec![String::new(); n]));
        self.colunas.len() - 1
    }

    /// Acrescenta uma coluna pronta (nome livre, linhas igualadas). Devolve o índice.
    pub fn acrescentar(&mut self, mut c: Coluna) -> usize {
        c.nome = self.nome_livre(&c.nome);
        self.colunas.push(c);
        self.igualar();
        self.colunas.len() - 1
    }

    pub fn remover_coluna(&mut self, col: usize) {
        if col < self.colunas.len() {
            self.colunas.remove(col);
        }
    }

    pub fn renomear(&mut self, col: usize, nome: &str) -> Result<(), String> {
        let nome = nome.trim();
        if nome.is_empty() {
            return Err(tx("planilha-o_nome_da_coluna_nao").into());
        }
        if self.indice(nome).is_some_and(|i| i != col) {
            return Err(fx("planilha-ja_existe_uma_coluna", &[("nome", vx(&nome))]));
        }
        match self.colunas.get_mut(col) {
            Some(c) => {
                c.nome = nome.to_string();
                Ok(())
            }
            None => Err(tx("planilha-coluna_inexistente").into()),
        }
    }

    pub fn adicionar_linhas(&mut self, n: usize) {
        let total = self.linhas() + n;
        for c in &mut self.colunas {
            c.celulas.resize(total, String::new());
        }
    }

    pub fn remover_linha(&mut self, linha: usize) {
        for c in &mut self.colunas {
            if linha < c.celulas.len() {
                c.celulas.remove(linha);
            }
        }
    }

    /// Tira as linhas do fim em que todas as células estão vazias.
    pub fn aparar(&mut self) {
        self.igualar();
        while self.linhas() > 0 {
            let u = self.linhas() - 1;
            if self.colunas.iter().all(|c| c.celulas[u].trim().is_empty()) {
                for c in &mut self.colunas {
                    c.celulas.pop();
                }
            } else {
                break;
            }
        }
    }

    /// Empilha as colunas: uma coluna com todos os valores, um embaixo do outro, e outra com
    /// o nome da coluna de onde cada valor veio. Devolve os índices das duas colunas novas.
    pub fn empilhar(&mut self, cols: &[usize], nome: &str) -> Result<(usize, usize), String> {
        if cols.len() < 2 {
            return Err(tx("planilha-escolha_ao_menos_duas_colunas").into());
        }
        let mut valores = Vec::new();
        let mut rotulos = Vec::new();
        let mut tipo = None;
        for &c in cols {
            let col = self
                .colunas
                .get(c)
                .ok_or(tx("planilha-coluna_inexistente"))?;
            tipo = match tipo {
                None => Some(col.tipo),
                Some(t) if t == col.tipo => Some(t),
                Some(_) => Some(Tipo::Texto),
            };
            for s in &col.celulas {
                if !s.trim().is_empty() {
                    valores.push(s.clone());
                    rotulos.push(col.nome.clone());
                }
            }
        }
        let nome = if nome.trim().is_empty() {
            tx("planilha-empilhado")
        } else {
            nome
        };
        let v = self.acrescentar(Coluna::nova(nome, tipo.unwrap_or_default(), valores));
        let r = self.acrescentar(Coluna::nova(
            &fx("planilha-rotulo", &[("nome", vx(&nome))]),
            Tipo::Texto,
            rotulos,
        ));
        Ok((v, r))
    }

    /// Desempilha: uma coluna nova para cada rótulo da coluna `grupo`, com os valores de
    /// `valor` daquele rótulo, na ordem em que aparecem. Devolve os índices das colunas novas.
    pub fn desempilhar(&mut self, valor: usize, grupo: usize) -> Result<Vec<usize>, String> {
        let vcol = self
            .colunas
            .get(valor)
            .ok_or(tx("planilha-coluna_de_valores_inexistente"))?;
        let gcol = self
            .colunas
            .get(grupo)
            .ok_or(tx("planilha-coluna_de_grupos_inexistente"))?;
        if valor == grupo {
            return Err(tx("planilha-a_coluna_de_valores_e").into());
        }
        let mut rotulos: Vec<String> = Vec::new();
        let mut por: Vec<Vec<String>> = Vec::new();
        for (v, g) in vcol.celulas.iter().zip(&gcol.celulas) {
            let g = g.trim();
            if g.is_empty() || v.trim().is_empty() {
                continue;
            }
            let i = match rotulos.iter().position(|r| r == g) {
                Some(i) => i,
                None => {
                    rotulos.push(g.to_string());
                    por.push(Vec::new());
                    rotulos.len() - 1
                }
            };
            por[i].push(v.clone());
        }
        if rotulos.is_empty() {
            return Err(tx("planilha-nao_ha_pares_de_valor").into());
        }
        let (base, tipo) = (vcol.nome.clone(), vcol.tipo);
        Ok(rotulos
            .iter()
            .zip(por)
            .map(|(r, cel)| self.acrescentar(Coluna::nova(&format!("{base}_{r}"), tipo, cel)))
            .collect())
    }

    /// Codifica: uma coluna nova trocando cada valor de `de` pelo de `para`; os valores sem
    /// código ficam como estão.
    pub fn codificar(
        &mut self,
        col: usize,
        codigos: &[(String, String)],
        nome: &str,
    ) -> Result<usize, String> {
        let c = self
            .colunas
            .get(col)
            .ok_or(tx("planilha-coluna_inexistente"))?;
        let cel: Vec<String> = c
            .celulas
            .iter()
            .map(|s| {
                let t = s.trim();
                codigos
                    .iter()
                    .find(|(de, _)| {
                        de.trim() == t || (numero(de).is_some() && numero(de) == numero(t))
                    })
                    .map_or_else(|| s.clone(), |(_, para)| para.clone())
            })
            .collect();
        let tipo = inferir(&cel);
        let nome = if nome.trim().is_empty() {
            fx("planilha-codificada", &[("nome", vx(&c.nome))])
        } else {
            nome.to_string()
        };
        Ok(self.acrescentar(Coluna::nova(&nome, tipo, cel)))
    }

    /// Se a linha passa na condição `coluna operador valor`.
    fn passa(&self, linha: usize, col: usize, op: Operador, valor: &str) -> bool {
        let s = self.celula(linha, col).trim();
        let tipo = self.colunas[col].tipo;
        let ord = match tipo {
            Tipo::Numero => numero(s)
                .zip(numero(valor))
                .and_then(|(a, b)| a.partial_cmp(&b)),
            Tipo::Data => data(s).zip(data(valor)).map(|(a, b)| a.cmp(&b)),
            Tipo::Texto => Some(s.to_lowercase().cmp(&valor.trim().to_lowercase())),
        };
        use std::cmp::Ordering::*;
        match op {
            Operador::Contem => s.to_lowercase().contains(&valor.trim().to_lowercase()),
            Operador::Igual => ord == Some(Equal),
            Operador::Diferente => ord != Some(Equal),
            Operador::Menor => ord == Some(Less),
            Operador::MenorIgual => matches!(ord, Some(Less | Equal)),
            Operador::Maior => ord == Some(Greater),
            Operador::MaiorIgual => matches!(ord, Some(Greater | Equal)),
        }
    }

    /// Subconjunto: uma planilha nova só com as linhas que passam na condição.
    pub fn subconjunto(&self, col: usize, op: Operador, valor: &str) -> Result<Planilha, String> {
        if col >= self.colunas.len() {
            return Err(tx("planilha-coluna_inexistente").into());
        }
        let manter: Vec<usize> = (0..self.linhas())
            .filter(|&l| self.passa(l, col, op, valor))
            .collect();
        let mut p = self.clone();
        p.id = String::new();
        p.nome = format!(
            "{} ({} {} {})",
            self.nome,
            self.colunas[col].nome,
            op.simbolo(),
            valor.trim()
        );
        for c in &mut p.colunas {
            c.celulas = manter
                .iter()
                .map(|&l| c.celulas.get(l).cloned().unwrap_or_default())
                .collect();
        }
        Ok(p)
    }

    /// Ordena as linhas pela coluna (ausentes no fim).
    pub fn ordenar(&mut self, col: usize, crescente: bool) {
        if col >= self.colunas.len() {
            return;
        }
        self.igualar();
        let chave: Vec<(Option<f64>, String)> = (0..self.linhas())
            .map(|l| {
                let s = self.celula(l, col).trim().to_string();
                let n = match self.colunas[col].tipo {
                    Tipo::Numero => numero(&s),
                    Tipo::Data => data(&s).map(|d| d as f64),
                    Tipo::Texto => None,
                };
                (n, s.to_lowercase())
            })
            .collect();
        let mut ordem: Vec<usize> = (0..self.linhas()).collect();
        ordem.sort_by(|&a, &b| {
            let (ka, kb) = (&chave[a], &chave[b]);
            let vazio = |k: &(Option<f64>, String)| k.0.is_none() && k.1.is_empty();
            match (vazio(ka), vazio(kb)) {
                (true, false) => return std::cmp::Ordering::Greater,
                (false, true) => return std::cmp::Ordering::Less,
                (true, true) => return std::cmp::Ordering::Equal,
                _ => {}
            }
            let o = match (ka.0, kb.0) {
                (Some(x), Some(y)) => x.total_cmp(&y),
                _ => ka.1.cmp(&kb.1),
            };
            if crescente { o } else { o.reverse() }
        });
        for c in &mut self.colunas {
            c.celulas = ordem.iter().map(|&l| c.celulas[l].clone()).collect();
        }
    }

    /// Calculadora: uma coluna nova (ou a coluna `nome` substituída) com a expressão
    /// calculada linha a linha. Devolve o índice da coluna.
    pub fn calcular(&mut self, expressao: &str, nome: &str) -> Result<usize, String> {
        let v = calculadora::avaliar(expressao, self)?;
        let cel: Vec<String> = v
            .iter()
            .map(|x| x.map(|x| format!("{x}")).unwrap_or_default())
            .collect();
        let nome = if nome.trim().is_empty() {
            tx("planilha-calculada").to_string()
        } else {
            nome.trim().to_string()
        };
        match self.indice(&nome) {
            Some(i) => {
                self.colunas[i].tipo = Tipo::Numero;
                self.colunas[i].celulas = cel;
                self.igualar();
                Ok(i)
            }
            None => Ok(self.acrescentar(Coluna::nova(&nome, Tipo::Numero, cel))),
        }
    }

    /// O texto da planilha separado por tabulação, com cabeçalho e números com ponto, para
    /// as receitas de análise (`utsim_lss_core::analises::Table::parse`).
    pub fn texto_tabela(&self) -> String {
        let limpa = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let mut t = String::new();
        let cab: Vec<String> = self
            .colunas
            .iter()
            .map(|c| {
                // Um cabeçalho que parece número seria lido como dado.
                let n = limpa(&c.nome);
                if n.trim().is_empty() || numero(&n).is_some() {
                    fx("planilha-coluna", &[("n", vx(&n))])
                } else {
                    n
                }
            })
            .collect();
        t.push_str(&cab.join("\t"));
        t.push('\n');
        for l in 0..self.linhas() {
            let cel: Vec<String> = self
                .colunas
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let s = self.celula(l, i);
                    let s = match c.tipo {
                        Tipo::Numero => numero(s).map(|v| format!("{v}")).unwrap_or_default(),
                        _ => limpa(s.trim()),
                    };
                    // Uma linha começando por '#' seria lida como comentário.
                    if i == 0 && s.starts_with('#') {
                        format!("_{s}")
                    } else {
                        s
                    }
                })
                .collect();
            // Uma linha toda vazia não traz dado (a leitura também a pularia).
            if cel.iter().all(String::is_empty) {
                continue;
            }
            t.push_str(&cel.join("\t"));
            t.push('\n');
        }
        t
    }

    /// SHA-256 do conteúdo (nomes, tipos e células), para o histórico saber se os dados
    /// mudaram desde a análise.
    pub fn hash(&self) -> String {
        let mut h = Sha256::new();
        for c in &self.colunas {
            h.update(c.nome.as_bytes());
            h.update([0, c.tipo as u8, 0]);
            for s in &c.celulas {
                h.update(s.trim().as_bytes());
                h.update([0x1f]);
            }
            // Os níveis do DOE mudam a análise; sem eles o hash fica o de antes.
            if let Some((b, a)) = c.niveis_doe {
                h.update([0x1d]);
                h.update(b.to_le_bytes());
                h.update(a.to_le_bytes());
            }
            h.update([0x1e]);
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn milhar_digitado_segue_a_lingua() {
        use utsim_idiomas::Idioma;
        let lido = |t: &str| numero(&entrada(t));
        utsim_idiomas::definir_nesta_thread(Some(Idioma::PtBr));
        assert_eq!(lido("1.234"), Some(1234.0));
        assert_eq!(lido("-12.345.678"), Some(-12345678.0));
        assert_eq!(lido("1.234,5"), Some(1234.5));
        assert_eq!(lido("1,5"), Some(1.5));
        // Sem grupos de três, o ponto continua decimal.
        assert_eq!(lido("1.5"), Some(1.5));
        assert_eq!(lido("0.234"), Some(0.234));
        assert_eq!(lido("1.2345"), Some(1.2345));
        assert_eq!(entrada(" máquina 1.234 "), "máquina 1.234");
        utsim_idiomas::definir_nesta_thread(Some(Idioma::En));
        assert_eq!(lido("1.234"), Some(1.234));
        assert_eq!(lido("1,234"), Some(1234.0));
        assert_eq!(lido("1,234,567.25"), Some(1234567.25));
        assert_eq!(lido("1,5"), Some(1.5));
        assert_eq!(lido("0,234"), Some(0.234));
        utsim_idiomas::definir_nesta_thread(None);
    }

    #[test]
    fn numeros_com_virgula_e_ponto() {
        assert_eq!(numero("1,5"), Some(1.5));
        assert_eq!(numero(" 2.25 "), Some(2.25));
        assert_eq!(numero("1.234,5"), Some(1234.5));
        assert_eq!(numero("1,234.5"), Some(1234.5));
        assert_eq!(numero("abc"), None);
        assert_eq!(numero(""), None);
        assert_eq!(fmt(1.5), "1,5");
        assert_eq!(fmt(3.0), "3");
        assert_eq!(fmt(0.123456789), "0,123457");
    }

    #[test]
    fn tipo_inferido() {
        assert_eq!(inferir(&s(&["1", "2,5", ""])), Tipo::Numero);
        assert_eq!(inferir(&s(&["2026-01-02", "03/02/2026"])), Tipo::Data);
        assert_eq!(inferir(&s(&["A", "1"])), Tipo::Texto);
    }

    #[test]
    fn empilhar_e_desempilhar_voltam_ao_inicio() {
        let mut p = Planilha::nova("t", 0);
        p.colunas = vec![
            Coluna::nova("A", Tipo::Numero, s(&["1", "2", "3"])),
            Coluna::nova("B", Tipo::Numero, s(&["4", "5", ""])),
        ];
        let (v, r) = p.empilhar(&[0, 1], "Tudo").unwrap();
        assert_eq!(p.colunas[v].celulas[..5], s(&["1", "2", "3", "4", "5"])[..]);
        assert_eq!(p.colunas[r].celulas[3], "B");
        let novas = p.desempilhar(v, r).unwrap();
        assert_eq!(novas.len(), 2);
        assert_eq!(p.colunas[novas[0]].nome, "Tudo_A");
        assert_eq!(p.valores(novas[1]), vec![4.0, 5.0]);
    }

    #[test]
    fn codificar_subconjunto_e_ordenar() {
        let mut p = Planilha::nova("t", 0);
        p.colunas = vec![
            Coluna::nova("turno", Tipo::Texto, s(&["1", "2", "1", "3"])),
            Coluna::nova("x", Tipo::Numero, s(&["10", "5", "7", "1"])),
        ];
        let c = p
            .codificar(
                0,
                &[("1".into(), "manhã".into()), ("2".into(), "tarde".into())],
                "",
            )
            .unwrap();
        assert_eq!(p.colunas[c].celulas, s(&["manhã", "tarde", "manhã", "3"]));
        let sub = p.subconjunto(1, Operador::MaiorIgual, "5").unwrap();
        assert_eq!(sub.valores(1), vec![10.0, 5.0, 7.0]);
        let sub = p.subconjunto(c, Operador::Igual, "MANHÃ").unwrap();
        assert_eq!(sub.linhas(), 2);
        p.ordenar(1, true);
        assert_eq!(p.valores(1), vec![1.0, 5.0, 7.0, 10.0]);
        assert_eq!(p.colunas[0].celulas[0], "3");
    }

    #[test]
    fn calcular_cria_coluna() {
        let mut p = Planilha::nova("t", 0);
        p.colunas = vec![Coluna::nova("x", Tipo::Numero, s(&["1", "4", ""]))];
        let i = p.calcular("sqrt(x) * 2", "y").unwrap();
        assert_eq!(p.numeros(i), vec![Some(2.0), Some(4.0), None]);
    }

    #[test]
    fn texto_para_as_receitas_e_hash() {
        let mut p = Planilha::nova("t", 0);
        p.colunas = vec![
            Coluna::nova("1", Tipo::Numero, s(&["1,5", ""])),
            Coluna::nova("g", Tipo::Texto, s(&["#a", ""])),
        ];
        let t = p.texto_tabela();
        assert_eq!(t, "coluna 1\tg\n1.5\t#a\n");
        let h = p.hash();
        p.definir(1, 0, "2");
        assert_ne!(h, p.hash());
        assert_eq!(p.linhas(), 2);
    }
}
