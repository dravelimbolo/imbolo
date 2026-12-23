# Évolution de l'architecture

## Conventions lues par l'outil

| Élément | Convention |
|---|---|
| Module | `modules/<nom>`, avec une fonction publique `build` rendant `routes`, et `contract` si d'autres modules en dépendent |
| Paramètres de `build` | `Transactions`, `Events`, `DatabaseConnection`, `Mailer` et `Arc<dyn Contrat>` |
| Contrat | Un seul trait public dans `contracts/<nom>`, dont le paquet se nomme `<nom>-contract`. Dans un monolithe : `modules/<nom>/src/contract.rs`, déclaré par `pub mod contract;` |
| Opération | `async fn(&self, ...) -> Result<T>`, sans référence ni type générique, avec des types sérialisables |
| Câblage | Dossiers `generated` et `deploiement`, entièrement produits par `fw generate wiring` |

Une opération impossible à transporter est refusée avec une explication.

## Du monolithe au monolithe modulaire

```bash
fw evolve --to monolithe-modulaire --plan
fw evolve --to monolithe-modulaire --apply
```

Le contrat de chaque module quitte celui-ci pour sa propre crate.

| Avant | Après |
|---|---|
| `modules/catalogue/src/contract.rs` | `contracts/catalogue/src/lib.rs`, au contenu identique |
| `use catalogue::contract::Catalogue;` | `use catalogue_contract::Catalogue;` |
| `pub mod contract;` dans le module | `use catalogue_contract as contract;` |
| `catalogue.workspace = true` | `catalogue-contract.workspace = true` |

Le corps des fonctions n'est jamais modifié. Un usage direct qui n'est pas un import du contrat est signalé avec son fichier et sa ligne, et rien n'est écrit. Il en va de même pour un contrat qui utilise le reste de son module.

## Du N-tiers à l'hexagonal

```bash
fw evolve --to hexagonal --plan
fw evolve --to hexagonal --apply
```

| N-tiers | Hexagonal |
|---|---|
| `models` | `domain` |
| `services` | `application` |
| `repositories` | `adapters/persistence` |
| `controllers` | `adapters/http` |

Les chemins suivent, y compris dans les macros, les tests et les autres modules. Le trait que le service attend de son stockage rejoint `application`, avec ses commentaires. L'API et sa documentation restent identiques.

L'outil s'arrête, avec le fichier et la ligne, dans deux cas à corriger à la main : un service utilise autre chose qu'un trait de son stockage, ou ce trait dépend d'un type défini dans le stockage.

## Du modulaire à l'événementiel

```bash
fw evolve --to evenementiel --plan
fw evolve --to evenementiel --apply
```

Le code ne change pas : les modules peuvent ensuite s'écouter, avec `ecoute` dans `fw.toml`. Le plan liste les appels directs qui existent, pour choisir ceux qui gagneraient à devenir des [événements](evenements.md).

## Extraire un service : simuler

```bash
fw evolve --to microservices --module commandes --plan
```

Le plan liste les fichiers, les données, les appels qui deviennent distants et les transactions coupées. Il n'écrit rien.

## Extraire un service : appliquer

```bash
fw evolve --to microservices --module commandes --decision passer_commande=saga --apply
```

```mermaid
flowchart TD
    A["Arbre Git propre, décisions prises"] --> B["Espace de travail séparé"]
    B --> C["Tests avant"]
    C -- "succès" --> D["Transformation du câblage"]
    D --> E["Règles, puis mêmes tests"]
    E -- "succès" --> F["Branche evolution/commandes-microservices"]
    C -- "échec" --> Z["Aucun changement"]
    E -- "échec" --> Z
```

Le dossier courant ne change pas. La branche se relit puis se fusionne. L'outil refuse toute modification d'un fichier absent du plan, et l'extraction d'un service ne touche jamais au code écrit à la main.

Les tests HTTP reçoivent l'adresse de l'application dans `BASE_URL`. Après une extraction, ils ont besoin de tous les processus. Cette commande les lance puis exécute les tests :

