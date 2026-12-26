import { Location } from "@angular/common";
import { provideLocationMocks } from "@angular/common/testing";
import { TestBed } from "@angular/core/testing";
import { Router } from "@angular/router";
import userEvent from "@testing-library/user-event";

import { App } from "../app/app";
import { appConfig } from "../app/app.config";
import { fakeApi, type Replies } from "./api";

export { fireEvent, screen, waitFor, within } from "@testing-library/dom";

/** Ouvre un écran devant une fausse API. Changer `replies` change la réponse suivante. */
export function open(path: string, replies: Replies) {
  const sent = fakeApi(replies);
  TestBed.configureTestingModule({
    providers: [...appConfig.providers, provideLocationMocks()],
  });
  const router = TestBed.inject(Router);
  const location = TestBed.inject(Location);
  TestBed.createComponent(App);
  const go = (path: string) => router.navigateByUrl(path);
  void go(path);
  const address = () => new URL(location.path(), window.location.origin);
  return { address, go, replies, sent, user: userEvent.setup() };
}
