# Plano: UTSim Estatística

Plano do app de análise estatística geral da família UTSim, pedido pelo dono em 2026-11-09. O conjunto de recursos segue o de um pacote estatístico comercial conhecido, chamado aqui só de "pacote de referência". O app é uma ferramenta de apoio, mas se integra como os outros: o modelo da simulação é o centro, os apps leem e gravam o mesmo dado do nó, e toda ferramenta funciona também sem simulação, com dado digitado ou importado.

Documentos relacionados, que este plano não repete:

- `docs/plano_integracao_familia.md`, regras I1 a I7 da família (pedido e resposta entre apps, dado do nó em mão dupla, trava de um escritor);
- `docs/plano_qualidade_e_seguranca.md`, o UTSim Qualidade, dono das telas de carta, capacidade, MSA, Pareto, FMEA, 8D e amostragem;
- `docs/plano_lean_seis_sigma.md`, o UTSim Seis Sigma e as receitas de análise (`utsim-lss-core/analises.rs`);
- `docs/plano_analises_e_dinamica.md`, a análise das saídas da simulação (`utsim-stats`).

---

## 0. Ponto de partida

### 0.1 O que já existe

Levantamento feito no código em 2026-11-09.

| Peça | Onde | O que tem |
|---|---|---|
| Estatística geral | `crates/utsim-stats` | descritiva com intervalos (`descriptive`), dados do histograma, boxplot, gráfico de probabilidade normal e sequência; testes t (uma amostra, Welch, combinado, pareado), uma e duas proporções, Fisher, qui-quadrado de independência e de aderência (`hypothesis`); Levene e Bartlett (`variances`); Mann-Whitney e Wilcoxon (`nonparametric`); Kruskal-Wallis, Mood, Friedman (`ranks`); ANOVA de um fator com Tukey e de dois fatores (`hypothesis`, `anova2`); regressão linear com VIF (`regression`); poder e tamanho de amostra (`power`); Pearson, Spearman e matriz (`correlation`); DOE 2^k completo e fracionado com confusão, pontos centrais e Lenth (`doe`); aquecimento, precisão, médias de lotes, lei de Little; comparação de cenários com números aleatórios comuns (`compare`) |
| Qualidade estatística | `crates/utsim-quality` | cartas I-MR, X̄-R, X̄-S, p, np, c, u, regras de Western Electric e Nelson, EWMA, CUSUM, ARL, capacidade com intervalos e Box-Cox, normalidade (Anderson-Darling), MSA por ANOVA e por médias e amplitudes, concordância de atributos com kappa, leitura de tabelas de texto (`data`) |
| Ajuste de distribuições | `crates/utsim-fit` | famílias contínuas e discretas (inclui Weibull e logística sem censura), aderência, ranking, diagnósticos; `report.rs::ron_line` dá a `Dist` em RON; `compare` compara simulado com real |
| Qualidade da unidade | `crates/utsim-qualidade-core` | amostragem de aceitação (simples e dupla, curva CO, AOQL), DPMO, qualidade simulada por nó (`simulado.rs`) |
| Receitas de análise | `crates/utsim-lss-core/src/analises.rs` | `Recipe` com 26 tipos (descritiva, normalidade, capacidade, carta, testes t, ANOVA, qui-quadrado, proporções, não paramétricos, Gage R&R, MSA tipo 1, viés, linearidade, atributos, fatorial, variâncias, Kruskal-Wallis, Mood, Friedman, ANOVA de dois fatores, regressão, tamanho de amostra); `run(receita, tabela) -> Outcome` puro, sem diário |
| Experimentos no modelo | `crates/utsim-model/src/experiment.rs` | cenários com `patches` e sementes, rodados pela biblioteca |
| Otimização | `crates/utsim-opt` | busca sobre parâmetros do modelo |
| Edição do modelo | `crates/utsim-edit` | comandos `Set*` com desfazer; `SetFieldSource { field, source: Dist(..) }` grava uma distribuição num campo; `utsim_pasta::trava` garante um escritor por modelo |
| Relatórios | `crates/utsim-ferramentas/src/relatorios` | documento com capa, sumário, tabelas, gráficos (barras, linhas, Pareto, histograma, dispersão), destaques e indicadores; saída HTML e PDF |
| Pasta de unidade | `crates/utsim-posto`, `crates/utsim-posto-ui` | registro de operações compartilhado pelo Drive, `relatorios/`, sessão e tela inicial em egui |
| Planilhas | `utsim_quality::data` (CSV), `rust_xlsxwriter` =0.102.0 (gravação de xlsx) | não havia leitor de xlsx |

