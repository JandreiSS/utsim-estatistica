//! Planejamento de experimentos no Estatística (etapa E3 de `docs/plano_estatistica.md`),
//! sobre o crate `utsim-doe`: criar o plano (Plackett-Burman, composto central ou
//! Box-Behnken) como uma planilha nova com as corridas em ordem de execução e a coluna da
//! resposta para preencher; analisar a superfície de resposta (modelo de primeira ou de
//! segunda ordem, ponto estacionário); e achar o melhor ponto de uma ou duas respostas pela
//! desejabilidade. Os fatores ficam codificados (`−1`, `0`, `+1`, `±α`) ou, quando o plano
//! recebe os níveis baixo e alto de cada fator, nas unidades do processo: cada coluna guarda
//! os seus níveis (`Coluna::niveis_doe`) e as análises a codificam antes de ajustar o modelo,
//! mostrando o ponto achado nas duas escalas.
//!
//! "Rodar o plano no modelo" (decisão D6) liga cada fator a um campo do modelo do UTSim,
//! roda as corridas pela biblioteca, com as mesmas sementes, e abre o resultado como
//! planilha. Depois, o melhor ponto da desejabilidade vira uma proposta para o modelo,
//! gravada sob a trava num passo de desfazer.

use crate::texto::{TEXTOS, fx, tx, vx};
use utsim_doe::{
    Alpha, Desirability, Goal, Kind, Model, Nature, Region, Term, linear_terms, quadratic_terms,
};

use crate::analise::{Grafico, NIVEL, Pedido, Resultado, Tabela};
use crate::planilha::{Coluna, Planilha, Tipo, fmt, numero};

/// Os planos que o diálogo oferece (chaves de `estatistica.ftl`: `tx` na tela).
pub const PLANOS: [&str; 3] = [
    "doe-plackett_burman_triagem",
    "doe-composto_central",
    "doe-box_behnken",
];

/// Os `α` do composto central.
pub const ALFAS: [&str; 3] = [
    "doe-rotacionavel",
    "doe-face_centrada_1",
    "doe-blocos_ortogonais_dois_blocos",
];

/// Os tamanhos do Plackett-Burman: `0` escolhe o menor que cabe.
pub const CORRIDAS_PB: [usize; 6] = [0, 8, 12, 16, 20, 24];

/// Os modelos da análise de superfície.
pub const MODELOS: [&str; 3] = [
    "doe-segunda_ordem_quadratico",
    "doe-primeira_ordem",
    "doe-primeira_ordem_com_interacoes",
];

/// Os objetivos da desejabilidade.
pub const OBJETIVOS: [&str; 3] = ["doe-maximizar", "doe-minimizar", "doe-alvo"];

/// As chaves dos nomes das colunas fixas da planilha do plano. A planilha sai na língua de
/// agora e se lê de volta em qualquer uma das cinco ([`e_coluna`]).
pub const COL_ORDEM_PADRAO: &str = "doe-col_ordem_padrao";
pub const COL_ORDEM_EXECUCAO: &str = "doe-col_ordem_execucao";
pub const COL_BLOCO: &str = "doe-col_bloco";
pub const COL_PONTO: &str = "doe-col_ponto";
/// A chave do nome da coluna da resposta na planilha criada.
pub const COL_RESPOSTA: &str = "doe-col_resposta";

/// Se `nome` é a coluna fixa `chave` (uma das `COL_*`) em alguma das cinco línguas: uma
/// planilha criada em inglês continua sendo um plano quando aberta em português.
pub fn e_coluna(nome: &str, chave: &str) -> bool {
    TEXTOS.em_todas(chave).iter().any(|n| n == nome)
}

fn indice_da_coluna(p: &Planilha, chave: &str) -> Option<usize> {
    p.colunas.iter().position(|c| e_coluna(&c.nome, chave))
}

/// O pedido de um plano novo (o diálogo "DOE > Criar plano").
#[derive(Clone, Debug, PartialEq)]
pub struct Criar {
    /// Índice em [`PLANOS`].
    pub plano: usize,
    pub fatores: usize,
    pub centros: usize,
    /// Índice em [`ALFAS`] (só no composto central).
    pub alfa: usize,
    /// Índice em [`CORRIDAS_PB`] (só no Plackett-Burman).
    pub corridas: usize,
    pub semente: u64,
    /// Os nomes dos fatores separados por vírgula (vazio: A, B, C...).
    pub nomes: String,
    /// Os níveis baixos (−1) no processo, separados por ponto e vírgula (vazio: codificado).
    pub baixos: String,
    /// Os níveis altos (+1) no processo, separados por ponto e vírgula.
    pub altos: String,
}

impl Default for Criar {
    fn default() -> Self {
        Self {
            plano: 1,
            fatores: 3,
            centros: 6,
            alfa: 0,
            corridas: 0,
            semente: 1,
            nomes: String::new(),
            baixos: String::new(),
            altos: String::new(),
        }
    }
}

impl Criar {
    /// Gera o plano pedido (e confere os níveis no processo).
    pub fn gerar(&self) -> Result<utsim_doe::Design, String> {
        self.niveis()?;
        match self.plano {
            0 => utsim_doe::plackett_burman(
                self.fatores,
                CORRIDAS_PB.get(self.corridas).copied().filter(|&n| n > 0),
                self.centros,
                self.semente,
            ),
            1 => {
                let (alfa, blocos, centros) = match self.alfa {
                    0 => (Alpha::Rotatable, 1, (self.centros, 0)),
                    1 => (Alpha::FaceCentered, 1, (self.centros, 0)),
                    _ => {
                        // Os centros se dividem entre o bloco do fatorial e o dos axiais.
                        let c1 = self.centros.div_ceil(2);
                        (Alpha::OrthogonalBlocks, 2, (c1, self.centros - c1))
                    }
                };
                utsim_doe::central_composite(self.fatores, alfa, centros, blocos, self.semente)
            }
            _ => utsim_doe::box_behnken(self.fatores, self.centros, self.semente),
        }
    }

    /// Os nomes dos fatores: os digitados, completados com as letras.
    pub fn nomes_dos_fatores(&self) -> Vec<String> {
        let dados: Vec<String> = self
            .nomes
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();
        (0..self.fatores)
            .map(|i| {
                dados
                    .get(i)
                    .filter(|s| !s.is_empty() && !reservado(s))
                    .cloned()
                    .unwrap_or_else(|| utsim_doe_letra(i))
            })
            .collect()
    }

