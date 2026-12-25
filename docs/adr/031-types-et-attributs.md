# 031. Décrire les champs par un type et des attributs

Statut : acceptée

## Contexte

`fw generate resource` connaissait six types. Une adresse électronique, un prix ou un statut devenaient de simples textes ou des nombres, et chaque projet écrivait ses propres contrôles.

## Décision

1. Un champ s'écrit `nom:type?,attribut,attribut=valeur`. Aucun de ces signes ne demande de guillemets dans un terminal, sauf `?`.
2. `email`, `url`, `phone`, `color`, `slug`, `longtext` et `choice` restent des textes dans le code et la base. Seuls changent le contrôle, la saisie et la description dans OpenAPI.
3. Les contrôles sont des fonctions de `imbolo_runtime::rule`, appelées dans le métier. Le projet garde une ligne lisible par champ et reçoit les corrections d'Imbolo.
4. Un nombre à virgule est un entier compté en unités, avec le nombre de chiffres dans son type : `Decimal<2>`. SQLite n'a pas de type décimal, et un nombre flottant perdrait des centimes.
5. L'unicité est un index de la base. La base nomme la colonne ou l'index refusé, ce qui donne l'erreur du champ. Vérifier avant d'écrire laisserait passer deux demandes simultanées.
6. `default` remplit le formulaire d'ajout. L'API demande toujours le champ.
7. Les attributs sont gardés dans un commentaire de la requête, comme les libellés.

```mermaid
flowchart LR
    C["courriel:email,unique"] --> R["Règle dans le métier"]
    C --> I["Index unique dans la base"]
    C --> S["Saisie type email"]
    C --> O["Format email dans OpenAPI"]
    R --> E["Erreur 422 sur le champ"]
    I --> F["Erreur 409 sur le champ"]
```

## Conséquences

1. Un choix est un texte contrôlé, pas une énumération Rust : ajouter une valeur ne change ni la base ni le type. En contrepartie, le compilateur ne vérifie pas que tous les cas sont traités.
2. Dans un outil SQL, un prix apparaît en centimes.
3. Les limites d'un `decimal` sont des nombres entiers dans la commande. Dans le code, elles acceptent aussi un `Decimal`.
4. Un projet créé avant cette décision reçoit les composants `Zone` et `ListeDeroulante` en les copiant d'un projet neuf, car ses composants lui appartiennent.
