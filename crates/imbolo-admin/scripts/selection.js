// Coche ou décoche toute la page. Sans ce script, cette case reste cachée. Les tuiles n'en ont pas.
const all = document.getElementById("tout-choisir");
if (all) {
  const boxes = [...document.querySelectorAll(".choisir input[name='id']")];
  const show = () => {
    const chosen = boxes.filter((box) => box.checked).length;
    all.checked = chosen === boxes.length;
    all.indeterminate = chosen > 0 && chosen < boxes.length;
  };
  all.hidden = false;
  all.addEventListener("change", () => {
    for (const box of boxes) box.checked = all.checked;
  });
  for (const box of boxes) box.addEventListener("change", show);
  show();
}
