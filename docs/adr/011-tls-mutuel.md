# ADR 011 : Chiffrer les échanges entre processus avec une identité par service

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une extraction fait passer par le réseau des appels qui restaient en mémoire. Un jeton partagé prouve l'appartenance à l'application, sans chiffrer ni dire quel processus appelle.

## Décision

1. Dès qu'il y a deux processus, leurs échanges utilisent TLS 1.3 dans les deux sens. Aucun mode en clair n'existe : sans certificat, le processus refuse de démarrer.
2. Chaque processus a un certificat à son nom. L'appelant vérifie qu'il parle au service voulu, et le service n'admet que les appelants déduits de `fw.toml`.
3. L'application possède sa propre autorité. Les autorités publiques ne sont pas acceptées pour ces échanges.
4. En production, un programme généré crée les certificats avant le démarrage. Lui seul voit la clé de l'autorité.
5. En développement et pendant les tests, des certificats neufs sont créés à chaque lancement.
6. Le chiffrement vient de `rustls` et les certificats de `rcgen`. Aucune cryptographie n'est écrite dans ce dépôt.

```mermaid
flowchart LR
    F["Serveur frontal"] --> A["Application"]
    A -- "TLS mutuel : relais, documentation" --> P["Service : adresse publique"]
    A -- "TLS mutuel : contrats, événements" --> I["Service : adresse interne"]
    S["Sonde locale"] -- "/sante, en clair" --> H["Service : 127.0.0.1"]
```

## Conséquences

1. L'adresse d'un service doit utiliser son nom, qui est vérifié dans le certificat.
2. Un service ne répond plus à une requête directe, même sur la machine de développement. Passer par l'application.
3. Le jeton partagé reste demandé, en seconde protection.
4. Un projet d'un seul processus n'a ni certificat ni réglage supplémentaire.
