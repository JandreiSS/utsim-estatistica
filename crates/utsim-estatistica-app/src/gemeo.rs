//! O UTSim Estatística ligado a um projeto Gêmeo Digital: os dados da fábrica real como
//! planilha de origem "Real".
//!
//! Os dados vêm de uma **gravação do gêmeo** (`utsim gemeo --gravar`): a pasta da sessão
//! tem o `sessao.json`, com o mapeamento sensor → objeto, e as leituras, uma por linha.
//! O formato e as contas são da crate `utsim-gemeo` da família; aqui só se monta a
//! planilha. Nada daqui fala com o equipamento.
//!
//! - **KPIs por janela** ([`janelas`]): uma linha por janela fechada, com os mesmos KPIs
//!   que o gêmeo comparou com o modelo na sessão (`objeto.vazao`, `objeto.wip`, ...);
//! - **leituras** ([`observacoes`]): uma linha por leitura, com o tag, o objeto e a medida;
//! - **real e simulado** ([`real_e_simulado`]): as janelas reais e as janelas das
//!   replicações do mesmo modelo, lidas como um sensor leria, em formato longo;
//! - **ao vivo** ([`do_painel`], [`acrescentar_janelas`]): as janelas que o painel local
//!   do gêmeo (`utsim gemeo --painel`) já fechou. Quem fala com a fábrica é o gêmeo, e
//!   ele só lê; o Estatística lê só o painel desta máquina (`127.0.0.1`).
//!
//! A análise [`comparar`] diz, por indicador, se o real difere do simulado nas médias e
//! nas distribuições, e com que precisão.

use std::path::{Path, PathBuf};
use std::time::Duration;

use utsim_gemeo::config::{Mapping, Measure, StateClass};
use utsim_gemeo::panel::Report;
use utsim_gemeo::record::{Recording, date_time};
use utsim_gemeo::shadow::WindowKpis;
use utsim_gemeo::{Error, model_hash, replay, simdist, validation};
use utsim_model::Model;

use crate::analise::{Grafico, Pedido, Resultado, Tabela, caixas, p_texto};
use crate::importar::de_linhas;
use crate::planilha::{Coluna, Origem, Planilha, Tipo as TipoColuna, fmt};
use crate::simulacao::{COL_REPLICACAO, ler, num};
use crate::texto::{fx, tx, vx};

/// Coluna com o número da janela (o mesmo dos alertas do gêmeo: a primeira é a 0).
pub const COL_JANELA: &str = "janela";
/// Colunas com o tempo do gêmeo em que a janela começa e termina.
pub const COL_INICIO: &str = "inicio";
pub const COL_FIM: &str = "fim";
/// Coluna que diz de onde vem cada linha da planilha real e simulado.
pub const COL_ORIGEM: &str = "origem";
/// Os dois valores de [`COL_ORIGEM`].
pub const REAL: &str = "real";
pub const SIMULADO: &str = "simulado";
/// O máximo de leituras numa planilha (o resto fica de fora, com aviso na origem).
pub const LIMITE_LEITURAS: usize = 100_000;
/// De quanto em quanto tempo o painel é lido no modo ao vivo.
pub const INTERVALO_AO_VIVO: Duration = Duration::from_secs(5);
/// O endereço padrão do painel do gêmeo (`utsim gemeo --painel 8080`).
pub const PAINEL_PADRAO: &str = "http://127.0.0.1:8080";

/// O que ler de uma gravação.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Leitura {
    /// Os KPIs de cada janela fechada.
    #[default]
    Janelas,
    /// As leituras, uma por linha.
    Leituras,
    /// As janelas reais e as simuladas do mesmo modelo.
    RealSimulado,
}

/// O pedido da janela "Abrir gravação do gêmeo".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Abrir {
    /// A pasta da sessão, a pasta das gravações (vale a sessão mais nova) ou um `.jsonl`.
    pub gravacao: String,
    pub leitura: Leitura,
    /// Só as leituras cujo tag ou objeto contém este texto (vazio: todas).
    pub filtro: String,
    /// O modelo `.ron` do gêmeo, para o lado simulado (vazio: o que a gravação aponta).
    pub modelo: String,
    /// Replicações do lado simulado (vazio: as da sombra do gêmeo).
    pub replicacoes: String,
    /// O que a janela já olhou da pasta escrita em `gravacao` ([`Abrir::olhar`]).
    pub visto: Option<Visto>,
}

