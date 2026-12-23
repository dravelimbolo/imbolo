# Sécurité

Ces protections sont actives dans tous les processus, sans aucun réglage.

| Protection | Valeur par défaut | Réglage |
|---|---|---|
| Taille d'une requête | 1 Mio | `FW_BODY_LIMIT`, en octets |
| Durée de traitement | 30 secondes | `FW_TIMEOUT`, en secondes |
| Débit par client | 50 requêtes par seconde, 100 en pointe | `FW_RATE_LIMIT`, 0 pour désactiver |
| En-têtes de sécurité | CSP, HSTS, `nosniff`, anti-cadre | Une route peut poser sa propre valeur |
| Panne du code | Réponse 500 sans détail | Détail dans le journal |
| Journal | Sans paramètre d'URL ni en-tête | `FW_LOG` : `error`, `warn`, `info`, `debug`, `trace` |

`/sante` n'est pas soumise à ces limites.

## Adresse du client

```mermaid
flowchart LR
    C["Client"] --> P["Serveur frontal"]
    P -- "X-Forwarded-For" --> A["Application"]
    A -- "adresse et jeton interne" --> S["Service extrait"]
```

`X-Forwarded-For` est ignoré, car n'importe qui peut l'écrire. Derrière un serveur frontal, indiquer son adresse dans `FW_TRUSTED_PROXIES`, plusieurs adresses étant séparées par des virgules. Sans ce réglage, tous les clients partagent la même limite de débit.

Un service extrait applique la limite au vrai client, grâce au jeton `FW_INTERNAL_TOKEN` partagé avec l'application.

## Développement

`FW_DEVELOPMENT=1` retire les exigences liées à HTTPS. `fw serve` et les tests la définissent. Ne jamais la définir en production.

## Limites

1. HTTPS est assuré par le serveur frontal, pas par l'application.
2. La limite de débit est tenue en mémoire par chaque processus : deux exemplaires comptent séparément.
3. Un client très lent à envoyer ses en-têtes n'est pas coupé. Le serveur frontal doit s'en charger.
