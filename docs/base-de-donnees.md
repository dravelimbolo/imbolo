# Bases de données et migrations

Chaque module possède sa base, ou ses propres tables. Il ne lit jamais celles d'un autre module.

| Base | Configuration |
|---|---|
| SQLite | Aucune : un fichier `<module>.sqlite` est créé dans `FW_DATA_DIR`, ou dans le dossier courant |
| PostgreSQL et MySQL | `FW_<MODULE>_DATABASE_URL` est obligatoire |
| MongoDB | `FW_<MODULE>_DATABASE_URL` est obligatoire, comme `mongodb://127.0.0.1:27017/boutique` |

L'adresse doit correspondre à la base déclarée dans `fw.toml`. Elle n'est jamais affichée, car elle contient un mot de passe.

## Connexion chiffrée

La connexion est chiffrée si le serveur le propose, sans réglage. Avec une base sur une autre machine, l'exiger et vérifier le certificat dans l'adresse :

| Exigence | PostgreSQL | MySQL |
|---|---|---|
| Chiffrer | `?sslmode=require` | `?ssl-mode=REQUIRED` |
| Chiffrer et vérifier le serveur | `?sslmode=verify-full` | `?ssl-mode=VERIFY_IDENTITY` |
| Autorité propre à l'entreprise | `&sslrootcert=/chemin/ca.pem` | `&ssl-ca=/chemin/ca.pem` |

## Commandes

| Commande | Effet |
|---|---|
| `fw migrate` | Applique les migrations en attente de tous les modules |
| `fw migrate status` | Affiche leur état, sans rien modifier |
| `fw migrate down --module <nom> --steps <n>` | Annule les dernières, après confirmation |

Une annulation peut supprimer des données. Elle demande une confirmation, ou `--yes` dans un script.

## Conventions

Un module qui utilise une base expose deux éléments dans `lib.rs` :

1. `build(database: DatabaseConnection, ...)`, ou `build(database: Database, ...)` avec MongoDB, qui reçoit la connexion ouverte par le câblage.
2. `migrations() -> Migrations`, la liste ordonnée des migrations.

`fw generate wiring` en déduit le programme `generated/migrate`. Deux modules peuvent partager une base, car chacun suit ses migrations dans la table `fw_migrations_<module>`.

## Un module dans MongoDB

MongoDB range des documents au lieu de lignes. Il se choisit pour un module entier, à sa création :

```bash
fw generate resource Mesure capteur:text valeur:decimal prise:datetime --module mesures --database mongodb
```

Seul le stockage change. Les règles métier, le service, l'API, les pages, l'administration et les clients sont les mêmes qu'avec une base SQL.

```mermaid
flowchart LR
    A["Service"] --> B["Trait<br>MesureRepository"]
    B --> C["Stockage<br>du module"]
    C --> D["MongoDB"]
    E["Module auth"] --> F["SQLite, PostgreSQL<br>ou MySQL"]
```

| Sujet | Avec MongoDB |
|---|---|
| Identifiant | Un entier dans `_id`, donné par la collection `fw_counters` |
| Valeur facultative absente | Le champ n'est pas écrit dans le document |
| `unique` et `index` | Des index de la collection. Plusieurs éléments peuvent ne pas avoir la valeur unique |
| Nombre à virgule | Un entier, comme en SQL : 12,50 devient 1250 |
| Moment | Le type date de MongoDB, en UTC |
| Migrations | Suivies dans `fw_migrations_<module>`, avec les mêmes commandes |

Le stockage emploie `imbolo_data::mongo` : `Items` lit et écrit une collection, `Filter` décrit les critères. `Items::collection` donne la collection du pilote pour une demande particulière.

Une migration est un type qui répond au trait `Migration`. Elle doit pouvoir recommencer sans dommage, car MongoDB n'annule pas un changement interrompu :

```rust
struct IndexCapteur;

#[async_trait]
impl Migration for IndexCapteur {
    fn name(&self) -> &'static str {
        "m20270110_090000_index_capteur"
    }

    async fn up(&self, database: &Database) -> mongo::Result<()> {
        mongo::create(database, COLLECTION, &[Index::plain("capteur")]).await
    }

    async fn down(&self, database: &Database) -> mongo::Result<()> {
        let items = database.collection::<Document>(COLLECTION);
        items.drop_index("index_capteur").await
    }
}
```

`mongo::create` garde une collection qui existe déjà et ajoute seulement les index qui manquent.

`mongodb+srv://` et `?tls=true` chiffrent la connexion et vérifient le serveur.

Ces éléments demandent encore une base SQL. `fw` les refuse avant toute écriture :

1. Les liens entre ressources, simples ou multiples.
2. Les fichiers joints.
3. Les exemples de `fw demo`.
4. Les comptes, les notifications, les événements et les tâches.

Le déploiement généré emploie MongoDB 7.0. La version 8.0 refuse de démarrer sur les noyaux Linux 6.19 à 7.0.13, à cause d'une incompatibilité connue de MongoDB.

## Tests

Les tests utilisent une base SQLite neuve à chaque lancement. `FW_AUTO_MIGRATE=1` y applique les migrations au démarrage. Cette variable est réservée aux tests et au développement.

## Limites

1. MySQL n'annule pas une migration interrompue au milieu : ses changements de structure ne sont pas transactionnels.
2. Un module PostgreSQL, MySQL ou MongoDB a besoin de son adresse pour lancer les tests, et ceux-ci écrivent dans cette base. `fw openapi` et `fw generate client` n'ouvrent aucune base.
