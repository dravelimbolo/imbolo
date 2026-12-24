<script setup lang="ts">
import { nextTick, ref, useTemplateRef } from "vue";
import { RouterLink, RouterView, useRoute, useRouter } from "vue-router";

import { t } from "../api/language";
import Erreur from "../pages/Erreur.vue";
import { Alerte } from "../ui";
import Menu from "./Menu.vue";
import { notice } from "./notice";

const route = useRoute();
const router = useRouter();
const main = useTemplateRef<HTMLElement>("main");

// Un lecteur d'écran annonce la nouvelle page, comme après un vrai chargement.
router.afterEach(async (to, from) => {
  if (from.matched.length === 0 || to.path === from.path) return;
  await nextTick();
  main.value?.focus();
});

// Le fichier d'un écran peut manquer après une mise à jour.
const hasFailed = ref(false);
router.onError(() => (hasFailed.value = true));
router.afterEach(() => (hasFailed.value = false));
</script>

<template>
  <a class="evitement" href="#contenu">{{ t("Aller au contenu") }}</a>
  <header class="barre">
    <div class="barre-contenu">
      <RouterLink class="marque" to="/">{{name}}</RouterLink>
      <Menu />
    </div>
  </header>
  <main id="contenu" ref="main" class="contenu" tabindex="-1">
    <Alerte v-if="notice" genre="succes">{{ notice }}</Alerte>
    <Erreur v-if="hasFailed" />
    <RouterView v-else v-slot="{ Component }">
      <component :is="Component" :key="route.path" />
    </RouterView>
  </main>
</template>
