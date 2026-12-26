# Comptes, sessions, groupes et droits

```bash
fw migrate
fw superuser
```

Un projet créé avec `fw new` a déjà ses comptes. `fw add auth` les ajoute à un projet créé avec `--no-auth`, `--interface aucun` ou un client séparé.

| Requête | Effet | Accès |
|---|---|---|
| `GET /api/v1/auth/inscription` | Savoir si chacun peut créer son compte | Tous |
| `POST /api/v1/auth/inscription` | Créer son compte, si l'inscription est ouverte | Tous |
| `POST /api/v1/auth/connexion` | Ouvrir une session | Tous |
| `POST /api/v1/auth/deconnexion` | Fermer la session | Tous |
| `GET /api/v1/auth/moi` | Lire son identité | Connecté |
| `GET /api/v1/auth/preferences` | Lire sa langue et son fuseau | Connecté |
| `PUT /api/v1/auth/preferences` | Choisir sa langue et son fuseau | Connecté |
| `PUT /api/v1/auth/mot-de-passe` | Changer de mot de passe et fermer toutes ses sessions | Connecté |
| `POST /api/v1/auth/double-authentification` | Obtenir le secret à enregistrer dans le téléphone | Connecté |
| `POST /api/v1/auth/double-authentification/activation` | Activer avec un premier code, recevoir 10 codes de secours | Connecté |
| `POST /api/v1/auth/double-authentification/retrait` | Retirer la protection, avec mot de passe et code | Connecté |
| `GET /api/v1/auth/externe` | Lister les fournisseurs externes | Public |
| `GET /auth/externe/{fournisseur}` | Partir vers le fournisseur | Public |
| `GET /api/v1/auth/externe/liaisons` | Lister les fournisseurs reliés à son compte | Connecté |
| `POST /api/v1/auth/externe/{fournisseur}/liaison` | Relier le fournisseur au compte ouvert, avec mot de passe et code, rend l'adresse à ouvrir | Connecté |
| `POST /api/v1/auth/externe/{fournisseur}/retrait` | Retirer un fournisseur, avec mot de passe et code | Connecté |
| `GET /auth/externe/{fournisseur}/retour` | Terminer la connexion au retour | Public |
| `GET /api/v1/auth/comptes` | Lister les comptes | Rôle `admin` |
| `POST /api/v1/auth/comptes` | Créer le compte d'une autre personne | Rôle `admin` |
| `GET /api/v1/auth/comptes/{id}` | Lire un compte et l'origine de ses droits | Rôle `admin` |
| `PUT /api/v1/auth/comptes/{id}/roles` | Remplacer les groupes et les rôles d'un compte | Rôle `admin` |
| `PUT /api/v1/auth/comptes/{id}/droits` | Remplacer les droits propres à un compte | Rôle `admin` |
| `DELETE /api/v1/auth/comptes/{id}` | Supprimer le compte d'une autre personne | Rôle `admin` |
| `GET /api/v1/auth/journal` | Lire le journal de l'administration | `administration.ouvrir` |
| `POST /api/v1/auth/journal` | Noter une action en son propre nom | `administration.ouvrir` |
| `GET /api/v1/auth/droits` | Lister les droits que le code demande | Rôle `admin` |
| `GET` et `POST /api/v1/auth/groupes` | Lister et créer les groupes | Rôle `admin` |
| `PUT /api/v1/auth/groupes/{nom}/droits` | Remplacer les droits d'un groupe | Rôle `admin` |
| `DELETE /api/v1/auth/groupes/{nom}` | Supprimer un groupe | Rôle `admin` |

Les listes des comptes et des groupes acceptent `page`, `size` et `search`, et annoncent leur total dans l'en-tête `x-total-count` :

```http
GET /api/v1/auth/comptes?search=exemple.fr&page=0&size=20
```

Le journal accepte aussi `resource`, `element`, `action` et `mine=true`. Un administrateur lit tout. Une autre personne lit ses propres actions, ou celles d'une ressource dont elle a le droit `voir`. Quand tous lisent une ressource, ce droit n'existe pas : un autre droit sur elle suffit.

Avec l'[envoi de messages](messages.md), l'inscription demande seulement l'adresse, et deux requêtes s'ajoutent :

| Requête | Effet | Accès |
|---|---|---|
| `POST /api/v1/auth/mot-de-passe/oubli` | Recevoir un lien | Tous |
| `POST /api/v1/auth/mot-de-passe/choix` | Choisir un mot de passe avec le jeton du lien | Porteur du lien |

## Pages

