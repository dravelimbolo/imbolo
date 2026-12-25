#!/usr/bin/env bash
# Construit et démarre un projet neuf avec Docker, puis vérifie qu'il fonctionne.
# Tout est créé dans un dossier temporaire et retiré à la fin.
# Usage : scripts/verifier-deploiement.sh [postgres|mysql|sqlite] [commande fw]
set -euo pipefail

database=${1:-postgres}
fw=$(realpath "${2:-target/debug/fw}")
work=$(mktemp -d)
# Un nom fixe permet à Docker de réutiliser la compilation précédente.
name="fw-essai"
https_port=${FW_HTTPS_PORT:-18443}
site="https://localhost:$https_port"
compose() { docker compose --file "$work/$name/deploiement/compose.yaml" "$@"; }
clean() {
  local code=$?
  if [[ $code -ne 0 ]]; then compose logs --tail 40 || true; fi
  compose down --volumes --rmi local --timeout 5 >/dev/null 2>&1 || true
  rm -rf "$work"
  exit "$code"
}
trap clean EXIT

expect() {
  local wanted=$1 label=$2 found
  shift 2
  found=$(curl --silent --insecure --output "$work/reponse" --write-out '%{http_code}' \
    --cookie "$work/cookies" --cookie-jar "$work/cookies" "$@")
  if [[ $found != "$wanted" ]]; then
    echo "échec : $label : $found au lieu de $wanted" >&2
    cat "$work/reponse" >&2
    return 1
  fi
  echo "réussi : $label"
}

# Le serveur frontal démarre avant d'avoir obtenu son certificat. Toute réponse HTTPS convient.
await_site() {
  local deadline=$((SECONDS + 30))
  until curl --silent --insecure --max-time 5 --output /dev/null "$site/sante"; do
    if ((SECONDS >= deadline)); then
      echo "échec : aucune réponse HTTPS après 30 secondes" >&2
      return 1
    fi
    sleep 0.5
  done
}

cd "$work"
"$fw" new "$name" --database "$database" --interface serveur >/dev/null
cd "$name"
"$fw" add auth >/dev/null
"$fw" generate resource Produit nom:text sortie:datetime --module catalogue >/dev/null
"$fw" add react >/dev/null
# L'image ne contient aucun fichier de fuseau : le programme fournit les siens.
sed --in-place 's|^\[interface\]|&\nfuseau = "Europe/Paris"|; s|^schema = 1|&\nlangues = ["fr", "en"]|' fw.toml
mkdir -p modules/catalogue/traductions
echo '"est obligatoire" = "please fill in"' > modules/catalogue/traductions/en.toml
"$fw" generate wiring >/dev/null
cargo generate-lockfile --quiet
"$fw" generate client >/dev/null

password=$(openssl rand -hex 16)
cat > deploiement/.env <<FIN
FW_DOMAIN=localhost
FW_INTERNAL_TOKEN=$(openssl rand -hex 32)
FW_DATABASE_PASSWORD=$(openssl rand -hex 32)
FW_HTTP_PORT=${FW_HTTP_PORT:-18080}
FW_HTTPS_PORT=$https_port
FIN
cat > deploiement/.env.application <<FIN
FW_ADMIN_EMAIL=admin@example.invalid
FW_ADMIN_PASSWORD=$password
FIN

compose up --build --detach --wait --quiet-pull
await_site
[[ $(compose exec -T application id -u) == 10001 ]]
echo "réussi : aucun droit administrateur"
if compose exec -T application touch /usr/local/bin/essai 2>/dev/null; then
  echo "échec : le système de fichiers est modifiable" >&2
  exit 1
fi
echo "réussi : système de fichiers en lecture seule"

