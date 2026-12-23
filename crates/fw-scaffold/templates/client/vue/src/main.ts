import "../../interface/styles/tokens.css";
import "../../interface/styles/base.css";
import "../../interface/styles/composants.css";

import { createWebHistory } from "vue-router";

import icon from "../../interface/styles/icone.svg";
import { create } from "./app/create";

const link = document.createElement("link");
Object.assign(link, { rel: "icon", type: "image/svg+xml", href: icon });
document.head.append(link);

create(createWebHistory("/app/")).app.mount("#application");
