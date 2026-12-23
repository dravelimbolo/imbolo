# Générer une ressource

```bash
fw add auth
fw generate resource Produit nom:text prix:int actif:bool note:text? --module catalogue
fw migrate
cargo test --workspace
```

| Élément | Valeur |
|---|---|
| Types | `text` (255 caractères), `int` (64 bits), `bool`, `date`, `datetime` |
| Champ facultatif | Ajouter `?` au type |
| `--module` | Module qui reçoit la ressource, créé au besoin. Par défaut, le nom au pluriel |
| `--public` | Ouvre toutes les URL, même en écriture, sans connexion |
| `--plural` | Pluriel des URL et de la table. Par défaut, le nom suivi de `s` |

## Résultat

Le schéma montre l'hexagonal. En N-tiers, les dossiers sont `controllers`, `services`, `models` et `repositories`.

```mermaid
flowchart LR
    HTTP["adapters/http : URL et pages"] --> APP["application : service"]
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

La lecture demande une session et l'écriture le rôle `admin`. Ces deux règles, `READ` et `WRITE`, se changent en tête du fichier `adapters/http`.

L'en-tête `x-total-count` de la liste donne le nombre total d'éléments.

Un élément absent donne 404 et un contenu refusé 422. Les tests du service utilisent un stockage simulé, ceux de `app/tests` une vraie base.

## Dates et heures

| Type | Pour | Dans l'API | Dans la base |
|---|---|---|---|
| `date` | Une naissance, une échéance | `2026-07-14` | Date, sans fuseau |
| `datetime` | Un moment précis, à la seconde | `2026-07-14T07:30:00Z` | Date et heure en UTC |

L'API accepte tout décalage, comme `2026-07-14T09:30:00+02:00`, et répond toujours en UTC. Une heure sans fuseau est refusée. Les années vont de 1000 à 9999.

Les pages du serveur montrent et lisent les heures dans le fuseau de `fw.toml`, UTC par défaut :

```toml
[interface]
clients = ["serveur"]
fuseau = "Europe/Paris"
```

Lancer ensuite `fw generate wiring`. Un [client séparé](clients.md) emploie le fuseau du navigateur.

Au changement d'heure, une heure n'existe pas et une autre existe deux fois. La saisie est alors refusée avec une explication, plutôt que devinée. L'API permet de la préciser avec son décalage.

Dans le code, `fw_runtime::time` fournit `Date`, `Instant` et la bibliothèque `jiff` pour les calculs. Voir la [décision](adr/020-dates.md).

## Écrans

Si le projet a l'[interface](interface.md) `serveur`, la commande crée aussi les pages.

| Page | Contenu | Accès |
|---|---|---|
| `/catalogue/pages/produits` | Liste, 20 éléments par page | Règle `READ` de l'API |
| `/catalogue/pages/produits/ajout` | Formulaire vide | Règle `WRITE` de l'API |
| `/catalogue/pages/produits/{id}` | Formulaire rempli | Règle `WRITE` de l'API |
| `/catalogue/pages/produits/{id}/suppression` | Confirmation | Règle `WRITE` de l'API |

Avec un [client séparé](clients.md), elle crée les mêmes écrans dans `client/src/pages`.

Les gabarits sont dans `modules/catalogue/templates/produit`. Le menu suit la constante `TITLE` du fichier `produit_pages.rs`, après `fw generate wiring`.

## À qui appartiennent les fichiers

Les fichiers de chaque couche sont créés une seule fois. Ils appartiennent ensuite au développeur et relancer la commande est refusé. Seul `resources.rs`, qui liste les ressources, reste tenu par `fw`.

Si une étape échoue, le projet retrouve son état initial.

## Limites

1. Une ressource ne peut pas être ajoutée à un module écrit entièrement à la main.
2. Les pages du serveur des ressources créées avant elles restent à écrire.
3. Les relations entre ressources restent à écrire.
4. Le fuseau est commun à toutes les personnes : elles ne peuvent pas choisir le leur dans les pages du serveur.
5. Un rendez-vous futur garde son moment en UTC. Si un pays change ses règles entre-temps, son heure locale change.
