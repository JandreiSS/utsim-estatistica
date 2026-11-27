//! Pedidos de outros apps ao Estatística (`--utsim-pedido`, seção 3.3 de
//! `docs/plano_estatistica.md`). Atende `planejar_experimento`, o pedido do UTSim e do Seis
//! Sigma para planejar um experimento sobre um modelo:
//!
//! - o pedido traz o modelo (`contexto.modelo`), os fatores (campo, níveis baixo e alto, o
//!   valor em RON com `{x}`, inteiro), as respostas, o orçamento de corridas e as replicações;
//! - o app escolhe o plano pelo orçamento ([`plano_para`]), abre a planilha do plano com cada
//!   fator já ligado ao campo dele e o diálogo "Rodar o plano no modelo" preenchido. Rodar,
//!   analisar e aplicar o melhor ponto seguem pela tela, com a pessoa decidindo;
//! - ao fechar, o app grava a resposta: o plano, a rodada, o melhor ponto aplicado e o que
//!   foi gravado no modelo. O modelo só muda se a pessoa aplicar e gravar, sob a trava; com
//!   `somente_leitura` a proposta não é aplicada.
//!
//! Atende também `analisar` com a ferramenta `teste_t_pareado`, o pedido do UTSim Ambiental
//! (contrato em `docs/troca_ambiental.md` do Ambiental): o CSV pareado vem em
//! `entrada.arquivos` (hash conferido), as colunas em `entrada.colunas` (`[cenario, base]`),
//! e a hipótese é H₁: `cenario − base < 0`. O app importa o CSV numa planilha, mostra o teste
//! t pareado na tela (fica no histórico) e responde na hora, em `resultado.dados`, com
//! `{ metrica, diferenca, de, ate, p_valor, n }` (intervalo de 95 % bilateral da diferença
//! média; p-valor unilateral). Nada é gravado no modelo.
//!
//! Um pedido que o app não atende (outra ação, modelo ausente, fatores inválidos, outra
//! ferramenta, colunas que faltam) recebe a resposta de erro na hora.

use std::path::{Path, PathBuf};

use utsim_troca::{Estado, Fator, Pedido, Resposta, Resultado, acao};

use crate::App;
use crate::doe::{CampoModelo, Criar, MARCA_NIVEL, Rodar};
use crate::texto::{fx, tx, vx};

/// O formato de [`Resultado::dados`] de `planejar_experimento`.
pub const FORMATO_DOE: u32 = 1;

/// O formato de [`Resultado::dados`] de `analisar` / `teste_t_pareado`.
pub const FORMATO_ANALISE: u32 = 1;

/// A ferramenta de `analisar` que o app atende.
pub const TESTE_T_PAREADO: &str = "teste_t_pareado";

/// As replicações de cada corrida quando o pedido não diz.
pub const REPLICACOES_PADRAO: u32 = 5;

/// O plano criado para o pedido.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanoFeito {
    pub id: String,
    pub nome: String,
    /// A chave do tipo de plano em `estatistica.ftl` ([`crate::doe::PLANOS`]).
    pub tipo: &'static str,
    pub corridas: usize,
}

/// A rodada do plano no modelo.
#[derive(Clone, Debug, PartialEq)]
pub struct RodadaFeita {
    pub id: String,
    pub nome: String,
    pub linhas: usize,
}

/// O pedido recebido e o que já foi feito com ele.
#[derive(Clone, Debug, PartialEq)]
pub struct Recebido {
    pub pedido: Pedido,
    /// O que impediu atender: a resposta sai com estado erro.
    pub falha: Option<String>,
    pub plano: Option<PlanoFeito>,
    pub rodada: Option<RodadaFeita>,
    /// O último melhor ponto aplicado ao modelo (campo, valor em RON).
    pub aplicado: Option<Vec<(String, String)>>,
    /// As mudanças que estavam no modelo na última gravação.
    pub gravado: Vec<String>,
    /// O resultado de `analisar` (os `dados` da resposta), quando a análise foi feita.
    pub analise: Option<serde_json::Value>,
    /// A resposta já foi gravada.
    pub respondido: bool,
}

