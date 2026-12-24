# ADR 009 : Organisations du code et frontière du monolithe

Statut : acceptée. Date : 2026-12-23.

## Contexte

`fw evolve` doit changer d'organisation ou de déploiement sans réécrire le code du développeur. Cela impose de fixer d'avance ce qui change et ce qui reste.

## Décision

Un module est une crate dans toutes les architectures. Une évolution ne découpe donc jamais un fichier écrit à la main.

Chaque fichier d'une organisation a un seul équivalent dans l'autre.

| Rôle | N-tiers | Hexagonal |
|---|---|---|
| Règles métier | `models/produit.rs` | `domain/produit.rs` |
| Cas d'usage | `services/produit.rs` | `application/produit.rs` |
| Stockage | `repositories/produit.rs` | `adapters/persistence/produit.rs` |
| URL | `controllers/produit.rs` | `adapters/http/produit.rs` |

La différence porte sur le sens des dépendances.

```mermaid
flowchart LR
    subgraph N["N-tiers"]
        C["controllers"] --> S["services"] --> R["repositories"] --> M["models"]
    end
    subgraph H["Hexagonal"]
        HT["adapters/http"] --> A["application"] --> D["domain"]
        P["adapters/persistence"] --> A
    end
```

En N-tiers, le trait du repository est déclaré avec le stockage, et le service dépend de cette couche. En hexagonal, il est déclaré avec le cas d'usage, et le stockage dépend de lui. Les services se testent avec un repository simulé dans les deux cas.

`build`, `migrations` et `routes` gardent la même signature. Le câblage, le déploiement et les tests HTTP ne dépendent donc pas de l'organisation.

| Déploiement | Appel d'un autre module |
|---|---|
| `monolithe` | Directement. Le contrat est un fichier du module appelé, `src/contract.rs` |
| `monolithe-modulaire` | Seulement par la crate de son contrat, `contracts/<module>` |

## Conséquences

1. Changer d'organisation revient à déplacer des fichiers et à corriger des chemins.
2. Passer du monolithe au modulaire revient à sortir ces fichiers et à corriger des chemins. L'usage direct d'un autre élément doit d'abord être retiré.
3. Le module `auth` garde sa crate de contrat dans tous les cas, car chaque processus en a besoin.
