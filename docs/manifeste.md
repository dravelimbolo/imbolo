# Manifeste fw.toml

Le manifeste décrit l'architecture du projet. Il se place à la racine.

```toml
schema = 1

[architecture]
code = "hexagonal"
deploiement = "monolithe-modulaire"

[modules.catalogue]
database = "postgres"

[modules.commandes]
database = "postgres"
depend_de = ["catalogue"]
execution = "local"
```

| Champ | Valeurs | Défaut |
|---|---|---|
| `schema` | `1` | `1` |
| `architecture.code` | `n-tiers`, `hexagonal` | Obligatoire |
| `architecture.deploiement` | `monolithe`, `monolithe-modulaire`, `evenementiel`, `microservices` | Obligatoire |
| `defaults.database` | `postgres`, `mysql`, `sqlite` | Aucune base proposée |
| `interface.clients` | Liste : `serveur`, `react`, `vue`, `angular` | Aucune interface |
| `interface.theme` | `riviere`, `neutre`, `registre`, `galet`, `bootstrap`, `material`, `tailwind` | `riviere` |
| `interface.gabarits` | `askama`, `vue` : syntaxe des nouvelles pages du serveur | `askama` |
| `interface.fuseau` | Nom comme `Europe/Paris` : heures des pages du serveur. Lancer ensuite `fw generate wiring` | `UTC` |
| `langues` | Codes comme `["fr", "en"]`, au début du fichier. Voir [les langues](langues.md) | Une seule langue |
| `limits` | Voir les [règles](regles-architecture.md) | 400 lignes, 60 lignes, complexité 12 |
| `modules.<nom>.database` | `postgres`, `mysql`, `sqlite`, `mongodb` | Aucune base |
| `modules.<nom>.depend_de` | Noms de modules | Liste vide |
| `modules.<nom>.ecoute` | Liste de modules dont il reçoit les événements | Aucun |
| `modules.<nom>.resources` | Ressources créées par `fw generate resource` | Liste vide |
| `modules.<nom>.execution` | `local`, `service` | `local` |
| `modules.<nom>.transactions.<transaction>` | `saga` | Aucune décision |

Un champ inconnu, une dépendance absente ou un cycle entre modules est refusé. `fw` modifie le manifeste en conservant les commentaires et la mise en forme.