impl Recebido {
    fn novo(pedido: Pedido) -> Recebido {
        Recebido {
            pedido,
            falha: None,
            plano: None,
            rodada: None,
            aplicado: None,
            gravado: Vec::new(),
            analise: None,
            respondido: false,
        }
    }

    /// O pedido foi aceito e `arquivo` é o modelo dele.
    pub fn do_modelo(&self, arquivo: &Path) -> bool {
        self.falha.is_none()
            && self
                .modelo()
                .is_some_and(|m| crate::app::mesmo_arquivo(m, arquivo))
    }

    /// O modelo do pedido.
    pub fn modelo(&self) -> Option<&Path> {
        self.pedido.contexto.modelo.as_deref()
    }

    /// A resposta no formato de troca.
    pub fn resposta(&self, origem: utsim_troca::Origem) -> Resposta {
        let p = &self.pedido;
        if let Some(m) = &self.falha {
            return Resposta {
                mensagem: Some(m.clone()),
                ..Resposta::nova(p, Estado::Erro, origem)
            };
        }
        if let Some(dados) = &self.analise {
            let num = |k: &str| {
                dados
                    .get(k)
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(f64::NAN)
            };
            return Resposta {
                mensagem: Some(fx(
                    "atender-teste_resumo",
                    &[
                        ("diferenca", vx(&crate::planilha::fmt(num("diferenca")))),
                        ("p", vx(&crate::planilha::fmt(num("p_valor")))),
                        ("n", vx(&num("n"))),
                    ],
                )),
                resultado: Some(Resultado {
                    ferramenta: TESTE_T_PAREADO.into(),
                    formato: FORMATO_ANALISE,
                    dados: dados.clone(),
                }),
                ..Resposta::nova(p, Estado::Concluido, origem)
            };
        }
        let Some(plano) = self.plano.as_ref().filter(|p| !p.id.is_empty()) else {
            return Resposta {
                mensagem: Some(tx("atender-o_plano_nao_foi_criado").into()),
                ..Resposta::nova(p, Estado::Cancelado, origem)
            };
        };
        let fatores: Vec<serde_json::Value> = p
            .entrada
            .fatores
            .iter()
            .map(|f| {
                serde_json::json!({
                    "nome": nome_do_fator(f),
                    "campo": f.campo.trim(),
                    "baixo": f.baixo,
                    "alto": f.alto,
                })
            })
            .collect();
        let dados = serde_json::json!({
            "plano": {
                "id": plano.id,
                "nome": plano.nome,
                "tipo": tipo_estavel(plano.tipo),
                "corridas": plano.corridas,
                "fatores": fatores,
            },
            "respostas": p.entrada.respostas,
            "rodada": self.rodada.as_ref().map(|r| serde_json::json!({
                "id": r.id,
                "nome": r.nome,
                "linhas": r.linhas,
            })),
            "melhor_ponto": self.aplicado.as_ref().map(|v| {
                v.iter()
                    .map(|(k, x)| serde_json::json!({ "campo": k, "valor": x }))
                    .collect::<Vec<_>>()
            }),
            "gravado_no_modelo": self.gravado,
        });
        let mensagem = fx(
            "atender-resumo",
            &[
                ("corridas", vx(&plano.corridas)),
                ("rodada", vx(&sim_nao(self.rodada.is_some()))),
                ("gravado", vx(&sim_nao(!self.gravado.is_empty()))),
            ],
        );
        Resposta {
            mensagem: Some(mensagem),
            resultado: Some(Resultado {
                ferramenta: "doe".into(),
                formato: FORMATO_DOE,
                dados,
            }),
            ..Resposta::nova(p, Estado::Concluido, origem)
        }
    }
}