    /// Os níveis (baixo, alto) no processo de cada fator; `None` deixa o fator codificado.
    /// Os dois campos usam ponto e vírgula para separar, porque a vírgula pode ser decimal.
    pub fn niveis(&self) -> Result<Vec<Option<(f64, f64)>>, String> {
        let k = self.fatores;
        let ler = |s: &str| -> Result<Vec<Option<f64>>, String> {
            if s.trim().is_empty() {
                return Ok(Vec::new());
            }
            let v: Vec<Option<f64>> = s
                .split(';')
                .map(|t| {
                    let t = t.trim();
                    if t.is_empty() {
                        Ok(None)
                    } else if t.contains(char::is_whitespace) {
                        // "150 1" seria lido como 1501: recusa em vez de adivinhar.
                        Err(fx("doe-nivel_invalido", &[("t", vx(&t))]))
                    } else {
                        numero(t)
                            .filter(|v| v.is_finite())
                            .map(Some)
                            .ok_or_else(|| fx("doe-nivel_invalido", &[("t", vx(&t))]))
                    }
                })
                .collect::<Result<_, _>>()?;
            // Um nível por fator: "150, 1" com dois fatores (vírgula no lugar do ponto e
            // vírgula) viraria um só número.
            if v.len() != k {
                return Err(fx(
                    "doe-um_nivel_por_fator",
                    &[("k", vx(&k)), ("n", vx(&v.len()))],
                ));
            }
            Ok(v)
        };
        let (b, a) = (ler(&self.baixos)?, ler(&self.altos)?);
        let nomes = self.nomes_dos_fatores();
        (0..self.fatores)
            .map(|i| {
                let n = &nomes[i];
                match (b.get(i).copied().flatten(), a.get(i).copied().flatten()) {
                    (None, None) => Ok(None),
                    (Some(lo), Some(hi)) if lo < hi => Ok(Some((lo, hi))),
                    (Some(_), Some(_)) => Err(fx("doe-baixo_menor_que_alto", &[("n", vx(&n))])),
                    _ => Err(fx("doe-falta_um_nivel", &[("n", vx(&n))])),
                }
            })
            .collect()
    }
}

/// As colunas fixas da planilha do plano: um fator não pode usar o nome delas, em nenhuma
/// das cinco línguas.
const RESERVADOS: [&str; 5] = [
    COL_ORDEM_PADRAO,
    COL_ORDEM_EXECUCAO,
    COL_BLOCO,
    COL_PONTO,
    COL_RESPOSTA,
];

fn reservado(nome: &str) -> bool {
    nome == crate::simulacao::COL_REPLICACAO || RESERVADOS.iter().any(|k| e_coluna(nome, k))
}

fn utsim_doe_letra(i: usize) -> String {
    utsim_stats::doe::letter(i).to_string()
}

/// Um número codificado na planilha: com ponto e sem zeros sobrando (`1.681793`, `-1`).
fn codificado(v: f64) -> String {
    let r = (v * 1e6).round() / 1e6;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r}")
}

/// Um nível no processo na planilha: com ponto e até dez algarismos significativos.
fn no_processo(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return codificado(v);
    }
    let casas = (9 - v.abs().log10().floor() as i32).clamp(0, 15);
    let m = 10f64.powi(casas);
    let r = (v * m).round() / m;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r}")
}

/// Os fatores das colunas que têm níveis no processo; as outras ficam como estão.
fn fatores_do_processo(p: &Planilha, fi: &[usize]) -> Vec<Option<utsim_doe::Factor>> {
    fi.iter()
        .map(|&i| {
            let c = &p.colunas[i];
            c.niveis_doe
                .map(|(b, a)| utsim_doe::Factor::new(&c.nome, b, a))
                .filter(|f| f.check().is_ok())
        })
        .collect()
}

/// Uma coluna sem níveis cujos valores ficam todos de um lado do zero não parece codificada
/// (um plano exportado e reimportado perde os níveis, por exemplo).
fn aviso_sem_niveis(
    r: &mut Resultado,
    x: &[Vec<f64>],
    fs: &[Option<utsim_doe::Factor>],
    nomes: &[String],
) {
    for (i, (f, n)) in fs.iter().zip(nomes).enumerate() {
        if f.is_some() {
            continue;
        }
        let (lo, hi) = x
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), l| {
                (lo.min(l[i]), hi.max(l[i]))
            });
        if lo > 0.0 || hi < 0.0 {
            r.avisos
                .push(fx("doe-fator_sem_niveis_fora_do_centro", &[("n", vx(&n))]));
        }
    }
}

/// Codifica, linha a linha, as colunas que estão em unidades do processo.
fn codificar(x: &mut [Vec<f64>], fs: &[Option<utsim_doe::Factor>]) {
    for linha in x.iter_mut() {
        for (v, f) in linha.iter_mut().zip(fs) {
            if let Some(f) = f {
                *v = f.coded(*v);
            }
        }
    }
}

/// O nível no processo de um ponto codificado (`—` no fator sem níveis).
fn nivel_processo(f: &Option<utsim_doe::Factor>, coded: f64) -> String {
    f.as_ref()
        .map_or_else(|| "—".to_string(), |f| fmt(f.natural(coded)))
}

/// A tabela de um ponto: fator e nível codificado, mais o nível no processo quando há.
fn tabela_do_ponto(
    titulo: String,
    nomes: &[String],
    coded: &[f64],
    fs: &[Option<utsim_doe::Factor>],
) -> Tabela {
    let processo = fs.iter().any(Option::is_some);
    let mut cabecalho = vec![tx("doe-fator").into(), tx("doe-nivel_codificado").into()];
    if processo {
        cabecalho.push(tx("doe-nivel_no_processo").into());
    }
    let mut t = Tabela {
        titulo,
        cabecalho,
        linhas: Vec::new(),
    };
    for ((n, v), f) in nomes.iter().zip(coded).zip(fs) {
        let mut l = vec![n.clone(), fmt(*v)];
        if processo {
            l.push(nivel_processo(f, *v));
        }
        t.linhas.push(l);
    }
    t
}

