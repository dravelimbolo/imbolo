# Projet des essais

Les essais d'Imbolo copient ce projet, puis le transforment. L'exemple à lire et à lancer est dans [`examples/boutique`](../../examples/boutique/README.md).

Cet exemple n'est pas fait pour être mis en ligne : sans comptes, chacun peut y ajouter un produit.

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
| `modules` | Métier, cas d'usage, adaptateurs et pages |
| `interface` | Cadre des pages, styles et dessins |
| `app/tests` | Tests HTTP communs à toutes les architectures |

La boutique s'ouvre sur six objets. Une fiche montre les quantités disponibles et le total avant la commande, sans script. Le formulaire n'envoie aucun prix : le serveur vérifie le stock et recalcule le total. Envoyer deux fois le même formulaire donne une seule commande.

Un produit ajouté par l'API apparaît aussi, avec un dessin neutre. Les comptes n'existent pas ici : toute personne qui a la référence d'un reçu peut le lire.

Passer une commande réserve du stock puis enregistre la commande. Cette transaction traverse volontairement deux modules.

```bash
cargo run
cargo test --workspace
BASE_URL=http://127.0.0.1:3000 cargo test -p boutique --test http
```