/// A métrica do pedido `analisar`: a primeira de `entrada.respostas`, ou a do nome do CSV
/// (`<cenário>_ambiental_co2e_kg.csv` → `ambiental.co2e_kg`, como o UTSim Ambiental grava),
/// ou o nome do arquivo.
pub fn metrica_do_pedido(p: &Pedido) -> String {
    if let Some(m) = p.entrada.respostas.first().filter(|m| !m.trim().is_empty()) {
        return m.trim().to_string();
    }
    let nome = p
        .entrada
        .arquivos
        .first()
        .and_then(|a| a.caminho.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    match nome.rfind("ambiental_") {
        Some(i) => format!("ambiental.{}", &nome[i + "ambiental_".len()..]),
        None => nome,
    }
}

/// O tipo de plano na resposta, igual em qualquer língua.
fn tipo_estavel(chave: &str) -> &'static str {
    match chave {
        "doe-plackett_burman_triagem" => "plackett_burman",
        "doe-box_behnken" => "box_behnken",
        _ => "composto_central_face",
    }
}

fn sim_nao(b: bool) -> String {
    tx(if b { "atender-sim" } else { "atender-nao" }).into()
}

/// O nome do fator na planilha: o dado, ou a chave do campo. A vírgula separa os nomes no
/// diálogo do plano, então vira espaço.
fn nome_do_fator(f: &Fator) -> String {
    let n = if f.nome.trim().is_empty() {
        &f.campo
    } else {
        &f.nome
    };
    n.replace(',', " ").trim().to_string()
}

/// O plano para `k` fatores dentro de `corridas` (sem orçamento: o composto central até
/// quatro fatores e o Plackett-Burman com três centros acima disso). A ordem de preferência
/// é o composto central de face centrada (todos os níveis dentro da faixa pedida, que o
/// modelo aceita), o Box-Behnken e, para triagem, o Plackett-Burman; em cada um, de seis
/// pontos centrais para menos. Com `semente`, a ordem de execução sorteada.
pub fn plano_para(k: usize, corridas: Option<usize>, semente: u64) -> Result<Criar, String> {
    if k < 2 {
        return Err(tx("atender-pelo_menos_dois_fatores").into());
    }
    let corridas = corridas.filter(|&n| n > 0);
    let Some(minimo) = utsim_doe::pb_runs(k) else {
        return Err(fx("atender-fatores_demais", &[("k", vx(&k))]));
    };
    let limite = corridas.unwrap_or(if k <= 4 { usize::MAX } else { 0 });
    let base = Criar {
        fatores: k,
        semente,
        ..Criar::default()
    };
    let mut candidatos = Vec::new();
    for centros in (1..=6).rev() {
        candidatos.push(Criar {
            plano: 1,
            alfa: 1,
            centros,
            ..base.clone()
        });
    }
    for centros in (3..=6).rev() {
        candidatos.push(Criar {
            plano: 2,
            centros,
            ..base.clone()
        });
    }
    for centros in (0..=3).rev() {
        candidatos.push(Criar {
            plano: 0,
            corridas: 0,
            centros,
            ..base.clone()
        });
    }
    for c in &candidatos {
        // Sem orçamento e com muitos fatores, a triagem com três centros.
        if corridas.is_none() && k > 4 {
            if c.plano == 0 && c.centros == 3 {
                return Ok(c.clone());
            }
            continue;
        }
        if let Ok(d) = c.gerar()
            && d.points.len() <= limite
        {
            return Ok(c.clone());
        }
    }
    Err(fx(
        "atender-orcamento_pequeno",
        &[("n", vx(&limite)), ("m", vx(&minimo))],
    ))
}

