# Boutique témoin

Une petite boutique d'objets pour la maison, faite avec `fw new` et `fw generate resource`, puis complétée à la main pour la vente.

```bash
fw migrate
fw demo
fw superuser
fw serve
```

| Adresse | Pour qui | Contenu |
|---|---|---|
| `/` | Tout le monde | Les objets, leur recherche et leurs filtres |
| `/administration` | Le personnel | Produits, catégories, étiquettes, commandes, comptes et groupes |
| `/docs` | Les développeurs | L'API, à essayer dans Swagger |

`fw demo` ajoute six objets avec leur image. Sans lui, la boutique s'ouvre vide.

## Passer une commande

```mermaid
flowchart LR
    A["Fiche :<br>une quantité"] --> B["Commande :<br>le prix est relu"]
    B --> C["Catalogue :<br>stock réservé"]
    C --> D["Commande<br>enregistrée"]
    D --> E["Reçu"]
    D -. "échec" .-> F["Stock rendu"]
```

C'est comme mettre un objet de côté à la caisse : il n'est plus en rayon pendant que l'on écrit le ticket. Si le ticket ne peut pas être écrit, l'objet retourne en rayon.

1. Le formulaire n'envoie aucun prix. Le serveur lit celui du catalogue et calcule le total.
2. Le stock diminue seulement s'il suffit, en une seule écriture. Deux personnes ne peuvent pas acheter le dernier objet.
3. Envoyer deux fois le même formulaire donne une seule commande.
4. Le personnel lit les commandes sans pouvoir les créer ni les modifier : le stock ne suivrait pas.

## Où regarder dans le code

| Dossier | Contenu |
|---|---|
| `contracts/catalogue` | Ce que le catalogue montre aux commandes : lire, réserver, rendre |
| `modules/catalogue/src/adapters/persistence/reservation.rs` | La réservation du stock dans la base |
| `modules/commandes/src/application/purchase.rs` | La commande, étape par étape |
| `modules/catalogue/src/demo.rs` | Les six objets |
| `interface` | Cadre des pages et styles |
| `interface/src/administration.rs` | Colonnes et sections de l'administration |
| `generated` | Câblage produit par `fw`, à ne pas modifier |
| `app/tests/achats.rs` | Les essais de vente, dont douze achats en même temps |

```bash
cargo test --workspace
fw check
```

## Limites

1. Il n'y a ni paiement ni livraison.
2. Une commande se passe sans compte et n'enregistre aucune donnée personnelle. Une personne malveillante peut donc réserver tout le stock.
3. Toute personne qui a l'adresse d'un reçu peut le lire.
4. Enregistrer un produit dans l'administration écrit aussi son stock. Une vente faite pendant la saisie est alors oubliée.
