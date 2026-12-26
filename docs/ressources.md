# Générer une ressource

```bash
fw generate resource Produit nom:text prix:int actif:bool note:text? --module catalogue
fw migrate
cargo test --workspace
```

| Élément | Valeur |
|---|---|
| Types | `text`, `longtext`, `email`, `url`, `phone`, `color`, `slug`, `choice`, `int`, `decimal`, `bool`, `date`, `time`, `datetime`, voir [les types](#types-de-champs) |
| Attributs | `unique`, `index`, `min`, `max`, `scale`, `default`, voir [les attributs](#attributs-de-champs) |
| Lien | `categorie:Categorie`, vers une ressource du même module |
| Plusieurs liens | `etiquettes:Etiquette,many`, voir [plusieurs à plusieurs](#plusieurs-à-plusieurs) |
| Fichier | `photo:file?`, toujours facultatif |
| Champ facultatif | Ajouter `?` au type |
| `--module` | Module qui reçoit la ressource, créé au besoin. Par défaut, le nom au pluriel |
| `--public` | Ouvre toutes les URL, même en écriture, sans connexion |
| `--database mongodb` | Choisit la base d'un nouveau module : `sqlite`, `postgres`, `mysql` ou `mongodb`. Voir [ses limites](base-de-donnees.md#un-module-dans-mongodb) |
| `--plural` | Pluriel des URL et de la table. Par défaut, le nom suivi de `s` |
| `--label` | Texte affiché, voir ci-dessous. Peut se répéter |
| `--hint` | Aide affichée sous le libellé d'un champ, comme `--hint "isbn=13 chiffres"`. Peut se répéter |

## Décrire une entité complète

Un champ s'écrit `nom:type`, puis `?` s'il est facultatif, puis ses attributs séparés par des virgules.

```text
note:int?,min=1,max=5
 │    │ │  └─ attributs
 │    │ └─ facultatif
 │    └─ type
 └─ nom
```

```bash
fw generate resource Membre --module annuaire \
  nom:text,min=2,max=80 \
  courriel:email,unique \
  "telephone:phone?" \
  "presentation:longtext?" \
  statut:choice=actif/en_attente/suspendu,default=en_attente \
  note:int,min=1,max=5,default=3 \
  cotisation:decimal,min=0,default=25.00 \
  inscrit_le:date \
  "arrivee:time?" \
  --hint "cotisation=En euros, pour une année"
```

Les guillemets évitent que le terminal interprète le `?`.

### Types de champs

| Type | Pour | Contrôle | Saisie | Longueur sans `max` |
|---|---|---|---|---|
| `text` | Un nom, un titre | Rempli | Une ligne | 255 |
| `longtext` | Une description, un article | Rempli | Plusieurs lignes, absent de la liste | 10 000, 16 000 au plus |
| `email` | Une adresse électronique | Un nom, `@` et un domaine | Clavier adapté | 254 |
| `url` | L'adresse d'une page | `http` ou `https` seulement | Clavier adapté | 500 |
| `phone` | Un téléphone | De 6 à 15 chiffres | Clavier numérique | 30 |
| `color` | Une couleur | `#` et six chiffres hexadécimaux | Sélecteur, ou texte si facultative | 7 |
| `slug` | Un nom dans une adresse, comme `mon-article` | Minuscules, chiffres et tirets | Une ligne | 100, 255 au plus |
| `choice=a/b` | Une valeur parmi 2 à 50 | Une des valeurs | Liste déroulante | 40 |
| `int` | Une quantité, une note | Entier de 64 bits | Nombre | |
| `decimal` | Un prix, un poids | Nombre exact, sans arrondi | Nombre, avec le bon pas | |
| `bool` | Oui ou non | | Case, ou liste si facultatif | |
| `date` | Une naissance, une échéance | Date qui existe | Calendrier | |
| `time` | Une heure d'ouverture | De 00:00 à 23:59 | Heure | |
| `datetime` | Un moment précis | Moment avec son fuseau | Date et heure | |

Un champ refusé donne 422, avec son explication dans `fields`. Un champ facultatif laissé vide n'est pas contrôlé.

Un choix s'écrit en minuscules, sans accent : `en_attente` s'affiche « En attente ». Ce texte se traduit dans `traductions/en.toml`.

Seul un message envoyé prouve qu'une adresse électronique existe : `email` arrête les fautes de frappe.

### Attributs de champs

| Attribut | Effet | Types |
|---|---|---|
| `min=1`, `max=5` | Limites d'un nombre, en nombres entiers | `int`, `decimal` |
| `min=2`, `max=80` | Longueur en caractères | `text`, `longtext`, `slug` |
| `scale=3` | Chiffres après la virgule, de 1 à 6. Deux par défaut | `decimal` |
| `default=3` | Valeur déjà écrite dans le formulaire d'ajout | Tous, sauf dates, liens et champs facultatifs ou uniques |
| `unique` | Refuse deux éléments avec la même valeur : 409, avec le champ dans `fields` | Textes courts, `int` et liens |
| `index` | Accélère les recherches exactes et les tris sur ce champ | Tous, sauf `longtext`, liens et champs uniques |

`default` aide la personne, il ne complète pas l'API : un appel sans ce champ reste refusé. Un remplacement incomplet ne peut donc pas effacer une valeur en silence.

`unique` est garanti par la base, même si deux demandes arrivent ensemble. SQLite et PostgreSQL distinguent les majuscules, MySQL non. Plusieurs éléments peuvent laisser vide un champ unique et facultatif. Sur un lien, `membre:Membre,unique` donne au plus une carte par membre : c'est une relation un à un.

### Changer une règle ensuite

Les règles sont dans la fonction `errors` du métier, une ligne par champ :

```rust
let mut check = imbolo_runtime::rule::Check::new();
check.text("nom", self.nom.as_str()).required().minimum(2).maximum(80);
check.text("courriel", self.courriel.as_str()).required().maximum(254).email();
check.number("note", self.note).minimum(1).maximum(5);
check.decimal("cotisation", self.cotisation).minimum(0);
if self.statut == "suspendu" && self.note > 3 {
    check.refuse("note", "un membre suspendu ne dépasse pas 3");
}
check.errors()
```

Chaque champ garde sa première erreur. L'API, les pages et les clients reçoivent la même. Le commentaire `/// Champ : email,unique.` de la requête garde les attributs, pour qu'un client ajouté plus tard les retrouve. Voir la [décision](adr/031-types-et-attributs.md).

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

Chaque action demande un [droit](comptes.md#groupes-et-droits), que le rôle `admin` possède déjà. Les quatre règles se changent en tête du fichier `adapters/http`.

| Règle | Droit demandé |
|---|---|
| `READ` | `catalogue.produits.voir` |
| `CREATE` | `catalogue.produits.ajouter` |
| `UPDATE` | `catalogue.produits.modifier` |
| `DELETE` | `catalogue.produits.supprimer` |

L'en-tête `x-total-count` de la liste donne le nombre d'éléments qui répondent aux critères.

Un élément absent donne 404 et un contenu refusé 422. Les tests du service utilisent un stockage simulé, ceux de `app/tests` une vraie base.

## Chercher, trier et filtrer

`GET /api/v1/catalogue/produits?search=lampe&actif=true&sort=-prix&page=1`

| Paramètre | Effet | Champs concernés |
|---|---|---|
| `search` | Garde les éléments dont un texte contient cette valeur, sans tenir compte des majuscules | Textes, sauf `color` et `choice` |
| `sort` | Trie du plus petit au plus grand, ou l'inverse avec `-` devant. `sort=-id` montre les plus récents | `id` et tous les champs, sauf les liens et `longtext` |
| Nom du champ | Garde les éléments qui ont cette valeur : `actif=true`, `categorie_id=3`, `statut=actif` | `bool`, `choice` et liens |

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
| `PUT` à la même adresse | Ajouter ou remplacer | `UPDATE` |
| `DELETE` à la même adresse | Retirer | `UPDATE` |

Le fichier s'ajoute après la création de l'élément. Modifier l'élément le garde, supprimer l'élément le supprime. Dans les pages du serveur, la fiche de l'élément mène à la page du fichier. Dans les écrans des clients, c'est sa colonne dans la liste. Cette page sert à le voir, le remplacer ou le retirer.

La limite est de 5 Mio, réglée par `FW_FILE_LIMIT`. Une règle du projet, comme n'accepter que des images, s'ajoute dans la méthode `photo` du service. Voir la [sécurité](securite.md) et la [décision](adr/026-fichiers.md).

## Relier deux ressources

| Relation | Exemple de la vie courante | Écriture | Dans la base |
|---|---|---|---|
| Plusieurs à un | Plusieurs articles dans une catégorie | `categorie:Categorie` | Colonne `categorie_id` |
| Un à un | Une carte par membre | `membre:Membre,unique` | La même colonne, avec un index unique |
| Plusieurs à plusieurs | Des étiquettes posées sur des articles | `etiquettes:Etiquette,many` | Table de liaison |

### Plusieurs à un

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

### Plusieurs à plusieurs

```bash
fw generate resource Etiquette nom:text,unique couleur:color --module blog
fw generate resource Article titre:text etiquettes:Etiquette,many --module blog
```

```mermaid
erDiagram
    blog_articles ||--o{ blog_articles_etiquettes : "item_id"
    blog_etiquettes ||--o{ blog_articles_etiquettes : "linked_id"
    blog_articles {
        bigint id
        varchar titre
    }
    blog_articles_etiquettes {
        bigint item_id
        bigint linked_id
    }
    blog_etiquettes {
        bigint id
        varchar nom
    }
```

L'API reçoit la liste complète des identifiants. Elle remplace l'ancienne, dans la même transaction que l'article : tout est enregistré, ou rien.

```json
{ "titre": "Bien débuter", "etiquettes_ids": [1, 4] }
```

| Requête | Réponse |
|---|---|
| `GET /api/v1/blog/articles/1` | `etiquettes_ids`, et `etiquettes` : les noms dans le même ordre, en lecture seule |
| `POST` ou `PUT` avec un identifiant inconnu | 422, avec l'erreur dans `fields.etiquettes_ids` |
| `PUT` avec `"etiquettes_ids": []` | Retire toutes les étiquettes |
| `DELETE` d'une étiquette encore posée | 409 |
| `DELETE` d'un article | Retire aussi ses liens, jamais les étiquettes |
| `GET /api/v1/blog/articles?etiquettes_ids=4` | Articles qui portent l'étiquette 4 |

Un formulaire montre une case par étiquette, 500 au plus. Une liste de liens peut être vide et n'accepte pas d'autre attribut. Pour garder une information sur le lien lui-même, comme une quantité ou une date, créer une ressource intermédiaire avec deux liens simples. Voir la [décision](adr/032-plusieurs-a-plusieurs.md).

## Nombres à virgule

`decimal` compte en unités entières : 12,50 est gardé `1250` dans la base. Le nombre reste exact, et l'ordre est le même avec SQLite, PostgreSQL et MySQL.

| Endroit | Écriture |
|---|---|
| API | Texte `"12.50"`, car JavaScript arrondirait un nombre |
| Formulaire | `12,5` ou `12.5` |
| Page | `12,50` en français, `12.50` en anglais |
| Code | `Decimal<2>` : `"12.50".parse()`, `Decimal::from(12)` ou `Decimal::from_units(1250)` |

Un chiffre de trop après la virgule est refusé, jamais arrondi. Les calculs `checked_add`, `checked_sub` et `checked_mul` rendent `None` si le résultat est trop grand.

## Dates et heures

| Type | Pour | Dans l'API | Dans la base |
|---|---|---|---|
| `date` | Une naissance, une échéance | `2026-07-14` | Date, sans fuseau |
| `time` | Une ouverture, un départ | `09:30` | Heure, sans date ni fuseau |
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

Dans le code, `imbolo_runtime::time` fournit `Date`, `Time`, `Instant` et la bibliothèque `jiff` pour les calculs. Voir la [décision](adr/020-dates.md).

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
| `/catalogue/pages/produits` | Liste, 20 éléments par page, avec les numéros de page | Règle `READ` de l'API |
| `/catalogue/pages/produits/{id}/fiche` | Un élément en entier | Règle `READ` de l'API |
| `/catalogue/pages/produits/ajout` | Formulaire vide | Règle `CREATE` de l'API |
| `/catalogue/pages/produits/{id}` | Formulaire rempli | Règle `UPDATE` de l'API |
| `/catalogue/pages/produits/{id}/suppression` | Confirmation | Règle `DELETE` de l'API |
| `/catalogue/pages/produits/{id}/photo` | Le fichier joint, son envoi et son retrait | `READ`, puis `UPDATE` pour envoyer |

La liste prend l'une de ces trois formes :

1. Une ressource avec un fichier donne une grille d'images. Le premier fichier sert d'image, et un dessin le remplace s'il manque ou n'est pas une image. Le nom, le premier montant et deux valeurs courtes apparaissent dessous.
2. Une ressource avec un nom et une autre valeur au plus donne des tuiles, comme des catégories ou des étiquettes.
3. Une autre ressource donne un tableau de cinq colonnes au plus. Sur un téléphone, chaque ligne devient un bloc : le nom, puis ses valeurs. Un nombre y garde son titre, grâce à l'attribut `data-libelle`.

Dans tous les cas, le nom ouvre la fiche, qui montre les autres champs. Pour changer ce choix, modifier `liste.html` : le fichier appartient au projet.

Le dessin d'une rubrique se choisit d'après son titre : « Catégories » donne des formes, « Clients » des personnes. Une tuile fait de même avec son nom : « Luminaires » donne une lampe. Un mot inconnu reçoit le dessin de sa rubrique. Pour imposer celui d'une rubrique, écrire son nom dans la constante `ICON` du fichier `produit_pages.rs`, puis lancer `fw generate wiring`.

Avec un [client séparé](clients.md), elle crée les mêmes écrans dans `client/src/pages`.

Les gabarits sont dans `modules/catalogue/templates/produit`. Le menu suit la constante `TITLE` du fichier `produit_pages.rs`, après `fw generate wiring`.

## À qui appartiennent les fichiers

Les fichiers de chaque couche sont créés une seule fois. Ils appartiennent ensuite au développeur et relancer la commande est refusé. Seul `resources.rs`, qui liste les ressources, reste tenu par `fw`.

Si une étape échoue, le projet retrouve son état initial.

## Limites

1. Une ressource ne peut pas être ajoutée à un module écrit entièrement à la main.
2. Les pages du serveur des ressources créées avant elles restent à écrire.
3. Une ressource ne peut pas se viser elle-même. Une liste de liens se montre du côté qui la déclare : la page d'une étiquette ne liste pas ses articles, mais la liste des articles se filtre par étiquette.
4. Une liste ne se trie pas par le nom d'un élément lié. Un filtre ne garde pas les éléments sans valeur.
5. Un `bool` ou un `choice` nommé `page`, `size`, `search`, `sort` ou `avis` n'a pas de filtre : la liste emploie déjà ces noms.
6. Avec SQLite, la recherche distingue `É` de `é`. La place des accents dans l'ordre dépend de la base.
7. Un rendez-vous futur garde son moment en UTC. Si un pays change ses règles entre-temps, son heure locale change.
