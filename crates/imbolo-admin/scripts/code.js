// Montre le code à 6 chiffres dans six cases. La saisie reste un seul champ : le collage, le
// remplissage automatique et les lecteurs d'écran marchent. Sans ce script, un champ ordinaire
// accepte aussi les codes de secours. Les phrases viennent de la page, déjà traduites.
const LENGTH = 6;
const field = document.querySelector(".code");
const code = field.querySelector("input");
const zone = field.querySelector(".chiffres");
const other = field.querySelector(".autre");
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
  const words = withBoxes ? zone.dataset : other.dataset;
  hasBoxes = withBoxes;
  zone.classList.toggle("en-cases", withBoxes);
  code.inputMode = withBoxes ? "numeric" : "text";
  code.autocomplete = withBoxes ? "one-time-code" : "off";
  field.querySelector("label").textContent = words.label;
  field.querySelector(".aide").textContent = words.help;
  other.textContent = words.other;
  draw();
};

row.className = "cases-code";
row.setAttribute("aria-hidden", "true");
row.append(...boxes);
zone.append(row);
other.hidden = false;
code.addEventListener("input", draw);
for (const name of ["focus", "click", "keyup"]) code.addEventListener(name, toEnd);
other.addEventListener("click", () => {
  code.value = "";
  choose(!hasBoxes);
  code.focus();
});
choose(true);
