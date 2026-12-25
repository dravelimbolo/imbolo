# Sécurité

Ces protections sont actives dans tous les processus, sans aucun réglage.

| Protection | Valeur par défaut | Réglage |
|---|---|---|
| Taille d'une requête | 1 Mio | `FW_BODY_LIMIT`, en octets |
| Champs d'un formulaire | 2 000, cases cochées comprises | |
| Taille d'un envoi de fichier | 5 Mio | `FW_FILE_LIMIT`, en octets |
| Durée de traitement | 30 secondes | `FW_TIMEOUT`, en secondes |
| Requête d'un autre site | Écriture refusée (CSRF) | `FW_TRUSTED_ORIGINS`, adresses séparées par des virgules |
| Débit par client | 50 requêtes par seconde, 100 en pointe | `FW_RATE_LIMIT`, 0 pour désactiver |
| Connexions WebSocket ouvertes | 1 000 par processus, 20 par client | `FW_SOCKET_LIMIT` et `FW_SOCKET_LIMIT_PER_CLIENT` |
| En-têtes de sécurité | CSP, HSTS, `nosniff`, anti-cadre | Une route peut poser sa propre valeur |
| Réponse de l'API | `Cache-Control: no-store` | Une route peut poser sa propre valeur |
| Panne du code | Réponse 500 sans détail | Détail dans le journal |
| Journal | Sans paramètre d'URL ni en-tête | `FW_LOG` : `error`, `warn`, `info`, `debug`, `trace` |

`/sante` n'est pas soumise à ces limites. `fw check` et `fw evolve` testent l'application avec un débit et un nombre de connexions de 1 000 : tous les tests d'un projet s'y adressent en même temps.

## Droits d'accès

Chaque URL porte une règle. L'oublier est une erreur de compilation.

```rust
Routes::new()
    .get("/articles", Access::Public, list)
    .post("/articles", Access::Role("redacteur"), create)
    .delete("/articles/{id}", Access::Authenticated, delete)
```

| Règle | Qui passe | Réponse sinon |
|---|---|---|
| `Access::Public` | Tout le monde | |
| `Access::Authenticated` | Les personnes connectées | 401 |
| `Access::Permission("catalogue.produits.voir")` | Les personnes ayant ce [droit](comptes.md#groupes-et-droits), et le rôle `admin` | 401 ou 403 |
| `Access::Role("nom")` | Les personnes ayant exactement ce rôle, sans exception pour `admin` | 401 ou 403 |

La règle est vérifiée avant l'exécution de la fonction. Sans module d'[identité](comptes.md), seules les URL publiques répondent. Une fonction reçoit la personne connectée avec un paramètre `Identity`.

`Access::Authenticated` accepte toute personne connectée. L'inscription est fermée par défaut. Si vous l'ouvrez, chacun peut s'inscrire puis lire ce que cette règle protège. Trois réponses existent :

| Besoin | Solution |
|---|---|
| Seules certaines personnes lisent | `Access::Permission("….voir")` sur la lecture, comme les ressources créées par `fw` |
| Seules des personnes choisies ont un compte | Garder `open_registration: false` dans `modules/auth/src/lib.rs` |
| Chacun lit ses propres éléments | Garder l'identifiant du compte avec l'élément, et le comparer à `Identity` dans le service |

## Requêtes d'un autre site

Les navigateurs indiquent l'origine de chaque requête et une page ne peut pas la falsifier. Une écriture venue d'un autre site est refusée, sans jeton à placer dans les formulaires. Si le serveur frontal remplace l'en-tête `Host`, ajouter l'adresse publique à `FW_TRUSTED_ORIGINS`.

## Adresse du client

```mermaid
flowchart LR
    C["Client"] --> P["Serveur frontal"]
    P -- "X-Forwarded-For" --> A["Application"]
    A -- "adresse et jeton interne" --> S["Service extrait"]
```

`X-Forwarded-For` est ignoré, car n'importe qui peut l'écrire. Derrière un serveur frontal, indiquer son adresse dans `FW_TRUSTED_PROXIES`, plusieurs adresses étant séparées par des virgules. Sans ce réglage, tous les clients partagent la même limite de débit.

Un service extrait applique la limite au vrai client, grâce au jeton `FW_INTERNAL_TOKEN` partagé avec l'application.

## Fichiers reçus

Le type annoncé par le navigateur n'est jamais cru. Seule une image PNG, JPEG, GIF ou WebP, reconnue à ses premiers octets, s'affiche. Tout autre fichier se télécharge, avec une politique qui interdit d'exécuter son contenu. Imbolo ne cherche pas de virus : brancher un antivirus dans le service si des inconnus envoient des documents.

`FW_FILE_LIMIT` s'applique aux envois `application/octet-stream` et `multipart/form-data`, dans l'application et dans chaque service. Un serveur frontal a souvent sa propre limite.

## Dépendances

`fw check` cherche les vulnérabilités connues avec cargo-deny. `fw sbom` écrit l'inventaire CycloneDX de toutes les crates de `Cargo.lock`, avec version, licence, empreinte et liens. La CI du framework le produit à chaque changement et le joint à chaque version publiée.

## Développement

`FW_DEVELOPMENT=1` retire les exigences liées à HTTPS. `fw serve` et les tests la définissent. Ne jamais la définir en production.

## Limites

1. HTTPS est assuré par le serveur frontal, pas par l'application.
2. La limite de débit est tenue en mémoire par chaque processus : deux exemplaires comptent séparément.
3. Un client très lent à envoyer ses en-têtes n'est pas coupé. Le serveur frontal doit s'en charger.