### 0.2 Lacunas

- Não há planilha editável com colunas tipadas nem as operações de dados (empilhar, desempilhar, codificar, subconjunto, calculadora).
- Não há leitor de xlsx.
- DOE: feito na E3 (es-0.4.3): planos, superfície, desejabilidade, unidades do processo, a rodada no simulador, o melhor ponto gravado no modelo e o pedido `planejar_experimento`.
- Regressão linear múltipla e logística binária (es-0.8.0): faltam GLM com fatores aleatórios e aninhados e stepwise.
- Intervalos de tolerância (es-0.6.0) e transformação de Johnson (es-0.7.0) feitos.
- Confiabilidade: Weibull existe sem censura; faltam censura, Kaplan-Meier, B10 e gráficos de probabilidade com censura.
- Faltam assistente guiado com boletim, séries temporais, bootstrap e equivalência (TOST).
- `utsim-troca` existe (pedido, resposta, hashes, argumentos). O Estatística já abre a ferramenta no Qualidade pelos argumentos diretos; o Qualidade já lê `--utsim-pedido` e grava a resposta, e o Estatística atende `planejar_experimento`; falta atender `analisar` e `ajustar_distribuicao`.

---

## 1. Cobertura por área

Situação: **sim** (pronto numa crate), **parcial**, **não**. Prioridade: P1 entra no MVP (E1), P2 nas etapas E2 a E5, P3 depois.

| Área | Recurso | Situação | Crate | Prioridade | Etapa |
|---|---|---|---|---|---|
| Dados | Planilha com colunas tipadas, edição de célula | não (feito na E1) | `utsim-estatistica-app` | P1 | E1 |
| Dados | Empilhar, desempilhar, codificar, subconjunto, ordenar, calculadora | não (feito na E1) | `utsim-estatistica-app` | P1 | E1 |
| Dados | Importar CSV | sim | `utsim-quality::data` | P1 | E1 |
| Dados | Importar xlsx | não (feito na E1) | `utsim-estatistica-app` (`zip` fixado, XML lido à mão) | P1 | E1 |
| Dados | Exportar xlsx | sim | `rust_xlsxwriter` | P2 | E2 |
| Dados | Saídas de replicação e de experimento da simulação | parcial | `utsim-model`, `utsim-qualidade-core::simulado` | P2 | E2 |
| Básica | Descritiva com intervalos | sim | `utsim-stats::descriptive` | P1 | E1 |
| Básica | Normalidade (Anderson-Darling) | sim | `utsim-quality::normality` | P1 | E1 |
| Básica | t de uma e duas amostras, pareado | sim | `utsim-stats::hypothesis` | P1 | E1 |
| Básica | Uma e duas proporções, Fisher | sim | `utsim-stats::hypothesis` | P1 | E1 |
| Básica | Igualdade de variâncias (Levene, Bartlett) | sim | `utsim-stats::variances` | P1 | E1 |
| Básica | Correlação (Pearson, Spearman, matriz) | sim | `utsim-stats::correlation` | P1 | E1 |
| Básica | Equivalência (TOST) | não | `utsim-stats` | P2 | E2 |
| Básica | Intervalos de tolerância | sim (es-0.6.0) | `utsim-stats` | P2 | E4 |
| ANOVA | Um fator com Tukey | sim | `utsim-stats::hypothesis` | P1 | E1 |
| ANOVA | Dois fatores | sim | `utsim-stats::anova2` | P1 | E1 |
| ANOVA | GLM com fatores aleatórios e aninhados | não | `utsim-stats` | P2 | E4 |
| Não paramétrica | Mann-Whitney, Wilcoxon, Kruskal-Wallis, Mood, Friedman | sim | `utsim-stats` | P1 | E1 |
| Tabelas | Qui-quadrado de independência e de aderência | sim | `utsim-stats::hypothesis` | P1 | E1 |
| Regressão | Linear múltipla com VIF e resíduos | sim | `utsim-stats::regression` | P1 | E1 |
| Regressão | Logística binária | sim (es-0.8.0) | `utsim-stats` | P2 | E4 |
| Regressão | Stepwise | não | `utsim-stats` | P2 | E4 |
| Poder | Poder e tamanho de amostra (média, duas médias, duas proporções) | sim | `utsim-stats::power` | P1 | E1 |
| Gráficos | Histograma, boxplot, probabilidade normal, dispersão | sim (dados) | `utsim-stats::descriptive` | P1 | E1 |
| Gráficos | Matriz de dispersão, intervalo, sequência, efeitos principais e interação | parcial | `utsim-stats` | P2 | E2 a E3 |
| DOE | 2^k completo e fracionado, Lenth | sim | `utsim-stats::doe` | P2 | E3 |
| DOE | Plackett-Burman, composto central, Box-Behnken, desejabilidade | sim (menu DOE, es-0.3.0) | `utsim-doe` | P2 | E3 |
| DOE | Rodar o plano no simulador | sim (DOE > Rodar o plano no modelo, es-0.4.2) | `utsim-model::experiment` | P2 | E3 |
| Qualidade | Cartas, capacidade, MSA | sim | `utsim-quality` | P1 (atalho) | E1 abre no Qualidade |
| Qualidade | Amostragem de aceitação, DPMO | sim | `utsim-qualidade-core` | P2 (atalho) | E2 abre no Qualidade |
| Qualidade | Transformação de Johnson | sim (es-0.7.0) | `utsim-quality` | P2 | E4 |
| Distribuições | Ajuste e aderência, `Dist` em RON | sim | `utsim-fit` | P2 | E2 |
| Confiabilidade | Weibull e outras com censura, Kaplan-Meier, B10 | parcial (Weibull sem censura) | `utsim-fit::confiabilidade` (módulo novo) | P2 | E5 |
| Assistente | Escolha guiada da análise e boletim | não | `utsim-estatistica-app` | P2 | E6 |
| Séries temporais | Tendência, decomposição, suavização, autocorrelação | parcial (autocorrelação de lag 1) | `utsim-stats::series` (novo) | P3 | E7 |
| Reamostragem | Bootstrap e permutação | parcial (bootstrap interno da aderência) | `utsim-stats::reamostragem` (novo) | P3 | E7 |
| Multivariada | Componentes principais, agrupamento, discriminante | não | a decidir | P3 | E8 |
| Preditiva | Árvores e afins | não | a decidir | P3 | E8 |

