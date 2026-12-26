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
| Demandes traitées ensemble | 1 000 par processus, 100 par client, puis réponse 503 | `FW_REQUEST_LIMIT` et `FW_REQUEST_LIMIT_PER_CLIENT` |
| Connexions ouvertes par une adresse | 500, les suivantes sont fermées | `FW_CONNECTION_LIMIT_PER_CLIENT` |
| Attente des en-têtes ou de la demande suivante | 75 secondes, puis connexion fermée | `FW_HEADER_TIMEOUT`, en secondes |
| Connexions WebSocket ouvertes | 1 000 par processus, 20 par client | `FW_SOCKET_LIMIT` et `FW_SOCKET_LIMIT_PER_CLIENT` |
| En-têtes de sécurité | CSP, HSTS, `nosniff`, anti-cadre | Une route peut poser sa propre valeur |
| Réponse de l'API | `Cache-Control: no-store` | Une route peut poser sa propre valeur |
| Panne du code | Réponse 500 sans détail | Détail dans le journal |
| Journal | Sans paramètre d'URL ni en-tête | `FW_LOG` : `error`, `warn`, `info`, `debug`, `trace` |

`/sante` et `/health` échappent aux limites de débit et de demandes, mais pas à celle des connexions. `fw check` et `fw evolve` testent l'application avec un débit et un nombre de connexions de 1 000 : tous les tests d'un projet s'y adressent en même temps.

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
| `Access::Nobody` | Personne, `admin` compris : l'administration ne propose pas l'action | 401 ou 403 |

La règle est vérifiée avant l'exécution de la fonction. Sans module d'[identité](comptes.md), seules les URL publiques répondent. Une fonction reçoit la personne connectée avec un paramètre `Identity`.

`Access::Authenticated` accepte toute personne connectée. L'inscription est fermée par défaut. Si vous l'ouvrez, chacun peut s'inscrire puis lire ce que cette règle protège. Trois réponses existent :

| Besoin | Solution |
|---|---|
| Seules certaines personnes lisent | `Access::Permission("….voir")` sur la lecture, comme les ressources créées par `fw` |
| Seules des personnes choisies ont un compte | Garder `open_registration: false` dans `modules/auth/src/lib.rs` |
| Chacun lit ses propres éléments | Garder l'identifiant du compte avec l'élément, et le comparer à `Identity` dans le service |

## Requêtes d'un autre site

Les navigateurs indiquent l'origine de chaque requête et une page ne peut pas la falsifier. Une écriture venue d'un autre site est refusée, sans jeton à placer dans les formulaires. Si le serveur frontal remplace l'en-tête `Host`, ajouter l'adresse publique à `FW_TRUSTED_ORIGINS`.

## Autoriser un autre site (CORS)

Par défaut, aucun autre site ne lit ni ne modifie les données. Pour un client servi à une autre adresse :

```bash
FW_TRUSTED_ORIGINS=https://admin.exemple.fr
```

```mermaid
sequenceDiagram
    participant N as Page de admin.exemple.fr
    participant A as api.exemple.fr
    N->>A: OPTIONS, puis-je envoyer un POST ?
    A-->>N: oui, pour cette origine seulement
    N->>A: POST avec le cookie de session
    A-->>N: réponse que la page peut lire
```

| Point | Comportement |
|---|---|
| Liste | Exacte, séparée par des virgules. `*` empêche le démarrage |
| Effet | Ces sites lisent et modifient avec la session de la personne : n'y mettre que les siens |
| Méthodes | `GET`, `POST`, `PUT`, `PATCH` et `DELETE` |
| Appel depuis la page | `fetch(url, { credentials: "include" })` |
| Cookie de session | `SameSite=Lax` : envoyé entre `admin.exemple.fr` et `api.exemple.fr`, jamais depuis un autre domaine |

Pour un client sur un tout autre domaine, faire passer l'API par le serveur qui sert ce client. La page et l'API ont alors la même adresse, et ce réglage devient inutile.

## Attaques et réponses

