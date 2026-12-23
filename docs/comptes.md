# Comptes, sessions et rôles

```bash
fw add auth
fw migrate
```

| Requête | Effet | Accès |
|---|---|---|
| `POST /auth/inscription` | Créer un compte | Tous |
| `POST /auth/connexion` | Ouvrir une session | Tous |
| `POST /auth/deconnexion` | Fermer la session | Tous |
| `GET /auth/moi` | Lire son identité | Connecté |
| `PUT /auth/mot-de-passe` | Changer de mot de passe et fermer toutes ses sessions | Connecté |
| `POST /auth/double-authentification` | Obtenir le secret à enregistrer dans le téléphone | Connecté |
| `POST /auth/double-authentification/activation` | Activer avec un premier code, recevoir 10 codes de secours | Connecté |
| `POST /auth/double-authentification/retrait` | Retirer la protection, avec mot de passe et code | Connecté |
| `GET /auth/comptes` | Lister les comptes | Rôle `admin` |
| `PUT /auth/comptes/{id}/roles` | Remplacer les rôles d'un compte | Rôle `admin` |

## Premier administrateur

Définir `FW_ADMIN_EMAIL` et `FW_ADMIN_PASSWORD`, puis se connecter avec ces valeurs. Le compte est créé à la première connexion. Un compte existant n'est jamais modifié. Retirer ensuite ces deux variables.

## Double authentification

La connexion demande alors un champ `code` : celui du téléphone, ou un code de secours. Un code ne sert qu'une fois, même si deux connexions arrivent ensemble. Les codes de secours sont affichés une seule fois et seule leur empreinte est stockée.

## Où est vérifiée l'identité

```mermaid
sequenceDiagram
    participant N as Navigateur
    participant A as Application avec auth
    participant S as Service extrait
    N->>A: requête et cookie
    A->>S: requête relayée
    S->>A: authenticate, avec le jeton interne
    A-->>S: identité et rôles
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
| Échecs de connexion | 5 par minute pour un compte depuis une adresse, 20 par minute depuis une adresse |

Les règles sensibles sont dans la crate `fw-auth` : une correction profite au projet dès la mise à jour. Le module `modules/auth` appartient au développeur, qui y règle la durée des sessions et l'ouverture des inscriptions.

## Limites

1. L'adresse électronique n'est pas confirmée, faute d'envoi de messages avant le jalon J6.
2. L'inscription révèle qu'une adresse est déjà utilisée. La connexion ne le révèle pas.
3. Les échecs de connexion sont comptés en mémoire, par processus.
4. Le secret du téléphone est lisible dans la base, car il faut le relire pour vérifier un code. Protéger les accès et les sauvegardes de la base.