json=(--header 'content-type: application/json')
product=("${json[@]}" --data '{"nom":"Chaise","sortie":"2026-07-14T07:30:00Z"}' "$site/api/v1/catalogue/produits")
account="{\"email\":\"admin@example.invalid\",\"password\":\"$password\"}"
expect 200 "contrôle de santé par HTTPS" "$site/sante"
expect 401 "création refusée sans session" "${product[@]}"
expect 200 "client à une adresse profonde" "$site/app/catalogue/produits"
grep --quiet 'id="application"' "$work/reponse"
script=$(grep --only-matching '/app/assets/[^"]*\.js' "$work/reponse" | head -1)
expect 200 "code du client" "$site$script"
expect 200 "connexion de l'administrateur" "${json[@]}" --data "$account" "$site/api/v1/auth/connexion"
expect 403 "création refusée depuis un autre site" --header 'origin: https://autre.example' "${product[@]}"
expect 201 "création avec session" "${product[@]}"

check_kept() {
  expect 200 "$1 : données conservées" "$site/api/v1/catalogue/produits"
  grep --quiet Chaise "$work/reponse"
  expect 200 "$1 : page affichée" "$site/catalogue/pages/produits"
  grep --quiet Chaise "$work/reponse"
  grep --quiet '14/07/2026 09:30' "$work/reponse"
  echo "réussi : $1 : heure du fuseau choisi"
  expect 200 "$1 : session toujours ouverte" "$site/api/v1/auth/moi"
  expect 422 "$1 : erreur dans la langue demandée" --header 'accept-language: en' "${json[@]}" --data '{}' "$site/api/v1/catalogue/produits"
  grep --quiet '"nom":"please fill in"' "$work/reponse"
  expect 200 "$1 : page dans la langue demandée" --header 'accept-language: en' "$site/catalogue/pages/produits"
  grep --quiet '<html lang="en">' "$work/reponse"
  grep --quiet '2026-07-14 09:30' "$work/reponse"
}

if [[ $database != sqlite ]]; then
  # Une base redémarrée oublie les connexions déjà acceptées.
  compose restart "$database"
fi
compose up --detach --wait --force-recreate application
check_kept "après redémarrage"

# Même module, exécuté dans son propre processus.
sed --in-place 's/^deploiement = .*/deploiement = "microservices"/; /^\[modules.catalogue\]/a execution = "service"' fw.toml
"$fw" generate wiring >/dev/null
cargo generate-lockfile --quiet
compose up --build --detach --wait --quiet-pull
await_site
compose exec -T catalogue true
echo "réussi : le module extrait est un service en bonne santé"
for service in application catalogue; do
  found=$(compose exec -T "$service" find /tls -type f | sort | xargs)
  expected=$(printf "/tls/$service/%s " autorite.pem certificat.pem cle.pem expiration | xargs)
  if [[ $found != "$expected" ]]; then
    echo "échec : $service voit $found" >&2
    exit 1
  fi
done
echo "réussi : chaque processus voit seulement son certificat"
if compose exec -T application bash -c "exec 3<>/dev/tcp/catalogue/3000 && printf 'GET /sante HTTP/1.0\r\n\r\n' >&3 && grep -aq HTTP <&3"; then
  echo "échec : le service répond en clair" >&2
  exit 1
fi
echo "réussi : le service refuse un échange en clair"
check_kept "après extraction"
expect 201 "après extraction : création avec session" "${product[@]}"
expect 303 "après extraction : formulaire envoyé" --data 'nom=Table&sortie=2026-07-14T09:30' "$site/catalogue/pages/produits"

# Un second service rejoint la même autorité, sans remplacer les certificats en place.
certificate() { compose exec -T catalogue sha256sum /tls/catalogue/certificat.pem; }
before=$(certificate)
sed --in-place '/^\[modules.auth\]/a execution = "service"' fw.toml
"$fw" generate wiring >/dev/null
cargo generate-lockfile --quiet
compose up --build --detach --wait --quiet-pull
await_site
compose exec -T auth true
[[ $(certificate) == "$before" ]]
echo "réussi : un second service garde les certificats existants"
check_kept "après la seconde extraction"
rm "$work/cookies"
expect 401 "après extraction : création refusée sans session" "${product[@]}"
echo "déploiement vérifié avec $database"
