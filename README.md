# Imbolo

Framework Rust multi-architecture : commencer simple, grandir sans réécrire.

Le développeur choisit son architecture à la création du projet, comprend ses enjeux, puis la fait évoluer en une commande. L'outil en ligne de commande s'appelle `fw`.

## État du projet

Le projet est au stade du prototype et aucune version n'est publiée. L'idée centrale fonctionne sur une application à deux modules : extraire un module en service séparé, avec les mêmes tests avant et après, puis revenir en arrière.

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
| `fw add auth` | Ajouter comptes, sessions et rôles |
| `fw add mail` | Envoyer des messages, confirmer les adresses, remplacer un mot de passe oublié |
| `fw add websocket` | Prévenir les personnes connectées sans qu'elles rechargent la page |
| `fw add dashboard` | Ajouter la page qui réunit les ressources |
| `fw generate resource` | Créer un CRUD complet avec ses tests |
| `fw migrate` | Appliquer, consulter ou annuler les migrations |
| `fw serve` | Lancer l'application et la recharger après une modification |
| `fw openapi` | Écrire la documentation OpenAPI |
| `fw sbom` | Écrire l'inventaire des dépendances |
| `fw doctor` | Diagnostiquer le projet et l'environnement |
| `fw generate wiring` | Produire le câblage à partir de `fw.toml` |
| `fw evolve --plan` | Simuler l'extraction d'un module |
| `fw evolve --apply` | L'appliquer sur une branche dédiée |
| `fw evolve rollback` | L'annuler |

## Essayer

Rust 1.100 ou plus récent est nécessaire, avec rustfmt.

```bash
cargo install --path crates/fw-cli
cd examples/boutique
fw evolve --to microservices --module commandes --plan
```

## Documentation

Le point d'entrée est [docs/README.md](docs/README.md). Le fonctionnement des contributions est décrit dans [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

Projet distribué sous licence MIT. Voir le fichier [LICENSE](LICENSE).
