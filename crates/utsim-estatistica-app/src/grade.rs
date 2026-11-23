//! O comportamento de planilha da grade, sem janela (testado sem egui): cursor, seleção,
//! escrever com crescimento automático, colar e copiar texto com tabulações (Excel),
//! apagar, renomear a coluna pelo cabeçalho, desfazer e refazer, e o tipo de cada coluna
//! deduzido dos valores enquanto o usuário não o fixa.
//!
//! A grade mostra sempre mais linhas e colunas que os dados (células "virtuais"): escrever
//! numa delas cria as linhas e colunas que faltam.

use crate::planilha::{Coluna, Planilha, Tipo, inferir};
use crate::texto::{fx, tx, vx};

/// Linhas e colunas vazias mostradas além dos dados.
pub const LINHAS_EXTRA: usize = 60;
pub const COLUNAS_EXTRA: usize = 8;
/// Mínimo mostrado numa planilha nova.
pub const LINHAS_MIN: usize = 100;
pub const COLUNAS_MIN: usize = 12;
/// Passos guardados para desfazer (menos em planilhas grandes: cada passo é uma cópia).
pub const MAX_DESFAZER: usize = 200;
/// Células copiadas no total pelos passos guardados, no máximo (fora o mínimo de passos).
const CELULAS_DESFAZER: usize = 4_000_000;
const MIN_DESFAZER: usize = 10;

/// Uma célula: linha e coluna, a partir de zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pos {
    pub lin: usize,
    pub col: usize,
}

impl Pos {
    pub fn new(lin: usize, col: usize) -> Pos {
        Pos { lin, col }
    }
}

/// Um retângulo de células, cantos inclusos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub lin0: usize,
    pub col0: usize,
    pub lin1: usize,
    pub col1: usize,
}

impl Area {
    pub fn de(a: Pos, b: Pos) -> Area {
        Area {
            lin0: a.lin.min(b.lin),
            col0: a.col.min(b.col),
            lin1: a.lin.max(b.lin),
            col1: a.col.max(b.col),
        }
    }

    pub fn contem(&self, p: Pos) -> bool {
        (self.lin0..=self.lin1).contains(&p.lin) && (self.col0..=self.col1).contains(&p.col)
    }

    pub fn celulas(&self) -> usize {
        (self.lin1 - self.lin0 + 1) * (self.col1 - self.col0 + 1)
    }
}

/// O estado de edição da grade (fica no app, junto da planilha aberta).
#[derive(Clone, Debug, Default)]
pub struct Grade {
    /// A célula ativa.
    pub cursor: Pos,
    /// A outra ponta da seleção (igual ao cursor sem seleção).
    pub ancora: Pos,
    /// Texto em edição na célula ativa (`None`: navegando).
    pub editando: Option<String>,
    /// Coluna com o nome em edição no cabeçalho, e o texto.
    pub cabecalho: Option<(usize, String)>,
    desfazer: Vec<Vec<Coluna>>,
    refazer: Vec<Vec<Coluna>>,
    /// Pedir à tela para rolar até o cursor.
    pub rolar: bool,
    /// "Colar" pedido pelo menu: o texto chega num quadro seguinte, talvez sem foco.
    pub colar_pendente: bool,
}

/// Lê texto com tabulações e quebras de linha (o que o Excel copia).
/// Uma célula entre aspas pode ter tabulação, quebra de linha e `""` (uma aspa).
/// Os nomes das colunas quando o texto colado no alto de colunas vazias traz um cabeçalho
/// (como o Excel copia): a primeira linha só tem textos, não repetidos, que não são números
/// nem nomes de outras colunas, e embaixo há algum número.
fn cabecalho_colado(p: &Planilha, blocos: &[Vec<String>], sel: Area) -> Option<Vec<String>> {
    if sel.lin0 != 0 || sel.celulas() != 1 || blocos.len() < 2 {
        return None;
    }
    let nomes: Vec<String> = blocos[0].iter().map(|n| n.trim().to_string()).collect();
    let largura = blocos.iter().map(Vec::len).max().unwrap_or(0);
    if nomes.len() != largura
        || nomes
            .iter()
            .any(|n| n.is_empty() || crate::planilha::numero(n).is_some())
    {
        return None;
    }
    let cols = sel.col0..sel.col0 + largura;
    let vazias = cols.clone().all(|c| {
        p.colunas
            .get(c)
            .is_none_or(|x| x.celulas.iter().all(|t| t.trim().is_empty()))
    });
    let tem_numero = blocos[1..]
        .iter()
        .flatten()
        .any(|t| crate::planilha::numero(t).is_some());
    let repetidos = nomes
        .iter()
        .enumerate()
        .any(|(i, n)| nomes[..i].contains(n));
    let de_outra = p
        .colunas
        .iter()
        .enumerate()
        .any(|(i, c)| !cols.contains(&i) && nomes.contains(&c.nome));
    (vazias && tem_numero && !repetidos && !de_outra).then_some(nomes)
}

