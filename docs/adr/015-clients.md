# ADR 015 : Servir le client séparé depuis l'application

Statut : acceptée. Date : 2026-12-23.

## Contexte

Un client React, Vue ou Angular est souvent placé sur un autre domaine. Il faut alors autoriser les requêtes entre sites et ranger un jeton dans le navigateur. Ses types, écrits à la main, s'éloignent aussi de l'API.

## Décision

1. L'application sert le client sous `/app/`, à la même origine que l'API. Les pages du serveur gardent leurs adresses. Sans elles, `/` conduit au client.
2. Les fichiers sont lus dans un dossier au démarrage. Compiler l'application ne demande pas Node.
3. Les types viennent de la description OpenAPI, produite par les routes. `openapi.json` est enregistré dans Git : le client se construit sans lancer l'application.
4. Hey API écrit ces types. Il est libre, fonctionne avec les trois frameworks et n'ajoute aucune dépendance au navigateur. Sa version est fixée.
5. Les styles restent dans `interface/styles` pour toutes les interfaces.
6. Chaque client emploie les outils habituels de son framework, sans couche propre à `fw`.

## Conséquences

1. La politique de sécurité du navigateur reste stricte. Seul le thème `material` autorise des styles créés par le client, avec une valeur à usage unique, voir l'[ADR 016](016-themes.md).
2. Extraire un module ne change ni `openapi.json` ni le client.
3. Un projet a un seul client séparé.
4. Les dépendances npm demandent leur propre audit, ajouté à `fw check` et à la CI.