/// O que há na pasta escrita na janela, olhado uma vez por texto: só o `sessao.json` é
/// lido, não as leituras.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Visto {
    /// O texto de `gravacao` quando a pasta foi olhada.
    pub texto: String,
    /// O caminho existe (pasta ou arquivo).
    pub existe: bool,
    /// O caminho é um arquivo (um `.jsonl` solto).
    pub arquivo: bool,
    /// O nome da sessão que seria aberta (a mais nova da pasta).
    pub sessao: Option<String>,
    /// O modelo que a gravação aponta, quando o arquivo está por perto.
    pub modelo: Option<PathBuf>,
}

impl Abrir {
    /// Olha a pasta escrita em `gravacao`, só quando o texto mudou desde a última vez.
    pub fn olhar(&mut self) -> &Visto {
        if self.visto.as_ref().is_none_or(|v| v.texto != self.gravacao) {
            let c = caminho(&self.gravacao);
            let vazio = c.as_os_str().is_empty();
            let sessao = (!vazio && c.is_dir())
                .then(|| utsim_gemeo::record::sessions(&c).ok()?.pop())
                .flatten();
            self.visto = Some(Visto {
                texto: self.gravacao.clone(),
                existe: !vazio && c.exists(),
                arquivo: !vazio && c.is_file(),
                modelo: sessao.as_deref().and_then(modelo_da_sessao),
                sessao: sessao.map(|s| {
                    s.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| s.display().to_string())
                }),
            });
        }
        self.visto.get_or_insert_with(Visto::default)
    }
}

fn caminho(texto: &str) -> PathBuf {
    PathBuf::from(texto.trim().trim_matches('"'))
}

/// O erro da família na língua de agora.
pub fn erro(e: &Error) -> String {
    match e {
        Error::Io(c, m) | Error::Header(c, m) => format!("{c}: {m}"),
        Error::NoRecording(c) => fx("gemeo-sem_gravacao", &[("caminho", vx(c))]),
        Error::Line {
            file,
            line,
            message,
        } => fx(
            "gemeo-linha_invalida",
            &[
                ("arquivo", vx(file)),
                ("linha", vx(line)),
                ("erro", vx(message)),
            ],
        ),
        Error::NoMapping => tx("gemeo-sem_mapeamento").into(),
        Error::Mapping(m) => fx("gemeo-mapeamento_invalido", &[("erro", vx(m))]),
        Error::UnknownObject(o) => fx("gemeo-objeto_inexistente", &[("objeto", vx(o))]),
        Error::WindowTooLong {
            window,
            origin,
            stop,
        } => fx(
            "gemeo-janela_nao_cabe",
            &[
                ("janela", vx(&fmt(*window))),
                ("inicio", vx(&fmt(*origin))),
                ("fim", vx(&fmt(*stop))),
            ],
        ),
        Error::ExternalDecisions => tx("gemeo-decisoes_externas").into(),
        Error::Simulation(m) => m.clone(),
        Error::Panel(m) => fx("gemeo-nao_e_painel", &[("erro", vx(m))]),
    }
}

/// O nome curto da sessão (a última pasta do caminho).
fn nome_sessao(g: &Recording) -> String {
    g.session
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| g.session.display().to_string())
}

/// O modelo que a sessão aponta, se o arquivo está por perto: o caminho como foi gravado,
/// ou o mesmo nome na pasta da sessão e nas duas acima dela. Só o `sessao.json` é lido.
fn modelo_da_sessao(sessao: &Path) -> Option<PathBuf> {
    let texto = std::fs::read_to_string(sessao.join(utsim_gemeo::record::HEADER)).ok()?;
    let cabecalho: utsim_gemeo::record::SessionHeader = serde_json::from_str(&texto).ok()?;
    let nome = PathBuf::from(&cabecalho.modelo);
    if nome.is_file() {
        return Some(nome);
    }
    let arquivo = nome.file_name()?;
    sessao
        .ancestors()
        .take(3)
        .flat_map(|d| [d.join(&nome), d.join(arquivo)])
        .find(|c| c.is_file())
}

/// O modelo que a gravação aponta (a sessão mais nova da pasta), se o arquivo está por perto.
pub fn modelo_da_gravacao(pasta: &Path) -> Option<PathBuf> {
    let sessao = utsim_gemeo::record::sessions(pasta).ok()?.pop()?;
    modelo_da_sessao(&sessao)
}

fn linha_da_janela(w: &WindowKpis, kpis: &[String]) -> Vec<String> {
    kpis.iter()
        .map(|k| w.values.get(k).map_or(String::new(), |v| num(*v)))
        .collect()
}

