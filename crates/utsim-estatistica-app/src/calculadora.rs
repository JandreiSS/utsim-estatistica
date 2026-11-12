//! A calculadora da planilha: uma expressão calculada linha a linha sobre as colunas.
//!
//! - números (`1,5` ou `1.5`), colunas pelo nome (`peso`) ou entre aspas (`'tempo de ciclo'`);
//! - `+ - * / ^`, parênteses e menos unário;
//! - funções de linha: `abs`, `raiz`/`sqrt`, `ln`, `log10`, `exp`, `arred(x; casas)`/`round`;
//! - funções da coluna inteira (o mesmo valor em todas as linhas): `media`, `desvio`, `soma`,
//!   `min`, `max`, `n`, `mediana`; por exemplo `(x - media(x)) / desvio(x)` padroniza `x`;
//! - os argumentos se separam por `;` (ou `,` quando não é vírgula decimal).
//!
//! Uma célula ausente ou uma conta impossível (raiz de negativo, divisão por zero) dá célula
//! vazia.

use crate::planilha::Planilha;
use crate::texto::{fx, sx, tx, vx};

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Num(f64),
    Nome(String),
    Op(char),
    Abre,
    Fecha,
    Sep,
}

fn tokens(texto: &str) -> Result<Vec<Token>, String> {
    let c: Vec<char> = texto.chars().collect();
    let mut t = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit()
            || (ch == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let ini = i;
            while i < c.len()
                && (c[i].is_ascii_digit()
                    || c[i] == '.'
                    || (c[i] == ',' && c.get(i + 1).is_some_and(char::is_ascii_digit))
                    || ((c[i] == 'e' || c[i] == 'E')
                        && c.get(i + 1)
                            .is_some_and(|d| d.is_ascii_digit() || *d == '-')))
            {
                if (c[i] == 'e' || c[i] == 'E') && c.get(i + 1) == Some(&'-') {
                    i += 1;
                }
                i += 1;
            }
            let s: String = c[ini..i].iter().collect();
            let v = s
                .replace(',', ".")
                .parse::<f64>()
                .map_err(|_| fx("calculadora-numero_invalido", &[("s", vx(&s))]))?;
            t.push(Token::Num(v));
        } else if ch == '\'' || ch == '"' {
            let fim = c[i + 1..]
                .iter()
                .position(|&x| x == ch)
                .ok_or(tx("calculadora-aspas_sem_fechar"))?;
            t.push(Token::Nome(c[i + 1..i + 1 + fim].iter().collect()));
            i += fim + 2;
        } else if ch.is_alphabetic() || ch == '_' {
            let ini = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            t.push(Token::Nome(c[ini..i].iter().collect()));
        } else if "+-*/^".contains(ch) {
            t.push(Token::Op(ch));
            i += 1;
        } else if ch == '(' {
            t.push(Token::Abre);
            i += 1;
        } else if ch == ')' {
            t.push(Token::Fecha);
            i += 1;
        } else if ch == ';' || ch == ',' {
            t.push(Token::Sep);
            i += 1;
        } else {
            return Err(fx("calculadora-caractere_inesperado", &[("ch", vx(&ch))]));
        }
    }
    Ok(t)
}

#[derive(Clone, Debug)]
enum No {
    Num(f64),
    Coluna(usize),
    Neg(Box<No>),
    Bin(char, Box<No>, Box<No>),
    Funcao(String, Vec<No>),
}

struct Leitor<'a> {
    t: Vec<Token>,
    i: usize,
    p: &'a Planilha,
}