/// Os valores do ponto no processo (para o histórico e os testes) e o texto da conclusão.
fn ponto_no_processo(
    r: &mut Resultado,
    chave: &str,
    nomes: &[String],
    coded: &[f64],
    fs: &[Option<utsim_doe::Factor>],
) -> Option<String> {
    let mut partes = Vec::new();
    for ((n, v), f) in nomes.iter().zip(coded).zip(fs) {
        if let Some(f) = f {
            let x = f.natural(*v);
            r.valores.push((fx(chave, &[("n", vx(&n))]), x));
            partes.push(fx("doe-fator_igual", &[("n", vx(&n)), ("v", vx(&fmt(x)))]));
        }
    }
    (!partes.is_empty()).then(|| partes.join("; "))
}

/// A planilha do plano: ordem padrão, ordem de execução, bloco, tipo do ponto, os fatores
/// codificados e a resposta vazia, com as linhas na ordem de execução.
pub fn planilha(c: &Criar, d: &utsim_doe::Design) -> Planilha {
    let nome = fx(
        "doe-doe_fatores_corridas",
        &[
            (
                "next",
                vx(&tx(PLANOS[c.plano.min(2)])
                    .split(" (")
                    .next()
                    .unwrap_or_default()),
            ),
            ("k", vx(&d.k)),
            ("points", vx(&d.points.len())),
        ],
    );
    let mut p = Planilha {
        nome,
        ..Planilha::default()
    };
    let niveis = c.niveis().unwrap_or_else(|_| vec![None; d.k]);
    let seq = d.run_sequence();
    let col = |f: &dyn Fn(&utsim_doe::Point) -> String| -> Vec<String> {
        seq.iter().map(|x| f(x)).collect()
    };
    p.acrescentar(Coluna::nova(
        tx(COL_ORDEM_PADRAO),
        Tipo::Numero,
        col(&|x| x.std_order.to_string()),
    ));
    p.acrescentar(Coluna::nova(
        tx(COL_ORDEM_EXECUCAO),
        Tipo::Numero,
        col(&|x| x.run_order.to_string()),
    ));
    p.acrescentar(Coluna::nova(
        tx(COL_BLOCO),
        Tipo::Numero,
        col(&|x| x.block.to_string()),
    ));
    p.acrescentar(Coluna::nova(
        tx(COL_PONTO),
        Tipo::Texto,
        col(&|x| {
            match x.kind {
                Kind::Factorial => tx("doe-ponto_fatorial"),
                Kind::Axial => tx("doe-ponto_axial"),
                Kind::Center => tx("doe-ponto_centro"),
            }
            .to_string()
        }),
    ));
    for (i, n) in c.nomes_dos_fatores().iter().enumerate() {
        match niveis.get(i).copied().flatten() {
            Some((baixo, alto)) => {
                let f = utsim_doe::Factor::new(n, baixo, alto);
                p.acrescentar(Coluna {
                    niveis_doe: Some((baixo, alto)),
                    ..Coluna::nova(
                        n,
                        Tipo::Numero,
                        col(&|x| no_processo(f.natural(x.coded[i]))),
                    )
                });
            }
            None => {
                p.acrescentar(Coluna::nova(
                    n,
                    Tipo::Numero,
                    col(&|x| codificado(x.coded[i])),
                ));
            }
        }
    }
    p.acrescentar(Coluna::nova(
        tx(COL_RESPOSTA),
        Tipo::Numero,
        vec![String::new(); seq.len()],
    ));
    p
}

/// As linhas em que a resposta e todos os fatores têm número: (fatores, respostas).
fn linhas(p: &Planilha, fatores: &[usize], respostas: &[usize]) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let f: Vec<Vec<Option<f64>>> = fatores.iter().map(|&i| p.numeros(i)).collect();
    let r: Vec<Vec<Option<f64>>> = respostas.iter().map(|&i| p.numeros(i)).collect();
    let n = p.linhas();
    let (mut x, mut y) = (Vec::new(), vec![Vec::new(); respostas.len()]);
    for l in 0..n {
        let xs: Option<Vec<f64>> = f.iter().map(|c| c.get(l).copied().flatten()).collect();
        let ys: Option<Vec<f64>> = r.iter().map(|c| c.get(l).copied().flatten()).collect();
        if let (Some(xs), Some(ys)) = (xs, ys) {
            x.push(xs);
            for (dest, v) in y.iter_mut().zip(ys) {
                dest.push(v);
            }
        }
    }
    (x, y)
}

fn sem_linhas(x: &[Vec<f64>]) -> Result<(), String> {
    if x.is_empty() {
        Err(tx("doe-nenhuma_linha_tem_numero_em").into())
    } else {
        Ok(())
    }
}

fn indices(p: &Planilha, nomes: &[String]) -> Result<Vec<usize>, String> {
    nomes
        .iter()
        .map(|n| {
            p.indice(n)
                .ok_or_else(|| fx("doe-a_coluna_nao_existe_mais", &[("n", vx(&n))]))
        })
        .collect()
}

/// O nome de um termo com os nomes dos fatores: `Temp`, `Temp×Pressão`, `Temp²`.
fn nome_termo(t: Term, nomes: &[String]) -> String {
    match t {
        Term::Linear(i) => nomes[i].clone(),
        Term::Interaction(i, j) => format!("{}×{}", nomes[i], nomes[j]),
        Term::Square(i) => format!("{}²", nomes[i]),
    }
}

fn termos(modelo: usize, k: usize) -> Vec<Term> {
    match modelo {
        0 => quadratic_terms(k),
        1 => linear_terms(k),
        _ => quadratic_terms(k)
            .into_iter()
            .filter(|t| !matches!(t, Term::Square(_)))
            .collect(),
    }
}

/// O maior afastamento do centro nos dados, para a região da busca e os avisos.
fn alcance(x: &[Vec<f64>]) -> (f64, f64) {
    let cubo = x.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    let raio = x
        .iter()
        .map(|r| r.iter().map(|v| v * v).sum::<f64>().sqrt())
        .fold(0.0f64, f64::max);
    (cubo, raio)
}

fn aviso_codificado(r: &mut Resultado, cubo: f64) {
    if cubo > 3.0 {
        r.avisos.push(fx(
            "doe-os_fatores_chegam_a_longe",
            &[("cubo", vx(&fmt(cubo)))],
        ));
    }
}

