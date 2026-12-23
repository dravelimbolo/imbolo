// Affiche les notifications reçues par WebSocket. Sans JavaScript, le reste du site fonctionne.

const zone = document.getElementById("notifications");
const longestDelay = 60_000;
/** Code envoyé quand la session est terminée : se reconnecter ne servirait à rien. */
const sessionEnded = 1008;
let delay = 1_000;

function show(message) {
  const alert = document.createElement("div");
  alert.className = "alerte alerte-information";
  const text = document.createElement("p");
  text.className = "message";
  // textContent : le message n'est jamais lu comme du HTML.
  text.textContent = message;
  const close = document.createElement("button");
  close.type = "button";
  close.className = "bouton bouton-discret";
  close.textContent = "Fermer";
  close.setAttribute("aria-label", `Fermer la notification : ${message}`);
  close.addEventListener("click", () => alert.remove());
  alert.append(text, close);
  zone.append(alert);
}

function connect() {
  const address = new URL("/notifications/flux", location.href);
  address.protocol = address.protocol.replace("http", "ws");
  const socket = new WebSocket(address);
  socket.addEventListener("open", () => {
    delay = 1_000;
  });
  socket.addEventListener("message", (event) => show(JSON.parse(event.data).message));
  socket.addEventListener("close", (event) => {
    if (event.code === sessionEnded) return;
    // Une part de hasard évite que tous les navigateurs reviennent ensemble.
    setTimeout(connect, delay * (0.5 + Math.random() / 2));
    delay = Math.min(delay * 2, longestDelay);
  });
}

if (zone) connect();