/// O que acrescentar à origem quando a sessão ainda estava sendo gravada.
fn cortada(g: &Recording) -> String {
    if g.truncated {
        format!("; {}", tx("gemeo-ultima_linha_cortada"))
    } else {
        String::new()
    }
}

/// Os KPIs por janela de uma gravação: uma linha por janela fechada.
pub fn janelas(pasta: &Path) -> Result<Planilha, String> {
    let g = Recording::open(pasta).map_err(|e| erro(&e))?;
    let mapa = g.mapping().map_err(|e| erro(&e))?;
    let real = replay(&g, &mapa);
    if real.windows.is_empty() {
        return Err(fx(
            "gemeo-nenhuma_janela",
            &[
                ("janela", vx(&fmt(mapa.shadow.window))),
                ("fim", vx(&fmt(real.end))),
            ],
        ));
    }
    let kpis = real.kpis();
    let mut cabecalho = vec![COL_JANELA.to_string(), COL_INICIO.into(), COL_FIM.into()];
    cabecalho.extend(kpis.iter().cloned());
    let linhas = real
        .windows
        .iter()
        .map(|w| {
            let mut l = vec![w.index.to_string(), num(w.start), num(w.end)];
            l.extend(linha_da_janela(w, &kpis));
            l
        })
        .collect();
    let mut p = de_linhas(
        &fx("gemeo-nome_janelas", &[("sessao", vx(&nome_sessao(&g)))]),
        Some(cabecalho),
        linhas,
    );
    p.origem = Origem::Real {
        detalhe: fx(
            "gemeo-detalhe_janelas",
            &[
                ("janelas", vx(&real.windows.len())),
                ("janela", vx(&fmt(mapa.shadow.window))),
                ("inicio", vx(&fmt(real.windows[0].start))),
                ("fim", vx(&fmt(real.end))),
                ("leituras", vx(&real.received)),
                ("fora", vx(&real.unmapped)),
            ],
        ) + cortada(&g).as_str(),
        gravacao: g.session.display().to_string(),
        modelo: g
            .header
            .as_ref()
            .map(|h| h.modelo.clone())
            .unwrap_or_default(),
        hash: g.hash.clone(),
    };
    Ok(p)
}

/// As leituras de uma gravação, uma por linha: o tempo do gêmeo, a hora, a conexão, o tag,
/// o objeto e a medida do mapeamento, o valor numérico, o texto quando não é número e a
/// classe do estado. `filtro` deixa só as leituras cujo tag ou objeto o contém.
pub fn observacoes(pasta: &Path, filtro: &str) -> Result<Planilha, String> {
    let g = Recording::open(pasta).map_err(|e| erro(&e))?;
    // Um `.jsonl` solto não tem mapeamento: as leituras saem sem objeto nem medida.
    let mapa: Option<Mapping> = match g.mapping() {
        Ok(m) => Some(m),
        Err(Error::NoMapping) => None,
        Err(e) => return Err(erro(&e)),
    };
    let filtro = filtro.trim().to_lowercase();
    let mut linhas = Vec::new();
    let mut total = 0usize;
    for o in g.observations() {
        let regra = mapa.as_ref().and_then(|m| {
            o.rule
                .filter(|r| *r < m.tags.len())
                .or_else(|| {
                    m.tags
                        .iter()
                        .position(|t| t.source == o.source && t.tag == o.tag)
                })
                .map(|r| &m.tags[r])
        });
        let objeto = regra.map(|r| r.object.as_str()).unwrap_or_default();
        if !filtro.is_empty()
            && !o.tag.to_lowercase().contains(&filtro)
            && !objeto.to_lowercase().contains(&filtro)
        {
            continue;
        }
        total += 1;
        if linhas.len() >= LIMITE_LEITURAS {
            continue;
        }
        let valor = o.value.as_f64();
        let chave = o.value.as_key();
        let estado = regra
            .filter(|r| r.measure == Measure::State)
            .and_then(|r| {
                r.states
                    .get(&chave)
                    .copied()
                    .or_else(|| StateClass::of_name(&chave))
            })
            .map(|c| c.label().to_string())
            .unwrap_or_default();
        linhas.push(vec![
            num(o.t),
            date_time(o.wall_ms),
            o.source.clone(),
            o.tag.clone(),
            objeto.to_string(),
            regra
                .map(|r| r.measure.label().to_string())
                .unwrap_or_default(),
            valor.map(num).unwrap_or_default(),
            if valor.is_none() {
                chave
            } else {
                String::new()
            },
            estado,
            format!("{:?}", o.quality),
        ]);
    }
    if linhas.is_empty() {
        return Err(if filtro.is_empty() {
            tx("gemeo-nenhuma_leitura").into()
        } else {
            fx("gemeo-nenhuma_leitura_com", &[("filtro", vx(&filtro))])
        });
    }
    let n = linhas.len();
    let cabecalho = [
        "t",
        "data_hora",
        "fonte",
        "tag",
        "objeto",
        "medida",
        "valor",
        "texto",
        "estado",
        "qualidade",
    ]
    .map(String::from)
    .to_vec();
    let mut p = de_linhas(
        &fx("gemeo-nome_leituras", &[("sessao", vx(&nome_sessao(&g)))]),
        Some(cabecalho),
        linhas,
    );
    // O tempo e o valor são números mesmo quando a coluna toda veio vazia; o resto é texto
    // (um tag "101" não vira número).
    for (nome, tipo) in [
        ("t", TipoColuna::Numero),
        ("valor", TipoColuna::Numero),
        ("fonte", TipoColuna::Texto),
        ("tag", TipoColuna::Texto),
        ("objeto", TipoColuna::Texto),
        ("texto", TipoColuna::Texto),
    ] {
        if let Some(i) = p.indice(nome) {
            p.colunas[i].tipo = tipo;
            p.colunas[i].tipo_fixo = true;
        }
    }
    let mut detalhe = fx("gemeo-detalhe_leituras", &[("leituras", vx(&n))]);
    if !filtro.is_empty() {
        detalhe += &format!("; {}", fx("gemeo-filtro", &[("filtro", vx(&filtro))]));
    }
    if total > n {
        detalhe += &format!(
            "; {}",
            fx(
                "gemeo-limite_de_leituras",
                &[("mostradas", vx(&n)), ("total", vx(&total))]
            )
        );
    }
    p.origem = Origem::Real {
        detalhe: detalhe + cortada(&g).as_str(),
        gravacao: g.session.display().to_string(),
        modelo: g
            .header
            .as_ref()
            .map(|h| h.modelo.clone())
            .unwrap_or_default(),
        hash: g.hash.clone(),
    };
    Ok(p)
}

