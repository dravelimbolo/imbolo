# 021. Traduire à la sortie, avec la phrase comme clé

## Contexte

Une erreur est écrite par un service qui ne connaît ni la page ni la personne. Elle peut traverser plusieurs processus avant d'être affichée.

## Décision

1. La phrase française du code est la clé. Le code reste lisible, et une traduction absente n'efface rien.
2. La traduction se fait une seule fois, à la sortie du processus qui répond à la personne. Entre deux services, l'erreur garde sa phrase d'origine.
3. Une clé peut contenir des valeurs : `{nom} {id} introuvable`. Elles sont retrouvées dans la phrase finie, puis replacées sans être interprétées.
4. Les fichiers sont inclus dans le programme. Ceux d'un module sont rangés avec lui et le suivent dans un autre projet ou un service.
5. La langue vient d'un cookie, du navigateur, puis du projet. Seule une langue déclarée est rendue.

## Conséquences

1. Les règles métier, les contrats et les erreurs existants ne changent pas.
2. Modifier une phrase française demande de modifier sa clé dans chaque langue.
3. Deux phrases identiques ont la même traduction.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Des clés comme `erreur.produit.absent` | Le code ne dit plus ce que lit la personne, et une clé oubliée s'affiche telle quelle |
| Des arguments ajoutés à chaque erreur | Chaque erreur existante serait à réécrire, contrats compris |
| Passer la langue aux services | Le métier dépendrait de la présentation |