pub fn ler_tsv(texto: &str) -> Vec<Vec<String>> {
    let t = texto.strip_suffix('\n').unwrap_or(texto);
    let t = t.strip_suffix('\r').unwrap_or(t);
    let mut linhas = Vec::new();
    let mut linha = Vec::new();
    let mut cel = String::new();
    let mut cs = t.chars().peekable();
    let mut inicio = true;
    while let Some(ch) = cs.next() {
        match ch {
            '"' if inicio => {
                // Célula entre aspas, até a aspa que fecha.
                while let Some(c) = cs.next() {
                    if c == '"' {
                        if cs.peek() == Some(&'"') {
                            cs.next();
                            cel.push('"');
                        } else {
                            break;
                        }
                    } else {
                        cel.push(c);
                    }
                }
                inicio = false;
            }
            '\t' => {
                linha.push(std::mem::take(&mut cel));
                inicio = true;
            }
            '\n' => {
                if cel.ends_with('\r') {
                    cel.pop();
                }
                linha.push(std::mem::take(&mut cel));
                linhas.push(std::mem::take(&mut linha));
                inicio = true;
            }
            c => {
                cel.push(c);
                inicio = false;
            }
        }
    }
    linha.push(cel);
    linhas.push(linha);
    linhas
}

/// Um nome de coluna automático para a posição `col` (C1, C2...), livre na planilha.
fn nome_auto(p: &Planilha, col: usize) -> String {
    p.nome_livre(&format!("C{}", col + 1))
}

impl Grade {
    pub fn nova() -> Grade {
        Grade::default()
    }

    /// Quantas linhas e colunas a grade mostra.
    pub fn tamanho(p: &Planilha) -> (usize, usize) {
        (
            (p.linhas() + LINHAS_EXTRA).max(LINHAS_MIN),
            (p.colunas.len() + COLUNAS_EXTRA).max(COLUNAS_MIN),
        )
    }

    pub fn selecao(&self) -> Area {
        Area::de(self.ancora, self.cursor)
    }

    /// Vai para uma célula; com `estender`, mantém a âncora (Shift).
    pub fn ir(&mut self, p: Pos, estender: bool) {
        self.cursor = p;
        if !estender {
            self.ancora = p;
        }
        self.rolar = true;
    }

    /// Anda `dl` linhas e `dc` colunas, sem sair da grade.
    pub fn andar(&mut self, p: &Planilha, dl: isize, dc: isize, estender: bool) {
        let (nl, nc) = Grade::tamanho(p);
        let lin = (self.cursor.lin as isize + dl).clamp(0, nl as isize - 1) as usize;
        let col = (self.cursor.col as isize + dc).clamp(0, nc as isize - 1) as usize;
        self.ir(Pos::new(lin, col), estender);
    }

    // --- desfazer ----------------------------------------------------------------------

    fn guardar(&mut self, p: &Planilha) {
        self.registrar(p.colunas.clone());
    }

    /// Guarda como passo de desfazer as colunas de antes de uma mudança já feita (um
    /// diálogo do menu Dados, que só sabe depois se deu certo).
    pub fn registrar(&mut self, antes: Vec<Coluna>) {
        let celulas = (antes.len() * antes.first().map_or(0, |c| c.celulas.len())).max(1);
        self.desfazer.push(antes);
        let max = (CELULAS_DESFAZER / celulas).clamp(MIN_DESFAZER, MAX_DESFAZER);
        if self.desfazer.len() > max {
            let sobra = self.desfazer.len() - max;
            self.desfazer.drain(..sobra);
        }
        self.refazer.clear();
    }