/// As janelas reais de uma gravação e as janelas simuladas do mesmo modelo, em formato
/// longo: `origem` (real ou simulado), `replicacao` (vazia no real), `janela` e uma coluna
/// por KPI. O modelo roda `reps` replicações (ou as da sombra do gêmeo), lido como um
/// sensor leria e cortado nas mesmas janelas.
pub fn real_e_simulado(
    pasta: &Path,
    modelo: Option<&Path>,
    reps: Option<u32>,
) -> Result<Planilha, String> {
    let g = Recording::open(pasta).map_err(|e| erro(&e))?;
    let mut mapa = g.mapping().map_err(|e| erro(&e))?;
    let real = replay(&g, &mapa);
    if real.windows.is_empty() {
        return Err(fx(
            "gemeo-nenhuma_janela",
            &[
                ("janela", vx(&fmt(mapa.shadow.window))),
                ("fim", vx(&fmt(real.end))),
            ],
        ));
    }
    let arquivo = match modelo {
        Some(c) => c.to_path_buf(),
        None => modelo_da_gravacao(pasta).ok_or_else(|| {
            fx(
                "gemeo-modelo_nao_achado",
                &[(
                    "modelo",
                    vx(&g
                        .header
                        .as_ref()
                        .map(|h| h.modelo.clone())
                        .unwrap_or_default()),
                )],
            )
        })?,
    };
    let (texto, sha) = ler(&arquivo)?;
    let m = Model::parse_in(&texto, arquivo.parent())
        .map_err(|e| format!("{}: {e}", arquivo.display()))?;
    if let Some(r) = reps {
        mapa.shadow.replications = r.max(1);
    }
    let sim = simdist::simulate_windows(&m, &mapa).map_err(|e| erro(&e))?;
    let mut kpis = real.kpis();
    for w in sim.iter().flatten() {
        for k in w.keys() {
            if !kpis.contains(k) {
                kpis.push(k.clone());
            }
        }
    }
    kpis.sort();
    let mut cabecalho = vec![
        COL_ORIGEM.to_string(),
        COL_REPLICACAO.into(),
        COL_JANELA.into(),
    ];
    cabecalho.extend(kpis.iter().cloned());
    let mut linhas: Vec<Vec<String>> = Vec::new();
    for w in &real.windows {
        let mut l = vec![REAL.to_string(), String::new(), w.index.to_string()];
        l.extend(linha_da_janela(w, &kpis));
        linhas.push(l);
    }
    for (r, janelas) in sim.iter().enumerate() {
        for (j, valores) in janelas.iter().enumerate() {
            let mut l = vec![SIMULADO.to_string(), (r + 1).to_string(), j.to_string()];
            l.extend(
                kpis.iter()
                    .map(|k| valores.get(k).map_or(String::new(), |v| num(*v))),
            );
            linhas.push(l);
        }
    }
    let mut p = de_linhas(
        &fx(
            "gemeo-nome_real_simulado",
            &[("sessao", vx(&nome_sessao(&g)))],
        ),
        Some(cabecalho),
        linhas,
    );
    if let Some(i) = p.indice(COL_ORIGEM) {
        p.colunas[i].tipo = TipoColuna::Texto;
        p.colunas[i].tipo_fixo = true;
    }
    let mut detalhe = fx(
        "gemeo-detalhe_real_simulado",
        &[
            ("janelas", vx(&real.windows.len())),
            ("janela", vx(&fmt(mapa.shadow.window))),
            ("replicacoes", vx(&sim.len())),
            ("por_replicacao", vx(&sim.first().map_or(0, Vec::len))),
            ("semente", vx(&m.run.seed)),
            ("sha", vx(&sha.get(..12).unwrap_or(&sha))),
        ],
    );
    // O `hash_modelo` do cabeçalho é o do modelo no dia da gravação.
    let gravado = g.header.as_ref().map(|h| h.hash_modelo.as_str());
    if gravado.is_some_and(|h| !h.is_empty() && h != model_hash(&texto)) {
        detalhe += &format!("; {}", tx("gemeo-o_modelo_mudou"));
    }
    p.origem = Origem::Real {
        detalhe: detalhe + cortada(&g).as_str(),
        gravacao: g.session.display().to_string(),
        modelo: arquivo.display().to_string(),
        hash: g.hash.clone(),
    };
    Ok(p)
}