/// DOE > Analisar superfície de resposta: resposta, fatores codificados e modelo.
pub fn superficie(ped: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let resposta = ped
        .coluna(0)
        .ok_or(tx("doe-escolha_a_resposta"))?
        .to_string();
    let nomes: Vec<String> = ped.lista(1).to_vec();
    if nomes.contains(&resposta) {
        return Err(tx("doe-a_resposta_nao_pode_ser").into());
    }
    let fi = indices(p, &nomes)?;
    let ri = indices(p, std::slice::from_ref(&resposta))?;
    let (mut x, y) = linhas(p, &fi, &ri);
    sem_linhas(&x)?;
    let fs = fatores_do_processo(p, &fi);
    codificar(&mut x, &fs);
    let y = &y[0];
    let ts = termos(ped.opcao(2), nomes.len());
    let m = Model::fit(&ts, &x, y, NIVEL).map_err(|e| {
        if ped.opcao(2) == 1 {
            e
        } else {
            fx("doe-num_plackett_burman_ou_com", &[("e", vx(&e))])
        }
    })?;
    let reg = &m.regression;
    let mut r = Resultado::default();
    aviso_sem_niveis(&mut r, &x, &fs, &nomes);
    r.valores.push(("n".into(), reg.n as f64));
    r.valores.push((tx("doe-r2").into(), reg.r2));
    r.valores.push((tx("doe-r2_ajustado").into(), reg.r2_adj));
    r.valores.push(("s".into(), reg.s));
    r.valores
        .push((tx("doe-valor_p_do_modelo").into(), reg.f_p_value));
    let mut t = Tabela {
        titulo: fx(
            "doe-coeficientes_de_fatores_codificados",
            &[("resposta", vx(&resposta))],
        ),
        cabecalho: [
            tx("doe-termo"),
            tx("doe-coeficiente"),
            tx("doe-erro_padrao"),
            "t",
            "valor-p",
        ]
        .map(String::from)
        .to_vec(),
        linhas: Vec::new(),
    };
    for (k, c) in reg.coefs.iter().enumerate() {
        let termo = if k == 0 {
            tx("doe-constante").to_string()
        } else {
            nome_termo(m.terms[k - 1], &nomes)
        };
        t.linhas.push(vec![
            termo,
            fmt(c.estimate),
            fmt(c.se),
            fmt(c.t),
            fmt(c.p_value),
        ]);
    }
    r.tabelas.push(t);
    let (cubo, raio) = alcance(&x);
    aviso_codificado(&mut r, cubo);
    r.conclusao = fx(
        "doe-modelo_de_de_r2",
        &[
            ("opcao", vx(&tx(MODELOS[ped.opcao(2).min(2)]))),
            ("resposta", vx(&resposta)),
            ("r2", vx(&fmt(reg.r2))),
        ],
    );
    if let Some(s) = m.stationary() {
        for (n, v) in nomes.iter().zip(&s.coded) {
            r.valores
                .push((fx("doe-ponto_estacionario", &[("n", vx(&n))]), *v));
        }
        let no_processo = ponto_no_processo(
            &mut r,
            "doe-ponto_estacionario_no_processo",
            &nomes,
            &s.coded,
            &fs,
        );
        r.valores.push((
            tx("doe-resposta_prevista_no_ponto_estacionario").into(),
            s.predicted,
        ));
        r.tabelas.push(tabela_do_ponto(
            tx("doe-ponto_estacionario_codificado").into(),
            &nomes,
            &s.coded,
            &fs,
        ));
        let natureza = match s.nature {
            Nature::Maximum => tx("doe-um_maximo"),
            Nature::Minimum => tx("doe-um_minimo"),
            Nature::Saddle => tx("doe-um_ponto_de_sela_nem"),
            Nature::Ridge => tx("doe-uma_crista_a_resposta_quase"),
        };
        r.conclusao.push_str(&fx(
            "doe-o_ponto_estacionario_e_com",
            &[
                ("natureza", vx(&natureza)),
                ("resposta", vx(&resposta)),
                ("predicted", vx(&fmt(s.predicted))),
            ],
        ));
        if let Some(t) = no_processo {
            r.conclusao
                .push_str(&fx("doe-no_processo", &[("ponto", vx(&t))]));
        }
        let dist = s.coded.iter().map(|v| v * v).sum::<f64>().sqrt();
        if dist > raio * 1.05 {
            r.avisos.push(fx(
                "doe-o_ponto_estacionario_fica_a",
                &[("dist", vx(&fmt(dist))), ("raio", vx(&fmt(raio)))],
            ));
        }
    }
    r.graficos.push(Grafico::Dispersao {
        titulo: fx("doe-residuos_ajustados_de", &[("resposta", vx(&resposta))]),
        x: tx("doe-ajustado").into(),
        y: tx("doe-residuo").into(),
        pontos: reg
            .fitted
            .iter()
            .zip(&reg.residuals)
            .map(|(a, b)| (*a, *b))
            .collect(),
        reta: None,
    });
    Ok(r)
}

/// Os campos de uma resposta na desejabilidade: objetivo, inferior, alvo, superior.
pub const CAMPOS_POR_RESPOSTA: usize = 4;