    pub fn pode_desfazer(&self) -> bool {
        !self.desfazer.is_empty()
    }

    pub fn pode_refazer(&self) -> bool {
        !self.refazer.is_empty()
    }

    pub fn desfazer(&mut self, p: &mut Planilha) -> bool {
        let Some(antes) = self.desfazer.pop() else {
            return false;
        };
        self.refazer.push(std::mem::replace(&mut p.colunas, antes));
        self.editando = None;
        true
    }

    pub fn refazer(&mut self, p: &mut Planilha) -> bool {
        let Some(depois) = self.refazer.pop() else {
            return false;
        };
        self.desfazer
            .push(std::mem::replace(&mut p.colunas, depois));
        self.editando = None;
        true
    }

    /// Guarda o estado de agora como um passo de desfazer, para mudanças feitas fora da
    /// grade (diálogos do menu Dados).
    pub fn antes_de_mudar(&mut self, p: &Planilha) {
        self.guardar(p);
    }

    // --- mudanças ----------------------------------------------------------------------

    /// Cria as colunas e linhas que faltam até `pos`.
    fn garantir(p: &mut Planilha, pos: Pos) {
        while p.colunas.len() <= pos.col {
            let nome = nome_auto(p, p.colunas.len());
            let n = p.linhas();
            p.colunas
                .push(Coluna::nova(&nome, Tipo::Numero, vec![String::new(); n]));
        }
        if pos.lin >= p.linhas() {
            for c in &mut p.colunas {
                c.celulas.resize(pos.lin + 1, String::new());
            }
        }
        p.igualar();
    }

    /// Deduz de novo o tipo das colunas que o usuário não fixou.
    fn deduzir(p: &mut Planilha, cols: impl IntoIterator<Item = usize>) {
        for c in cols {
            if let Some(col) = p.colunas.get_mut(c)
                && !col.tipo_fixo
            {
                col.tipo = inferir(&col.celulas);
            }
        }
    }

    /// Escreve numa célula (um passo de desfazer). Devolve se mudou algo.
    pub fn escrever(&mut self, p: &mut Planilha, pos: Pos, texto: &str) -> bool {
        let texto = &crate::planilha::entrada(texto);
        if p.celula(pos.lin, pos.col) == texto {
            return false;
        }
        if texto.is_empty() && (pos.col >= p.colunas.len() || pos.lin >= p.linhas()) {
            return false;
        }
        self.guardar(p);
        Grade::garantir(p, pos);
        p.definir(pos.lin, pos.col, texto);
        Grade::deduzir(p, [pos.col]);
        true
    }

    /// Começa a editar a célula ativa: com `texto`, substitui o conteúdo (digitar por cima);
    /// sem, continua do conteúdo atual (F2, duplo clique).
    pub fn comecar_edicao(&mut self, p: &Planilha, texto: Option<String>) {
        self.ancora = self.cursor;
        self.editando =
            Some(texto.unwrap_or_else(|| p.celula(self.cursor.lin, self.cursor.col).to_string()));
    }

    /// Termina a edição gravando o texto e anda (`dl`, `dc`), como Enter e Tab.
    pub fn confirmar(&mut self, p: &mut Planilha, dl: isize, dc: isize) -> bool {
        let Some(t) = self.editando.take() else {
            return false;
        };
        let mudou = self.escrever(p, self.cursor, &t);
        self.andar(p, dl, dc, false);
        mudou
    }

    pub fn cancelar(&mut self) {
        self.editando = None;
    }

    /// Apaga as células da seleção (Delete). Um passo de desfazer.
    pub fn apagar(&mut self, p: &mut Planilha) -> bool {
        let a = self.selecao();
        let tem = (a.lin0..=a.lin1).any(|l| (a.col0..=a.col1).any(|c| !p.celula(l, c).is_empty()));
        if !tem {
            return false;
        }
        self.guardar(p);
        for c in a.col0..=a.col1.min(p.colunas.len().saturating_sub(1)) {
            for l in a.lin0..=a.lin1.min(p.linhas().saturating_sub(1)) {
                p.colunas[c].celulas[l].clear();
            }
        }
        Grade::deduzir(p, a.col0..=a.col1);
        true
    }

