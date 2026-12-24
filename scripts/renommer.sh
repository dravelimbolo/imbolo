#!/usr/bin/env bash
# Renomme le framework, ses crates et sa documentation, sans toucher à la commande fw.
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

actuel=$(sed -n 's/^pub const FRAMEWORK_NAME: &str = "\(.*\)";$/\1/p' crates/imbolo/src/brand.rs)
if [[ -z $actuel ]]; then
  echo "Nom actuel introuvable dans crates/imbolo/src/brand.rs" >&2
  exit 1
fi

# Un mot entier : le compte GitHub contient le même nom.
minuscules=${actuel,,}
for dossier in "crates/$minuscules" crates/"$minuscules"-*; do
  git mv "$dossier" "${dossier/$minuscules/${nouveau,,}}"
done
git grep -lziF -e "$actuel" -- ':!CHANGELOG.md' ':!LICENSE' |
  xargs -0 sed -i -E "s/\b$actuel\b/$nouveau/g; s/(\b|\\\\n)$minuscules(\b|_)/\1${nouveau,,}\2/g"
cargo fmt --all

git diff --stat HEAD
echo
echo "Relire avec git diff, lancer les tests, puis renommer le dépôt : gh repo rename ${nouveau,,}"