/// Confere o pedido e monta o diálogo do plano e o da rodada.
fn preparar(p: &Pedido) -> Result<(Criar, Rodar), String> {
    if p.acao != acao::PLANEJAR_EXPERIMENTO {
        return Err(fx("atender-acao_nao_atendida", &[("acao", vx(&p.acao))]));
    }
    let modelo = p
        .contexto
        .modelo
        .as_ref()
        .ok_or(tx("atender-o_pedido_nao_traz_o"))?;
    if !modelo.is_file() {
        return Err(fx(
            "atender-modelo_nao_encontrado",
            &[("caminho", vx(&modelo.display()))],
        ));
    }
    let fs = &p.entrada.fatores;
    let mut c = plano_para(fs.len(), p.entrada.corridas, 1)?;
    let mut campos = Vec::new();
    let mut nomes = Vec::new();
    for f in fs {
        let nome = nome_do_fator(f);
        if !(f.baixo.is_finite() && f.alto.is_finite() && f.baixo < f.alto) {
            return Err(fx("doe-baixo_menor_que_alto", &[("n", vx(&nome))]));
        }
        let campo = CampoModelo {
            chave: f.campo.trim().to_string(),
            valor: if f.valor.trim().is_empty() {
                MARCA_NIVEL.into()
            } else {
                f.valor.trim().to_string()
            },
            inteiro: f.inteiro,
        };
        campo.conferir(&nome)?;
        // Os planos de três níveis põem o centro no meio: num campo inteiro ele tem de ser
        // inteiro, senão o arredondamento junta o centro a um dos extremos.
        let faixa = f.alto - f.baixo;
        if f.inteiro && (f.baixo.fract() != 0.0 || faixa.fract() != 0.0 || faixa % 2.0 != 0.0) {
            return Err(fx("atender-inteiro_sem_centro", &[("n", vx(&nome))]));
        }
        if campos.iter().any(|c: &CampoModelo| c.chave == campo.chave) {
            return Err(fx("atender-fator_repetido", &[("n", vx(&campo.chave))]));
        }
        if nomes.contains(&nome) {
            return Err(fx("atender-fator_repetido", &[("n", vx(&nome))]));
        }
        nomes.push(nome);
        campos.push(campo);
    }
    let num = |v: f64| format!("{v}");
    c.nomes = nomes.join(",");
    c.baixos = fs
        .iter()
        .map(|f| num(f.baixo))
        .collect::<Vec<_>>()
        .join(";");
    c.altos = fs.iter().map(|f| num(f.alto)).collect::<Vec<_>>().join(";");
    // Um nome reservado ("Ponto", "Resposta"...) viraria letra e o fator se perderia.
    if c.nomes_dos_fatores() != nomes {
        let n = nomes
            .iter()
            .zip(c.nomes_dos_fatores())
            .find(|(a, b)| *a != b)
            .map(|(a, _)| a.clone())
            .unwrap_or_default();
        return Err(fx("atender-nome_reservado", &[("n", vx(&n))]));
    }
    c.niveis()?;
    let rodar = Rodar {
        modelo: modelo.display().to_string(),
        replicacoes: p
            .entrada
            .replicacoes
            .filter(|&r| r >= 1)
            .unwrap_or(REPLICACOES_PADRAO),
        campos,
    };
    Ok((c, rodar))
}