```bash
fw check --only tests
```

## Replacer un service dans l'application

```bash
fw evolve --to monolithe-modulaire --module commandes --plan
fw evolve --to monolithe-modulaire --module commandes --apply
```

Le projet redevient modulaire quand le dernier service est replacé. Les données ne sont pas copiées : l'application reçoit l'adresse de la base du service, dans `FW_<MODULE>_DATABASE_URL`. Une base SQLite est un fichier à copier. Contrairement à `rollback`, cette évolution s'applique à n'importe quel service, même extrait il y a longtemps.

## Revenir en arrière

```bash
fw evolve rollback
```

La dernière évolution fusionnée est annulée par un nouveau commit, vérifié par les mêmes tests. Le travail ajouté depuis est conservé. S'il touche les mêmes lignes, l'outil s'arrête et indique les fichiers.

Le retour concerne le code. Les données écrites par le service extrait restent à reprendre à la main.

## Transactions coupées

Une transaction locale annule tout en une fois et reste isolée. Entre deux services, ces garanties disparaissent.

| Stratégie | État |
|---|---|
| Saga : étapes idempotentes, annulées par compensation | Disponible |
| Outbox : événement enregistré puis livré | Le développeur réécrit le cas d'usage avec un [événement](evenements.md), car la réponse à l'utilisateur change |

Seules les transactions déclarées en saga perdent leur isolation. Les autres gardent un verrou commun à leur processus, et `fw check` refuse une transaction répartie sans décision. En revanche, une transaction restée locale n'est pas isolée d'une saga qui touche le même module : elle peut lire une étape que la saga annulera ensuite.

L'idempotence seule ne suffit pas : elle évite de répéter une étape, sans défaire une étape réussie. La saga l'utilise.

## Communication après extraction

```mermaid
flowchart LR
    U["Utilisateur"] --> A["Application : adresse publique"]
    A -- "relais /commandes, TLS mutuel" --> S["Service commandes"]
    S -- "contrat catalogue, TLS mutuel et jeton" --> I["Application : adresse interne"]
```

| Variable | Processus | Rôle |
|---|---|---|
| `FW_ADDRESS` | Tous | Adresse publique, `127.0.0.1:3000` par défaut |
| `FW_INTERNAL_ADDRESS` | Processus exposant un contrat | Adresse réservée aux services, `127.0.0.1:3100` par défaut |
| `FW_<MODULE>_URL` | Application | Adresse publique du service relayé |
| `FW_<MODULE>_INTERNAL_URL` | Appelant | Adresse interne du processus qui exécute le module |
| `FW_TLS_DIRECTORY` | Tous | Dossier du certificat, de la clé et de l'autorité du processus |
| `FW_HEALTH_ADDRESS` | Service | Adresse locale de la sonde `/sante`, `127.0.0.1:3001` par défaut |
| `FW_INTERNAL_TOKEN` | Tous | Jeton partagé, au moins 32 caractères |

## Limites

1. Un service ne répond plus aux requêtes directes : il n'admet que l'application et les processus qui l'appellent. Voir la [décision](adr/011-tls-mutuel.md).
2. Une compensation interrompue par l'arrêt du processus n'est pas reprise.
3. Un appel entre modules suivi d'une écriture, sans `begin_shared`, n'est pas reconnu comme une transaction. Les appels devenus distants sont tous listés pour permettre cette vérification.
4. Le projet doit être à la racine de son dépôt Git. Les dépendances locales situées hors du dépôt ne sont pas trouvées depuis l'espace de travail séparé, sauf avec un chemin absolu.
5. Les fichiers ignorés par Git, comme `.env`, sont absents pendant la vérification.
6. Une interruption brutale laisse l'espace de travail en place. L'outil indique alors la commande pour le retirer.
7. Un service s'extrait d'un monolithe modulaire, pas directement d'un monolithe.
8. Une implémentation interdite hors de la crate du contrat, comme `impl Product` écrit ailleurs dans le module, n'est pas annoncée par le plan. La compilation l'arrête, sans rien changer au projet.
