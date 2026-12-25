# Déployer une application

`fw` génère le dossier `deploiement` et le met à jour avec le câblage. Un module extrait devient donc un service de plus, sans rien écrire.

| Fichier | Rôle |
|---|---|
| `Dockerfile` | Une seule image, qui contient tous les processus |
| `compose.yaml` | Démarrage des processus, des migrations, des bases et de HTTPS |
| `.env.example` | Réglages obligatoires |

```mermaid
flowchart LR
    N["Navigateur"] -- HTTPS --> F["Serveur frontal"]
    F --> A["Application"]
    A --> S["Services extraits"]
    A --> B[("Bases")]
    S --> B
    M["Migrations"] -- "avant le démarrage" --> B
```

## Première mise en ligne

Il faut un serveur avec Docker, les ports 80 et 443 ouverts et un nom de domaine qui pointe vers lui.

1. Enregistrer `Cargo.lock` dans Git : l'image utilise exactement ces versions.
2. Copier `deploiement/.env.example` sous le nom `deploiement/.env` et remplir chaque valeur.
3. Avec le module `auth`, écrire `FW_ADMIN_EMAIL` et `FW_ADMIN_PASSWORD` dans `deploiement/.env.application`.
4. Dans le dossier `deploiement`, lancer `docker compose up --build --detach --wait`.
5. Se connecter une fois avec ce compte, puis retirer `FW_ADMIN_EMAIL` et `FW_ADMIN_PASSWORD` de `deploiement/.env.application` et relancer l'étape 4.

Ces deux fichiers contiennent des secrets. Git et Docker les ignorent.

## Mettre à jour

Relancer la commande de l'étape 4. Les migrations passent d'abord ; si l'une échoue, la nouvelle version ne démarre pas. Sauvegarder les bases avant.

## Réglages

| Variable | Fichier | Rôle |
|---|---|---|
| `FW_DOMAIN` | `.env` | Nom de domaine, utilisé pour le certificat |
| `FW_INTERNAL_TOKEN` | `.env` | Secret partagé par les processus |
| `FW_DATABASE_PASSWORD` | `.env` | Mot de passe de la base fournie |
| `FW_<MODULE>_DATABASE_URL` | `.env` | Base externe, à la place de celle fournie |
| `FW_IMAGE` | `.env` | Nom de l'image, par exemple dans un registre privé |
| `FW_HTTP_PORT`, `FW_HTTPS_PORT` | `.env` | Ports publics, 80 et 443 par défaut |
| `FW_PROXY_SUBNET`, `FW_PROXY_ADDRESS` | `.env` | Réseau du serveur frontal, si la plage par défaut est déjà prise |
| Les autres `FW_...` | `.env.application` | Réglages lus par l'application, comme les [fournisseurs externes](comptes.md) ou l'[envoi de messages](messages.md) |

## Certificats internes

Dès qu'un module est extrait, les processus échangent en TLS mutuel. Le service `certificats` crée ce qu'il faut avant le démarrage, sans action de votre part. Chaque processus reçoit seulement son propre certificat, dans un volume en lecture seule.

| Élément | Durée | Remplacement |
|---|---|---|
| Certificat d'un processus | 1 an | Au démarrage, s'il reste moins de 90 jours |
| Autorité | 10 ans | Au démarrage, s'il reste environ un an, avec tous les certificats |

Un processus lit son certificat au démarrage. Relancer tous les processus au moins une fois par trimestre garantit qu'aucun certificat n'expire :

```bash
docker compose up --detach --wait
docker compose restart
```

Sans Docker, lancer `cargo run -p issue-certificates` avec `FW_TLS_DIRECTORY`, puis donner à chaque processus son sous-dossier dans la même variable. L'adresse de chaque service doit utiliser son nom, par exemple `https://commandes:3100`.

## Personnaliser

Ne pas modifier les fichiers générés : `fw` refuserait ensuite de les mettre à jour. Écrire les changements dans `deploiement/compose.override.yaml`, que Docker ajoute de lui-même quand la commande est lancée depuis ce dossier.

## Mesures

Chaque processus peut compter ses demandes, pour un outil comme Prometheus :

```bash
FW_METRICS_ADDRESS=127.0.0.1:9100 fw serve
curl http://127.0.0.1:9100/metrics
```

```text
http_request_duration_seconds_count{route="/api/v1/catalogue/produits/{id}",method="GET",status="200"} 42
```

| Question | Requête Prometheus |
|---|---|
| Demandes par seconde | `sum(rate(http_request_duration_seconds_count[5m]))` |
| Part des erreurs | `sum(rate(http_request_duration_seconds_count{status=~"5.."}[5m])) / sum(rate(http_request_duration_seconds_count[5m]))` |
| Durée de 95 % des demandes, par route | `histogram_quantile(0.95, sum by (le, route) (rate(http_request_duration_seconds_bucket[5m])))` |

Sans cette variable, rien n'est mesuré. Plusieurs processus sur une même machine demandent chacun leur adresse. Avec les conteneurs fournis, écrire `FW_METRICS_ADDRESS=0.0.0.0:9100` dans `.env.application`, puis ajouter Prometheus au réseau des processus. Ne jamais publier ce port : les mesures ne demandent aucun mot de passe. Voir la [décision](adr/027-mesures.md).

## Protections

1. Les processus n'ont ni droits administrateur ni privilèges, et leur système de fichiers est en lecture seule.
2. Seul le serveur frontal est accessible de l'extérieur.
3. Les bases sont sur un réseau sans accès à Internet.
4. Les secrets de `.env.application` ne sont pas donnés aux migrations ni à la création des certificats.
5. Le démarrage est refusé si un secret ou un certificat manque.
6. Les processus échangent en TLS mutuel, et chacun n'admet que les appelants prévus dans `fw.toml`.

## Limites

1. Une seule machine : la répartition sur plusieurs serveurs n'est pas fournie.
2. Aucune sauvegarde automatique des bases.
3. Tous les modules partagent la base fournie. Donner une adresse par module pour les séparer.
4. Une base MySQL externe qui exige `caching_sha2_password` doit déjà connaître la connexion ou accepter une connexion chiffrée, que `fw` n'active pas encore. Les échanges avec elle passent donc en clair : la garder sur un réseau privé. La base fournie fonctionne.
5. Les étiquettes des images de base suivent leurs mises à jour. Pour une construction identique dans le temps, conserver l'image produite.
