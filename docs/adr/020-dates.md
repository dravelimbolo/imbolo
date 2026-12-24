# 020. Dates et fuseaux

## Contexte

Une date peut désigner un jour ou un moment. Les trois bases enregistrent les heures différemment, et une page envoie une heure sans fuseau.

## Décision

1. Deux types : `date`, un jour sans fuseau, et `datetime`, un moment en UTC.
2. L'heure va dans une colonne sans fuseau, en UTC et à la seconde. Le type avec fuseau de MySQL s'arrête en 2038, celui de PostgreSQL dépend de la session, et MySQL arrondit les fractions.
3. L'API refuse une heure sans fuseau. Seule la lecture d'un formulaire en ajoute un : celui du projet.
4. Le fuseau est placé sur les routes au démarrage, à partir de `fw.toml`. Aucun réglage global ne change pendant l'exécution.
5. Une heure supprimée ou répétée par un changement d'heure est refusée. En choisir une décalerait d'une heure, sans avertir, un élément modifié pour une autre raison.
6. La base mondiale des fuseaux est incluse dans le programme : l'image Docker ne la contient pas.

## Conséquences

1. Une valeur relue est identique sur toutes les bases.
2. Le domaine emploie `imbolo_runtime::time`, sans dépendre d'une base ni du web.
3. Une nouvelle règle de fuseau demande de mettre à jour `jiff`, si le système ne fournit pas la sienne.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Un entier de secondes | Illisible dans la base et inutilisable par ses fonctions de dates |
| L'heure locale avec son fuseau | Utile aux rendez-vous futurs, mais deux colonnes à garder cohérentes. À ajouter comme troisième type si le besoin apparaît |
| Le fuseau du serveur | Le résultat change avec la machine |
