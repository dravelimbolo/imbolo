const target = process.env.FW_API_URL ?? "http://127.0.0.1:3000";

// Le reste des adresses appartient à l'API et aux pages du serveur.
// L'hôte reste celui du navigateur : l'application vérifie l'origine des requêtes.
export default { "^/(?!app/)": { target, ws: true } };
