import { Component } from "@angular/core";

import { t } from "../api/language";
import { project } from "../generated/project";
import { Copie } from "./copie";
import { line, steps } from "./steps";

/** Page de bienvenue, à remplacer par la vôtre. */
@Component({
  selector: "app-accueil",
  imports: [Copie],
  templateUrl: "./accueil.html",
})
export class Accueil {
  protected readonly t = t;
  protected readonly project = project;
  protected readonly steps = steps;
  protected readonly line = line;
  protected readonly file = "client/src/pages/accueil.html";
}
