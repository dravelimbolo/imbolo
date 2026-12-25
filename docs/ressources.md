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
| Lien | `categorie:Categorie`, vers une ressource du même module |
| Fichier | `photo:file?`, toujours facultatif |
| Champ facultatif | Ajouter `?` au type |
| `--module` | Module qui reçoit la ressource, créé au besoin. Par défaut, le nom au pluriel |
| `--public` | Ouvre toutes les URL, même en écriture, sans connexion |
| `--plural` | Pluriel des URL et de la table. Par défaut, le nom suivi de `s` |
| `--label` | Texte affiché, voir ci-dessous. Peut se répéter |

## Afficher un autre texte que le nom

Un nom sert au code, à la table et aux URL : il s'écrit sans accent. `--label` choisit le texte montré aux personnes :

```bash
fw generate resource Tache titre:text echeance:date? --module todo \
  --label Tache=Tâche --label taches=Tâches --label "echeance=Date d'échéance"
```

Le nom désigne un champ, un lien, un fichier, la ressource ou son pluriel. Le texte apparaît dans les pages du serveur, les clients, leurs tests et la documentation de l'API. Une apostrophe droite devient une apostrophe courbe. Dans `traductions/en.toml`, la clé est ce texte.

Le libellé est gardé dans un commentaire de la requête de l'API, comme `/// Libellé : Tâche.` : un client ajouté plus tard le relit. Une ressource déjà créée appartient au développeur : changer le texte dans ses pages et ses écrans.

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
| `GET /api/v1/catalogue/produits?page=0&size=20` | Lister, 100 éléments au plus | 200 |
| `POST /api/v1/catalogue/produits` | Créer | 201 |
| `GET /api/v1/catalogue/produits/{id}` | Lire | 200 |
| `PUT /api/v1/catalogue/produits/{id}` | Remplacer | 200 |
| `DELETE /api/v1/catalogue/produits/{id}` | Supprimer | 204 |

La lecture demande une session et l'écriture le rôle `admin`. Ces deux règles, `READ` et `WRITE`, se changent en tête du fichier `adapters/http`.

L'en-tête `x-total-count` de la liste donne le nombre d'éléments qui répondent aux critères.

Un élément absent donne 404 et un contenu refusé 422. Les tests du service utilisent un stockage simulé, ceux de `app/tests` une vraie base.

## Chercher, trier et filtrer

`GET /api/v1/catalogue/produits?search=lampe&actif=true&sort=-prix&page=1`

| Paramètre | Effet | Champs concernés |
|---|---|---|
| `search` | Garde les éléments dont un texte contient cette valeur, sans tenir compte des majuscules | `text` |
| `sort` | Trie du plus petit au plus grand, ou l'inverse avec `-` devant. `sort=-id` montre les plus récents | `id` et tous les champs, sauf les liens |
| Nom du champ | Garde les éléments qui ont cette valeur : `actif=true`, `categorie_id=3` | `bool` et liens |

Les critères se cumulent. Un paramètre vide ne compte pas, et un ordre inconnu donne 422. Les valeurs absentes sont toujours en dernier.

Les pages du serveur et les écrans des clients ont un formulaire de recherche et des titres de colonne qui trient. L'adresse garde les critères d'une page à l'autre. Les pages du serveur le font sans JavaScript.

Pour une condition de plus, l'ajouter à `ProduitSearch` dans `domain`, à la fonction `matching` du stockage et à `ProduitQuery` dans `adapters/http`. Voir la [décision](adr/024-recherche.md).

## Joindre un fichier

```bash
fw generate resource Produit nom:text photo:file? --module catalogue
curl -X PUT -H "Content-Type: application/octet-stream" --data-binary @lampe.png \
  "http://127.0.0.1:3000/api/v1/catalogue/produits/1/fichiers/photo?name=lampe.png"
```

| Requête | Effet | Règle |
|---|---|---|
| `GET /api/v1/catalogue/produits/1` | `photo` : nom, type et taille, ou `null` | `READ` |
| `GET /api/v1/catalogue/produits/1/fichiers/photo` | Contenu du fichier | `READ` |
| `PUT` à la même adresse | Ajouter ou remplacer | `WRITE` |
| `DELETE` à la même adresse | Retirer | `WRITE` |

Le fichier s'ajoute après la création de l'élément. Modifier l'élément le garde, supprimer l'élément le supprime. Dans les pages du serveur et les écrans des clients, la colonne du fichier ouvre une page pour le voir, le remplacer ou le retirer.

La limite est de 5 Mio, réglée par `FW_FILE_LIMIT`. Une règle du projet, comme n'accepter que des images, s'ajoute dans la méthode `photo` du service. Voir la [sécurité](securite.md) et la [décision](adr/026-fichiers.md).

## Relier deux ressources

```bash
fw generate resource Categorie nom:text --module catalogue
fw generate resource Article titre:text categorie:Categorie --module catalogue
```

La ressource visée se crée en premier. Le lien `categorie` est enregistré dans `categorie_id`, avec une clé étrangère et un index.

