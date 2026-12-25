# Créer un projet

```bash
fw new ma-boutique
```

Dans un terminal, `fw` pose les questions dont la réponse manque. Dans un script, ou avec `--no-input`, il n'en pose aucune : seul le nom est obligatoire.

`fw` recommande une architecture à partir de trois réponses et explique pourquoi. Le développeur peut choisir autre chose. Les mêmes réponses donnent la même recommandation avec ou sans questions.

| Option | Valeurs | Sans réponse |
|---|---|---|
| `--equipe` | `seul`, `petite`, `grande` | `petite` |
| `--complexite` | `simple`, `moyenne`, `riche` | `moyenne` |
| `--charge` | `faible`, `moderee`, `forte` | `moderee` |
| `--code` | `n-tiers`, `hexagonal` | Organisation recommandée |
| `--deploiement` | `monolithe`, `monolithe-modulaire`, `evenementiel` | Déploiement recommandé |

`fw explain` compare les architectures et `fw explain <nom>` en détaille une. Un projet ne commence pas en microservices : il y arrive module par module avec [`fw evolve`](evolution.md).

| Option | Effet |
|---|---|
| `--interface <nom>` | `serveur`, `react`, `vue`, `angular` ou `aucun`, voir [Interface](interface.md), `aucun` par défaut |
| `--theme <nom>` | Apparence des écrans, voir [Thèmes](themes.md), `riviere` par défaut |
| `--gabarits <nom>` | `askama` ou `vue` : [syntaxe des pages du serveur](gabarits-vue.md), `askama` par défaut |
| `--database <base>` | `sqlite`, `postgres` ou `mysql`, proposée aux nouveaux modules, `sqlite` par défaut |
| `--no-input` | Aucune question |
| `--runtime <dossier>` | Dossier local contenant les crates du framework |
| `--no-git` | Aucun dépôt Git initialisé |

La destination doit être absente ou vide. Le projet est préparé à côté, puis apparaît en une seule opération.

## Structure

```mermaid
flowchart TB
    APP["app : démarrage et tests HTTP"] --> GEN["generated : câblage produit par fw"]
    GEN --> MOD["modules : métier"]
    MOD --> CON["contracts : ce que les modules se montrent"]
```

| Dossier | Contenu | Écrit par |
|---|---|---|
| `app` | Démarrage et tests HTTP | Le développeur |
| `modules` | Métier, cas d'usage et adaptateurs | Le développeur |
| `contracts` | Traits visibles entre modules | Le développeur |
| `interface` | Gabarits, composants et styles, si le projet a des pages | Le développeur |
| `client` | [Client séparé](clients.md), s'il est demandé | Le développeur |
| `generated` | Branchement des modules | `fw` |
| `.fw` | Empreintes des fichiers générés | `fw` |

## Dossiers d'un module

| Rôle | N-tiers | Hexagonal |
|---|---|---|
| Règles métier | `models` | `domain` |
| Cas d'usage | `services` | `application` |
| Stockage | `repositories` | `adapters/persistence` |
| URL | `controllers` | `adapters/http` |

L'API, sa documentation et ses tests sont identiques. Voir la [décision](adr/009-organisations-du-code.md).

## Origine du framework

| Installation de `fw` | Dépendances du projet créé |
|---|---|
| `cargo install imbolo --locked` | Version publiée sur crates.io, la même que l'outil |
| `cargo install --path crates/imbolo`, depuis un clone | Crates du clone, par un chemin absolu : garder le clone sur la machine |
| Option `--runtime <dossier>` | Crates de ce dossier |
