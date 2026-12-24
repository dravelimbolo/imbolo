# 024. Chercher, trier et filtrer sans langage de requête

## Contexte

Une liste rendue page par page oblige à tout parcourir pour retrouver un élément. Les trois bases ne comparent pas les textes de la même façon et ne placent pas les valeurs absentes au même endroit.

## Décision

1. Chaque ressource a ses critères typés : un texte, un ordre, un filtre par booléen et par lien. Ils sont dans le métier et ne dépendent ni de HTTP, ni de la base.
2. L'ordre vient d'une liste de colonnes connue à la compilation. Un autre nom est refusé sur le champ `sort`.
3. `%` et `_` se cherchent comme du texte. La base met elle-même en minuscules la colonne et le texte cherché.
4. L'identifiant départage toujours les égalités, et une valeur absente vient en dernier.
5. Le total utilise les mêmes critères que la page.
6. Un paramètre vide vaut un paramètre absent : un formulaire sans JavaScript envoie tous ses champs.
7. Les pages gardent leurs critères dans l'adresse. Elle se partage et le retour du navigateur fonctionne.

## Conséquences

1. Le code produit se lit et se change comme le reste : une condition de plus est une ligne dans `matching`.
2. Une recherche au milieu d'un texte lit toute la table. Au-delà de quelques centaines de milliers de lignes, prévoir un index de recherche propre à la base.
3. L'ordre des accents dépend de la base, et SQLite ne rapproche pas `É` de `é`.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Un langage de filtres dans l'adresse | Il donnerait accès à toute colonne et à des requêtes coûteuses |
| La recherche plein texte de chaque base | Trois syntaxes et trois résultats différents |
| Un curseur au lieu d'un numéro de page | Il empêche d'aller à une page précise, que les écrans montrent |