| Requête | Réponse |
|---|---|
| `GET /api/v1/catalogue/articles/1` | `categorie_id`, et `categorie` : le nom de l'élément lié, en lecture seule |
| `POST` ou `PUT` avec un `categorie_id` inconnu | 422, avec l'erreur dans `fields.categorie_id` |
| `DELETE` d'une catégorie encore employée | 409 |
| `GET /api/v1/catalogue/articles/choix/categorie_id?current=3` | Éléments à proposer, 500 au plus, avec l'élément 3 |

Le nom affiché est le premier texte obligatoire de la ressource visée, sinon son identifiant. Il se change dans le fichier de stockage, constante `CATEGORIE_LINK`. Une page de la liste demande une seule requête par lien.

Les choix suivent la règle `READ` de la ressource, car ils servent aussi à filtrer sa liste. Si la ressource visée est réservée à moins de personnes, changer la règle de cette route.

Pour un lien vers un autre module, enregistrer l'identifiant dans un champ `int` et lire l'élément par le [contrat](regles-architecture.md) de ce module : chacun peut ainsi devenir un service. Voir la [décision](adr/023-relations.md).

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

Lancer ensuite `fw generate wiring`. Avec des comptes, chaque personne peut [choisir le sien](langues.md#choix-gardé-dans-le-compte). Un [client séparé](clients.md) emploie le fuseau du navigateur.

Au changement d'heure, une heure n'existe pas et une autre existe deux fois. La saisie est alors refusée avec une explication, plutôt que devinée. L'API permet de la préciser avec son décalage.

Dans le code, `imbolo_runtime::time` fournit `Date`, `Instant` et la bibliothèque `jiff` pour les calculs. Voir la [décision](adr/020-dates.md).

## Exemples

Pour montrer une liste, une recherche ou plusieurs pages, remplir les tables avec des exemples :

```bash
fw generate demo catalogue   # écrit modules/catalogue/src/demo.rs
fw migrate
fw demo                      # demande une confirmation, ou --yes
```

Le fichier `demo.rs` crée 25 éléments de chaque ressource, ceux visés par un lien d'abord. Il appartient au projet : changer les noms, les prix ou le nombre. Chaque élément passe par le service, avec les règles du métier.

1. `fw demo` est la seule commande qui ajoute les exemples : jamais au démarrage, ni avec les migrations automatiques.
2. Un module qui contient déjà une donnée ne reçoit rien. Une modification des exemples demande donc une base vide.
3. Aucun compte n'est créé, et les fichiers joints restent vides.
4. Une ressource créée après `demo.rs` s'y ajoute à la main.
5. Si un exemple est refusé, ceux qui le précèdent restent dans la base.
6. Chaque ressource ajoute environ 25 lignes. Au-delà d'une quinzaine, partager `demo.rs` en plusieurs fichiers pour rester sous la limite de `fw check`.

`fw demo` écrit dans les bases données par les variables d'environnement. Ne pas le lancer sur celles de la production. Un module qui émet des événements ou confie des tâches le fait aussi pour ses exemples : ils seront traités au prochain démarrage.

## Écrans

Si le projet a l'[interface](interface.md) `serveur`, la commande crée aussi les pages.

| Page | Contenu | Accès |
|---|---|---|
| `/catalogue/pages/produits` | Liste, 20 éléments par page | Règle `READ` de l'API |
| `/catalogue/pages/produits/ajout` | Formulaire vide | Règle `WRITE` de l'API |
| `/catalogue/pages/produits/{id}` | Formulaire rempli | Règle `WRITE` de l'API |
| `/catalogue/pages/produits/{id}/suppression` | Confirmation | Règle `WRITE` de l'API |
| `/catalogue/pages/produits/{id}/photo` | Le fichier joint, son envoi et son retrait | `READ`, puis `WRITE` pour envoyer |

Avec un [client séparé](clients.md), elle crée les mêmes écrans dans `client/src/pages`.

Les gabarits sont dans `modules/catalogue/templates/produit`. Le menu suit la constante `TITLE` du fichier `produit_pages.rs`, après `fw generate wiring`.

## À qui appartiennent les fichiers

Les fichiers de chaque couche sont créés une seule fois. Ils appartiennent ensuite au développeur et relancer la commande est refusé. Seul `resources.rs`, qui liste les ressources, reste tenu par `fw`.

Si une étape échoue, le projet retrouve son état initial.

## Limites

1. Une ressource ne peut pas être ajoutée à un module écrit entièrement à la main.
2. Les pages du serveur des ressources créées avant elles restent à écrire.
3. Un lien va vers un seul élément. Un élément lié à plusieurs autres demande une ressource intermédiaire, et une ressource ne peut pas se viser elle-même.
4. Une liste ne se trie pas par le nom d'un élément lié. Un filtre ne garde pas les éléments sans valeur.
5. Un `bool` nommé `page`, `size`, `search`, `sort` ou `avis` n'a pas de filtre : la liste emploie déjà ces noms.
6. Avec SQLite, la recherche distingue `É` de `é`. La place des accents dans l'ordre dépend de la base.
4. Un rendez-vous futur garde son moment en UTC. Si un pays change ses règles entre-temps, son heure locale change.