Si le projet a l'[interface](interface.md) `serveur`, `fw add auth` ajoute aussi les pages, qui fonctionnent sans JavaScript.

| Page | Contenu |
|---|---|
| `/auth/pages/connexion` | Connexion, puis retour à la page demandée |
| `/auth/pages/inscription` | Création de son compte, si l'inscription est ouverte |
| `/auth/pages/compte` | Compte, sécurité et fournisseurs externes |
| `/auth/pages/liaison/{fournisseur}` et `/retrait` | Relier ou retirer un fournisseur, après confirmation du mot de passe |
| `/auth/pages/preferences` | Langue et fuseau |
| `/auth/pages/mot-de-passe` | Changement de mot de passe |
| `/auth/pages/mot-de-passe/oubli` et `/choix` | Mot de passe oublié, avec l'envoi de messages |
| `/auth/pages/double-authentification` | Activation avec un code QR, puis codes de secours |

Les comptes des autres personnes, les groupes et leurs droits se gèrent dans l'[administration](administration.md), ajoutée par `fw add admin`.

Les gabarits sont dans `modules/auth/templates`. Un mot de passe refusé n'est jamais réaffiché.

## Qui peut avoir un compte

L'inscription est fermée dans un projet neuf : un administrateur crée les comptes. Avec l'envoi de messages, il donne seulement l'adresse, et la personne choisit son mot de passe avec le lien reçu.

