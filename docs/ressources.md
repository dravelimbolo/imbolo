# Générer une ressource

```bash
fw generate resource Produit nom:text prix:int actif:bool note:text? --module catalogue
fw migrate
cargo test --workspace
```

| Élément | Valeur |
|---|---|
| Types | `text` (255 caractères), `int` (64 bits), `bool` |
| Champ facultatif | Ajouter `?` au type |
| `--module` | Module qui reçoit la ressource, créé au besoin. Par défaut, le nom au pluriel |
| `--plural` | Pluriel des URL et de la table. Par défaut, le nom suivi de `s` |

## Résultat

```mermaid
flowchart LR
    HTTP["adapters/http : URL"] --> APP["application : service"]
    APP --> DOM["domain : règles"]
    DB["adapters/persistence : table et migration"] -. "implémente le stockage" .-> APP
```

| Requête | Effet | Succès |
|---|---|---|
| `GET /catalogue/produits?page=0&size=20` | Lister, 100 éléments au plus | 200 |
| `POST /catalogue/produits` | Créer | 201 |
| `GET /catalogue/produits/{id}` | Lire | 200 |
| `PUT /catalogue/produits/{id}` | Remplacer | 200 |
| `DELETE /catalogue/produits/{id}` | Supprimer | 204 |

Un élément absent donne 404 et un contenu refusé 422. Les tests du service utilisent un stockage simulé, ceux de `app/tests` une vraie base.

## À qui appartiennent les fichiers

Les fichiers de chaque couche sont créés une seule fois. Ils appartiennent ensuite au développeur et relancer la commande est refusé. Seul `resources.rs`, qui liste les ressources, reste tenu par `fw`.

Si une étape échoue, le projet retrouve son état initial.

## Limites

1. Les URL générées sont ouvertes à tous : les comptes et les droits arrivent au jalon J2. Ne pas les exposer publiquement avant.
2. Une ressource ne peut pas être ajoutée à un module écrit entièrement à la main.
3. Les relations entre ressources restent à écrire.