    /// O texto da seleção com tabulações e quebras de linha (para colar no Excel).
    pub fn copiar(&self, p: &Planilha) -> String {
        let a = self.selecao();
        let mut t = String::new();
        for l in a.lin0..=a.lin1 {
            let linha: Vec<&str> = (a.col0..=a.col1).map(|c| p.celula(l, c)).collect();
            t.push_str(&linha.join("\t"));
            t.push('\n');
        }
        t
    }

    /// Cola texto com tabulações a partir do canto da seleção (um passo de desfazer).
    /// Um valor só, com uma área selecionada, preenche a área toda. Devolve a área colada.
    pub fn colar(&mut self, p: &mut Planilha, texto: &str) -> Option<Area> {
        if texto.is_empty() {
            return None;
        }
        let mut blocos = ler_tsv(texto);
        let sel = self.selecao();
        if blocos.len() == 1 && blocos[0].len() == 1 && sel.celulas() > 1 {
            let v = blocos[0][0].clone();
            blocos = vec![vec![v; sel.col1 - sel.col0 + 1]; sel.lin1 - sel.lin0 + 1];
        }
        let largura = blocos.iter().map(Vec::len).max().unwrap_or(0);
        let nomes = cabecalho_colado(p, &blocos, sel);
        if nomes.is_some() {
            blocos.remove(0);
        }
        let altura = blocos.len();
        if altura == 0 || largura == 0 {
            return None;
        }
        let area = Area {
            lin0: sel.lin0,
            col0: sel.col0,
            lin1: sel.lin0 + altura - 1,
            col1: sel.col0 + largura - 1,
        };
        self.guardar(p);
        Grade::garantir(p, Pos::new(area.lin1, area.col1));
        for (i, linha) in blocos.iter().enumerate() {
            for (j, v) in linha.iter().enumerate() {
                p.colunas[area.col0 + j].celulas[area.lin0 + i] = crate::planilha::entrada(v);
            }
        }
        for (j, n) in nomes.unwrap_or_default().iter().enumerate() {
            p.colunas[area.col0 + j].nome = n.clone();
        }
        Grade::deduzir(p, area.col0..=area.col1);
        self.ancora = Pos::new(area.lin0, area.col0);
        self.cursor = Pos::new(area.lin1, area.col1);
        self.editando = None;
        Some(area)
    }

    /// Recorta: copia e apaga.
    pub fn recortar(&mut self, p: &mut Planilha) -> String {
        let t = self.copiar(p);
        self.apagar(p);
        t
    }

    /// Renomeia a coluna pelo cabeçalho (cria a coluna se ela for virtual).
    pub fn renomear(&mut self, p: &mut Planilha, col: usize, nome: &str) -> Result<(), String> {
        let nome = nome.trim();
        if col < p.colunas.len() && p.colunas[col].nome == nome {
            return Ok(());
        }
        // Uma coluna virtual com o nome de sempre: nada a criar.
        if col >= p.colunas.len() && nome == format!("C{}", col + 1) {
            return Ok(());
        }
        if nome.is_empty() {
            return Err(tx("grade-o_nome_da_coluna_nao").into());
        }
        // Cria as colunas que faltam numa cópia: os nomes automáticos delas também contam.
        let mut nova = p.clone();
        Grade::garantir(&mut nova, Pos::new(0, col));
        if nova.indice(nome).is_some_and(|i| i != col) {
            return Err(fx("grade-ja_existe_uma_coluna", &[("nome", vx(&nome))]));
        }
        nova.renomear(col, nome)?;
        self.guardar(p);
        *p = nova;
        Ok(())
    }

    /// Fixa o tipo de uma coluna (escolha do usuário; ela deixa de ser deduzida).
    pub fn fixar_tipo(&mut self, p: &mut Planilha, col: usize, tipo: Tipo) {
        if col >= p.colunas.len() {
            return;
        }
        self.guardar(p);
        p.colunas[col].tipo = tipo;
        p.colunas[col].tipo_fixo = true;
    }

    /// Volta a deduzir o tipo da coluna pelos valores.
    pub fn tipo_automatico(&mut self, p: &mut Planilha, col: usize) {
        if col >= p.colunas.len() {
            return;
        }
        self.guardar(p);
        p.colunas[col].tipo_fixo = false;
        Grade::deduzir(p, [col]);
    }