---

## 2. Divisão com Qualidade e Seis Sigma

| Recurso | Dono da tela | O que o Estatística faz |
|---|---|---|
| Carta de controle, capacidade, MSA (Gage R&R, tipo 1, viés, linearidade, atributos) | UTSim Qualidade | O menu Qualidade mostra os itens e abre no Qualidade por pedido (`abrir_ferramenta`, ferramenta `carta`, `capacidade` ou `msa`), mandando a coluna escolhida. Até existir `utsim-troca`, o item explica e abre o UTSim Qualidade se ele estiver instalado. Sem tela duplicada. |
| Pareto, FMEA, 8D, amostragem, Ishikawa | UTSim Qualidade | Não aparecem como análise. Pareto pode ser pedido ao Qualidade a partir de uma coluna de categorias (E2). |
| Testes, ANOVA, regressão, correlação, poder, não paramétricos, DOE, confiabilidade, séries | UTSim Estatística | Telas e relatórios próprios. |
| Receitas do DMAIC (projeto `.lss`, tollgates, entregáveis) | UTSim Seis Sigma | O Seis Sigma mantém as receitas e as telas dele até o Estatística cobrir cada uma (decisão 4). Depois o botão do Seis Sigma abre a análise no Estatística por pedido `analisar` e grava a resposta como entregável do projeto. |

**Receitas comuns.** O MVP usa `utsim_lss_core::analises::run`, que já é puro (receita e tabela de texto entram, resultado sai), dependendo da crate como o UTSim Qualidade já faz. Não foi preciso mover nada na E1. A mudança fica para a E4: as receitas e o `Outcome` saem de `utsim-lss-core` para uma crate comum (`utsim-analises`), reexportadas no mesmo caminho em `utsim_lss_core::analises`, sem mudar o formato gravado no diário do Seis Sigma (`funcao` e campos iguais). Assim o Estatística deixa de puxar o domínio do Seis Sigma.

---

