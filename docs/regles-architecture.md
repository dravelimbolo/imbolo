# Règles d'architecture

`fw check` analyse les modules et les contrats déclarés dans `fw.toml`. Il se termine avec le code 0 si tout est conforme, 1 si une règle est enfreinte et 2 si l'analyse est impossible.

| Partie | Interdit |
|---|---|
| `domain` | `application`, `adapters`, bibliothèques techniques |
| `application` | `adapters`, bibliothèques techniques |
| Module | Utiliser un autre module sans passer par son contrat |
| Module | Utiliser un contrat absent de `depend_de` |
| Contrat | Exposer une bibliothèque technique |

Une transaction entre modules s'ouvre uniquement avec `begin_shared`, un nom et une liste de modules écrits en toutes lettres. Un contrat ne peut pas transporter une transaction SQL.

## Limites

1. L'analyse porte sur la syntaxe. Le code produit par une macro n'est pas examiné.
2. La réexportation d'une bibliothèque technique sous un autre nom n'est pas détectée.
3. Les bibliothèques techniques forment une liste fixe : axum, hyper, reqwest, sea_orm, sqlx, tower et tower_http.
