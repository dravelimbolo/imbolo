# 026. Garder les fichiers joints dans la base du module

## Contexte

Une photo ou une pièce jointe accompagne un élément. Le disque d'un processus n'est pas partagé avec les autres, disparaît avec un conteneur et ne participe pas aux transactions. Un fichier reçu est aussi une entrée dangereuse : une page HTML nommée `photo.png` s'exécuterait avec la session du visiteur.

## Décision

1. Un fichier est dans la base du module, dans une table propre à chaque champ, reliée à l'élément. La base le supprime avec lui.
2. Il a ses propres URL. La création et la modification de l'élément restent en JSON et ne le touchent pas. Il est donc toujours facultatif.
3. Une liste lit le nom, le type et la taille, jamais le contenu.
4. Le type annoncé n'est pas cru. PNG, JPEG, GIF et WebP, reconnus à leurs premiers octets, s'affichent. Tout le reste se télécharge, SVG, HTML et PDF compris.
5. Un fichier a sa propre limite de taille, choisie d'après le type de l'envoi. Une application qui relaie vers un service peut ainsi l'appliquer sans connaître ses routes.
6. Le service donne accès aux fichiers par un trait, `FileStore`. Un autre stockage se branche à cet endroit.

## Conséquences

1. Aucun fichier orphelin, aucun volume à partager, et une seule sauvegarde.
2. Un module devenu un service emporte ses fichiers avec sa base.
3. Un fichier est lu en entier en mémoire. Ce choix convient à des photos et à des documents, pas à des vidéos.
4. La base grossit avec les fichiers. Au-delà de quelques dizaines de gigaoctets, prévoir un stockage d'objets.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Un dossier sur le disque | À partager entre processus, à sauvegarder à part, et des fichiers orphelins après chaque arrêt mal placé |
| Un stockage d'objets comme S3 | Un service de plus à installer pour la première photo |
| Le contenu en base64 dans le JSON | Un tiers de volume en plus, et des listes très lourdes |
| Croire le type envoyé par le navigateur | Celui qui envoie le fichier le choisit |
