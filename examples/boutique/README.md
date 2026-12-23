# Application témoin

Cette boutique sert à éprouver `fw evolve`. Le stockage est en mémoire : les données disparaissent à l'arrêt.

```mermaid
flowchart LR
    APP["app : câblage"] --> K["catalogue"]
    APP --> C["commandes"]
    C -- "utilise" --> T["contrat catalogue"]
    K -. "implémente" .-> T
```

| Dossier | Rôle |
|---|---|
| `generated` | Câblage produit par `fw`, seul code dépendant de l'architecture |
| `contracts` | Traits visibles entre modules |
| `modules` | Métier, cas d'usage et adaptateurs |
| `app/tests` | Tests HTTP communs à toutes les architectures |

Passer une commande réserve du stock puis enregistre la commande. Cette transaction traverse volontairement deux modules.

```bash
cargo run
cargo test --workspace
BASE_URL=http://127.0.0.1:3000 cargo test -p boutique --test http
```
