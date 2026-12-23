# ADR 012 : Choisir l'interface séparément de l'architecture

Statut : acceptée. Date : 2026-12-23.

## Contexte

Certaines équipes veulent des pages rendues par le serveur, d'autres un client séparé, d'autres seulement une API. Ce choix ne dépend ni de l'organisation du code ni du déploiement.

## Décision

1. `fw.toml` décrit l'interface dans une liste, car plusieurs peuvent coexister. Sans section `interface`, le projet ne fournit que des API.
2. Les pages du serveur utilisent Askama : une syntaxe proche de Jinja, vérifiée à la compilation, avec un texte échappé par défaut.
3. Aucune syntaxe ne se fait passer pour celle de React, Vue ou Angular. Une équipe qui connaît l'un d'eux choisira le vrai client.
4. Les pages d'un module font partie de ses routes, sous `/<module>/pages`. Droits, relais et extraction fonctionnent donc comme pour l'API.
5. Gabarits, composants et styles appartiennent au développeur. `fw` ne tient à jour que le menu.
6. Toute l'apparence vient de `tokens.css`, un fichier de variables CSS que chaque interface peut lire.
7. Les pages fonctionnent sans JavaScript, sous une politique de sécurité qui interdit les scripts et les styles écrits dans la page.

```mermaid
flowchart TB
    T["tokens.css"] --> C["Composants"]
    C --> G["Gabarit de page"]
    G --> P["Pages de chaque module"]
    P --> S["Cas d'usage, les mêmes que l'API"]
```

## Conséquences

1. L'API et les pages partagent validation et droits.
2. Une page ne se modifie pas sans recompiler. `fw serve` le fait après chaque enregistrement.
3. Une correction des gabarits fournis n'atteint pas les projets déjà créés, car ces fichiers appartiennent au développeur.
