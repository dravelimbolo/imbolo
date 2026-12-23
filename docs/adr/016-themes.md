# ADR 016 : Changer de thème sans toucher aux écrans

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une équipe veut choisir l'apparence de son projet, puis en changer. Les écrans lui appartiennent : aucune commande ne doit les réécrire.

## Décision

1. Les écrans emploient des composants et des classes dont les noms ne dépendent pas du thème.
2. Un thème remplit `tokens.css`, avec les mêmes variables que les autres. Il peut aussi fournir les styles d'une bibliothèque et ses propres composants.
3. `fw theme` remplace un fichier seulement s'il est identique à celui fourni. Sinon, rien ne change et la commande nomme les fichiers concernés.
4. Le contrôle des contrastes fourni aux projets est aussi appliqué à chaque thème de `fw`.
5. Une bibliothèque qui crée des styles reçoit une valeur à usage unique, placée dans la page par l'application. Sans emplacement prévu dans la page, la politique la plus stricte s'applique. `unsafe-inline` n'est jamais employé.

## Conséquences

1. Un projet dont `tokens.css` a été personnalisé change de thème à la main.
2. Un nouveau thème doit définir toutes les variables, y compris pour le mode sombre.
3. Le code des composants Material existe en trois versions, une par client. Les mêmes tests d'écran les vérifient.
