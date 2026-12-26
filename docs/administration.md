# Administration

L'espace d'administration réunit toutes les ressources du projet : une liste, un formulaire et une suppression pour chacune. Il se trouve sur `/administration`.

## Ouvrir l'espace

Un projet créé avec `fw new` a déjà cet espace. Il reste à préparer la base et à créer le premier administrateur :

```bash
fw migrate
fw superuser
cargo run
```

Ouvrir `/administration` : l'espace a sa propre page de connexion, avec la double authentification et les comptes extérieurs du projet. Une ressource créée ensuite avec `fw generate resource` y apparaît sans autre geste.

### Dans un projet qui ne l'a pas encore

Un projet créé avec `--no-auth`, ou avant cette version, reçoit l'espace en deux commandes, suivies de `fw migrate` :

| Commande | Effet |
|---|---|
| `fw add auth` | Ajoute les comptes et les droits, à lancer une seule fois |
| `fw add admin` | Ajoute l'espace et ses réglages |

Avec un client React, Vue ou Angular seul, cet espace n'existe pas : il est fait de pages du serveur.

## Fonctionnement

```mermaid
flowchart LR
    A["Code de<br>la ressource"] --> B["fw décrit<br>les champs"]
    B --> C["Écran de<br>l'administration"]
    C --> D["API du projet"]
    D --> E["Droits et règles"]
    E --> F["Base de données"]
```

Les écrans appellent l'API avec la session de la personne. Une règle écrite dans le métier vaut donc aussi dans l'administration, y compris quand le module est devenu un service.

| Dans le code | Dans l'écran |
|---|---|
| Champs de la demande de l'API | Saisies du formulaire, dans le même ordre |
| Choix, date, couleur, lien, fichier | Saisie adaptée |
| Critères et tris de la liste | Filtres et entêtes de colonnes |
| Règles `READ`, `CREATE`, `UPDATE`, `DELETE` | Boutons montrés ou absents |

`fw generate wiring` relit le code après une modification à la main. Un champ dont `fw` ne connaît pas le type laisse la ressource en lecture seule, avec une explication.

Une action sans règle dans le code n'existe pas : ni bouton, ni page. Une ressource qui garde seulement `READ` s'affiche donc sans pouvoir être modifiée, même par un administrateur. C'est utile quand une autre partie du code crée ces éléments, comme les commandes de l'[application témoin](../examples/boutique/README.md). L'écran montre alors les champs de la réponse de l'API.

## Droits

`administration.ouvrir` ouvre l'espace et rien d'autre. Chaque ressource garde ses propres droits.

| Droits de la personne | Ce qu'elle voit |
|---|---|
| Aucun | Refus |
| `administration.ouvrir` | L'accueil, sans ressource |
| Et `catalogue.produits.voir` | La liste et les fiches des produits, sans bouton |
| Et `catalogue.produits.modifier` | Le formulaire des produits |
| Rôle `admin` | Tout, avec les comptes et les groupes |

Ils se donnent à une personne ou à un groupe, voir [Comptes](comptes.md).

## Comptes et groupes

Le rôle `admin` ouvre deux rubriques de plus, `/administration/auth/comptes` et `/administration/auth/groupes`.

| Page | Contenu |
|---|---|
| Comptes | Liste avec recherche et pages, création d'un compte |
| Un compte | Ses groupes, puis ses droits propres. « par un groupe » signale un droit déjà reçu |
| Groupes | Liste avec le nombre de membres, création d'un groupe |
| Un groupe | Ses droits, une ligne par élément et une colonne par action |
| Journal | Toutes les actions des personnes connectées, avec recherche et filtre |

Une personne nouvelle reçoit d'abord un groupe, par exemple `vendeurs`. Un droit propre sert seulement à une exception.

Supprimer un compte ferme ses sessions et retire ses droits, sa double authentification et ses liens reçus par message. Trois comptes ne se suppriment pas : le sien, le dernier administrateur et celui de `FW_ADMIN_EMAIL`, que l'application recréerait à son démarrage. Les éléments créés avec ce compte restent, avec son ancien numéro.

## Agir sur plusieurs éléments

Une case accompagne chaque ligne pour qui peut modifier ou supprimer. Dès qu'une case est cochée, les actions permises apparaissent :

| Bouton | Droit | Ce qu'il fait |
|---|---|---|
| « Modifier la sélection » | `modifier` | Donne la même valeur à tous les éléments, pour un champ à choix ou un oui ou non |
| « Supprimer la sélection » | `supprimer` | Supprime les éléments |

Une page montre ensuite les éléments choisis. Pour une modification, chaque champ propose « Ne pas changer » au départ, et tous les autres champs gardent leur valeur. Pour une suppression, la page demande confirmation.

