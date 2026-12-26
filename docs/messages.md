# Messages

```bash
fw add mail
```

La commande s'utilise avant ou après `fw add auth`. Le module `auth` reçoit alors un `Mailer` : l'adresse est confirmée avant la création du compte, et un mot de passe oublié peut être remplacé.

## Réglages

| Variable | Rôle | Exemple |
|---|---|---|
| `FW_MAIL_URL` | Serveur d'envoi | `smtps://nom:secret@smtp.exemple.fr` |
| `FW_MAIL_FROM` | Expéditeur | `Boutique <bonjour@exemple.fr>` |
| `FW_PUBLIC_URL` | Début des liens | `https://exemple.fr` |

En production, l'application refuse de démarrer si une valeur manque ou si la connexion au serveur n'est pas chiffrée. Pour le port 587, écrire `smtp://…:587?tls=required`.

En développement, sans `FW_MAIL_URL`, chaque message est écrit dans le dossier `messages`. Les tests font toujours ainsi : aucun message réel ne part.

## Créer un compte ou remplacer un mot de passe

```mermaid
sequenceDiagram
    participant P as Personne
    participant A as Application
    participant M as Messagerie
    P->>A: adresse électronique
    A-->>P: même réponse, compte existant ou non
    A->>M: lien valable une heure
    M-->>P: lien
    P->>A: jeton du lien et mot de passe choisi
    A-->>P: compte créé ou mot de passe remplacé
```

| Règle | Effet |
|---|---|
| Le compte est créé après l'ouverture du lien | Personne ne réserve l'adresse d'une autre |
| Un lien sert une fois et seule son empreinte est stockée | Lire la base ne donne aucun lien |
| Ouvrir le lien ne l'utilise pas | Un antivirus peut le visiter avant la personne |
| Un nouveau mot de passe ferme toutes les sessions | Un intrus est déconnecté |
| La double authentification reste demandée | Lire la messagerie ne suffit pas |
| 3 messages par minute vers une adresse | La boîte n'est pas inondée |

Sans pages, régler `password_page` dans `modules/auth/src/lib.rs` : c'est la page de votre client qui lit `jeton` et l'envoie à `POST /api/v1/auth/mot-de-passe/choix`.

## Envoyer un message depuis un module

```rust
pub fn build(database: DatabaseConnection, mailer: Mailer) -> Module { … }

mailer.send_later(Message {
    to: "ada@exemple.fr".to_owned(),
    subject: "Commande expédiée".to_owned(),
    text: format!("Suivi : {}", mailer.link("/commandes/12")),
});
```

Ajouter `imbolo-mail.workspace = true` aux dépendances du module, puis lancer `fw generate wiring`. `send` attend la réponse du serveur, `send_later` ne fait pas attendre et essaie trois fois.

## Limites

1. Un message en attente est perdu si l'application s'arrête. La personne peut en demander un autre.
2. Les messages sont en texte simple. Ceux des comptes ne se personnalisent pas encore.
3. Les limites sont comptées en mémoire, par processus.
