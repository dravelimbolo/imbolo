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
| Les autres `FW_...` | `.env.application` | Réglages lus par l'application, comme les [fournisseurs externes](comptes.md) |

## Personnaliser

Ne pas modifier les fichiers générés : `fw` refuserait ensuite de les mettre à jour. Écrire les changements dans `deploiement/compose.override.yaml`, que Docker ajoute de lui-même quand la commande est lancée depuis ce dossier.

## Protections

1. Les processus n'ont ni droits administrateur ni privilèges, et leur système de fichiers est en lecture seule.
2. Seul le serveur frontal est accessible de l'extérieur.
3. Les bases sont sur un réseau sans accès à Internet.
4. Le démarrage est refusé si un secret manque.

## Limites

1. Une seule machine : la répartition sur plusieurs serveurs n'est pas fournie.
2. Aucune sauvegarde automatique des bases.
3. Tous les modules partagent la base fournie. Donner une adresse par module pour les séparer.
4. Une base MySQL externe qui exige `caching_sha2_password` doit déjà connaître la connexion ou accepter une connexion chiffrée, que `fw` n'active pas encore. La base fournie fonctionne.
5. Les étiquettes des images de base suivent leurs mises à jour. Pour une construction identique dans le temps, conserver l'image produite.
