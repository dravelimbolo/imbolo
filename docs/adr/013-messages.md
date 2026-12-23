# ADR 013 : Confirmer l'adresse avant de créer le compte

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une adresse jamais vérifiée permet de créer un compte au nom d'une autre personne. Un mot de passe oublié bloque son propriétaire.

## Décision

1. Un seul mécanisme : un lien à usage unique, qui sert à choisir un mot de passe. Il crée le compte s'il n'existe pas.
2. Le mot de passe est choisi après l'ouverture du lien. Un intrus ne peut donc pas préparer un compte que sa victime confirmerait.
3. L'envoi utilise `lettre`, en SMTP chiffré. Le `Mailer` est donné aux modules par le câblage, comme une base.

## Conséquences

1. Il n'existe aucun compte non confirmé, donc aucun état à vérifier à la connexion.
2. L'API d'inscription change quand les messages sont activés : l'adresse seule, puis le jeton et le mot de passe.
3. Un serveur d'envoi devient nécessaire en production.