/// Abre a gravação conforme o pedido da janela.
pub fn abrir(a: &Abrir) -> Result<Planilha, String> {
    let pasta = caminho(&a.gravacao);
    match a.leitura {
        Leitura::Janelas => janelas(&pasta),
        Leitura::Leituras => observacoes(&pasta, &a.filtro),
        Leitura::RealSimulado => {
            let modelo = Some(caminho(&a.modelo)).filter(|c| !c.as_os_str().is_empty());
            let reps = a.replicacoes.trim().parse::<u32>().ok().filter(|r| *r > 0);
            real_e_simulado(&pasta, modelo.as_deref(), reps)
        }
    }
}

// --- ao vivo -----------------------------------------------------------------------------

/// O endereço do relatório do painel: `http://127.0.0.1:porta` ganha `/api/gemeo`.
pub fn endereco_do_painel(endereco: &str) -> String {
    let a = endereco.trim().trim_end_matches('/');
    if a.matches('/').count() <= 2 {
        format!("{a}/api/gemeo")
    } else {
        a.to_string()
    }
}

/// Lê o relatório do painel do gêmeo desta máquina (só `127.0.0.1`, só leitura).
pub fn ler_painel(endereco: &str) -> Result<Report, String> {
    let url = endereco_do_painel(endereco);
    let json = utsim_quality::gemeo::fetch_local(&url, Duration::from_secs(3))
        .map_err(|e| fx("gemeo-painel_nao_respondeu", &[("erro", vx(&e))]))?;
    Report::parse(&json).map_err(|e| erro(&e))
}

/// A planilha das janelas que o painel já fechou.
pub fn do_painel(r: &Report, endereco: &str) -> Result<Planilha, String> {
    if r.janelas.is_empty() {
        return Err(tx("gemeo-painel_sem_janelas").into());
    }
    let mut p = de_linhas(
        &fx("gemeo-nome_ao_vivo", &[("modelo", vx(&r.modelo))]),
        Some(vec![
            COL_JANELA.to_string(),
            COL_INICIO.into(),
            COL_FIM.into(),
        ]),
        Vec::new(),
    );
    for c in &mut p.colunas {
        c.tipo = TipoColuna::Numero;
    }
    p.origem = Origem::Real {
        detalhe: fx("gemeo-detalhe_ao_vivo", &[("janela", vx(&fmt(r.janela)))]),
        gravacao: endereco_do_painel(endereco),
        modelo: r.modelo.clone(),
        hash: String::new(),
    };
    acrescentar_janelas(&mut p, r);
    Ok(p)
}

