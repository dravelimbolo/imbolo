# 028. Donner un cache en mémoire, sans rien garder par défaut

## Contexte

Certaines lectures coûtent cher et changent peu. Garder une valeur est simple, mais l'oublier au bon moment ne l'est pas : une erreur montre une donnée périmée, ou celle d'une autre personne.

## Décision

1. `imbolo_runtime::cache::Cache` s'emploie dans la couche application, où se trouvent les règles qui disent quand oublier.
2. La taille et la durée sont obligatoires : une valeur oubliée par erreur finit par partir, et la mémoire reste bornée.
3. Le code produit par `fw` n'en utilise aucun.
4. La bibliothèque `moka` gère la place, la durée et les calculs simultanés. Son nom n'apparaît pas dans le code des projets, et elle n'est compilée que si le module le demande.

## Conséquences

1. Un cache s'ajoute en quelques lignes, et les tests produits avec la ressource repèrent un oubli après une modification.
2. Une donnée peut rester ancienne pendant la durée choisie, surtout avec plusieurs copies de l'application.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Redis | Un service de plus, une panne de plus et des données à convertir, pour un gain rare au début |
| Garder les réponses de l'API | L'adresse ne dit pas qui demande : risque de montrer la donnée d'une autre personne |
| Un cache dans chaque ressource produite | Des données périmées sans que le développeur l'ait décidé |
| Écrire l'éviction dans Imbolo | Un code délicat, déjà bien fait ailleurs |