/// DOE > Otimizar respostas: fatores, uma ou duas respostas e o objetivo de cada uma.
pub fn desejabilidade(ped: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let nomes: Vec<String> = ped.lista(0).to_vec();
    let respostas: Vec<String> = ped.lista(1).to_vec();
    if respostas.is_empty() || respostas.len() > 2 {
        return Err(tx("doe-escolha_uma_ou_duas_respostas").into());
    }
    if respostas.iter().any(|r| nomes.contains(r)) {
        return Err(tx("doe-uma_resposta_nao_pode_ser").into());
    }
    let fi = indices(p, &nomes)?;
    let ri = indices(p, &respostas)?;
    let (mut x, ys) = linhas(p, &fi, &ri);
    sem_linhas(&x)?;
    let fs = fatores_do_processo(p, &fi);
    codificar(&mut x, &fs);
    let mut r = Resultado::default();
    aviso_sem_niveis(&mut r, &x, &fs, &nomes);
    let mut modelos = Vec::new();
    let mut ds = Vec::new();
    for (k, (nome, y)) in respostas.iter().zip(&ys).enumerate() {
        let b = 2 + CAMPOS_POR_RESPOSTA * k;
        let (low, alvo, high) = (ped.numero(b + 1), ped.numero(b + 2), ped.numero(b + 3));
        let goal = match ped.opcao(b) {
            0 => Goal::Maximize { low, high },
            1 => Goal::Minimize { low, high },
            _ => Goal::Target {
                low,
                target: alvo,
                high,
            },
        };
        let d = Desirability::new(goal);
        d.check().map_err(|e| format!("{nome}: {e}"))?;
        // O modelo de segunda ordem quando os dados permitem; senão o de primeira.
        let m = match Model::fit(&quadratic_terms(nomes.len()), &x, y, NIVEL) {
            Ok(m) => m,
            Err(_) => {
                r.avisos
                    .push(fx("doe-os_dados_nao_bastam_para", &[("nome", vx(&nome))]));
                Model::fit(&linear_terms(nomes.len()), &x, y, NIVEL)
                    .map_err(|e| format!("{nome}: {e}"))?
            }
        };
        r.valores
            .push((fx("doe-r2_de", &[("nome", vx(&nome))]), m.regression.r2));
        modelos.push(m);
        ds.push(d);
    }
    let (cubo, raio) = alcance(&x);
    if cubo <= 0.0 {
        return Err(tx("doe-os_fatores_nao_variam").into());
    }
    aviso_codificado(&mut r, cubo);
    // Composto rotacionável (axiais além do cubo unitário): a esfera dos axiais; senão o cubo.
    let regiao = if cubo > 1.0 + 1e-9 {
        Region::Sphere(raio.min(cubo))
    } else {
        Region::Cube(cubo)
    };
    let o = utsim_doe::optimize(&modelos, &ds, regiao)?;
    r.valores
        .push((tx("doe-desejabilidade_geral").into(), o.overall));
    for (n, v) in nomes.iter().zip(&o.coded) {
        r.valores
            .push((fx("doe-melhor_ponto", &[("n", vx(&n))]), *v));
    }
    let no_processo = ponto_no_processo(
        &mut r,
        "doe-melhor_ponto_no_processo",
        &nomes,
        &o.coded,
        &fs,
    );
    r.tabelas.push(tabela_do_ponto(
        tx("doe-melhor_ponto_fatores_codificados").into(),
        &nomes,
        &o.coded,
        &fs,
    ));
    let mut tr = Tabela {
        titulo: tx("doe-respostas_previstas_no_melhor_ponto").into(),
        cabecalho: [
            tx("doe-resposta_cabecalho"),
            tx("doe-objetivo"),
            tx("doe-prevista_min"),
            tx("doe-desejabilidade"),
        ]
        .map(String::from)
        .to_vec(),
        linhas: Vec::new(),
    };
    for (k, n) in respostas.iter().enumerate() {
        let obj = tx(OBJETIVOS[ped.opcao(2 + CAMPOS_POR_RESPOSTA * k).min(2)]);
        r.valores
            .push((fx("doe-prevista", &[("n", vx(&n))]), o.responses[k]));
        r.valores.push((
            fx("doe-desejabilidade_de", &[("n", vx(&n))]),
            o.desirabilities[k],
        ));
        tr.linhas.push(vec![
            n.clone(),
            obj.into(),
            fmt(o.responses[k]),
            fmt(o.desirabilities[k]),
        ]);
    }
    r.tabelas.push(tr);
    r.proposta = proposta_do_ponto(p, &fi, &o.coded, &fs);
    r.conclusao = fx(
        "doe-desejabilidade_geral_no_melhor_ponto",
        &[("overall", vx(&fmt(o.overall)))],
    );
    if let Some(t) = no_processo {
        r.conclusao
            .push_str(&fx("doe-no_processo", &[("ponto", vx(&t))]));
    }
    if o.overall <= 0.0 {
        r.avisos
            .push(tx("doe-nenhum_ponto_da_regiao_atende").into());
    }
    Ok(r)
}

// --- rodar o plano no simulador (decisão D6) --------------------------------------------

pub use crate::planilha::CampoModelo;

/// O marcador do nível no valor em RON de [`CampoModelo::valor`].
pub const MARCA_NIVEL: &str = "{x}";

/// O pedido "DOE > Rodar o plano no modelo": o modelo, as replicações de cada corrida e o
/// campo de cada fator (na ordem das colunas de fator do plano).
#[derive(Clone, Debug, PartialEq)]
pub struct Rodar {
    pub modelo: String,
    pub replicacoes: u32,
    pub campos: Vec<CampoModelo>,
}

impl Rodar {
    /// O pedido para a planilha aberta: os campos que as colunas de fator já guardam (de
    /// uma rodada anterior) ou em branco.
    pub fn para(p: &Planilha, modelo: Option<&std::path::Path>) -> Rodar {
        let campos = colunas_de_fator(p)
            .unwrap_or_default()
            .iter()
            .map(|&i| p.colunas[i].campo_modelo.clone().unwrap_or_default())
            .collect();
        Rodar {
            modelo: modelo.map(|m| m.display().to_string()).unwrap_or_default(),
            replicacoes: 5,
            campos,
        }
    }
}

impl Default for CampoModelo {
    fn default() -> Self {
        CampoModelo {
            chave: String::new(),
            valor: MARCA_NIVEL.into(),
            inteiro: false,
        }
    }
}

impl CampoModelo {
    /// O valor em RON para um nível: `{x}` trocado pelo número (com ponto; inteiro se
    /// pedido, para campos como `capacity`).
    pub fn ron(&self, nivel: f64) -> String {
        let x = if self.inteiro {
            format!("{}", nivel.round() as i64)
        } else {
            let r = (nivel * 1e9).round() / 1e9;
            let t = format!("{r}");
            // `150` vira `150.0`: um campo decimal em RON aceita os dois, mas fica claro.
            if t.contains(['.', 'e', 'E']) || t.contains("inf") || t.contains("NaN") {
                t
            } else {
                format!("{t}.0")
            }
        };
        self.valor.replace(MARCA_NIVEL, &x)
    }

