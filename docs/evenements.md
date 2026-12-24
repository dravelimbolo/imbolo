# Événements

Un module annonce un fait, les autres y réagissent sans qu'il les attende. Le projet doit être en `evenementiel` ou en `microservices`. Voir la [décision](adr/010-evenements.md).

## Annoncer

L'événement se déclare dans `contracts/commandes/src/lib.rs`, seul endroit que l'abonné peut lire :

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandePassee {
    pub reference: String,
    pub quantite: i64,
}

impl Event for CommandePassee {
    const NAME: &'static str = "commandes.passee";
}
```

`build` reçoit `imbolo_data::events::Events`. Le stockage enregistre l'événement dans la transaction qui écrit la donnée :

```rust
let transaction = self.database.begin().await.map_err(failed)?;
let saved = row(content).insert(&transaction).await.map_err(failed)?;
self.events.record(&transaction, &event).await?;
transaction.commit().await.map_err(failed)?;
```

Pour une ressource créée par `fw generate resource`, ajouter le paramètre `events: Events` à sa fonction `repository`, puis lancer `fw generate wiring` : le câblage le transmet.

## Réagir

L'abonné déclare qui il écoute dans `fw.toml` :

```toml
[modules.stock]
database = "sqlite"
ecoute = ["commandes"]
```

Sa réaction écrit dans la transaction reçue, validée en même temps que le reçu :

```rust
#[async_trait]
impl Handler<CommandePassee> for SortieDeStock {
    async fn handle(&self, event: CommandePassee, transaction: &DatabaseTransaction) -> Result<()> { ... }
}
```

`build` rend les abonnements dans le champ `subscriptions` :

```rust
subscriptions: Subscriptions::new("stock", database).on(SortieDeStock),
```

## Reprises

| Réponse de l'abonné | Suite |
|---|---|
| Succès | L'événement est retiré de la file |
| Indisponible | Nouvel essai après 1 seconde, puis 2, 4, jusqu'à 5 minutes, sans limite de nombre |
| Refus | Mêmes délais, puis mise de côté au dixième refus, sans compter les pannes, avec une ligne dans le journal |

Après correction, une livraison mise de côté se relance dans la base de l'émetteur :

```sql
UPDATE fw_outbox SET failed = FALSE, attempts = 0, refusals = 0, next_attempt = 0 WHERE failed;
```

## Entre deux services

Extraire l'émetteur ou l'abonné ne change ni le code ni les garanties. La livraison passe alors par l'adresse interne de l'abonné, chiffrée et réservée aux processus prévus :

```mermaid
flowchart LR
    C["Service commandes"] --> O[("fw_outbox")]
    O --> L["Tâche de livraison"]
    L -- "POST /_evenements/stock" --> S["Service stock"]
    S --> I[("fw_inbox et effet")]
```

Si l'abonné est arrêté, les événements attendent dans la base de l'émetteur et partent à son retour, même si l'émetteur a redémarré entre-temps.

## À savoir

1. L'effet arrive après un court délai : un test attend le résultat, dans une limite de temps.
2. L'ordre des événements n'est pas garanti.
3. Une action hors de la base, comme un e-mail, peut se répéter si le processus s'arrête au mauvais moment.
4. Un module qui s'abonne ne reçoit pas les événements passés.
5. Le nom d'un événement ne change pas, et un nouveau champ doit être facultatif, car des événements anciens peuvent attendre.
6. Un événement est limité à 65 535 octets, taille acceptée par les trois bases. Au-delà, y mettre un identifiant.
7. La table `fw_inbox` garde un reçu par événement et n'est pas purgée.