Pour laisser chacun s'inscrire, écrire `open_registration: true` dans `modules/auth/src/lib.rs`. Une personne inscrite n'a aucun droit au départ. Elle lit seulement ce que protège `Access::Authenticated` : voir les [droits d'accès](securite.md).

## Premier administrateur

```bash
fw superuser
fw superuser --email vous@exemple.fr
```

La commande demande l'adresse et deux fois le mot de passe, sans l'afficher. Un script donne le mot de passe sur l'entrée, jamais en argument : un argument reste visible dans l'historique et la liste des processus. Si le compte existe, la commande propose de lui donner le rôle `admin` sans toucher à son mot de passe. `--promote` répond oui.

En production, `fw` est absent. Le programme de migration contient la même commande :

```bash
docker compose run --rm migrations migrate superuser
```

Sans accès à un terminal, une autre voie existe. Définir `FW_ADMIN_EMAIL` et `FW_ADMIN_PASSWORD`, puis se connecter avec ces valeurs. Le compte est créé à la première connexion ou inscription, avant de l'examiner : personne ne peut prendre cette adresse avant. Un compte existant n'est jamais modifié. Retirer ensuite ces deux variables.

## Groupes et droits

Un droit porte sur un élément et une action, comme `catalogue.produits.ajouter`. Un groupe réunit des droits.

```mermaid
flowchart LR
    G1["Groupe vendeurs<br>voir, ajouter"] --> P["Awa"]
    D["Droit propre<br>modifier"] --> P
    P --> R["voir, ajouter<br>et modifier"]
```

| Notion | Ce que c'est | Qui la définit |
|---|---|---|
| Droit | Ce que le code demande : `Access::Permission("catalogue.produits.ajouter")` | Le développeur |
| Groupe | Un ensemble de droits, donné à plusieurs personnes | L'administrateur |
| Droit propre | Un droit donné à une seule personne, en plus de ses groupes | L'administrateur |
| Rôle `admin` | Tous les droits, et la gestion des comptes, groupes et droits | `fw superuser` ou un administrateur |

`fw generate resource` écrit les quatre droits d'une ressource : `voir`, `ajouter`, `modifier` et `supprimer`. Pour un droit de plus, l'écrire dans une route puis lancer `fw generate wiring` : il apparaît dans la grille.

```rust
.post("/{id}/publication", Access::Permission("catalogue.produits.publier"), publish)
```

`fw generate wiring` relève ces droits dans le code des modules et les écrit dans `modules/auth/src/permissions.rs`. Seul un texte écrit dans l'appel est relevé, pas une constante. L'administrateur ne peut accorder que des droits de cette liste.

Un droit accordé ou retiré s'applique dès la demande suivante, sans nouvelle connexion. Dans une page, `frame.can("catalogue.produits.ajouter")` montre ou cache une action. Dans un client, `can(session, "catalogue.produits.ajouter")` fait de même. L'API vérifie toujours.

Un groupe est aussi un rôle : ses membres passent `Access::Role("vendeurs")`. Créer un groupe qui porte le nom d'un rôle existant donne donc ses droits aux comptes qui l'ont déjà. Supprimer un groupe retire ce rôle à tous ses membres.

## Double authentification

La connexion demande alors un champ `code` : celui du téléphone, ou un code de secours. Un code ne sert qu'une fois, même si deux connexions arrivent ensemble. Les codes de secours sont affichés une seule fois et seule leur empreinte est stockée.

L'activation ferme les autres sessions du compte. Après 20 codes faux en une heure, d'où qu'ils viennent, les codes du téléphone sont suspendus pour ce compte. Les codes de secours restent acceptés. Seule une personne qui connaît le mot de passe peut en arriver là : le journal le signale, et il faut alors changer ce mot de passe.

## Connexion par un fournisseur externe

`google`, `gitlab` et `github` sont connus. Tout autre nom désigne un fournisseur OpenID Connect, dont il faut donner l'émetteur.

| Variable | Rôle |
|---|---|
| `FW_AUTH_PROVIDERS` | Noms séparés par des virgules, par exemple `google,entreprise` |
| `FW_PUBLIC_URL` | Adresse de l'application vue par les navigateurs |
| `FW_AUTH_<NOM>_CLIENT_ID` | Identifiant donné par le fournisseur |
| `FW_AUTH_<NOM>_CLIENT_SECRET` | Secret donné par le fournisseur |
| `FW_AUTH_<NOM>_ISSUER` | Émetteur, pour un fournisseur inconnu |

L'adresse de retour à déclarer chez le fournisseur est `<FW_PUBLIC_URL>/auth/externe/<nom>/retour`. Elle ne porte pas de version : le fournisseur la connaît, et une nouvelle version de l'API ne doit pas la changer.

Un compte existant n'est jamais relié sur la seule foi de son adresse électronique. La personne se connecte d'abord à son compte, puis demande la liaison. Suivre un simple lien ne relie jamais rien. Une liaison ouvre ensuite le compte sans mot de passe : le mot de passe est donc demandé pour la créer et pour la retirer. Changer de mot de passe annule les liaisons commencées, mais garde celles qui existent : les vérifier dans la page du compte.

Le fournisseur doit placer `email` et `email_verified` dans le jeton d'identité pour créer un compte. Certains ne le font pas : la création est alors refusée.

La connexion externe ne demande pas le code de double authentification : cette vérification revient au fournisseur. Un compte créé ainsi n'a pas de mot de passe connu, donc il ne peut ni le changer, ni activer la double authentification, ni relier un autre fournisseur ici. Avec l'envoi de messages, « Mot de passe oublié » permet d'en choisir un.

## Où est vérifiée l'identité

```mermaid
sequenceDiagram
    participant N as Navigateur
    participant A as Application avec auth
    participant S as Service extrait
    N->>A: requête et cookie
    A->>S: requête relayée
    S->>A: authenticate, avec le jeton interne
    A-->>S: identité, rôles et droits
    S-->>N: réponse, ou refus 401 ou 403
```

Chaque processus vérifie les droits lui-même. Appeler un service sans passer par l'application ne contourne donc rien. Si l'identité est injoignable, l'accès est refusé.

## Choix de sécurité

| Élément | Choix |
|---|---|
| Mot de passe | Argon2id, 12 caractères au moins |
| Jeton de session | 256 bits aléatoires, seule son empreinte est stockée |
| Cookie | `HttpOnly`, `SameSite=Lax`, `Secure` et préfixe `__Host-` hors développement |
| Durée d'une session | 7 jours |
| Échecs de connexion | 5 par minute pour un compte depuis une adresse, 20 par minute depuis une adresse, inscriptions par message comprises. Pour un bureau qui partage une adresse, changer cette seconde limite avec `FW_LOGIN_LIMIT` |
| Inscriptions et départs vers un fournisseur | 20 par minute depuis une adresse, avec la même variable |
| Codes faux | 20 par heure pour un compte, toutes adresses confondues |

Les règles sensibles sont dans la crate `imbolo-auth` : une correction profite au projet dès la mise à jour. Le module `modules/auth` appartient au développeur, qui y règle la durée des sessions et l'ouverture des inscriptions.

## Limites

1. Sans `fw add mail`, l'adresse électronique n'est pas confirmée et un mot de passe oublié est perdu.
2. Sans `fw add mail`, l'inscription révèle qu'une adresse est déjà utilisée. La connexion ne le révèle pas.
3. Les écrans d'administration sont des pages du serveur. Un projet avec un client React, Vue ou Angular gère les groupes par l'API.
4. Les échecs de connexion et les codes faux sont comptés en mémoire, par processus. Un redémarrage les oublie.
4. Le secret du téléphone est lisible dans la base, car il faut le relire pour vérifier un code. Protéger les accès et les sauvegardes de la base.
