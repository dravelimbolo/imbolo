import "./ui/styles.css";

import { createWebHistory } from "vue-router";

import { create } from "./app/create";

create(createWebHistory("/app/")).app.mount("#application");
