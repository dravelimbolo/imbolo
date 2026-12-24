# 022. Garder la langue et le fuseau dans le compte, les porter par cookie

## Contexte

Une personne veut retrouver sa langue et son fuseau sur chaque appareil. Les lire dans la base à chaque page ajouterait une requête partout, même dans les services qui n'ont pas la table des comptes.

## Décision

1. Le compte garde les deux choix, facultatifs.
2. La connexion les copie dans les cookies `langue` et `fuseau`, pour la durée de la session. Chaque processus les lit sans appeler les comptes.
3. Un compte sans choix efface ces cookies. La déconnexion aussi.
4. Ces cookies sont lisibles par les clients et ne contiennent rien de secret. Une valeur inconnue est ignorée.
5. Un courriel suit la langue du compte, sinon celle de la demande, retenue avant l'envoi en arrière-plan.

## Conséquences

1. Un changement fait sur un appareil atteint les autres à leur prochaine connexion.
2. Un client recharge la page si la connexion change la langue.
3. Sur un poste partagé, le choix d'une personne ne reste pas pour la suivante.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Lire le compte à chaque demande | Une requête de plus partout, et un appel réseau depuis un service extrait |
| Placer le choix dans la session | Les écrans du client ne pourraient pas le lire |
| Garder le cookie après la déconnexion | La personne suivante hériterait d'une langue qu'elle n'a pas choisie |