    /// Insere uma coluna vazia antes de `col` (numa coluna virtual, cria até ela).
    pub fn inserir_coluna(&mut self, p: &mut Planilha, col: usize) -> bool {
        self.guardar(p);
        if col >= p.colunas.len() {
            Grade::garantir(p, Pos::new(0, col));
            return true;
        }
        let nome = p.nome_livre(&format!("C{}", p.colunas.len() + 1));
        let n = p.linhas();
        p.colunas.insert(
            col,
            Coluna::nova(&nome, Tipo::Numero, vec![String::new(); n]),
        );
        true
    }

    /// Remove as colunas da seleção que existem.
    pub fn remover_colunas(&mut self, p: &mut Planilha) -> bool {
        let a = self.selecao();
        if a.col0 >= p.colunas.len() {
            return false;
        }
        self.guardar(p);
        for c in (a.col0..=a.col1.min(p.colunas.len() - 1)).rev() {
            p.colunas.remove(c);
        }
        self.ir(Pos::new(self.cursor.lin, a.col0), false);
        true
    }

    /// Insere uma linha vazia antes de `lin`.
    /// Abaixo dos dados não há o que empurrar: não muda nada.
    pub fn inserir_linha(&mut self, p: &mut Planilha, lin: usize) -> bool {
        if lin >= p.linhas() {
            return false;
        }
        self.guardar(p);
        for c in &mut p.colunas {
            c.celulas.insert(lin, String::new());
        }
        true
    }

