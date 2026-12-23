# ADR 018 : Ne pas fournir de gabarits Vue ni Inertia côté serveur

Statut : complétée par l'[ADR 019](019-syntaxe-vue.md). Date : 2026-12-23.

## Contexte

Certaines équipes connaissent Vue ou Inertia et aimeraient garder leurs habitudes dans les pages du serveur. Trois outils Rust ont été essayés avec la même liste de produits, dont un nom contenait du code malveillant.

## Résultats

| Question | Askama 0.16, employé par `fw` | prevue 0.4.0 | Van 0.1.32 |
|---|---|---|---|
| Une faute dans un nom de variable est signalée | À la compilation | Non, la page affiche un vide | Non, la page affiche l'expression |
| Le HTML d'une donnée est neutralisé | Oui | Oui | Pas toujours |
| Une page de 20 lignes | 1,4 µs | 118 µs | 1,8 ms |
| Une expression est évaluée par | Rust | Un moteur JavaScript embarqué | Un moteur propre |

Avec Van, une donnée n'est plus neutralisée dès qu'elle contient `{{`, dans une boucle ou non. Une personne pourrait donc faire exécuter un script chez les autres visiteurs.

La page produite par axum-inertia 0.10.0 neutralise bien les données et fonctionne avec Axum 0.8. Elle place cependant ses données dans un attribut, alors que le client Inertia 3.12 les cherche dans une balise `script`. Les deux ne se comprennent donc pas sans adaptation. Aucun client officiel n'existe pour Angular.

D'autres adaptateurs Inertia existent et n'ont pas été essayés : inertia_rs, ferro-inertia et loco-inertia. Ce dernier annonce la version 3, mais pour le framework Loco.

Les durées viennent d'une seule machine. Seul leur ordre de grandeur compte.

## Décision

1. Aucun de ces outils n'est ajouté : les pages du serveur restent rendues par Askama.
2. Une équipe qui connaît Vue, React ou Angular choisit le [client séparé](015-clients.md), avec les vrais outils de son framework.
3. Van est écarté définitivement.
4. Les composants gardent les mêmes noms partout, pour passer facilement de l'un à l'autre.

## Conséquences

1. `fw` ne propose pas de pages Vue ou React pilotées par le serveur.
2. Pour Inertia, la décision est à revoir si un adaptateur pour Axum suit la version 3.
3. La syntaxe de Vue est proposée autrement, voir l'[ADR 019](019-syntaxe-vue.md).
