import createCache from "@emotion/cache";
import { CacheProvider } from "@emotion/react";
import { createTheme, ThemeProvider } from "@mui/material/styles";
import type { ReactNode } from "react";

const mark = document.querySelector<HTMLElement>("meta[property=csp-nonce]");
const cache = createCache({ key: "css", nonce: mark?.nonce });

/** Les couleurs et les formes viennent de tokens.css, mode sombre compris. */
const theme = createTheme({
  cssVariables: { nativeColor: true },
  palette: {
    primary: {
      main: "var(--couleur-action)",
      dark: "var(--couleur-action-survol)",
      contrastText: "var(--couleur-action-texte)",
    },
    error: {
      main: "var(--couleur-erreur)",
      dark: "var(--couleur-erreur-survol)",
      contrastText: "var(--couleur-erreur-texte)",
    },
    text: {
      primary: "var(--couleur-texte)",
      secondary: "var(--couleur-texte-discret)",
    },
    background: {
      default: "var(--couleur-fond)",
      paper: "var(--couleur-surface)",
    },
    action: { active: "var(--couleur-texte-discret)" },
    divider: "var(--couleur-separateur)",
  },
  typography: {
    fontFamily: "var(--police)",
    button: { fontSize: "1rem", textTransform: "none" },
  },
  components: {
    MuiButton: {
      defaultProps: { disableElevation: true },
      styleOverrides: {
        root: {
          minHeight: "var(--cible)",
          paddingInline: "var(--espace-6)",
          borderRadius: "var(--arrondi-bouton)",
          // MUI retire le contour du clavier.
          "&:focus-visible": { outline: "3px solid var(--couleur-focus)" },
          ".barre &": { paddingInline: 0 },
          ".barre &:focus-visible": { outlineColor: "currentcolor" },
        },
      },
    },
    MuiCard: {
      defaultProps: { variant: "outlined" },
      styleOverrides: { root: { borderRadius: "var(--arrondi)" } },
    },
    MuiTable: { styleOverrides: { root: { captionSide: "top" } } },
    MuiOutlinedInput: {
      styleOverrides: {
        root: {
          borderRadius: "var(--arrondi-champ)",
          backgroundColor: "var(--couleur-surface)",
        },
        notchedOutline: { borderColor: "var(--couleur-bordure)" },
        input: { "&:focus-visible": { outline: "none" } },
      },
    },
  },
});

/** Branche la bibliothèque de composants du thème. */
export function Theme({ children }: { children: ReactNode }) {
  return (
    <CacheProvider value={cache}>
      <ThemeProvider theme={theme}>{children}</ThemeProvider>
    </CacheProvider>
  );
}
