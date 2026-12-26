// Affiche un mot de passe à la demande et montre un code à 6 chiffres dans six cases.
// Sans ce script, les deux restent des champs ordinaires. Les phrases viennent de la page.
const LENGTH = 6;

const setUpEye = (eye) => {
  const password = document.getElementById(eye.getAttribute("aria-controls"));
  const show = (visible) => {
    password.type = visible ? "text" : "password";
    eye.setAttribute("aria-pressed", visible);
  };
  eye.hidden = false;
  eye.addEventListener("click", () => show(password.type === "password"));
  // Le navigateur ne doit pas retenir la saisie comme un texte ordinaire.
  password.form.addEventListener("submit", () => show(false));
};

// La saisie reste un seul champ : le collage, le remplissage automatique et les lecteurs
// d'écran marchent.
const setUpCode = (zone) => {
  const code = zone.querySelector("input");
  const field = zone.parentElement;
  const other = field.querySelector(".autre");
  const help = field.querySelector(".champ-aide, .form-text[id]");
  const label = field.querySelector("label");
  const boxes = Array.from({ length: LENGTH }, () => document.createElement("span"));
  const row = document.createElement("div");
  let hasBoxes = false;

  const draw = () => {
    if (!hasBoxes) return;
    code.value = code.value.replace(/\D/g, "").slice(0, LENGTH);
    const place = Math.min(code.value.length, LENGTH - 1);
    boxes.forEach((box, rank) => {
      box.textContent = code.value[rank] ?? "";
      box.classList.toggle("active", rank === place);
    });
  };
  // Le curseur reste après le dernier chiffre, comme les cases le montrent.
  const toEnd = () => {
    if (hasBoxes) code.setSelectionRange(code.value.length, code.value.length);
  };
  const choose = (withBoxes) => {
    hasBoxes = withBoxes;
    zone.classList.toggle("en-cases", withBoxes);
    code.inputMode = withBoxes ? "numeric" : "text";
    if (other) {
      const words = withBoxes ? zone.dataset : other.dataset;
      label.textContent = words.label;
      if (help) help.textContent = words.help;
      other.textContent = words.other;
    }
    draw();
  };

  row.className = "cases-code";
  row.setAttribute("aria-hidden", "true");
  row.append(...boxes);
  zone.append(row);
  code.addEventListener("input", draw);
  for (const name of ["focus", "click", "keyup"]) code.addEventListener(name, toEnd);
  if (other) {
    other.hidden = false;
    other.addEventListener("click", () => {
      code.value = "";
      choose(!hasBoxes);
      code.focus();
    });
  }
  choose(true);
};

document.querySelectorAll(".oeil").forEach(setUpEye);
document.querySelectorAll(".chiffres").forEach(setUpCode);
