# Changelog

As mudanças deste repositório ficam registradas aqui. O histórico de antes da separação
(2026-11-26) está no CHANGELOG.md da família.

## [Não lançado]

### Adicionado
- Projeto Gêmeo Digital, o terceiro jeito de usar o app (ao lado de sozinho e de ligado a um projeto simulado). Menu **Gêmeo**:
  - "Abrir gravação do gêmeo" lê a pasta que o `utsim gemeo --gravar` criou e abre uma planilha de origem "Real": os KPIs por janela (os mesmos que o gêmeo comparou com o modelo na sessão), as leituras dos sensores com tag, objeto e medida (com filtro e limite de 100 000 linhas), ou o real e o simulado do mesmo modelo em formato longo. A origem guarda a pasta da sessão e o SHA-256 das leituras, e avisa quando o modelo mudou desde a gravação.
  - "Comparar real e simulado": por indicador, a diferença das médias (com o erro-padrão do real corrigido pela autocorrelação das janelas e Benjamini-Hochberg entre os indicadores), o Kolmogorov-Smirnov das distribuições e a precisão (meia-largura de cada média, erro do modelo e janelas reais necessárias).
  - "Acompanhar o painel ao vivo": as janelas que o painel local do gêmeo (`--painel`) fecha entram no fim da planilha a cada 5 s. Só leitura e só `127.0.0.1`: o app nunca fala com o equipamento.
  - Atalhos para a carta de controle e a capacidade do UTSim Qualidade com os dados reais.
- O pedido ao UTSim Qualidade leva a origem dos dados (`entrada.origem`: real, simulado, importado ou manual) e a descrição dela.
- Exemplo `examples/gemeo/` (modelo, arquivo do gêmeo e uma gravação pronta) e testes sem rede em `tests/gemeo.rs`.
- Textos novos nas cinco línguas.

### Alterado
- Usa a família pela tag v0.9.0 (era a v0.2.2): crate `utsim-gemeo` (formato e leitor da gravação, KPIs por janela, real contra simulado), Kolmogorov-Smirnov de duas amostras na `utsim-stats` e a origem dos dados no pedido da `utsim-troca`.

## [0.10.1]

### Corrigido
- A língua no pé da barra lateral saía cortada na borda de baixo e, numa janela baixa, por cima das últimas telas. A barra da família ganhou um pé próprio (`Barra::mostrar_com_pe`, família v0.2.2) e o app passa a usá-lo.

### Alterado
- Usa a família pela tag v0.2.2 (era a v0.1.0).

## [0.10.0]

### Adicionado
- Pedido `analisar` com a ferramenta `teste_t_pareado`, do UTSim Ambiental (contrato em `docs/troca_ambiental.md` do Ambiental). O app confere o hash do CSV pareado, importa os dados numa planilha, mostra o teste t pareado na tela (fica no histórico) e responde na hora com `{ metrica, diferenca, de, ate, p_valor, n }`: H₁ `cenario − base < 0`, intervalo de 95 % bilateral da diferença média. Outra ferramenta, coluna que falta, menos de dois pares ou arquivo mudado depois do pedido recebem resposta de erro. Teste `tests/pedido_analisar.rs`.

## [0.9.1]

### Alterado
- Repositório próprio, separado do monorepo da família UTSim; usa a família pela tag v0.1.0.
