# Règles d'architecture

`fw check` lance six contrôles et affiche le résultat de chacun. Le code de sortie vaut 0 si tout réussit, 1 si un contrôle échoue et 2 si la commande ne peut pas s'exécuter.

| Contrôle | Vérifie |
|---|---|
| `format` | Mise en forme |
| `architecture` | Dépendances entre couches et modules, taille et complexité |
| `traductions` | Textes des pages traduits, si le projet déclare des [langues](langues.md) |
| `audit` | Vulnérabilités et origine des dépendances, avec cargo-deny |
| `lint` | Erreurs et avertissements de clippy |
| `tests` | Tous les tests, avec tous les processus lancés |

`--only format,lint` limite la vérification. `--skip audit` ignore un contrôle.

## Limites de taille et de complexité

```toml
[limits]
lignes_par_fichier = 400
lignes_par_fonction = 60
complexite = 12
```

Ces valeurs sont celles par défaut. La complexité compte un chemin, plus un par décision. Un `match` qui associe seulement des noms ou des valeurs compte une fois : il se lit comme un tableau. Le code de test écrit dans les modules est compris. Le dossier `app/tests` et le code généré hors des modules ne le sont pas.

## Dépendances

Les couches dépendent de l'organisation déclarée dans `architecture.code`.

| Organisation | Couche | Interdit |
|---|---|---|
| Hexagonal | `domain` | `application`, `adapters`, bibliothèques techniques |
| Hexagonal | `application` | `adapters`, bibliothèques techniques |
| N-tiers | `models` | Les autres couches, bibliothèques techniques |
| N-tiers | `repositories` | `services`, `controllers`, bibliothèques web |
| N-tiers | `services` | `controllers`, bibliothèques techniques |
| N-tiers | `controllers` | `repositories`, bibliothèques de base de données |

Un dossier de couche qui appartient à l'autre organisation est refusé.

Les règles suivantes valent partout.

| Partie | Interdit |
|---|---|
| Module | Utiliser un autre module sans passer par son contrat |
| Module | Utiliser un contrat absent de `depend_de` |
| Contrat | Exposer une bibliothèque technique |

Une transaction entre modules s'ouvre uniquement avec `begin_shared`, un nom et une liste de modules écrits en toutes lettres. Un contrat ne peut pas transporter une transaction SQL.

## Limites

1. L'analyse porte sur la syntaxe. Le code produit par une macro n'est pas examiné.
2. La réexportation d'une bibliothèque technique sous un autre nom n'est pas détectée.
3. Les bibliothèques techniques forment une liste fixe : axum, imbolo_data, hyper, reqwest, sea_orm, sqlx, tower et tower_http.