impl App {
    /// Atende o pedido de outro app (`--utsim-pedido=<arquivo>`). Abre a unidade do pedido
    /// (ou a última usada), cria o plano com os fatores ligados ao modelo e abre o diálogo
    /// "Rodar o plano no modelo". Um pedido que não dá para atender recebe a resposta de
    /// erro na hora.
    pub fn atender_pedido(&mut self, caminho: &Path) -> bool {
        let pedido = match Pedido::ler(caminho) {
            Ok(p) => p,
            Err(e) => {
                self.sessao.falhar(e.to_string());
                return false;
            }
        };
        self.recebido = Some(Recebido::novo(pedido.clone()));
        let unidade = pedido.contexto.unidade.clone();
        match unidade.filter(|u| u.is_dir()) {
            Some(u) => {
                let autor = self.sessao.config.autor.clone();
                self.sessao.abrir(&u, &autor);
                self.recarregar_lista();
            }
            None => self.abrir_ultima_unidade(),
        }
        if self.sessao.unidade.is_none() {
            return self.recusar_pedido(tx("atender-sem_unidade").into());
        }
        if pedido.acao == acao::ANALISAR {
            return self.atender_analise(&pedido);
        }
        let (criar, rodar) = match preparar(&pedido) {
            Ok(x) => x,
            Err(e) => return self.recusar_pedido(e),
        };
        if let Err(e) = criar.gerar() {
            return self.recusar_pedido(e);
        }
        if !self.criar_doe(&criar) {
            return false;
        }
        if let Some(fs) = crate::doe::colunas_de_fator(&self.planilha) {
            for (&i, c) in fs.iter().zip(&rodar.campos) {
                self.planilha.colunas[i].campo_modelo = Some(c.clone());
            }
        }
        if !self.gravar_planilha() {
            let e = self.sessao.mensagem.clone();
            return self.recusar_pedido(e);
        }
        let tipo = crate::doe::PLANOS[criar.plano.min(2)];
        if let Some(r) = self.recebido.as_mut() {
            r.plano = Some(PlanoFeito {
                id: self.planilha.id.clone(),
                nome: self.planilha.nome.clone(),
                tipo,
                corridas: self.planilha.linhas(),
            });
        }
        self.dialogo = Some(crate::Dialogo::DoeRodar(rodar));
        self.sessao.avisar(fx(
            "atender-pedido_de_plano_criado",
            &[
                ("de", vx(&pedido.de)),
                ("n", vx(&self.planilha.linhas())),
                ("tipo", vx(&tx(tipo).split(" (").next().unwrap_or_default())),
            ],
        ));
        true
    }

    /// `analisar` com `teste_t_pareado`: importa o CSV, mostra o teste na tela e responde
    /// na hora com a diferença, o intervalo e o p-valor de H₁: `cenario − base < 0`.
    fn atender_analise(&mut self, pedido: &Pedido) -> bool {
        let f = pedido.ferramenta.as_deref().unwrap_or_default();
        if f != TESTE_T_PAREADO {
            return self.recusar_pedido(fx("atender-ferramenta_nao_atendida", &[("f", vx(&f))]));
        }
        let Some(arquivo) = pedido.entrada.arquivos.first() else {
            return self.recusar_pedido(tx("atender-sem_arquivo").into());
        };
        if let Err(e) = pedido.conferir_entrada() {
            return self.recusar_pedido(e.to_string());
        }
        let [cenario, base] = pedido.entrada.colunas.as_slice() else {
            return self.recusar_pedido(tx("atender-duas_colunas").into());
        };
        if !self.importar(&arquivo.caminho, None) {
            let e = self.sessao.mensagem.clone();
            return self.recusar_pedido(e);
        }
        let (ic, ib) = match (self.planilha.indice(cenario), self.planilha.indice(base)) {
            (Some(c), Some(b)) => (c, b),
            (c, _) => {
                let n = if c.is_none() { cenario } else { base };
                return self.recusar_pedido(fx("atender-coluna_ausente", &[("nome", vx(n))]));
            }
        };
        let p = &self.planilha;
        let (cen, bas): (Vec<f64>, Vec<f64>) = (0..p.linhas())
            .filter_map(|l| {
                let c = crate::planilha::numero(p.celula(l, ic))?;
                let b = crate::planilha::numero(p.celula(l, ib))?;
                Some((c, b))
            })
            .unzip();
        use utsim_stats::hypothesis::{Alternative, t_paired};
        let (Some(menor), Some(dois)) = (
            t_paired(&cen, &bas, 0.0, 0.95, Alternative::Less),
            t_paired(&cen, &bas, 0.0, 0.95, Alternative::TwoSided),
        ) else {
            return self.recusar_pedido(tx("atender-poucos_pares").into());
        };
        let dados = serde_json::json!({
            "metrica": metrica_do_pedido(pedido),
            "diferenca": menor.estimate,
            "de": dois.ci.low,
            "ate": dois.ci.high,
            "p_valor": menor.p_value,
            "n": cen.len(),
        });
        if let Some(r) = self.recebido.as_mut() {
            r.analise = Some(dados);
        }
        // O teste na tela e no histórico (antes = base, depois = cenário: a diferença é
        // cenário − base).
        let mut a = crate::analise::Pedido::novo(crate::analise::Tipo::TPareado, &self.planilha);
        a.valores = vec![
            crate::analise::Valor::Coluna(Some(base.clone())),
            crate::analise::Valor::Coluna(Some(cenario.clone())),
        ];
        self.executar(&a);
        match self.responder_pedido() {
            Some(Err(e)) => self.sessao.falhar(e),
            _ => self
                .sessao
                .avisar(fx("atender-teste_respondido", &[("de", vx(&pedido.de))])),
        }
        true
    }

