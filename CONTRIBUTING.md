# Contribuer

## Branches

`main` représente la production et reste toujours stable. `develop` sert à l'intégration continue. Aucun commit direct n'est accepté sur ces deux branches.

| Branche | Part de | Fusionne vers | Mode de fusion |
|---|---|---|---|
| `feature/<issue>-<nom>` | `develop` | `develop` | Rebase |
| `release/<version>` | `develop` | `main` puis `develop` | Commit de merge |
| `hotfix/<version>` | `main` | `main` puis `develop` | Commit de merge |

```mermaid
flowchart LR
    I["Issue"] --> F["feature"] -- "PR, rebase" --> D["develop"]
    D --> R["release"] -- "PR, merge" --> M["main"]
    M --> T["Tag annoté SemVer"]
    M --> H["hotfix"] -- "PR, merge" --> M
    M -- "retour" --> D
```

## Étapes

1. Choisir ou créer une issue.
2. Créer la branche depuis `develop` : `git switch -c feature/12-nom develop`.
3. Écrire le code, les tests et la documentation.
4. Lancer les contrôles ci-dessous.
5. Mettre la branche à jour par rebase sur `develop`, puis ouvrir une PR liée à l'issue.

## Contrôles locaux

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo deny --all-features check
```

## Commits

Les messages suivent Conventional Commits, par exemple `feat(cli): ajouter la commande explain`. Chaque commit reste petit et cohérent.

## Rédaction

Le code est en anglais. La ligne de commande, la documentation, les issues et les commits sont en français. La documentation utilise des listes numérotées, des tableaux et des paragraphes.

## Versions

Un tag annoté SemVer, comme `v0.1.0`, correspond toujours à du code livré sur `main` et à une release GitHub.

Une version publiée sur crates.io ne se remplace pas. L'ordre est donc toujours le même :

1. Répéter avec `cargo publish --workspace --dry-run --locked`, qui n'envoie rien.
2. Fusionner la branche `release/<version>` dans `main`, avec une CI verte.
3. Publier depuis ce commit avec `cargo publish --workspace --locked`.
4. Poser le tag sur ce même commit et créer la release GitHub.

Les liens de `README.md` sont des adresses complètes, car crates.io affiche aussi cette page.

## Renommer le framework

```bash
scripts/renommer.sh NouveauNom
```

Le script change le nom des crates, du code et de la documentation, ainsi que l'adresse du dépôt. La commande `fw`, la licence et l'historique du journal ne changent pas.
