# Bases de données et migrations

Chaque module possède sa base, ou ses propres tables. Il ne lit jamais celles d'un autre module.

| Base | Configuration |
|---|---|
| SQLite | Aucune : un fichier `<module>.sqlite` est créé dans `FW_DATA_DIR`, ou dans le dossier courant |
| PostgreSQL et MySQL | `FW_<MODULE>_DATABASE_URL` est obligatoire |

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

1. `build(database: DatabaseConnection, ...)`, qui reçoit la connexion ouverte par le câblage.
2. `migrations() -> Migrations`, la liste ordonnée des migrations.

`fw generate wiring` en déduit le programme `generated/migrate`. Deux modules peuvent partager une base, car chacun suit ses migrations dans la table `fw_migrations_<module>`.

## Tests

Les tests utilisent une base SQLite neuve à chaque lancement. `FW_AUTO_MIGRATE=1` y applique les migrations au démarrage. Cette variable est réservée aux tests et au développement.

## Limites

1. MySQL n'annule pas une migration interrompue au milieu : ses changements de structure ne sont pas transactionnels.
2. Un module PostgreSQL ou MySQL a besoin de son adresse pour lancer les tests, et ceux-ci écrivent dans cette base. `fw openapi` et `fw generate client` n'ouvrent aucune base.
