import type { Genre } from "./classes";

const common = { minHeight: "var(--cible)" } as const;

/** Apparence de chaque bouton dans Vuetify. */
export const looks = {
  principal: { ...common, variant: "flat", color: "primary" },
  secondaire: { ...common, variant: "outlined" },
  danger: { ...common, variant: "flat", color: "error" },
  discret: { ...common, variant: "text" },
} as const satisfies Record<Genre, object>;