/// O número da última janela que a planilha já tem.
fn ultima_janela(p: &Planilha) -> Option<usize> {
    let j = p.indice(COL_JANELA)?;
    p.numeros(j)
        .into_iter()
        .flatten()
        .map(|x| x.round() as usize)
        .max()
}

/// Acrescenta à planilha as janelas do relatório que ela ainda não tem, depois da última
/// linha preenchida, e uma coluna para cada KPI novo. Devolve quantas linhas entraram.
pub fn acrescentar_janelas(p: &mut Planilha, r: &Report) -> usize {
    let novas = r.windows_after(ultima_janela(p));
    if novas.is_empty() || p.indice(COL_JANELA).is_none() {
        return 0;
    }
    p.aparar();
    for w in novas {
        for k in w.values.keys() {
            if p.indice(k).is_none() {
                p.acrescentar(Coluna::nova(k, TipoColuna::Numero, Vec::new()));
            }
        }
    }
    p.igualar();
    for w in novas {
        let linha = p.linhas();
        p.adicionar_linhas(1);
        for (nome, texto) in [
            (COL_JANELA, w.index.to_string()),
            (COL_INICIO, num(w.start)),
            (COL_FIM, num(w.end)),
        ] {
            if let Some(c) = p.indice(nome) {
                p.definir(linha, c, &texto);
            }
        }
        for (k, v) in &w.values {
            if let Some(c) = p.indice(k) {
                p.definir(linha, c, &num(*v));
            }
        }
    }
    novas.len()
}

/// O endereço do painel de uma planilha lida ao vivo.
pub fn painel_de(p: &Planilha) -> Option<&str> {
    match &p.origem {
        Origem::Real { gravacao, .. } if gravacao.starts_with("http://") => Some(gravacao),
        _ => None,
    }
}

// --- análise: real contra simulado -------------------------------------------------------

/// As colunas de indicadores de uma planilha do gêmeo: as de números que não são a janela,
/// os tempos nem a replicação.
pub fn indicadores(p: &Planilha) -> Vec<String> {
    p.colunas
        .iter()
        .filter(|c| {
            c.tipo == TipoColuna::Numero
                && ![COL_JANELA, COL_INICIO, COL_FIM, COL_REPLICACAO].contains(&c.nome.as_str())
        })
        .map(|c| c.nome.clone())
        .collect()
}

/// Uma fração como percentual com uma casa (`0,125` vira `12,5%`), na marca da língua.
fn percentual(x: f64) -> String {
    if !x.is_finite() {
        return fmt(x);
    }
    let p = 100.0 * x;
    let casas = if p.abs() >= 100.0 || p == p.trunc() {
        0
    } else {
        1
    };
    format!("{}%", utsim_idiomas::marca_decimal(&format!("{p:.casas$}")))
}

fn sim_nao(b: bool) -> String {
    if b {
        tx("analise-simulacao-sim")
    } else {
        tx("analise-simulacao-nao")
    }
    .into()
}