    pub(crate) fn conferir(&self, fator: &str) -> Result<(), String> {
        let chave = self.chave.trim();
        if chave.is_empty() || !chave.contains('.') {
            return Err(fx("doe-escolha_o_campo_do_fator", &[("n", vx(&fator))]));
        }
        // As replicações e a semente são da rodada inteira: como fator, desalinhariam a
        // planilha e quebrariam as sementes comuns entre as corridas.
        if matches!(chave, "run.replications" | "run.seed") {
            return Err(fx(
                "doe-campo_nao_pode_ser_fator",
                &[("n", vx(&fator)), ("k", vx(&chave))],
            ));
        }
        if !self.valor.contains(MARCA_NIVEL) {
            return Err(fx(
                "doe-o_valor_precisa_do_nivel",
                &[("n", vx(&fator)), ("marca", vx(&MARCA_NIVEL))],
            ));
        }
        Ok(())
    }
}

/// As colunas de fator de uma planilha do plano: entre a coluna do ponto e a primeira coluna
/// de resposta (a da resposta ou, depois de rodar no modelo, `replicacao`). Os nomes valem em
/// qualquer das cinco línguas.
pub fn colunas_de_fator(p: &Planilha) -> Option<Vec<usize>> {
    let ponto = indice_da_coluna(p, COL_PONTO)?;
    let fim = p
        .colunas
        .iter()
        .enumerate()
        .skip(ponto + 1)
        .find(|(_, c)| {
            e_coluna(&c.nome, COL_RESPOSTA) || c.nome == crate::simulacao::COL_REPLICACAO
        })
        .map(|(i, _)| i)?;
    let v: Vec<usize> = (ponto + 1..fim).collect();
    (!v.is_empty()).then_some(v)
}

/// Roda cada corrida do plano no modelo (as mesmas sementes em todas, como nos cenários
/// do UTSim) e devolve a planilha longa: as colunas do plano repetidas a cada replicação,
/// a coluna `replicacao` e uma coluna por indicador do relatório. As colunas de fator
/// guardam o campo do modelo, para o melhor ponto voltar ao modelo depois.
pub fn rodar_no_modelo(p: &Planilha, r: &Rodar) -> Result<Planilha, String> {
    let fatores = colunas_de_fator(p).ok_or(tx("doe-a_planilha_nao_e_um_plano"))?;
    if r.campos.len() != fatores.len() {
        return Err(tx("doe-a_planilha_nao_e_um_plano").into());
    }
    let mut chaves = Vec::new();
    for (&i, c) in fatores.iter().zip(&r.campos) {
        c.conferir(&p.colunas[i].nome)?;
        // Sem os níveis no processo, o modelo receberia −1 e +1.
        if p.colunas[i].niveis_doe.is_none() {
            return Err(fx(
                "doe-fator_sem_niveis_para_o_modelo",
                &[("n", vx(&p.colunas[i].nome))],
            ));
        }
        let k = c.chave.trim().to_string();
        if chaves.contains(&k) {
            return Err(fx("doe-dois_fatores_no_mesmo_campo", &[("k", vx(&k))]));
        }
        chaves.push(k);
    }
    let caminho = std::path::PathBuf::from(r.modelo.trim().trim_matches('"'));
    let (texto, hash) = crate::simulacao::ler(&caminho)?;
    let mut base = utsim_model::Model::parse_in(&texto, caminho.parent())
        .map_err(|e| format!("{}: {e}", caminho.display()))?;
    base.run.replications = r.replicacoes.max(1);
    // Uma corrida por linha do plano com todos os fatores preenchidos.
    let colunas_fator: Vec<Vec<Option<f64>>> = fatores.iter().map(|&i| p.numeros(i)).collect();
    // Numa planilha já rodada (uma linha por replicação), cada corrida vale uma vez.
    let replicacao = p
        .indice(crate::simulacao::COL_REPLICACAO)
        .map(|i| p.numeros(i));
    let mut linhas_plano = Vec::new();
    let mut niveis_por_corrida = Vec::new();
    let mut cenarios = Vec::new();
    for l in 0..p.linhas() {
        if replicacao
            .as_ref()
            .is_some_and(|r| r[l].is_some_and(|v| v != 1.0))
        {
            continue;
        }
        let niveis: Vec<Option<f64>> = colunas_fator.iter().map(|c| c[l]).collect();
        if niveis.iter().all(Option::is_none) {
            continue; // linha vazia no fim da planilha
        }
        let Some(niveis) = niveis.into_iter().collect::<Option<Vec<f64>>>() else {
            return Err(fx("doe-falta_o_nivel_na_linha", &[("l", vx(&(l + 1)))]));
        };
        let set = chaves
            .iter()
            .zip(&r.campos)
            .zip(&niveis)
            .map(|((k, c), &x)| (k.clone(), c.ron(x)))
            .collect();
        cenarios.push(utsim_model::experiment::Scenario {
            name: fx("doe-corrida", &[("l", vx(&(l + 1)))]),
            set,
        });
        linhas_plano.push(l);
        niveis_por_corrida.push(niveis);
    }
    if cenarios.is_empty() {
        return Err(tx("doe-o_plano_nao_tem_corridas").into());
    }
    let res = utsim_model::experiment::run_scenarios(&base, &cenarios, &[], &|_, _| true)
        .map_err(|e| e.to_string())?;
    let mut metricas: Vec<String> = Vec::new();
    for s in &res {
        for k in s.per_replication.keys() {
            if !metricas.contains(k) {
                metricas.push(k.clone());
            }
        }
    }
    metricas.sort();
    // As colunas do plano (até os fatores), repetidas a cada replicação.
    let ultima = *fatores.last().unwrap_or(&0);
    let mut q = Planilha {
        nome: fx("doe-plano_no_modelo", &[("nome", vx(&base.name))]),
        ..Planilha::default()
    };
    let reps = base.run.replications as usize;
    for (j, c) in p.colunas.iter().enumerate().take(ultima + 1) {
        let fator = fatores.iter().position(|&f| f == j);
        let mut celulas = Vec::with_capacity(linhas_plano.len() * reps);
        for (&l, niveis) in linhas_plano.iter().zip(&niveis_por_corrida) {
            // Um fator inteiro guarda o nível que o modelo de fato recebeu (arredondado).
            let celula = match fator {
                Some(k) if r.campos[k].inteiro => format!("{}", niveis[k].round() as i64),
                _ => c.celulas.get(l).cloned().unwrap_or_default(),
            };
            for _ in 0..reps {
                celulas.push(celula.clone());
            }
        }
        let mut nova = Coluna {
            celulas,
            ..c.clone()
        };
        if let Some(k) = fator {
            let mut campo = r.campos[k].clone();
            campo.chave = campo.chave.trim().to_string();
            nova.campo_modelo = Some(campo);
        }
        q.acrescentar(nova);
    }
    let mut rep = Vec::new();
    for _ in &linhas_plano {
        rep.extend((1..=reps).map(|i| i.to_string()));
    }
    q.acrescentar(Coluna::nova(
        crate::simulacao::COL_REPLICACAO,
        Tipo::Numero,
        rep,
    ));
    for m in &metricas {
        let mut celulas = Vec::new();
        for s in &res {
            let xs = s.per_replication.get(m);
            for i in 0..reps {
                celulas.push(
                    xs.and_then(|v| v.get(i))
                        .filter(|v| v.is_finite())
                        .map_or(String::new(), |v| format!("{v}")),
                );
            }
        }
        q.acrescentar(Coluna::nova(m, Tipo::Numero, celulas));
    }
    q.origem = crate::planilha::Origem::Simulado {
        modelo: caminho.display().to_string(),
        detalhe: fx(
            "doe-plano_corridas_replicacoes_semente",
            &[
                ("plano", vx(&p.nome)),
                ("corridas", vx(&cenarios.len())),
                ("reps", vx(&reps)),
                ("semente", vx(&base.run.seed)),
            ],
        ),
        hash,
    };
    Ok(q)
}

