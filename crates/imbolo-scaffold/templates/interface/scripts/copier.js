// Ajoute un bouton « Copier » aux commandes de la page de bienvenue. Sans JavaScript, un clic sur le texte le sélectionne.

const page = document.querySelector(".bienvenue");
/** Durée d'affichage de la confirmation, en millisecondes. */
const shown = 2200;

function equip(source) {
  const text = source.textContent;
  // Les phrases viennent de la page, déjà traduites.
  const messages = source.closest(".fichier")
    ? { name: page.dataset.copierChemin, done: page.dataset.cheminCopie }
    : { name: page.dataset.copierCommande, done: page.dataset.commandeCopiee };
  const name = messages.name.replace("{commande}", text);
  const button = document.createElement("button");
  const label = document.createElement("span");
  const status = document.createElement("p");
  let timer;

  function reset() {
    label.textContent = page.dataset.copier;
    button.classList.remove("copie-reussie");
    button.setAttribute("aria-label", name);
    status.textContent = "";
    status.className = "discret";
  }

  button.type = "button";
  button.className = "copier";
  status.setAttribute("role", "status");
  reset();
  button.append(label);
  source.after(button, status);

  button.addEventListener("click", async () => {
    clearTimeout(timer);
    reset();
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Le navigateur a refusé : le texte est prêt pour une copie au clavier.
      window.getSelection()?.selectAllChildren(source);
      status.className = "aide-copie";
      status.textContent = page.dataset.aide;
      return;
    }
    label.textContent = page.dataset.copie;
    button.classList.add("copie-reussie");
    button.setAttribute("aria-label", page.dataset.copie);
    status.textContent = messages.done;
    timer = setTimeout(reset, shown);
  });
}

page?.querySelectorAll("code").forEach(equip);
