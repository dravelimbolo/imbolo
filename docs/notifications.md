# Notifications

```bash
fw add websocket
```

La commande demande le module `auth`, car un flux appartient toujours à une personne connectée. Elle crée le module `notifications`. Avec l'[interface](interface.md) `serveur`, les pages affichent aussi les messages reçus.

| URL | Accès | Rôle |
|---|---|---|
| `/notifications/flux` | Personne connectée | Recevoir les messages, par WebSocket |
| `POST /notifications` | Rôle `admin` | Prévenir un compte avec `recipient`, ou tout le monde sans lui |

Un message reçu a la forme `{"message": "La commande 42 est prête."}`.

## Prévenir depuis un autre module

Déclarer la dépendance dans `fw.toml` :

```toml
[modules.commandes]
database = "sqlite"
depend_de = ["notifications"]
```

Ajouter `notifications-contract.workspace = true` au `Cargo.toml` du module, puis le paramètre à `build` :

```rust
pub fn build(database: DatabaseConnection, notifications: Arc<dyn Notifications>) -> Module
```

Lancer `fw generate wiring`, puis appeler le contrat :

```rust
notifications.notify(Some(account), "La commande 42 est prête.".to_owned()).await?;
```

Ce code reste le même si `notifications` devient un service :

```mermaid
flowchart LR
    N["Navigateur"] <-- "WebSocket" --> A["Application"]
    A <-- "relais chiffré" --> S["Service notifications"]
    C["Module commandes"] -- "contrat" --> S
```

## Écrire son propre flux

Une route s'ajoute avec `socket`, et sa fonction reçoit `Upgrade` :

```rust
Routes::new().socket("/echo", Access::Authenticated, async |upgrade: Upgrade| {
    upgrade.run(async |mut socket| {
        while let Some(message) = socket.receive::<Question>().await {
            // Répondre avec socket.send(&reponse).await
        }
    })
})
```

Appeler `receive` en continu, même sans attendre de message : c'est ainsi que l'application remarque un client parti.

## Protections

| Règle | Valeur | Réglage |
|---|---|---|
| Origine et droits vérifiés avant l'ouverture | Toujours | `FW_TRUSTED_ORIGINS` pour un autre site |
| Droits vérifiés pendant la connexion | Toutes les 30 secondes | `FW_SOCKET_INTERVAL`, en secondes |
| Connexions ouvertes | 1 000 par processus, 20 par client | `FW_SOCKET_LIMIT` et `FW_SOCKET_LIMIT_PER_CLIENT` |
| Taille d'un message reçu | 64 Kio | Aucun |
| Messages reçus | 600 entre deux vérifications | Aucun |

Un serveur frontal doit transmettre les en-têtes `Upgrade` et `Connection`, et garder `Host`. S'il remplace `Host`, ajouter l'adresse publique à `FW_TRUSTED_ORIGINS`.

## À savoir

1. Un message n'est pas enregistré. Pour une information importante, l'écrire aussi en base ou l'envoyer par [message](messages.md).
2. Un client trop lent est déconnecté, puis se reconnecte sans les messages manqués.
3. Avec plusieurs exemplaires de l'application, chacun prévient seulement ses propres connexions.
