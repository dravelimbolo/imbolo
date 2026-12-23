# Créer un projet

```bash
fw new ma-boutique
```

Dans un terminal, `fw` pose les questions dont la réponse manque. Dans un script, ou avec `--no-input`, il n'en pose aucune : le nom est obligatoire et la base vaut `sqlite` par défaut.

| Option | Effet |
|---|---|
| `--database <base>` | `sqlite`, `postgres` ou `mysql`, proposée aux nouveaux modules |
| `--no-input` | Aucune question |
| `--runtime <dossier>` | Copie locale de `fw-runtime` à utiliser |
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
| `generated` | Branchement des modules | `fw` |
| `.fw` | Empreintes des fichiers générés | `fw` |

## Limite

Aucune version du framework n'est publiée. Le projet créé utilise donc la copie locale de `fw-runtime` d'où vient l'outil, par un chemin absolu.
