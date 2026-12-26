<script setup lang="ts">
import { computed } from "vue";
import { RouterLink, useRoute } from "vue-router";

import { t } from "../api/language";
import { canAdminister, canOpen } from "../api/session";
import { accounts, screens } from "../generated/screens";
import { Icone } from "../ui";
import Deconnexion from "./Deconnexion.vue";
import Rubriques from "./Rubriques.vue";
import { splitMenu } from "./sections";
import { useSession } from "./session";

const { data: session } = useSession();
const route = useRoute();
const links = computed(() =>
  screens.filter((screen) => canOpen(session.value, screen)),
);
const menu = computed(() => splitMenu(links.value));
</script>

<template>
  <nav
    v-if="links.length > 0 || accounts.length > 0"
    class="navigation"
    :aria-label="t('Menu principal')"
  >
    <div class="rubriques">
      <Rubriques :screens="menu.shown" />
      <!-- Une nouvelle page referme la liste. -->
      <details v-if="menu.hidden.length > 0" :key="route.path" class="plus">
        <summary>{{ t("Plus") }}<Icone nom="chevron-down" /></summary>
        <div><Rubriques :screens="menu.hidden" /></div>
      </details>
    </div>
    <div class="outils">
      <a
        v-if="canAdminister(session)"
        class="outil"
        href="/administration"
        :title="t('Administration')"
      >
        <Icone nom="settings" /><span class="lu">{{ t("Administration") }}</span>
      </a>
      <RouterLink
        v-if="accounts.length > 0 && session === null"
        to="/auth/connexion"
      >
        <Icone nom="user-round" />{{ t("Se connecter") }}
      </RouterLink>
      <Deconnexion v-if="session" />
    </div>
  </nav>
</template>