## 3. Integração com a simulação

O modelo é o centro. O Estatística lê o que a simulação produziu e devolve ao nó o que a análise decidiu, pelos mesmos comandos dos outros apps.

### 3.1 O que entra

| Fonte | Como chega | Etapa |
|---|---|---|
| Saídas por replicação (indicadores do modelo e por nó) | o app roda o modelo pela biblioteca (`utsim-model`) e monta uma planilha com uma linha por replicação, origem Simulado | E2 |
| Saídas de experimento (cenários com `patches`) | `utsim_model::experiment::Experiment::run`, uma linha por cenário e replicação, com as colunas dos fatores | E2 |
| Medições simuladas da característica do nó | `utsim_qualidade_core::simulado` (a mesma fonte do Qualidade) | E2 |
| Dados reais e do gêmeo | CSV e xlsx, origem Real ou Gêmeo, com arquivo e hash | E1 (CSV e xlsx) |

### 3.2 O que volta

| Resultado | Para onde | Como | Etapa |
|---|---|---|---|
| `Dist` ajustada (por exemplo, tempo de ciclo) | campo do nó no `.ron` | `utsim-fit` ajusta, `report.rs::ron_line` dá a `Dist`, o app aplica `Command::SetFieldSource { field, source: FieldSource::Dist(..) }` de `utsim-edit` com a trava de `utsim_pasta::trava` (um escritor por modelo; o outro só lê) | E2 |
| Ótimo proposto pelo DOE | parâmetros do modelo | o app roda o plano pela biblioteca (decisão 6), mostra a proposta e grava com `Set*`/`Batch` sob a trava, num passo de desfazer | E3 |
| Precisão e replicações necessárias | parâmetro `run.replications` do modelo | mesmo caminho, com confirmação | E2 |

### 3.3 Pedidos aceitos (`--utsim-pedido`)

Formato da seção 2.2 da integração, quando `utsim-troca` existir.

| Ação | Quem pede | Entrada | Resposta |
|---|---|---|---|
| `analisar` | Seis Sigma, Qualidade, UTSim, Ensino | tabela (arquivo com hash ou conteúdo pequeno), receita sugerida, contexto (projeto e entregável, modelo e nó) | receita, resultado (`valores`, `conclusao`, gráficos), relatório HTML e PDF com hash |
| `planejar_experimento` | UTSim, Seis Sigma | modelo, fatores (campo, níveis), resposta, orçamento de rodadas | plano, rodadas, efeitos, ótimo proposto; o modelo só muda se o usuário aplicar (com a trava) |
| `ajustar_distribuicao` | UTSim, Qualidade | coluna de dados ou arquivo, modelo e campo do nó | `Dist` escolhida com a aderência; aplicada ao campo pelo `SetFieldSource` quando o usuário confirma |

### 3.4 O que o Estatística pede

| Pedido | Para | Etapa |
|---|---|---|
| `abrir_ferramenta` `carta`, `capacidade`, `msa` com a coluna escolhida | UTSim Qualidade | E1 (atalho), E2 (pedido com dados) |
| `abrir_ferramenta` `pareto` com uma coluna de categorias | UTSim Qualidade | E2 |
| `abrir_modelo` no nó analisado | UTSim | E2 |

---

## 4. Projeto e armazenamento

- **Pasta de unidade** (decisão 1), a mesma do Qualidade e do Segurança (`utsim_posto::Unidade`).
- **Planilhas:** `estatistica/planilhas/<id>.json` dentro da unidade, gravadas de uma vez (`utsim_pasta::write_replace`), com nome, colunas tipadas, origem e hash do conteúdo.
- **Análises:** registro `estatistica_analises` no diário da unidade: receita, planilha e o hash dela no momento, resumo dos valores, conclusão, autor e data. "Rodar de novo" relê a planilha, recalcula e avisa quando o hash mudou.
- **Relatórios:** `relatorios/` da unidade, HTML e PDF por análise e um consolidado com as análises escolhidas, todos por `utsim_ferramentas::relatorios`.
- **Origem sempre visível:** Manual, Importado (arquivo e hash), Simulado (modelo, cenário, sementes), Real.

---

## 5. Etapas