/// Real contra simulado, por indicador: diferença das médias, distribuições e precisão.
///
/// Campos: os indicadores, a coluna da origem (`real` e `simulado`), a coluna da
/// replicação, a confiança e a meia largura relativa desejada (em %). As janelas entram
/// na ordem da coluna `janela`, quando ela existe (a autocorrelação depende da ordem).
pub(crate) fn comparar(pe: &Pedido, p: &Planilha) -> Result<Resultado, String> {
    let col = |k: usize| -> Result<usize, String> {
        p.indice(
            pe.coluna(k)
                .ok_or(tx("analise-simulacao-coluna_nao_escolhida"))?,
        )
        .ok_or_else(|| tx("analise-simulacao-a_coluna_nao_existe_mais").into())
    };
    let (origem, rep) = (col(1)?, col(2)?);
    let nivel = {
        let x = pe.numero(3);
        let l = if x > 1.0 { x / 100.0 } else { x };
        if !(l > 0.0 && l < 1.0) {
            return Err(tx("analise-simulacao-a_confianca_precisa_estar_entre").into());
        }
        l
    };
    let alvo = pe.numero(4) / 100.0;
    if alvo.is_nan() || alvo <= 0.0 {
        return Err(tx("gemeo-a_meia_largura_precisa_ser_positiva").into());
    }
    let reps = p.numeros(rep);
    let janela = p.indice(COL_JANELA).map(|j| p.numeros(j));
    // A ordem das linhas de cada lado: pela janela, quando há a coluna.
    let ordem = |linha: usize| -> (f64, usize) {
        (
            janela
                .as_ref()
                .and_then(|j| j[linha])
                .unwrap_or(linha as f64),
            linha,
        )
    };
    let mut reais: Vec<usize> = Vec::new();
    let mut simuladas: Vec<(i64, Vec<usize>)> = Vec::new();
    for (l, rep) in reps.iter().enumerate() {
        match p.celula(l, origem).trim().to_lowercase().as_str() {
            REAL => reais.push(l),
            SIMULADO => {
                let r = rep.map_or(0, |x| x.round() as i64);
                match simuladas.iter_mut().find(|(k, _)| *k == r) {
                    Some((_, v)) => v.push(l),
                    None => simuladas.push((r, vec![l])),
                }
            }
            _ => {}
        }
    }
    if reais.len() < 2 || simuladas.is_empty() {
        return Err(fx(
            "gemeo-faltam_os_dois_lados",
            &[
                ("coluna", vx(&p.colunas[origem].nome)),
                ("real", vx(&REAL)),
                ("simulado", vx(&SIMULADO)),
            ],
        ));
    }
    reais.sort_by(|a, b| {
        ordem(*a)
            .partial_cmp(&ordem(*b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    simuladas.sort_by_key(|(k, _)| *k);
    for (_, v) in &mut simuladas {
        v.sort_by(|a, b| {
            ordem(*a)
                .partial_cmp(&ordem(*b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    let nomes = pe.lista(0);
    let conf = percentual(nivel);
    let mut medias = Tabela {
        titulo: fx("gemeo-medias_ic_de", &[("conf", vx(&conf))]),
        cabecalho: [
            tx("gemeo-indicador"),
            tx("gemeo-janelas_reais"),
            tx("gemeo-n_efetivo"),
            tx("gemeo-media_real"),
            tx("gemeo-media_simulada"),
            tx("analise-simulacao-diferenca"),
            tx("analise-simulacao-ic_inferior"),
            tx("analise-simulacao-ic_superior"),
            "p",
            tx("analise-simulacao-difere"),
        ]
        .map(String::from)
        .to_vec(),
        linhas: Vec::new(),
    };
    let mut dist = Tabela {
        titulo: tx("gemeo-distribuicoes_ks").into(),
        cabecalho: [
            tx("gemeo-indicador"),
            "D",
            tx("gemeo-onde"),
            "p",
            tx("analise-simulacao-difere"),
        ]
        .map(String::from)
        .to_vec(),
        linhas: Vec::new(),
    };
    let mut prec = Tabela {
        titulo: tx("gemeo-precisao").into(),
        cabecalho: [
            tx("gemeo-indicador"),
            tx("gemeo-meia_largura_real"),
            tx("gemeo-meia_largura_simulada"),
            tx("gemeo-erro_do_modelo"),
            tx("analise-simulacao-ic_inferior"),
            tx("analise-simulacao-ic_superior"),
            tx("gemeo-autocorrelacao"),
            &fx("gemeo-janelas_para", &[("alvo", vx(&percentual(alvo)))]),
        ]
        .map(String::from)
        .to_vec(),
        linhas: Vec::new(),
    };

    let mut r = Resultado::default();
    let mut feitas: Vec<(String, validation::Comparison)> = Vec::new();
    let mut graficos: Vec<Grafico> = Vec::new();
    let mut sem_dados: Vec<String> = Vec::new();
    for nome in nomes {
        let c = p
            .indice(nome)
            .ok_or_else(|| fx("analise-a_coluna_nao_existe_mais", &[("nome", vx(&nome))]))?;
        let xs = p.numeros(c);
        let real: Vec<f64> = reais.iter().filter_map(|&l| xs[l]).collect();
        let sim: Vec<Vec<f64>> = simuladas
            .iter()
            .map(|(_, v)| v.iter().filter_map(|&l| xs[l]).collect())
            .collect();
        let Some(k) = validation::compare(&real, &sim, nivel) else {
            sem_dados.push(nome.clone());
            continue;
        };
        if graficos.len() < 8 {
            let todas: Vec<f64> = sim.iter().flatten().copied().collect();
            graficos.extend(caixas(
                nome,
                &[
                    (tx("gemeo-real").to_string(), real.clone()),
                    (tx("gemeo-simulado").to_string(), todas),
                ],
            ));
            graficos.push(Grafico::Linhas {
                titulo: fx("gemeo-real_por_janela", &[("nome", vx(&nome))]),
                barras: false,
                rotulos: reais
                    .iter()
                    .filter(|&&l| xs[l].is_some())
                    .map(|&l| fmt(ordem(l).0))
                    .collect(),
                series: vec![(tx("gemeo-real").to_string(), real.clone())],
                referencias: vec![(tx("gemeo-media_simulada").to_string(), k.simulated.mean)],
            });
        }
        feitas.push((nome.clone(), k));
    }
    if feitas.is_empty() {
        return Err(tx("gemeo-nenhum_indicador_com_dados").into());
    }
    // Vários indicadores de uma vez: a taxa de falsas descobertas fica em 1 − confiança.
    let q = 1.0 - nivel;
    let p_medias: Vec<f64> = feitas.iter().map(|(_, k)| k.p_value).collect();
    let p_dist: Vec<f64> = feitas.iter().map(|(_, k)| k.ks_p).collect();
    let difere_media = validation::benjamini_hochberg(&p_medias, q);
    let difere_dist = validation::benjamini_hochberg(&p_dist, q);
    let (mut nas_medias, mut nas_dist) = (Vec::new(), Vec::new());
    for (i, (nome, k)) in feitas.iter().enumerate() {
        medias.linhas.push(vec![
            nome.clone(),
            k.real.n.to_string(),
            fmt(k.real.n_eff),
            fmt(k.real.mean),
            fmt(k.simulated.mean),
            fmt(k.difference),
            fmt(k.ci.0),
            fmt(k.ci.1),
            p_texto(k.p_value),
            sim_nao(difere_media[i]),
        ]);
        dist.linhas.push(vec![
            nome.clone(),
            fmt(k.ks_d),
            fmt(k.ks_at),
            p_texto(k.ks_p),
            sim_nao(difere_dist[i]),
        ]);
        let pct = |x: Option<f64>| x.map_or("—".to_string(), percentual);
        prec.linhas.push(vec![
            nome.clone(),
            pct(k.real.relative_half_width()),
            pct(k.simulated.relative_half_width()),
            pct(k.relative_error),
            pct(k.relative_error_ci.map(|c| c.0)),
            pct(k.relative_error_ci.map(|c| c.1)),
            fmt(k.real.r1),
            k.windows_for(alvo)
                .map_or("—".to_string(), |n| n.to_string()),
        ]);
        if difere_media[i] {
            nas_medias.push(match k.relative_error {
                Some(e) => format!("{nome} ({})", percentual(e)),
                None => nome.clone(),
            });
        }
        if difere_dist[i] {
            nas_dist.push(nome.clone());
        }
        r.valores.push((
            fx("gemeo-diferenca_de", &[("nome", vx(&nome))]),
            k.difference,
        ));
        r.valores
            .push((fx("gemeo-p_de", &[("nome", vx(&nome))]), k.p_value));
        r.valores
            .push((fx("gemeo-p_ks_de", &[("nome", vx(&nome))]), k.ks_p));
    }
    let (n_real, n_reps) = (reais.len(), simuladas.len());
    r.conclusao = if nas_medias.is_empty() && nas_dist.is_empty() {
        fx(
            "gemeo-o_modelo_descreve",
            &[
                ("indicadores", vx(&feitas.len())),
                ("janelas", vx(&n_real)),
                ("replicacoes", vx(&n_reps)),
            ],
        )
    } else if nas_medias.is_empty() {
        fx(
            "gemeo-so_as_distribuicoes_diferem",
            &[("lista", vx(&nas_dist.join(", ")))],
        )
    } else {
        fx(
            "gemeo-o_real_difere_do_modelo",
            &[
                ("quantos", vx(&nas_medias.len())),
                ("indicadores", vx(&feitas.len())),
                ("lista", vx(&nas_medias.join(", "))),
            ],
        )
    };
    r.tabelas.extend([medias, dist, prec]);
    r.graficos = graficos;
    r.avisos.push(tx("gemeo-aviso_autocorrelacao").into());
    if feitas.len() > 1 {
        r.avisos.push(fx(
            "gemeo-aviso_varios_indicadores",
            &[("q", vx(&percentual(q)))],
        ));
    }
    if n_real < 10 {
        r.avisos.push(fx(
            "gemeo-aviso_poucas_janelas",
            &[("janelas", vx(&n_real))],
        ));
    }
    if !sem_dados.is_empty() {
        r.avisos.push(fx(
            "gemeo-aviso_sem_dados",
            &[("lista", vx(&sem_dados.join(", ")))],
        ));
    }
    Ok(r)
}
