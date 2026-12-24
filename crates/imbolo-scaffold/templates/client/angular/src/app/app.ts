import {
  afterNextRender,
  Component,
  type ElementRef,
  inject,
  Injector,
  signal,
  viewChild,
} from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import {
  NavigationEnd,
  NavigationError,
  Router,
  RouterLink,
  RouterOutlet,
} from "@angular/router";

import { t } from "../api/language";
import { Erreur } from "../pages/erreur";
import { Alerte } from "../ui";
import { Menu } from "./menu";
import type { Notice } from "./screen";

/** Cadre de toutes les pages. */
@Component({
  selector: "app-root",
  imports: [Alerte, Erreur, Menu, RouterLink, RouterOutlet],
  templateUrl: "./app.html",
})
export class App {
  protected readonly t = t;

  private readonly router = inject(Router);
  private readonly injector = inject(Injector);
  private readonly main = viewChild.required<ElementRef<HTMLElement>>("main");
  private path: string | undefined;

  protected readonly notice = signal<string | undefined>(undefined);
  /** Le fichier d'un écran peut manquer après une mise à jour. */
  protected readonly hasFailed = signal(false);

  constructor() {
    this.router.events.pipe(takeUntilDestroyed()).subscribe((event) => {
      if (event instanceof NavigationError) this.hasFailed.set(true);
      if (event instanceof NavigationEnd) this.turnPage(event);
    });
  }

  private turnPage({ urlAfterRedirects }: NavigationEnd): void {
    const { state } = this.router.currentNavigation()?.extras ?? {};
    this.notice.set((state as Notice | undefined)?.notice);
    this.hasFailed.set(false);
    const [path] = urlAfterRedirects.split("?");
    const hasChanged = this.path !== undefined && this.path !== path;
    this.path = path;
    // Un lecteur d'écran annonce la nouvelle page, comme après un vrai chargement.
    const focus = () => this.main().nativeElement.focus();
    if (hasChanged) afterNextRender(focus, { injector: this.injector });
  }

  /** Le lien viserait sinon la page d'accueil, à cause de la balise base. */
  protected skip(event: Event): void {
    event.preventDefault();
    this.main().nativeElement.focus();
  }
}
