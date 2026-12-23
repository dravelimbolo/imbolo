# ADR 014 : Vérifier les droits pendant toute une connexion WebSocket

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une connexion WebSocket peut durer des heures. Vérifier la session seulement à l'ouverture laisserait une personne déconnectée continuer à recevoir des messages. Un navigateur ouvre aussi cette connexion depuis n'importe quel site, avec les cookies de la personne.

## Décision

1. Une route WebSocket a une règle d'accès, comme toute autre route. L'origine et la règle sont vérifiées avant l'ouverture.
2. La règle est vérifiée de nouveau toutes les 30 secondes, en dehors du code du module. Ni un client bavard ni une route qui n'écoute pas ne peuvent l'éviter.
3. Le relais d'un service extrait transmet les octets sans les lire. L'application contrôle l'origine, le service contrôle les droits.
4. `fw add websocket` crée un module ordinaire, `notifications`. Les autres modules passent par son contrat et ne connaissent pas WebSocket.

## Conséquences

1. Une déconnexion ferme le flux en 30 secondes au plus, délai réglable.
2. Si le module `auth` est injoignable, les flux se ferment avec le code 1013. Le navigateur se reconnecte ensuite. Une session terminée donne le code 1008, sans nouvelle tentative.
3. Les messages ne sont pas enregistrés : une personne absente ne les reçoit pas.
4. Avec plusieurs exemplaires d'un même processus, chacun prévient seulement ses propres connexions.
