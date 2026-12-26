# Décisions d'architecture

| Numéro | Décision | Statut |
|---|---|---|
| [001](001-deux-axes.md) | Deux axes d'architecture indépendants | Acceptée |
| [002](002-propriete-des-fichiers.md) | Séparer le code généré du code manuel | Acceptée |
| [003](003-contrats-par-traits.md) | Relier les modules par des traits | Acceptée |
| [004](004-transactions-entre-modules.md) | Rendre explicites les transactions entre modules | Acceptée |
| [005](005-seaorm.md) | Utiliser SeaORM derrière les repositories | Acceptée |
| [006](006-evolution-sur-branche.md) | Exécuter une évolution sur une branche dédiée | Acceptée |
| [007](007-donnees.md) | Traiter les données séparément du code | Acceptée |
| [008](008-briques-techniques.md) | Choisir des briques Rust éprouvées | Acceptée |
| [009](009-organisations-du-code.md) | Organisations du code et frontière du monolithe | Acceptée |
| [010](010-evenements.md) | Livrer les événements depuis la base du module | Acceptée |
| [011](011-tls-mutuel.md) | Chiffrer les échanges entre processus avec une identité par service | Acceptée |
| [012](012-interface.md) | Choisir l'interface séparément de l'architecture | Acceptée |
| [013](013-messages.md) | Confirmer l'adresse avant de créer le compte | Acceptée |
| [014](014-websocket.md) | Vérifier les droits pendant toute une connexion WebSocket | Acceptée |
| [015](015-clients.md) | Servir le client séparé depuis l'application | Acceptée |
| [016](016-themes.md) | Changer de thème sans toucher aux écrans | Acceptée |
| [017](017-modules-partages.md) | Partager un module sans format de plugin | Acceptée |
| [018](018-gabarits-vue-inertia.md) | Ne pas fournir de gabarits Vue ni Inertia côté serveur | Complétée par 019 |
| [019](019-syntaxe-vue.md) | Traduire la syntaxe de Vue pour Askama | Acceptée |
| [020](020-dates.md) | Enregistrer les heures en UTC et refuser une heure ambiguë | Acceptée |
| [021](021-langues.md) | Traduire à la sortie, avec la phrase comme clé | Acceptée |
| [022](022-preferences.md) | Garder la langue et le fuseau dans le compte, les porter par cookie | Acceptée |
| [023](023-relations.md) | Relier les ressources à l'intérieur d'un module | Acceptée |
| [024](024-recherche.md) | Chercher, trier et filtrer sans langage de requête | Acceptée |
| [025](025-taches.md) | Confier les tâches à la base du module | Acceptée |
| [026](026-fichiers.md) | Garder les fichiers joints dans la base du module | Acceptée |
| [027](027-mesures.md) | Mesurer les demandes sur une adresse à part | Acceptée |
| [028](028-cache.md) | Donner un cache en mémoire, sans rien garder par défaut | Acceptée |
| [029](029-exemples.md) | Remplir les tables par le code du module | Acceptée |
| [030](030-version-de-l-api.md) | Servir l'API sous /api/v1 | Acceptée |
| [031](031-types-et-attributs.md) | Décrire les champs par un type et des attributs | Acceptée |
| [032](032-plusieurs-a-plusieurs.md) | Relier plusieurs éléments à plusieurs autres par une table de liaison | Acceptée |
| [033](033-mongodb.md) | Garder un module dans MongoDB | Acceptée |
| [034](034-journal.md) | Noter les actions à la règle d'accès | Acceptée |