| Etapa | Conteúdo | Pronto quando |
|---|---|---|
| E0 | Este plano; linhas do app na tabela da seção 4 da integração; base do app | plano no repositório |
| E1 | MVP: crate e binário `utsim-estatistica`, pasta de unidade com histórico que roda de novo, planilha tipada com operações básicas, CSV e xlsx, menus ligados às contas existentes (descritiva, normalidade, testes, ANOVA com Tukey, não paramétricos, qui-quadrado, regressão, correlação, poder), gráficos (histograma, boxplot, probabilidade normal, dispersão), relatório por análise e consolidado, atalhos para Qualidade, manual, script de publicação | `verificar.sh` "Tudo certo", janela conferida |
| E2 | `utsim-troca` (se nenhuma outra frente fizer antes); saídas da simulação como planilha; ajuste de distribuição com `Dist` gravada no nó (`SetFieldSource` e trava); TOST; precisão e replicações; exportar xlsx; pedidos ao Qualidade com dados | pedido `ajustar_distribuicao` de ponta a ponta |
| E3 | `utsim-doe`: Plackett-Burman, composto central, Box-Behnken, desejabilidade, blocos; o app roda o plano no simulador e grava o ótimo com `Set*` sob a trava; pedido `planejar_experimento` | ótimo de um exemplo gravado e desfeito |
| E4 | GLM com fatores aleatórios e aninhados, stepwise, logística binária, Johnson, intervalos de tolerância; receitas movidas para `utsim-analises` | Seis Sigma passando com as receitas na crate nova |
| E5 | Confiabilidade em `utsim-fit`: censura à direita e por intervalo, Weibull, lognormal e exponencial por máxima verossimilhança, Kaplan-Meier, B10, gráfico de probabilidade com censura | exemplos resolvidos à mão conferidos |
| E6 | Assistente guiado (pergunta, tipo de dado, número de grupos) com boletim (checagens de tamanho, normalidade, variâncias, valores atípicos) | assistente cobre as análises da E1 |
| E7 | Séries temporais (tendência, decomposição, suavização exponencial, autocorrelação) e reamostragem (bootstrap, permutação) | exemplos conferidos |
| E8 | Opcional: multivariada e preditiva (decisão 7) | decisão do dono |

---

## 6. Decisões do dono

Aceitas em 2026-11-09.

| # | Pergunta | Decisão |
|---|---|---|
| D1 | Nome e projeto | "UTSim Estatística", projeto na pasta de unidade, como os outros apps |
| D2 | Planilha | Completa e editável, colunas tipadas, empilhar e desempilhar, codificar, subconjunto e calculadora |
| D3 | Capacidade, cartas e MSA | Aparecem nos menus e abrem no UTSim Qualidade por pedido, sem tela duplicada |
| D4 | Análises do Seis Sigma | Migram aos poucos; o Seis Sigma mantém as receitas dele até o Estatística cobrir cada uma |
| D5 | Crates | `utsim-doe` nova; confiabilidade vira módulo de `utsim-fit` |
| D6 | DOE e simulação | O DOE roda a simulação pela biblioteca dentro do app e grava o ótimo proposto no modelo por `utsim-edit`, sob a trava de um escritor |
| D7 | Multivariada e preditiva | Ficam para a E8 |
| D8 | Leitor de xlsx | Aceito como dependência de versão fixa. Na E1 o leitor usa só o `zip` =2.6.1, que já está no `Cargo.lock`; o XML das abas é lido à mão (`importar.rs`) |

---

## 7. O que a E1 entrega (registro)

- Crate `crates/utsim-estatistica-app`, binário `utsim-estatistica`, versão própria (tag `es-v<versão>`).
- Módulos puros testados sem janela: `planilha` (colunas tipadas, operações, calculadora), `importar` (CSV e xlsx), `analise` (formulários dos menus e execução sobre `utsim_lss_core::analises` mais correlação e gráficos), `relatorio` (HTML e PDF por análise e consolidado), `projeto` (planilhas e histórico na unidade).
- Telas egui: unidade, planilha, análises (histórico), resultado com gráficos `egui_plot`.
- Menu Qualidade: carta, capacidade e MSA abrem o UTSim Qualidade quando instalado; enquanto `utsim-troca` não existe, a tela explica que os dados ainda não vão junto.
- `docs/manual/src/estatistica-app.md`, `scripts/publicar-estatistica.sh`, ícone provisório `assets/icone/familia/estatistica_*`.

---