impl Leitor<'_> {
    fn olhar(&self) -> Option<&Token> {
        self.t.get(self.i)
    }

    fn proximo(&mut self) -> Option<Token> {
        let x = self.t.get(self.i).cloned();
        self.i += 1;
        x
    }

    fn soma(&mut self) -> Result<No, String> {
        let mut e = self.produto()?;
        while let Some(Token::Op(o @ ('+' | '-'))) = self.olhar().cloned() {
            self.i += 1;
            e = No::Bin(o, Box::new(e), Box::new(self.produto()?));
        }
        Ok(e)
    }

    fn produto(&mut self) -> Result<No, String> {
        let mut e = self.unario()?;
        while let Some(Token::Op(o @ ('*' | '/'))) = self.olhar().cloned() {
            self.i += 1;
            e = No::Bin(o, Box::new(e), Box::new(self.unario()?));
        }
        Ok(e)
    }

    fn unario(&mut self) -> Result<No, String> {
        if let Some(Token::Op('-')) = self.olhar() {
            self.i += 1;
            return Ok(No::Neg(Box::new(self.unario()?)));
        }
        if let Some(Token::Op('+')) = self.olhar() {
            self.i += 1;
            return self.unario();
        }
        self.potencia()
    }

    fn potencia(&mut self) -> Result<No, String> {
        let base = self.atomo()?;
        if let Some(Token::Op('^')) = self.olhar() {
            self.i += 1;
            // À direita: 2^3^2 = 2^(3^2).
            let exp = self.unario()?;
            return Ok(No::Bin('^', Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    fn atomo(&mut self) -> Result<No, String> {
        match self.proximo() {
            Some(Token::Num(v)) => Ok(No::Num(v)),
            Some(Token::Abre) => {
                let e = self.soma()?;
                match self.proximo() {
                    Some(Token::Fecha) => Ok(e),
                    _ => Err(tx("calculadora-falta_fechar_o_parentese").into()),
                }
            }
            Some(Token::Nome(n)) => {
                if let Some(Token::Abre) = self.olhar() {
                    self.i += 1;
                    let mut args = Vec::new();
                    if self.olhar() != Some(&Token::Fecha) {
                        loop {
                            args.push(self.soma()?);
                            match self.proximo() {
                                Some(Token::Sep) => continue,
                                Some(Token::Fecha) => break,
                                _ => {
                                    return Err(fx(
                                        "calculadora-falta_fechar_os_argumentos_de",
                                        &[("n", vx(&n))],
                                    ));
                                }
                            }
                        }
                    } else {
                        self.i += 1;
                    }
                    let f = n.to_lowercase();
                    let aridade = match f.as_str() {
                        "arred" | "round" => 1..=2,
                        _ => 1..=1,
                    };
                    if FUNCOES.contains(&f.as_str()) || AGREGADOS.contains(&f.as_str()) {
                        if !aridade.contains(&args.len()) {
                            return Err(fx(
                                "calculadora-numero_de_argumentos_errado",
                                &[("n", vx(&n))],
                            ));
                        }
                        Ok(No::Funcao(f, args))
                    } else {
                        Err(fx("calculadora-funcao_desconhecida", &[("n", vx(&n))]))
                    }
                } else {
                    self.p
                        .indice(&n)
                        .or_else(|| {
                            self.p
                                .colunas
                                .iter()
                                .position(|c| c.nome.to_lowercase() == n.to_lowercase())
                        })
                        .map(No::Coluna)
                        .ok_or_else(|| fx("calculadora-coluna_desconhecida", &[("n", vx(&n))]))
                }
            }
            Some(t) => Err(fx(
                "calculadora-nao_esperava_aqui",
                &[("t", sx(format!("{:?}", t)))],
            )),
            None => Err(tx("calculadora-a_expressao_terminou_antes_da").into()),
        }
    }
}

const FUNCOES: [&str; 8] = [
    "abs", "raiz", "sqrt", "ln", "log10", "exp", "arred", "round",
];
const AGREGADOS: [&str; 9] = [
    "media", "média", "desvio", "soma", "min", "max", "n", "mediana", "dp",
];

fn agregado(f: &str, v: &[Option<f64>]) -> Option<f64> {
    let x: Vec<f64> = v.iter().flatten().copied().collect();
    if x.is_empty() {
        return if f == "n" { Some(0.0) } else { None };
    }
    let n = x.len() as f64;
    let m = x.iter().sum::<f64>() / n;
    Some(match f {
        "media" | "média" => m,
        "soma" => x.iter().sum(),
        "n" => n,
        "min" => x.iter().copied().fold(f64::INFINITY, f64::min),
        "max" => x.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "mediana" => {
            let mut s = x.clone();
            s.sort_by(f64::total_cmp);
            let k = s.len();
            if k % 2 == 1 {
                s[k / 2]
            } else {
                0.5 * (s[k / 2 - 1] + s[k / 2])
            }
        }
        _ => {
            if x.len() < 2 {
                return None;
            }
            (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
        }
    })
}

fn ok(v: f64) -> Option<f64> {
    v.is_finite().then_some(v)
}

fn calcular(no: &No, p: &Planilha, n: usize) -> Vec<Option<f64>> {
    match no {
        No::Num(v) => vec![Some(*v); n],
        No::Coluna(c) => {
            let mut v = p.numeros(*c);
            v.resize(n, None);
            v
        }
        No::Neg(a) => calcular(a, p, n)
            .into_iter()
            .map(|x| x.map(|x| -x))
            .collect(),
        No::Bin(o, a, b) => {
            let (a, b) = (calcular(a, p, n), calcular(b, p, n));
            a.into_iter()
                .zip(b)
                .map(|(x, y)| {
                    let (x, y) = (x?, y?);
                    ok(match o {
                        '+' => x + y,
                        '-' => x - y,
                        '*' => x * y,
                        '/' => x / y,
                        _ => x.powf(y),
                    })
                })
                .collect()
        }
        No::Funcao(f, args) => {
            let a = calcular(&args[0], p, n);
            if AGREGADOS.contains(&f.as_str()) {
                return vec![agregado(f, &a); n];
            }
            let casas = args.get(1).map(|c| calcular(c, p, n));
            a.into_iter()
                .enumerate()
                .map(|(i, x)| {
                    let x = x?;
                    ok(match f.as_str() {
                        "abs" => x.abs(),
                        "raiz" | "sqrt" => x.sqrt(),
                        "ln" => x.ln(),
                        "log10" => x.log10(),
                        "exp" => x.exp(),
                        _ => {
                            let k = casas.as_ref().map_or(Some(0.0), |c| c[i])?;
                            let m = 10f64.powi(k as i32);
                            (x * m).round() / m
                        }
                    })
                })
                .collect()
        }
    }
}

/// Calcula a expressão em cada linha da planilha.
pub fn avaliar(expressao: &str, p: &Planilha) -> Result<Vec<Option<f64>>, String> {
    let t = tokens(expressao)?;
    if t.is_empty() {
        return Err(tx("calculadora-escreva_uma_expressao").into());
    }
    let mut l = Leitor { t, i: 0, p };
    let no = l.soma()?;
    if l.i < l.t.len() {
        return Err(fx(
            "calculadora-sobrou_no_fim_da_expressao",
            &[("i", sx(format!("{:?}", l.t[l.i])))],
        ));
    }
    Ok(calcular(&no, p, p.linhas()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planilha::{Coluna, Tipo};

    fn planilha() -> Planilha {
        let mut p = Planilha::nova("t", 0);
        p.colunas = vec![
            Coluna::nova(
                "x",
                Tipo::Numero,
                ["1", "2", "3", ""].map(String::from).to_vec(),
            ),
            Coluna::nova(
                "tempo de ciclo",
                Tipo::Numero,
                ["10", "20", "30", "40"].map(String::from).to_vec(),
            ),
        ];
        p
    }

    #[test]
    fn precedencia_e_funcoes() {
        let p = planilha();
        assert_eq!(avaliar("1 + 2 * 3", &p).unwrap()[0], Some(7.0));
        assert_eq!(avaliar("-2^2", &p).unwrap()[0], Some(-4.0));
        assert_eq!(avaliar("2^3^2", &p).unwrap()[0], Some(512.0));
        assert_eq!(avaliar("1,5 * 2", &p).unwrap()[0], Some(3.0));
        assert_eq!(avaliar("arred(10/3; 2)", &p).unwrap()[0], Some(3.33));
        assert_eq!(avaliar("raiz(-1)", &p).unwrap()[0], None);
        assert_eq!(avaliar("1/0", &p).unwrap()[0], None);
    }

    #[test]
    fn colunas_e_agregados() {
        let p = planilha();
        let v = avaliar("x + 'tempo de ciclo'", &p).unwrap();
        assert_eq!(v, vec![Some(11.0), Some(22.0), Some(33.0), None]);
        let z = avaliar("(x - media(x)) / desvio(x)", &p).unwrap();
        assert_eq!(z, vec![Some(-1.0), Some(0.0), Some(1.0), None]);
        assert_eq!(avaliar("n(x)", &p).unwrap()[3], Some(3.0));
    }

    #[test]
    fn erros_claros() {
        let p = planilha();
        assert!(
            avaliar("y + 1", &p)
                .unwrap_err()
                .contains("coluna desconhecida")
        );
        assert!(avaliar("(1 + 2", &p).unwrap_err().contains("parêntese"));
        assert!(avaliar("foo(1)", &p).unwrap_err().contains("função"));
        assert!(avaliar("", &p).is_err());
    }
}
