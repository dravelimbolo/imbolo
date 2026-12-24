# 027. Mesurer les demandes sur une adresse à part

## Contexte

Le journal décrit chaque demande, mais ne dit pas si l'application ralentit ni si les erreurs augmentent. Ces mesures montrent aussi l'activité d'une entreprise : elles ne doivent pas être publiques.

## Décision

1. Chaque processus compte ses demandes et leur durée, par route, méthode et statut, au format texte de Prometheus.
2. Rien n'est mesuré ni ouvert tant que `FW_METRICS_ADDRESS` est absent. L'adresse publique ne donne jamais les mesures.
3. La route est celle du code, comme `/catalogue/produits/{id}`. Les adresses inconnues sont comptées ensemble, comme les méthodes inventées : la mémoire reste bornée et aucun identifiant ne sort.
4. Une seule mesure suffit : son compteur donne le nombre de demandes et d'erreurs, ses groupes donnent les durées.

## Conséquences

1. Un outil courant, comme Prometheus et Grafana, se branche sans code.
2. Les valeurs repartent de zéro à chaque démarrage, ce que ces outils savent gérer.
3. En microservices, une demande relayée est comptée par l'application, puis par le service.

## Alternatives écartées

| Solution | Raison |
|---|---|
| `/metrics` sur l'adresse publique | Une règle oubliée dans le serveur frontal publie l'activité |
| OpenTelemetry | Un collecteur et de nombreuses dépendances avant la première courbe. Utile plus tard pour suivre une demande entre plusieurs services |
| Un tableau de bord fourni | Il demande de garder les valeurs dans le temps, le métier de Prometheus |
