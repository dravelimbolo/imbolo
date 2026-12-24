# 023. Relier les ressources à l'intérieur d'un module

## Contexte

Presque toute application relie ses données : un article a une catégorie, une ligne a une commande. Mais un module doit pouvoir devenir un service avec sa propre base.

## Décision

1. Un lien vise une ressource du même module. La base le garantit par une clé étrangère.
2. Entre deux modules, on enregistre un identifiant et on passe par un contrat. `fw` refuse le lien et l'explique.
3. Le service vérifie que l'élément visé existe, pour donner une erreur sur le bon champ. La clé étrangère reste le dernier rempart.
4. Supprimer un élément encore employé est refusé. Rien n'est supprimé en cascade.
5. Le stockage lit les noms de toute une page en une requête par lien.
6. Une ressource ouverte à tous ne peut pas viser une ressource protégée : ses noms deviendraient publics.

## Conséquences

1. Extraire un module ne casse aucune clé étrangère.
2. La liste de choix est limitée à 500 éléments. Celui déjà choisi y figure toujours.
3. Les fichiers de la ressource visée ne sont pas modifiés.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Une clé étrangère entre modules | Elle interdirait de séparer leurs bases |
| Une jointure écrite dans chaque requête | Le code produit serait plus long, pour un gain faible sur une page de 20 lignes |
| La suppression en cascade | Une seule action pourrait effacer beaucoup de données sans prévenir |
