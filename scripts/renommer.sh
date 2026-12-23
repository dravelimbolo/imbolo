#!/usr/bin/env bash
# Renomme le framework dans le code et la documentation, sans toucher à la commande fw.
# Usage : scripts/renommer.sh <NouveauNom>
set -euo pipefail
cd "$(dirname "$0")/.."

nouveau=${1:-}
if [[ ! $nouveau =~ ^[A-Z][A-Za-z0-9]{1,29}$ ]]; then
  echo "Usage : scripts/renommer.sh <NouveauNom>, une majuscule puis des lettres ou des chiffres" >&2
  exit 2
fi
if [[ -n $(git status --porcelain) ]]; then
  echo "Des modifications ne sont pas enregistrées : faire un commit d'abord" >&2
  exit 1
fi

actuel=$(sed -n 's/^pub const FRAMEWORK_NAME: &str = "\(.*\)";$/\1/p' crates/fw-cli/src/brand.rs)
if [[ -z $actuel ]]; then
  echo "Nom actuel introuvable dans crates/fw-cli/src/brand.rs" >&2
  exit 1
fi

# Les minuscules ne changent que dans l'adresse du dépôt : le compte GitHub porte un nom voisin.
depot=$(sed -n 's|^repository = "\(.*\)"$|\1|p' Cargo.toml)
nouveau_depot="${depot%/*}/${nouveau,,}"
git grep -lzF -e "$actuel" -e "$depot" -- ':!CHANGELOG.md' ':!LICENSE' |
  xargs -0 sed -i "s|$depot|$nouveau_depot|g; s|\b$actuel\b|$nouveau|g"

git diff --stat
echo
echo "Relire avec git diff, lancer les tests, puis renommer le dépôt : gh repo rename ${nouveau,,}"
