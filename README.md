# Imbolo

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/dravelimbolo/imbolo/main/docs/images/imbolo-logo-sombre.svg">
  <img alt="Logo d'Imbolo : un caïman qui se mord la queue" src="https://raw.githubusercontent.com/dravelimbolo/imbolo/main/docs/images/imbolo-logo.svg" width="420">
</picture>

Framework Rust multi-architecture : commencer simple, grandir sans réécrire.

Le développeur choisit son architecture à la création du projet, comprend ses enjeux, puis la fait évoluer en une commande. L'outil en ligne de commande s'appelle `fw`.

## État du projet

La version `0.1.0` est la première. Les commandes ci-dessous fonctionnent et sont testées à chaque changement, mais aucune application n'a encore été mise en ligne avec cet outil. Avant la version `1.0.0`, une nouvelle version peut demander d'adapter un projet ; le [journal](https://github.com/dravelimbolo/imbolo/blob/main/CHANGELOG.md) le signale.

L'organisation du code, le déploiement et l'interface se choisissent séparément. Les deux premiers changent ensuite avec `fw evolve`, sans réécrire le métier.

| Choix | Valeurs |
|---|---|
| Code | N-tiers ou hexagonal |
| Déploiement | Monolithe, monolithe modulaire, événementiel ou microservices |
| Interface | Pages du serveur, React, Vue, Angular ou API seule |
| Apparence | `riviere`, `neutre`, `registre`, `galet`, `bootstrap`, `material` ou `tailwind` |
| Écriture des pages du serveur | Askama, proche de Twig, ou [syntaxe de Vue](https://github.com/dravelimbolo/imbolo/blob/main/docs/gabarits-vue.md) |
| Base de données | SQLite, PostgreSQL ou MySQL, et MongoDB pour un module choisi |

```mermaid
flowchart LR
    M["Monolithe modulaire"] -- "fw evolve --apply" --> S["Application et service séparé"]
    S -- "fw evolve rollback" --> M
```

| Commande | Rôle |
|---|---|
| `fw new <projet>` | Créer un projet |
| `fw explain <architecture>` | Comprendre une architecture avant de la choisir |
| `fw check` | Format, lint, règles, audit et tests |
| `fw add auth` | Ajouter comptes, sessions, groupes et droits |
| `fw add mail` | Envoyer des messages, confirmer les adresses, remplacer un mot de passe oublié |
| `fw add websocket` | Prévenir les personnes connectées sans qu'elles rechargent la page |
| `fw add admin` | Ajouter l'espace d'administration, sur `/administration` |
| `fw add dashboard` | Ajouter la page qui réunit les ressources |
| `fw add react`, `vue` ou `angular` | Ajouter un client séparé, relié à l'API |
| `fw add module <source>` | Reprendre un module d'un autre projet, montré avant d'être installé |
| `fw theme <nom>` | Changer l'apparence sans toucher aux écrans |
| `fw generate resource` | Créer un CRUD complet avec ses tests |
| `fw migrate` | Appliquer, consulter ou annuler les migrations |
| `fw generate demo` | Écrire les exemples d'un module, à adapter |
| `fw superuser` | Créer le premier administrateur |
| `fw demo` | Ajouter ces exemples dans des tables vides |
| `fw serve` | Lancer l'application et la recharger après une modification |
| `fw openapi` | Écrire la documentation OpenAPI |
| `fw sbom` | Écrire l'inventaire des dépendances |
| `fw doctor` | Diagnostiquer le projet et l'environnement |
| `fw generate client` | Mettre les types du client à jour après un changement de l'API |
| `fw generate wiring` | Produire le câblage à partir de `fw.toml` |
| `fw evolve --plan` | Simuler une évolution, comme l'extraction d'un module |
| `fw evolve --apply` | L'appliquer sur une branche dédiée |
| `fw evolve rollback` | L'annuler |

## Essayer

Rust 1.100 ou plus récent est nécessaire, avec rustfmt.

```bash
cargo install imbolo --locked
fw new ma-boutique
cd ma-boutique
fw generate resource Produit nom:text prix:int --module catalogue
fw migrate
fw superuser
fw serve
```

L'application répond sur `http://127.0.0.1:3000`. Se connecter sur `/administration` avec le compte créé par `fw superuser` : les produits, les comptes et les groupes s'y gèrent déjà. L'[application témoin](https://github.com/dravelimbolo/imbolo/blob/main/examples/boutique/README.md) est une boutique complète : catalogue, commandes qui réservent le stock, comptes et administration.

Le projet créé utilise les crates `imbolo-…` publiées sur crates.io, dans la même version que l'outil. Pour travailler sur le framework lui-même, `cargo install --path crates/imbolo` depuis un clone crée des projets reliés à ce clone.

## Documentation

Le [site de documentation](https://dravelimbolo.github.io/imbolo-docs/) apprend Imbolo pas à pas, avec des schémas et des exercices. La [référence du dépôt](https://github.com/dravelimbolo/imbolo/blob/main/docs/README.md) décrit chaque commande. Le fonctionnement des contributions est décrit dans [CONTRIBUTING.md](https://github.com/dravelimbolo/imbolo/blob/main/CONTRIBUTING.md).

## Licence

Projet distribué sous licence MIT. Voir le fichier [LICENSE](https://github.com/dravelimbolo/imbolo/blob/main/LICENSE).
