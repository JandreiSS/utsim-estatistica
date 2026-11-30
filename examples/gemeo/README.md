# Exemplo do projeto Gêmeo Digital

Uma linha pequena para experimentar o menu Gêmeo do UTSim Estatística sem fábrica e sem rede.

| Arquivo | O que é |
|---|---|
| `linha.ron` | o modelo do gêmeo: chegadas a cada 1,0 em média e uma máquina com ciclo médio de 0,6 |
| `linha.gemeo.ron` | o arquivo do gêmeo: que sensor fala de que objeto, janelas de 200 depois de 400 de aquecimento |
| `linha_real.ron` | a "fábrica" do exemplo: a mesma linha com a máquina mais lenta (ciclo médio de 0,85) |
| `gravacoes/` | uma sessão gravada com essa fábrica: 16 janelas, uma leitura a cada 4 |

No app: Gêmeo › Abrir gravação do gêmeo, escolha a pasta `gravacoes` e abra "Real e simulado". Depois, Gêmeo › Comparar real e simulado mostra que a utilização da máquina e a fila da fábrica estão acima do que o modelo espera, e que a vazão bate.

A gravação foi feita por um modelo fazendo o papel da planta (crate `utsim-gemeo` da família), com o relógio fixo, e sai sempre igual:

```bash
cargo run -p utsim-gemeo --example gravar_exemplo -- linha_real.ron linha.gemeo.ron gravacoes --ate 3600 --dt 4
```

Numa fábrica de verdade a gravação vem do `utsim gemeo modelo.ron --gravar pasta`, lendo os sensores por OPC UA, MQTT ou Sparkplug B. O gêmeo só lê; o Estatística só lê o que o gêmeo gravou.
