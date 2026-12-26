# 032. Relier plusieurs éléments à plusieurs autres

Statut : acceptée

## Contexte

Un article porte plusieurs étiquettes, et une étiquette sert à plusieurs articles. `fw` ne savait lier qu'un élément à un autre. Il fallait une ressource intermédiaire et ses propres écrans, même sans information à garder sur le lien.

## Décision

1. Le lien s'écrit `etiquettes:Etiquette,many`, du seul côté qui le modifie.
2. Une table de liaison garde les deux identifiants. Leur paire est la clé primaire : la base refuse un doublon.
3. L'API reçoit la liste complète dans `etiquettes_ids`, comme les autres champs. `PUT` remplace l'élément entier, il remplace donc aussi ses liens.
4. L'élément et ses liens s'écrivent dans la même transaction. Seuls les liens qui changent sont touchés : effacer une ligne absente ferait attendre deux créations simultanées sur MySQL.
5. Supprimer un article retire ses liens. Supprimer une étiquette encore posée est refusé, comme pour un lien simple.
6. Le formulaire montre des cases à cocher. Elles se lisent, se cochent au clavier et sans JavaScript.

```mermaid
flowchart LR
    F["Cases cochées"] --> A["etiquettes_ids : 1, 4"]
    A --> C["Contrôle : chaque étiquette existe"]
    C --> T["Transaction : article, puis liens"]
    T --> R["Réponse avec les noms"]
```

## Conséquences

1. Lire une page demande deux requêtes de plus par liste de liens, jamais une par ligne.
2. Deux personnes qui modifient le même article gardent la dernière liste envoyée, comme pour les autres champs.
3. Une liste compte 500 liens au plus, le nombre de choix proposés.
4. Un projet créé avant cette décision reçoit le composant `Cases` en le copiant d'un projet neuf.
