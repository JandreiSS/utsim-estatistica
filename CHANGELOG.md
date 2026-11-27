# Changelog

As mudanças deste repositório ficam registradas aqui. O histórico de antes da separação
(2026-11-26) está no CHANGELOG.md da família.

## [Não lançado]

### Adicionado
- Pedido `analisar` com a ferramenta `teste_t_pareado`, do UTSim Ambiental (contrato em `docs/troca_ambiental.md` do Ambiental). O app confere o hash do CSV pareado, importa os dados numa planilha, mostra o teste t pareado na tela (fica no histórico) e responde na hora com `{ metrica, diferenca, de, ate, p_valor, n }`: H₁ `cenario − base < 0`, intervalo de 95 % bilateral da diferença média. Outra ferramenta, coluna que falta, menos de dois pares ou arquivo mudado depois do pedido recebem resposta de erro. Teste `tests/pedido_analisar.rs`.

### Alterado
- Repositório próprio, separado do monorepo da família UTSim; usa a família pela tag v0.1.0.
