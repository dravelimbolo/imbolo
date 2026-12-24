import type { ReactNode } from "react";

/** Branche la bibliothèque de composants du thème. Celui-ci n'en a pas. */
export function Theme({ children }: { children: ReactNode }) {
  return children;
}