/// A proposta de gravar um ponto no modelo, quando todas as colunas de fator sabem o seu
/// campo: o nível no processo (ou o valor da coluna, sem níveis) em RON.
fn proposta_do_ponto(
    p: &Planilha,
    fi: &[usize],
    coded: &[f64],
    fs: &[Option<utsim_doe::Factor>],
) -> Option<crate::analise::Proposta> {
    let mut valores = Vec::new();
    for ((&i, v), f) in fi.iter().zip(coded).zip(fs) {
        let campo = p.colunas[i].campo_modelo.as_ref()?;
        // Sem níveis no processo não há como voltar ao valor do modelo.
        let nivel = f.as_ref()?.natural(*v);
        valores.push((campo.chave.clone(), campo.ron(nivel)));
    }
    (!valores.is_empty()).then_some(crate::analise::Proposta::Valores(valores))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analise::{Tipo as TipoAnalise, Valor};

    fn com_resposta(c: &Criar, f: impl Fn(&[f64]) -> f64) -> Planilha {
        let d = c.gerar().unwrap();
        let mut p = planilha(c, &d);
        let k = c.fatores;
        let base = p.colunas.len() - 1 - k;
        let n = p.linhas();
        let vals: Vec<String> = (0..n)
            .map(|l| {
                let x: Vec<f64> = (0..k)
                    .map(|i| crate::planilha::numero(p.celula(l, base + i)).unwrap())
                    .collect();
                format!("{}", f(&x) + 0.01 * ((l % 3) as f64 - 1.0))
            })
            .collect();
        let last = p.colunas.len() - 1;
        p.colunas[last].celulas = vals;
        p
    }

    #[test]
    fn plano_criado_numa_lingua_se_le_em_outra() {
        use utsim_idiomas::Idioma;
        let c = Criar {
            nomes: "Temperatura, Pressão".into(),
            fatores: 2,
            centros: 1,
            ..Criar::default()
        };
        let d = c.gerar().unwrap();
        utsim_idiomas::definir_nesta_thread(Some(Idioma::En));
        let p = planilha(&c, &d);
        assert_eq!(p.nomes()[3], "Point");
        assert_eq!(p.nomes()[6], "Response");
        utsim_idiomas::definir_nesta_thread(Some(Idioma::PtBr));
        assert_eq!(colunas_de_fator(&p), Some(vec![4, 5]));
        // Um fator não pode se chamar como uma coluna fixa, em nenhuma língua.
        let c = Criar {
            nomes: "Response, Bloque".into(),
            ..c
        };
        assert_eq!(c.nomes_dos_fatores(), vec!["A", "B"]);
        utsim_idiomas::definir_nesta_thread(None);
    }

    #[test]
    fn cria_planilha_em_ordem_de_execucao() {
        let c = Criar {
            nomes: "Temperatura, Pressão".into(),
            fatores: 2,
            centros: 5,
            ..Criar::default()
        };
        let d = c.gerar().unwrap();
        let p = planilha(&c, &d);
        assert_eq!(
            p.nomes(),
            vec![
                "Ordem padrão",
                "Ordem de execução",
                "Bloco",
                "Ponto",
                "Temperatura",
                "Pressão",
                "Resposta"
            ]
        );
        assert_eq!(p.linhas(), 13);
        let exec: Vec<f64> = p.valores(1);
        assert_eq!(exec, (1..=13).map(f64::from).collect::<Vec<_>>());
        assert!(p.valores(4).iter().any(|v| (v - 2f64.sqrt()).abs() < 1e-5));
        assert_eq!(
            Criar {
                fatores: 3,
                ..Criar::default()
            }
            .nomes_dos_fatores(),
            vec!["A", "B", "C"]
        );
    }

    #[test]
    fn analisa_a_superficie_e_acha_o_maximo() {
        let c = Criar {
            fatores: 2,
            centros: 5,
            ..Criar::default()
        };
        let p = com_resposta(&c, |x| {
            70.0 - 3.0 * (x[0] - 0.4).powi(2) - 2.0 * (x[1] + 0.3).powi(2)
        });
        let mut ped = Pedido::novo(TipoAnalise::Superficie, &p);
        ped.valores = vec![
            Valor::Coluna(Some("Resposta".into())),
            Valor::Colunas(vec!["A".into(), "B".into()]),
            Valor::Opcao(0),
        ];
        let r = crate::analise::executar(&ped, &p).unwrap();
        assert!(r.conclusao.contains("máximo"), "{}", r.conclusao);
        assert!((r.valor("ponto estacionário: A").unwrap() - 0.4).abs() < 0.02);
        assert!((r.valor("ponto estacionário: B").unwrap() + 0.3).abs() < 0.02);
        assert!(r.valor("R²").unwrap() > 0.99);
        assert_eq!(r.tabelas[0].linhas.len(), 6);
        assert_eq!(r.tabelas[0].linhas[5][0], "B²");
    }

    #[test]
    fn fatores_em_unidades_do_processo() {
        let c = Criar {
            fatores: 2,
            centros: 5,
            nomes: "Temperatura, Pressão".into(),
            baixos: "150; 1,5".into(),
            altos: "200; 2,5".into(),
            ..Criar::default()
        };
        assert_eq!(
            c.niveis().unwrap(),
            vec![Some((150.0, 200.0)), Some((1.5, 2.5))]
        );
        let p = com_resposta(&c, |x| {
            let (t, q) = ((x[0] - 175.0) / 25.0, (x[1] - 2.0) / 0.5);
            70.0 - 3.0 * (t - 0.4).powi(2) - 2.0 * (q + 0.3).powi(2)
        });
        assert_eq!(
            p.colunas.iter().filter(|c| c.niveis_doe.is_some()).count(),
            2
        );
        // Os fatoriais ficam nos níveis dados; os axiais em 175 ± 25·√2.
        let t = p.valores(4);
        assert!(t.contains(&150.0) && t.contains(&200.0), "{t:?}");
        assert!(
            t.iter()
                .any(|v| (v - (175.0 + 25.0 * 2f64.sqrt())).abs() < 1e-6)
        );
        let mut ped = Pedido::novo(TipoAnalise::Superficie, &p);
        ped.valores = vec![
            Valor::Coluna(Some("Resposta".into())),
            Valor::Colunas(vec!["Temperatura".into(), "Pressão".into()]),
            Valor::Opcao(0),
        ];
        let r = crate::analise::executar(&ped, &p).unwrap();
        assert!(r.avisos.is_empty(), "{:?}", r.avisos);
        assert!((r.valor("ponto estacionário: Temperatura").unwrap() - 0.4).abs() < 0.02);
        let tp = r
            .valor("ponto estacionário no processo: Temperatura")
            .unwrap();
        assert!((tp - 185.0).abs() < 0.5, "{tp}");
        let pp = r.valor("ponto estacionário no processo: Pressão").unwrap();
        assert!((pp - 1.85).abs() < 0.01, "{pp}");
        assert_eq!(r.tabelas[1].cabecalho.len(), 3);
        assert!(r.conclusao.contains("Temperatura = "), "{}", r.conclusao);
        // Os níveis ficam na coluna (renomear os leva junto) e entram no hash.
        let mut q = p.clone();
        q.renomear(4, "Temp").unwrap();
        assert_eq!(q.colunas[4].niveis_doe, Some((150.0, 200.0)));
        let mut sem = q.clone();
        sem.colunas[4].niveis_doe = None;
        assert_ne!(q.hash(), sem.hash());
        // Sem os níveis, a coluna em unidades do processo é lida como codificada, com aviso.
        let mut ped2 = ped.clone();
        ped2.valores[1] = Valor::Colunas(vec!["Temp".into(), "Pressão".into()]);
        let r2 = crate::analise::executar(&ped2, &sem).unwrap();
        assert!(!r2.avisos.is_empty());
        // Nomes repetidos: cada coluna guarda os próprios níveis.
        let rep = Criar {
            nomes: "A, A".into(),
            ..c.clone()
        };
        let pr = planilha(&rep, &rep.gerar().unwrap());
        assert_eq!(pr.colunas[5].niveis_doe, Some((1.5, 2.5)));
        assert_ne!(pr.colunas[4].nome, pr.colunas[5].nome);
        // Nível faltando ou invertido não gera o plano.
        let falta = Criar {
            altos: "200".into(),
            ..c.clone()
        };
        assert!(falta.gerar().is_err());
        let invertido = Criar {
            baixos: "200; 1,5".into(),
            altos: "150; 2,5".into(),
            ..c.clone()
        };
        assert!(invertido.gerar().is_err());
        let virgula = Criar {
            baixos: "150, 1".into(),
            altos: "200, 3".into(),
            ..c.clone()
        };
        assert!(
            virgula.gerar().is_err(),
            "vírgula no lugar do ponto e vírgula"
        );
        let espaco = Criar {
            baixos: "150 1; 1".into(),
            altos: "200; 3".into(),
            ..c.clone()
        };
        assert!(espaco.gerar().is_err());
        // Um fator codificado e outro no processo.
        let misto = Criar {
            baixos: "; 1,5".into(),
            altos: "; 2,5".into(),
            ..c.clone()
        };
        assert_eq!(misto.niveis().unwrap(), vec![None, Some((1.5, 2.5))]);
        assert!(
            Criar {
                baixos: "x".into(),
                ..c
            }
            .gerar()
            .is_err()
        );
    }

    #[test]
    fn otimiza_duas_respostas() {
        let c = Criar {
            fatores: 2,
            centros: 3,
            alfa: 1,
            ..Criar::default()
        };
        let mut p = com_resposta(&c, |x| 50.0 + 10.0 * x[0]);
        let custo: Vec<String> = (0..p.linhas())
            .map(|l| {
                let b = crate::planilha::numero(p.celula(l, 5)).unwrap();
                format!("{}", 100.0 + 20.0 * b + 0.01 * (l % 2) as f64)
            })
            .collect();
        p.acrescentar(Coluna::nova("Custo", Tipo::Numero, custo));
        let mut ped = Pedido::novo(TipoAnalise::Desejabilidade, &p);
        ped.valores = vec![
            Valor::Colunas(vec!["A".into(), "B".into()]),
            Valor::Colunas(vec!["Resposta".into(), "Custo".into()]),
            Valor::Opcao(0),
            Valor::Numero(40.0),
            Valor::Numero(0.0),
            Valor::Numero(60.0),
            Valor::Opcao(1),
            Valor::Numero(80.0),
            Valor::Numero(0.0),
            Valor::Numero(120.0),
        ];
        let r = crate::analise::executar(&ped, &p).unwrap();
        assert!((r.valor("melhor ponto: A").unwrap() - 1.0).abs() < 1e-3);
        assert!((r.valor("melhor ponto: B").unwrap() + 1.0).abs() < 1e-3);
        assert!(r.valor("desejabilidade geral").unwrap() > 0.99);
    }
}