```mermaid
flowchart LR
    A["Cases<br>cochées"] --> B["Page des<br>éléments choisis"]
    B --> C["API, un élément<br>après l'autre"]
    C --> D["Liste, ou raison<br>de chaque refus"]
```

Un refus n'arrête pas les suivants. Une page montre alors ce qui reste et pourquoi, par exemple une catégorie encore employée. Les groupes se suppriment un par un. Le [journal](#journal-et-historique) garde une ligne par élément changé, et un élément qui avait déjà la valeur reste tel quel.

## Journal et historique

Chaque création, modification ou suppression réussie est notée : la personne, le moment, l'élément, l'action et le nom des champs changés. Les valeurs ne sont pas notées, car elles peuvent être confidentielles.

L'endroit ne compte pas : cet espace, les pages du site, un client React, Vue ou Angular, ou un appel direct de l'API.

```mermaid
flowchart LR
    A["Page, client<br>ou administration"] --> B["Règle d'accès,<br>qui est-ce ?"]
    B --> C["Service, quel<br>champ change ?"]
    C --> D["Journal, si<br>l'action réussit"]
```

Un refus ne laisse aucune ligne. Enregistrer un formulaire sans rien changer non plus.

| Où | Ce que l'on lit | Pour qui |
|---|---|---|
| Accueil, « Reprendre » | Ses quatre derniers éléments, s'ils existent encore | Chacun |
| Bouton « Historique » d'un élément | Les actions sur cet élément | Droit `voir` de la ressource, ou un autre droit sur elle si tous la lisent |
| Comptes et droits, « Journal » | Toutes les actions | Rôle `admin` |

Le journal est dans la base du module `auth`, table `auth_journal`. Un projet qui existe déjà la reçoit avec `fw migrate`. L'adresse de la personne reste lisible dans ses actions même si son compte est supprimé.

Si le journal est en panne, l'action réussit quand même et l'erreur est écrite dans la sortie du serveur.

### Choisir la durée de conservation

Une action est effacée après un an. Pour une autre durée, ajouter `journal` aux réglages de `modules/auth/src/lib.rs` :

```rust
Settings {
    // Trois mois.
    journal: std::time::Duration::from_hours(90 * 24),
    ..Settings::default()
}
```

### Noter une action écrite à la main

Le service produit par `fw generate resource` annonce déjà ses changements. Dans un autre service, appeler `note` après l'écriture :

```rust
use imbolo_runtime::journal::{Deed, note};

note(Deed::changed("catalogue.produits", id, &nom, &["prix"]));
```

`Deed::added` décrit une création et `Deed::removed` une suppression. La personne ne se choisit pas : la règle d'accès de l'adresse la connaît.

La fonction `changes` du modèle compare chaque champ. Si vous ajoutez un champ à la main, la compilation s'arrête là tant qu'il n'y figure pas : le journal n'oublie donc rien en silence.

Sans cet appel, une adresse protégée par un droit comme `catalogue.produits.modifier` est notée quand même, sans le nom de l'élément ni ses champs. Une adresse protégée par `Access::Authenticated` ou `Access::Role` n'est notée que si le service appelle `note`.

### Mettre à jour un projet plus ancien

`fw doctor` signale un module de comptes qui ne reçoit pas les actions. Ajouter alors la fonction au trait de `contracts/auth/src/lib.rs`, avec `pub use imbolo_runtime::journal::Deed;` en tête :

```rust
async fn note(&self, author: i64, deed: Deed) -> Result<()>;
```

Puis l'écrire dans `modules/auth/src/lib.rs`, en important `Deed` depuis `auth_contract`, et lancer `fw generate wiring` :

```rust
async fn note(&self, author: i64, deed: Deed) -> Result<()> {
    self.0.note(author, deed).await
}
```

## Présenter une ressource

`interface/src/administration.rs` appartient au projet.

```rust
use imbolo_admin::{Icon, Settings};

pub fn settings() -> Settings {
    Settings::new()
        .title("Ma boutique")
        .resource("catalogue.produits", |produits| {
            produits
                .icon(Icon::Package)
                .columns(&["nom", "categorie_id", "prix", "stock", "etat"])
                .choice("etat", &[("epuise", "Épuisé"), ("retire", "Retiré")])
                .alert("etat", &["epuise"])
                .section("Prix et stock", &["prix", "stock", "etat"])
        })
}
```

| Réglage | Rôle | Sans lui |
|---|---|---|
| `title` | Nom en haut de l'espace | Nom du projet |
| `icon` | Icône du menu | Une liste |
| `columns` | Colonnes, la première ouvre l'élément | Les cinq premiers champs |
| `choice` | Mots affichés pour les valeurs d'un choix | La valeur, avec une majuscule |
| `alert` | Valeurs d'un choix qui attendent une action, montrées en ocre avec une icône | Aucune |
| `section` | Titre au-dessus d'un groupe de champs | Un seul groupe |