| Attaque | Protection | Ce qui reste à faire |
|---|---|---|
| XSS, code glissé dans une page | Valeurs échappées par Askama et les trois clients, CSP sans code écrit dans la page | Ne pas désactiver l'échappement avec `safe`, `v-html` ou `dangerouslySetInnerHTML` |
| CSRF, écriture depuis un autre site | Origine vérifiée, cookie `SameSite=Lax` | Ne jamais modifier de données avec `GET` |
| Lecture depuis un autre site | Aucun en-tête CORS sans réglage | Garder une liste courte |
| Injection SQL | Requêtes préparées par SeaORM | Ne pas assembler une requête avec du texte reçu |
| Page cachée dans un cadre | `frame-ancestors 'none'` et `X-Frame-Options` | |
| Essais de mots de passe | Limites par compte et par adresse, Argon2id, [double authentification](comptes.md) | L'activer pour les administrateurs |
| Vol de session | Cookie `HttpOnly` et `Secure`, HSTS, empreinte seule en base | Servir en HTTPS |
| Accès à l'action d'un autre | Règle obligatoire sur chaque adresse, refus par défaut | Vérifier dans le service à qui appartient un élément |
| Fichier piégé | Type lu dans le contenu, téléchargement forcé | Antivirus si des inconnus envoient des fichiers |
| Sortie du dossier des fichiers | Nom choisi par l'application | |
| Afflux de demandes | Débit, demandes en cours et connexions bornés | Voir ci-dessous |
| Client volontairement lent | Délai des en-têtes, durée de traitement, connexions par adresse | |
| Dépendance vulnérable | `cargo deny` dans `fw check` | Mettre à jour |

## Attaque par déni de service (DDoS)

```mermaid
flowchart LR
    A["Des milliers<br>de machines"] --> H["Hébergeur ou CDN<br>absorbe le volume"]
    H --> F["Serveur frontal<br>HTTPS"]
    F --> I["Imbolo<br>borne chaque client"]
```

Les limites d'Imbolo arrêtent un client abusif. Le nombre total de connexions n'a pas de plafond : celui du système s'applique. Elles n'arrêtent pas des milliers de machines qui remplissent la ligne réseau : la demande est déjà arrivée quand l'application la refuse. Aucun framework ne le peut. Activer la protection de l'hébergeur ou d'un CDN, puis n'accepter que ses adresses dans le pare-feu.

## Ajouter un middleware

Le vôtre se place dans `app/src/main.rs`, après `cargo add axum --manifest-path app/Cargo.toml` :

```rust
use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;

async fn chronometre(request: Request, next: Next) -> Response {
    let debut = std::time::Instant::now();
    let mut response = next.run(request).await;
    if let Ok(duree) = debut.elapsed().as_millis().to_string().parse() {
        response.headers_mut().insert("x-duree-ms", duree);
    }
    response
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut app = wiring::application().await?;
    app.public = app.public.layer(middleware::from_fn(chronometre));
    imbolo_runtime::server::serve(app).await
}
```

```mermaid
flowchart LR
    R["Demande"] --> P["Protections<br>d'Imbolo"]
    P --> M["Votre<br>middleware"]
    M --> D["Règle<br>d'accès"]
    D --> F["Votre<br>fonction"]
```

Il s'exécute à l'intérieur des protections : il voit seulement les demandes admises et ne peut pas retirer les limites, le contrôle de l'origine ou les en-têtes. `fw generate wiring` et `fw evolve` ne modifient pas ce fichier.

## Adresse du client

```mermaid
flowchart LR
    C["Client"] --> P["Serveur frontal"]
    P -- "X-Forwarded-For" --> A["Application"]
    A -- "adresse et jeton interne" --> S["Service extrait"]
```

`X-Forwarded-For` est ignoré, car n'importe qui peut l'écrire. Derrière un serveur frontal, indiquer son adresse dans `FW_TRUSTED_PROXIES`, plusieurs adresses étant séparées par des virgules. Sans ce réglage, tous les clients partagent les mêmes limites de débit, de demandes et de connexions. Un serveur déclaré ouvre autant de connexions que nécessaire et les garde aussi longtemps qu'il le souhaite : la limite de connexions et le délai des en-têtes lui reviennent. Un serveur oublié voit ses connexions inactives fermées après 75 secondes, et certaines demandes échouent.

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
2. Les limites sont tenues en mémoire par chaque processus : deux exemplaires comptent séparément.
3. Un attaquant qui dispose de nombreuses adresses obtient les limites de chacune : voir le [déni de service](#attaque-par-déni-de-service-ddos).
