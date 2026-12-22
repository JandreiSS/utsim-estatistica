#!/usr/bin/env bash
# Publica o UTSim Estatística pelo launcher, como produto próprio (`estatistica`): monta a
# pasta do programa, cifra, assina e grava o pacote e o manifesto na pasta de publicação (local). Não envia nada à internet: depois, 'utsim-publicar github' sobe o pacote e o
# manifesto para o GitHub. O launcher já instalado passa a mostrar o produto; ele não precisa mudar.
#
# Uso: bash scripts/publicar-estatistica.sh <pasta_de_publicação> [canal] [versão]
#   canal   padrão: estavel (o launcher 0.4.0 mostra todos; o canal só conta para launchers antigos)
#   versão  padrão: a de crates/utsim-estatistica-app/Cargo.toml (versão própria, tag es-v<versão>)
#
# Antes: cargo build --release -p utsim-estatistica-app -p utsim-publicar
# Notas da versão: a seção "## [es-<versão>]" do CHANGELOG.md, se existir; senão, os itens
# da seção "## [Não lançado]" que citam o UTSim Estatística.

set -eu

cd "$(dirname "$0")/.." || exit 1

[ $# -ge 1 ] || { echo "uso: $0 <pasta_de_publicação> [canal] [versão]" >&2; exit 2; }
SAIDA=$1
CANAL=${2:-estavel}
VERSAO=${3:-$(awk -F'"' '/^version = /{print $2; exit}' crates/utsim-estatistica-app/Cargo.toml)}
VERSAO=${VERSAO#es-}
VERSAO=${VERSAO#v}

PUBLICAR=target/release/utsim-publicar
[ -x "$PUBLICAR" ] || PUBLICAR=target/release/utsim-publicar.exe
[ -x "$PUBLICAR" ] || { echo "erro: rode antes cargo build --release -p utsim-publicar" >&2; exit 1; }

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) PLATAFORMA=windows-x64; NOME=utsim-estatistica.exe ;;
    Linux) PLATAFORMA=linux-x64; NOME=utsim-estatistica ;;
    *) echo "erro: plataforma não suportada" >&2; exit 1 ;;
esac
BIN=target/release/$NOME
[ -f "$BIN" ] || { echo "erro: $BIN não encontrado; rode antes cargo build --release -p utsim-estatistica-app" >&2; exit 1; }

PASTA=$(mktemp -d)
trap 'rm -rf "$PASTA"' EXIT
mkdir -p "$PASTA/estatistica/bin" "$PASTA/estatistica/manual"
cp "$BIN" "$PASTA/estatistica/bin/"
cp docs/manual/src/estatistica-app.md "$PASTA/estatistica/manual/"

if grep -q "^## \[es-$VERSAO\]" CHANGELOG.md; then
    bash scripts/notas-versao.sh "es-$VERSAO" > "$PASTA/notas.md"
else
    awk '/^## \[/ { n++ } n == 1 && /^- / && /UTSim Estatística/ { print }' CHANGELOG.md > "$PASTA/notas.md"
fi
[ -s "$PASTA/notas.md" ] || echo "(sem notas)" > "$PASTA/notas.md"

"$PUBLICAR" publicar \
    --saida "$SAIDA" \
    --produto estatistica \
    --nome "UTSim Estatística" \
    --descricao "Análise estatística de planilhas, simulações e dados da fábrica" \
    --subtitulo "Análise estatística" \
    --autor "UTSim" \
    --cor "#1FB5A3" \
    --icone assets/icone/familia/estatistica_256.png \
    --versao "$VERSAO" \
    --canal "$CANAL" \
    --plataforma "$PLATAFORMA" \
    --pasta "$PASTA/estatistica" \
    --executavel "bin/$NOME" \
    --notas "$PASTA/notas.md"
