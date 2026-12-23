/** Texte d'une valeur dans une liste. */
export function shown(value: string | number | boolean | null | undefined) {
  if (typeof value === "boolean") return value ? "Oui" : "Non";
  return value?.toString() ?? "Non renseigné";
}

/** Jour sans fuseau : le convertir le décalerait d'un jour à l'ouest de Londres. */
export function shownDate(value: string | null | undefined) {
  return value?.split("-").reverse().join("/") ?? shown(value);
}

/** Heure dans le fuseau du navigateur. */
export function shownInstant(value: string | null | undefined) {
  if (!value) return shown(null);
  const [date = "", time = ""] = instantInput(value).split("T");
  return `${shownDate(date)} ${time.slice(0, 5)}`;
}

/** Valeur d'une saisie `datetime-local`. Les secondes sont écrites si elles comptent. */
export function instantInput(value: string | null | undefined) {
  if (!value) return "";
  const moment = new Date(value);
  const two = (part: number) => part.toString().padStart(2, "0");
  const date = [
    moment.getFullYear().toString().padStart(4, "0"),
    two(moment.getMonth() + 1),
    two(moment.getDate()),
  ];
  const time = [two(moment.getHours()), two(moment.getMinutes())];
  if (moment.getSeconds()) time.push(two(moment.getSeconds()));
  return `${date.join("-")}T${time.join(":")}`;
}