Un nom qui ne désigne rien est signalé au démarrage. Les icônes viennent de Lucide, sous licence ISC, et sont servies par l'application.

## Se repérer

```mermaid
flowchart LR
    A["Colonne<br>projet et rubriques"] --> B["Liste<br>recherche et filtres"]
    B --> C["Fiche<br>champs et fichiers"]
```

| Endroit | Contenu |
|---|---|
| Haut de la colonne | Nom du projet, qui ramène à l'accueil |
| Milieu de la colonne | Rubriques rangées par module, un seul module ouvert à la fois |
| Bas de la colonne | Mon compte, le site, le thème et la déconnexion |
| Liste | Vingt éléments par page, avec les numéros, précédent et suivant |
| Première colonne d'une liste | Image jointe à l'élément, s'il en a une |

Sur un téléphone, la colonne devient un bouton « Menu ». Un projet sans ressource montre la commande qui crée la première.

## Connexion

L'œil affiche le mot de passe. Le code à 6 chiffres se saisit ou se colle dans six cases, et un lien passe au code de secours. Sans JavaScript, ces deux champs restent des saisies ordinaires.

## Icônes

Le dessin d'une rubrique se choisit d'après son titre, avec `Icon::Auto`. Dans une liste courte, chaque élément reçoit le sien de la même façon. Pour imposer celui d'une rubrique, remplacer ce nom par un de ceux du tableau.

| Icône | Sujet |
|---|---|
| `Auto` | Choisie d'après le titre, employée sans réglage |
| `List` | Liste |
| `Package` | Colis ou produit |
| `Tags` | Étiquettes ou catégories |
| `Bookmark` | Marque-page |
| `ShoppingBag` | Commande |
| `ShoppingCart` | Panier |
| `Rows` | Lignes |
| `Truck` | Livraison |
| `Users` | Plusieurs personnes |
| `User` | Une personne |
| `Group` | Groupe |
| `MapPin` | Lieu |
| `Book` | Livre |
| `Calendar` | Date ou rendez-vous |
| `Clock` | Horaire |
| `File` | Document |
| `Folder` | Dossier |
| `Image` | Image |
| `Mail` | Message envoyé |
| `Message` | Conversation ou commentaire |
| `Phone` | Téléphone |
| `CreditCard` | Paiement |
| `Receipt` | Facture |
| `Wallet` | Compte ou budget |
| `Building` | Entreprise |
| `Briefcase` | Métier ou dossier client |
| `Store` | Magasin |
| `House` | Logement |
| `Star` | Note ou favori |
| `Heart` | Préférence |
| `Flag` | Étape ou signalement |
| `Ticket` | Billet ou demande |
| `Wrench` | Réparation |
| `Settings` | Réglage |
| `Graduation` | Formation |
| `Utensils` | Repas |
| `Car` | Véhicule |
| `Globe` | Pays ou site |
| `Music` | Musique |
| `News` | Article |
| `Lock` | Accès |
| `History` | Historique |

## Apparence

L'espace est sombre au départ. Le soleil, en bas de la colonne, passe au thème clair, et ce choix est gardé dans un cookie.

## Deux personnes sur le même élément

Le formulaire porte une empreinte de ce qu'il montrait. Si l'élément a changé entre-temps, rien n'est écrasé : la page montre chaque valeur enregistrée à côté de la saisie, et un second envoi confirme.

## Limites

1. Entre la vérification de l'empreinte et l'écriture, une autre modification reste possible pendant un très court instant.
2. Un élément lié se crée dans sa propre page, pas dans le formulaire qui l'utilise.
3. « Mon compte » s'ouvre dans les pages du module `auth`. Un mot de passe oublié se remplace aussi depuis ces pages.
4. Le journal ne note rien sans personne connectée : adresse publique, tâche, événement, `fw demo` et `fw superuser`. Dans la boutique, la page d'achat est ouverte à tous : aucun achat n'y figure, même celui d'un client connecté, et le stock baisse sans ligne. La commande enregistrée en garde la trace.
5. Le journal aide à comprendre, ce n'est pas une preuve : qui accède à la base peut le modifier. Un fichier joint y figure avec son champ, sans le nom de l'élément.
6. Une action sur plusieurs lignes est limitée à 100 éléments. Elle ne vide pas un champ et ne change ni un texte, ni un nombre, ni un lien.
7. Une API écrite autrement que par `fw generate resource` n'apparaît pas.