    /// Guarda a falha e responde na hora.
    fn recusar_pedido(&mut self, e: String) -> bool {
        self.sessao.falhar(e.clone());
        if let Some(r) = self.recebido.as_mut() {
            r.falha = Some(e);
        }
        if let Some(Err(e)) = self.responder_pedido() {
            self.sessao.falhar(e);
        }
        false
    }

    /// Grava a resposta do pedido recebido (uma vez). Devolve o caminho gravado ou o erro;
    /// `None` sem pedido, sem caminho de resposta ou já respondido.
    pub fn responder_pedido(&mut self) -> Option<Result<PathBuf, String>> {
        let origem = utsim_troca::Origem {
            app: "estatistica".into(),
            versao: env!("CARGO_PKG_VERSION").into(),
            quem: self.autor(),
            quando: utsim_posto_ui::util::agora_iso(),
        };
        let r = self.recebido.as_mut().filter(|r| !r.respondido)?;
        let caminho = r.pedido.resposta.clone()?;
        let resposta = r.resposta(origem);
        let res = resposta
            .gravar(&caminho)
            .map(|()| caminho)
            .map_err(|e| e.to_string());
        if res.is_ok() {
            r.respondido = true;
        }
        Some(res)
    }

    /// Depois de receber a planilha de uma rodada: se ela é a rodada do plano do pedido,
    /// guarda e avisa as respostas pedidas que não saíram do modelo.
    pub(crate) fn notar_rodada(&mut self, linhas: usize, modelo: &Path) {
        let Some(r) = self.recebido.as_mut().filter(|r| r.do_modelo(modelo)) else {
            return;
        };
        let Some(fs) = crate::doe::colunas_de_fator(&self.planilha) else {
            return;
        };
        let campos: Vec<String> = fs
            .iter()
            .filter_map(|&i| self.planilha.colunas[i].campo_modelo.as_ref())
            .map(|c| c.chave.clone())
            .collect();
        let pedidos: Vec<String> = r
            .pedido
            .entrada
            .fatores
            .iter()
            .map(|f| f.campo.trim().to_string())
            .collect();
        if campos != pedidos {
            return;
        }
        r.rodada = Some(RodadaFeita {
            id: self.planilha.id.clone(),
            nome: self.planilha.nome.clone(),
            linhas,
        });
        let faltam: Vec<String> = r
            .pedido
            .entrada
            .respostas
            .iter()
            .filter(|n| self.planilha.indice(n).is_none())
            .cloned()
            .collect();
        if !faltam.is_empty() {
            self.sessao.falhar(fx(
                "atender-respostas_que_o_modelo_nao",
                &[("lista", vx(&faltam.join(", ")))],
            ));
        }
    }
}