## 8. O que a E2 entrega (registro)

Versão es-0.2.0. Feito:

- `simulacao`: um modelo do UTSim vira planilha com uma linha por replicação (`utsim_model::Model::run_replications` e `analysis::per_replication`); um arquivo de experimento vira planilha longa (cenário, fatores, replicação, indicadores) pelo `Experiment::run`. Origem "Simulado" com caminho, replicações, semente e SHA-256 do modelo. Roda num fio à parte.
- TOST em `utsim_stats::equivalence` (uma amostra, Welch, combinada, pareada), sobre os testes t de `hypothesis`.
- Menu Simulação: comparar cenários pareado por replicação (diferença para o primeiro com IC, Bonferroni de `compare::bonferroni_paired`), precisão e replicações necessárias (`precision`), ajuste de distribuição (`utsim_fit::auto::auto_fit`).
- Proposta gravada no modelo (`modelo`): `Command::SetFieldSource { FieldSource::Dist }` e `Command::Set` em `run.replications` por `utsim_edit::Document`, sob `utsim_pasta::trava` (app `estatistica`), um passo de desfazer por aplicação, gravação do arquivo inteiro e trava solta ao fechar.

Depois da es-0.2.0 (resto da E2): exportar a planilha em xlsx (`rust_xlsxwriter` =0.102.0, abas Dados e Origem); as medições simuladas das características por `utsim_qualidade_core::simulado::rodar`, em formato longo; Pareto no menu Qualidade, com o CSV `categoria;contagem` já contado (ou somado por uma coluna de números); `--utsim-abrir=<csv ou xlsx>`.

Fica para depois: `utsim-troca` e os pedidos (`ajustar_distribuicao` chega pela tela, ainda não por pedido de outro app), e o Qualidade lendo os CSV de capacidade, MSA e Pareto na área Ferramentas.

---

## 9. O que a E3 entrega (registro)

- es-0.3.0: crate `utsim-doe` (Plackett-Burman, composto central com blocos, Box-Behnken, modelo de segunda ordem, desejabilidade) e o menu DOE (criar plano, superfície, desejabilidade).
- es-0.4.1: fatores nas unidades do processo (`Coluna::niveis_doe`).
- es-0.4.2: "Rodar o plano no modelo" (decisão D6) e o melhor ponto gravado no modelo com a trava e o desfazer (`tests/doe_modelo.rs`).
- es-0.4.3: o pedido `planejar_experimento` (`atender.rs`, `tests/pedido_doe.rs`). O plano sai do orçamento de corridas; a resposta leva o plano, a rodada, o melhor ponto aplicado e o que foi gravado.

Fica para depois: o ponto estacionário como proposta (só dentro da região), cancelar a rodada, as replicações padrão lidas do modelo e os nomes das colunas do plano traduzidos.

---

## 10. O que a E4 entrega (registro)

- es-0.6.0: intervalos de tolerância em `utsim_stats::tolerance` (normal com fatores exatos de dois lados e de um lado, não paramétrico por estatísticas de ordem, com a confiança atingida e o tamanho mínimo) e a análise "Intervalo de tolerância" no menu Estatística básica (`tolerancia.rs`, `tests/tolerancia.rs`).

- es-0.7.0: transformação de Johnson em `utsim_quality::johnson` (SU, SB e SL pelos quantis de Chou, Polansky e Mason, escolha pelo Anderson-Darling, inversa) e a análise "Transformação de Johnson" no menu Estatística básica (`johnson.rs`, `tests/johnson.rs`).

- es-0.8.0: regressão logística binária em `utsim_stats::logistic` (Newton-Raphson em preditores padronizados, Wald, razão de chances, teste G, McFadden, AIC, Hosmer-Lemeshow, recusa da separação) e a análise "Regressão logística binária" no menu Regressão (`logistica.rs`, `tests/logistica.rs`), com preditores de texto como indicadores. Junto, "Gravar na planilha" (`Resultado::colunas`): Johnson e logística gravam os valores transformados e as probabilidades como colunas novas.

Fica para depois, ainda na E4: a capacidade com Johnson no UTSim Qualidade (a crate já tem a conta), GLM com fatores aleatórios e aninhados, stepwise e as receitas movidas para `utsim-analises`. Os resíduos e ajustados da regressão linear também podem ganhar o "Gravar na planilha".
