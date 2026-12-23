import "./ui/styles.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { createBrowserRouter } from "react-router";

import { App } from "./app/App";
import { routes } from "./app/routes";

const router = createBrowserRouter(routes, { basename: "/app" });

const root = document.getElementById("application");
if (!root) throw new Error("index.html doit contenir #application");
createRoot(root).render(
  <StrictMode>
    <App router={router} />
  </StrictMode>,
);