    /// Remove as linhas da seleção que existem.
    pub fn remover_linhas(&mut self, p: &mut Planilha) -> bool {
        let a = self.selecao();
        if a.lin0 >= p.linhas() {
            return false;
        }
        self.guardar(p);
        let fim = a.lin1.min(p.linhas() - 1);
        for c in &mut p.colunas {
            c.celulas.drain(a.lin0..=fim);
        }
        self.ir(Pos::new(a.lin0, self.cursor.col), false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vazia() -> Planilha {
        Planilha::nova("t", 0)
    }

    #[test]
    fn escrever_alem_do_fim_cria_linhas_e_colunas() {
        let mut p = vazia();
        let mut g = Grade::nova();
        assert!(g.escrever(&mut p, Pos::new(4, 5), "7,5"));
        assert_eq!(p.colunas.len(), 6);
        assert_eq!(p.linhas(), 5);
        assert_eq!(p.colunas[5].nome, "C6");
        assert_eq!(p.celula(4, 5), "7,5");
        assert_eq!(p.colunas[5].tipo, Tipo::Numero);
        // Apagar uma célula virtual não cria nada.
        assert!(!g.escrever(&mut p, Pos::new(50, 50), ""));
        assert_eq!(p.colunas.len(), 6);
    }

    #[test]
    fn tipo_deduzido_ate_o_usuario_fixar() {
        let mut p = vazia();
        let mut g = Grade::nova();
        g.escrever(&mut p, Pos::new(0, 0), "1");
        assert_eq!(p.colunas[0].tipo, Tipo::Numero);
        g.escrever(&mut p, Pos::new(1, 0), "abc");
        assert_eq!(p.colunas[0].tipo, Tipo::Texto);
        g.escrever(&mut p, Pos::new(1, 0), "2");
        assert_eq!(p.colunas[0].tipo, Tipo::Numero);
        g.fixar_tipo(&mut p, 0, Tipo::Texto);
        g.escrever(&mut p, Pos::new(2, 0), "3");
        assert_eq!(p.colunas[0].tipo, Tipo::Texto);
        g.tipo_automatico(&mut p, 0);
        assert_eq!(p.colunas[0].tipo, Tipo::Numero);
    }

    #[test]
    fn enter_e_tab_andam_e_gravam() {
        let mut p = vazia();
        let mut g = Grade::nova();
        g.comecar_edicao(&p, Some("10".into()));
        g.confirmar(&mut p, 1, 0);
        assert_eq!(g.cursor, Pos::new(1, 0));
        g.comecar_edicao(&p, Some("20".into()));
        g.confirmar(&mut p, 0, 1);
        assert_eq!(g.cursor, Pos::new(1, 1));
        assert_eq!(p.valores(0), vec![10.0, 20.0]);
        g.comecar_edicao(&p, None);
        g.cancelar();
        assert!(g.editando.is_none());
        // Não sai da grade pela esquerda nem por cima.
        g.ir(Pos::new(0, 0), false);
        g.andar(&p, -1, -1, false);
        assert_eq!(g.cursor, Pos::new(0, 0));
    }

    #[test]
    fn milhar_digitado_ou_colado_em_portugues() {
        utsim_idiomas::definir_nesta_thread(Some(utsim_idiomas::Idioma::PtBr));
        let mut p = vazia();
        let mut g = Grade::nova();
        g.escrever(&mut p, Pos::new(0, 0), "1.234");
        g.ir(Pos::new(1, 0), false);
        g.colar(
            &mut p,
            "2.500,5
0.75
",
        );
        let v: Vec<Option<f64>> = (0..3)
            .map(|l| crate::planilha::numero(p.celula(l, 0)))
            .collect();
        assert_eq!(v, [Some(1234.0), Some(2500.5), Some(0.75)]);
        assert_eq!(p.colunas[0].tipo, Tipo::Numero);
        utsim_idiomas::definir_nesta_thread(None);
    }

    #[test]
    fn colar_do_excel_copiar_e_recortar() {
        let mut p = vazia();
        let mut g = Grade::nova();
        // Coluna A já ocupada: o cabeçalho não é lido como nomes.
        g.escrever(&mut p, Pos::new(5, 0), "x");
        g.ir(Pos::new(0, 0), false);
        let a = g
            .colar(&mut p, "nome\tvalor\r\nA\t1,5\r\nB\t2\r\n")
            .unwrap();
        assert_eq!(
            a,
            Area {
                lin0: 0,
                col0: 0,
                lin1: 2,
                col1: 1
            }
        );
        assert_eq!(p.celula(2, 0), "B");
        assert_eq!(p.colunas[0].tipo, Tipo::Texto);
        // Colado no meio dos dados, o cabeçalho vira texto na coluna B, que é de texto até
        // virar o nome.
        g.renomear(&mut p, 1, "valor").unwrap();
        g.ir(Pos::new(0, 1), false);
        g.apagar(&mut p);
        assert_eq!(p.colunas[1].tipo, Tipo::Numero);
        g.ir(Pos::new(1, 0), false);
        g.ir(Pos::new(2, 1), true);
        assert_eq!(g.copiar(&p), "A\t1,5\nB\t2\n");
        // Um valor só preenche a área selecionada.
        g.colar(&mut p, "9\n");
        assert_eq!(p.valores(1), vec![9.0, 9.0]);
        assert_eq!(p.celula(1, 0), "9");
        let t = g.recortar(&mut p);
        assert_eq!(t, "9\t9\n9\t9\n");
        assert_eq!(p.celula(2, 1), "");
    }

    #[test]
    fn desfazer_e_refazer() {
        let mut p = vazia();
        let mut g = Grade::nova();
        g.escrever(&mut p, Pos::new(0, 0), "1");
        g.escrever(&mut p, Pos::new(0, 0), "2");
        g.renomear(&mut p, 0, "x").unwrap();
        assert!(g.desfazer(&mut p));
        assert_eq!(p.colunas[0].nome, "C1");
        assert!(g.desfazer(&mut p));
        assert_eq!(p.celula(0, 0), "1");
        assert!(g.refazer(&mut p));
        assert_eq!(p.celula(0, 0), "2");
        g.escrever(&mut p, Pos::new(1, 0), "3");
        assert!(
            !g.pode_refazer(),
            "mudar depois de desfazer apaga o refazer"
        );
        while g.desfazer(&mut p) {}
        assert_eq!(p.celula(0, 0), "");
        assert!(g.renomear(&mut p, 1, "C1").is_err());
    }

    #[test]
    fn inserir_e_remover_linhas_e_colunas() {
        let mut p = vazia();
        let mut g = Grade::nova();
        g.colar(&mut p, "1\t2\n3\t4\n");
        g.inserir_linha(&mut p, 1);
        assert_eq!(p.celula(2, 0), "3");
        g.ir(Pos::new(1, 0), false);
        g.remover_linhas(&mut p);
        assert_eq!(p.celula(1, 0), "3");
        g.inserir_coluna(&mut p, 0);
        assert_eq!(p.celula(0, 1), "1");
        g.ir(Pos::new(0, 0), false);
        g.remover_colunas(&mut p);
        assert_eq!(p.celula(0, 0), "1");
        assert!(g.desfazer(&mut p));
        assert_eq!(p.celula(0, 1), "1");
    }

    #[test]
    fn tsv_com_aspas_e_vazio() {
        assert_eq!(ler_tsv(""), vec![vec![String::new()]]);
        assert_eq!(ler_tsv("\"a\"\tb"), vec![vec!["a".to_string(), "b".into()]]);
        assert_eq!(ler_tsv("1\n\n2\n").len(), 3);
        // O Excel põe entre aspas a célula com aspa, tabulação ou quebra de linha.
        assert_eq!(
            ler_tsv("\"a \"\"b\"\"\"\t\"x\ny\"\r\n3\t4\r\n"),
            vec![
                vec!["a \"b\"".to_string(), "x\ny".into()],
                vec!["3".to_string(), "4".into()]
            ]
        );
        assert_eq!(
            ler_tsv("5\t\t6"),
            vec![vec!["5".to_string(), String::new(), "6".into()]]
        );
    }

    #[test]
    fn cabecalho_virtual_sem_mudanca_nao_cria_colunas() {
        let mut p = Planilha::nova("t", 2);
        let mut g = Grade::nova();
        g.renomear(&mut p, 8, "C9").unwrap();
        assert_eq!(p.colunas.len(), 3);
        assert!(!g.pode_desfazer());
        // Um nome que as colunas criadas no caminho vão usar: erro, e nada muda.
        assert!(g.renomear(&mut p, 5, "C5").is_err());
        assert_eq!(p.colunas.len(), 3);
        assert!(!g.pode_desfazer());
        g.renomear(&mut p, 5, "peso").unwrap();
        assert_eq!(p.colunas.len(), 6);
        assert_eq!(p.colunas[5].nome, "peso");
        assert!(g.desfazer(&mut p));
        assert_eq!(p.colunas.len(), 3);
    }

    #[test]
    fn cabecalho_do_excel_vira_nome_das_colunas() {
        let mut p = vazia();
        let mut g = Grade::nova();
        let a = g
            .colar(&mut p, "Máquina\tDiâmetro (mm)\r\nA\t10,02\r\nB\t9,98\r\n")
            .unwrap();
        assert_eq!((a.lin0, a.lin1, a.col1), (0, 1, 1));
        assert_eq!(p.colunas[0].nome, "Máquina");
        assert_eq!(p.colunas[1].nome, "Diâmetro (mm)");
        assert_eq!(p.valores(1), vec![10.02, 9.98]);
        assert_eq!(p.colunas[1].tipo, Tipo::Numero);
        // Desfazer volta tudo de uma vez.
        assert!(g.desfazer(&mut p));
        assert!(p.colunas.iter().all(|c| c.nome != "Máquina"));
        // Só textos, sem número embaixo: fica tudo como dado.
        let mut q = vazia();
        let mut g = Grade::nova();
        g.colar(&mut q, "a\tb\nc\td\n").unwrap();
        assert_eq!(q.celula(0, 0), "a");
        assert_eq!(q.colunas[0].nome, "C1");
    }

    #[test]
    fn colar_vazio_e_inserir_em_planilha_vazia() {
        let mut p = vazia();
        let mut g = Grade::nova();
        g.ir(Pos::new(10, 4), false);
        assert!(g.colar(&mut p, "").is_none());
        assert!(p.colunas.len() == 3 && p.linhas() == 0);
        let mut q = Planilha {
            colunas: Vec::new(),
            ..vazia()
        };
        assert!(g.inserir_coluna(&mut q, 0));
        assert_eq!(q.colunas.len(), 1);
        // Abaixo dos dados não há linha a empurrar.
        let n = q.linhas();
        assert!(!g.inserir_linha(&mut q, n));
    }

    #[test]
    fn registrar_desfaz_mudanca_de_dialogo() {
        let mut p = vazia();
        let mut g = Grade::nova();
        g.escrever(&mut p, Pos::new(0, 0), "1");
        let antes = p.colunas.clone();
        p.inserir_coluna("y", Tipo::Numero);
        g.registrar(antes);
        assert!(g.desfazer(&mut p));
        assert_eq!(p.colunas.len(), 3);
        assert_eq!(p.celula(0, 0), "1");
    }
}
