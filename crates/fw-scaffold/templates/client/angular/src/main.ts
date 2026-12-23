import { bootstrapApplication } from "@angular/platform-browser";

import icon from "../../interface/styles/icone.svg";
import { App } from "./app/app";
import { appConfig } from "./app/app.config";

const link = document.createElement("link");
Object.assign(link, { rel: "icon", type: "image/svg+xml", href: icon });
document.head.append(link);

bootstrapApplication(App, appConfig).catch(console.error);
